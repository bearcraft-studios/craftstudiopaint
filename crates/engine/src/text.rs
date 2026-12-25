//! Text layers: a text of one or more lines set in one face, size and colour, across (lines top to
//! bottom, each lined up left, centred or right in the box as wide as the longest) or down (lines
//! as columns right to left, characters top to bottom: runs of up to two half-width characters
//! stand upright side by side, longer ones lie on their side). Lines stand 1.2 × the size apart
//! as text starts (the stored percentage). Its picture is drawn again whenever the text changes.
//! Characters may carry their own styles (bold, italic, underlined, struck), size, colour and face:
//! those set on a selection while the text was typed (measured: only the selected characters
//! change, a line's characters share one baseline at its biggest characters' ascent, and what is
//! typed after a character takes its look).
//! A box dragged out holds the lines across (wrapping at its width) or the columns down (wrapping
//! at its height, from its right side); a text on a circle sets its first line round it.

use std::collections::HashMap;

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, point};

use crate::colour::Rgba;
use crate::fonts::{self, Face};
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

/// A text set round a circle (its first line alone; underline, strike and a box's wrapping left
/// out): the circle's middle is the text's point, each character stands on it at its place along
/// the line, turned to follow it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextCircle {
    /// The circle's radius, canvas pixels.
    pub radius: f32,
    /// Clockwise: the characters run clockwise, standing outside the circle; else they run the
    /// other way round, standing inside it.
    pub clockwise: bool,
    /// Where the text's stretch of the circle starts and ends, degrees clockwise from the
    /// circle's top (the same: all the way round).
    pub start: f32,
    pub end: f32,
    /// The characters spaced evenly from the start to the end.
    pub even: bool,
}

/// The circle a circular text starts on: the sub tool's radius (stored 100).
pub const CIRCLE_RADIUS: f32 = 100.0;
/// A circle's radius limits, canvas pixels (the Radius row's range: no unit of length, so not
/// converted to the document's).
pub const CIRCLE_MIN: f32 = 5.0;
pub const CIRCLE_MAX: f32 = 50000.0;

/// How far round a new circle's stretch goes, degrees (the rest of the circle left open).
pub const NEW_STRETCH: f32 = 330.0;

impl TextCircle {
    /// A new circle: its stretch as the text's alignment, direction and spacing set it (see
    /// [`TextCircle::stretch`]).
    pub fn new(radius: f32, clockwise: bool, even: bool, align: TextAlign, vertical: bool) -> TextCircle {
        let (start, end) = TextCircle::stretch(clockwise, even, align, vertical);
        TextCircle { radius, clockwise, start, end, even }
    }

    /// A new circle's stretch (start, end), degrees clockwise from the top, 0..=360: 330 degrees
    /// round, centred on the top (clockwise) or the bottom for a centred text, ending at the
    /// circle's right for a right-aligned one, else starting at its left; down the page a
    /// quarter on (centred on the right or the left, ending at the bottom, starting at the top).
    /// Spaced evenly, it starts as a left-aligned one.
    pub fn stretch(clockwise: bool, even: bool, align: TextAlign, vertical: bool) -> (f32, f32) {
        let half = NEW_STRETCH / 2.0;
        let gap = 360.0 - NEW_STRETCH;
        let (start, end) = match align {
            TextAlign::Centre if !even => {
                let middle = if vertical { 90.0 } else { 0.0 } + if clockwise { 0.0 } else { 180.0 };
                if clockwise { (middle - half, middle + half) } else { (middle + half, middle - half) }
            }
            TextAlign::Right if !even => {
                let end = if vertical { 180.0 } else { 90.0 };
                (if clockwise { end + gap } else { end - gap }, end)
            }
            _ => {
                let start = if vertical { 0.0 } else { 270.0 };
                (start, if clockwise { start - gap } else { start + gap })
            }
        };
        (whole_turns_off(start), whole_turns_off(end))
    }

    /// The direction changed: the start and the end change places, so the text keeps to its
    /// stretch.
    pub fn set_clockwise(&mut self, clockwise: bool) {
        if clockwise != self.clockwise {
            std::mem::swap(&mut self.start, &mut self.end);
            self.clockwise = clockwise;
        }
    }

    /// The radius as used: within the limits (the default for an unusable one).
    pub fn r(&self) -> f32 {
        if self.radius.is_finite() { self.radius.clamp(CIRCLE_MIN, CIRCLE_MAX) } else { CIRCLE_RADIUS }
    }

    /// How far round the text's stretch goes, degrees: from the start to the end the way the
    /// characters run, more than 0 and up to 360 (the same start and end: 360).
    pub fn span(&self) -> f32 {
        let (s, e) = (finite(self.start), finite(self.end));
        let mut d = if self.clockwise { e - s } else { s - e };
        d = d.rem_euclid(360.0);
        if d.abs() < 1e-6 { 360.0 } else { d }
    }

    /// The stretch's length, canvas pixels (rounded up to a whole pixel).
    pub fn room(&self) -> f32 {
        (self.r() * self.span().to_radians() - 1e-6).ceil().max(1.0)
    }

    /// The angle (radians, clockwise from the top) of the place `s` pixels along the stretch.
    pub fn angle_at(&self, s: f32) -> f32 {
        let a = finite(self.start).to_radians();
        if self.clockwise { a + s / self.r() } else { a - s / self.r() }
    }

    /// The point on a circle round (`cx`, `cy`) `out` pixels beyond the radius at angle `theta`.
    pub fn point(&self, cx: f32, cy: f32, theta: f32, out: f32) -> (f32, f32) {
        let r = self.r() + out;
        (cx + r * theta.sin(), cy - r * theta.cos())
    }
}

fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// An angle brought into 0..=360 degrees by whole turns.
fn whole_turns_off(mut a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    while a > 360.0 {
        a -= 360.0;
    }
    while a < 0.0 {
        a += 360.0;
    }
    a
}

/// A reading: small characters set over a run of the text (across above its line, down the page
/// right of its column; never on a circle), with its own look: its size, where it lines up along
/// the run, how its characters spread over a longer run, and how far it is moved along the run
/// and away from it. Readings take no room of their own while the lines' spacing is a percentage
/// (they stand in the gap above).
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// The run it reads: its first character's place in the text and how many characters.
    pub start: usize,
    pub len: usize,
    pub text: String,
    /// Its size, percent of the run's first character's.
    pub size: f32,
    /// Where it lines up along the run: 0 at its start, 1 its middle, 2 its end (a longer
    /// reading overhangs the other way).
    pub align: u8,
    /// How its characters spread over a longer run: 0 `space` apart (Free); 1 the room left
    /// shared between them; 2 shared in one part more than there are characters; 3 in as many
    /// parts as characters (a part between each two, the rest where it lines up).
    pub spacing: u8,
    /// The Free spacing between its characters, points.
    pub space: f32,
    /// Moved along the run, points.
    pub adjust: f32,
    /// Away from the run (across up, down the page right), points.
    pub distance: f32,
}

/// A new reading's size, percent of its run's (the tool's stored setting) and its limits.
pub const READING_SIZE: f32 = 50.0;
pub const READING_SIZE_MIN: f32 = 10.0;
pub const READING_SIZE_MAX: f32 = 100.0;
/// How far a reading may be moved along its run, points either way.
pub const READING_ADJUST: f32 = 99.99;
/// The limits of a reading's distance from its run and of its Free spacing, points.
pub const READING_GAP_MIN: f32 = -10.0;
pub const READING_GAP_MAX: f32 = 99.99;

impl Reading {
    /// A reading of `text` over the `len` characters from `start`, set as the tool's stored
    /// settings (half the size, at the run's start, Free spacing of 0, not moved).
    pub fn new(start: usize, len: usize, text: &str) -> Reading {
        Reading {
            start,
            len,
            text: text.to_owned(),
            size: READING_SIZE,
            align: 0,
            spacing: 0,
            space: 0.0,
            adjust: 0.0,
            distance: 0.0,
        }
    }

    /// Where its run ends (the character after it).
    pub fn end(&self) -> usize {
        self.start.saturating_add(self.len)
    }

    /// The spacing kept with a reading for the tool's choice (1, 2, 3 the three even ways, 4
    /// Free: stored 4).
    pub fn spacing_from_tool(code: u8) -> u8 {
        code & 3
    }

    /// The tool's choice for a reading's spacing (see [`Reading::spacing_from_tool`]).
    pub fn spacing_to_tool(spacing: u8) -> u8 {
        match spacing & 3 {
            0 => 4,
            s => s,
        }
    }

    /// The same look as `like` (its text and run kept).
    pub fn styled_as(&self, like: &Reading) -> Reading {
        Reading { start: self.start, len: self.len, text: self.text.clone(), ..like.clone() }
    }

    /// Its numbers within their limits (unusable ones as a new reading's).
    fn kept(&self) -> (f32, f32, f32, f32) {
        let within = |v: f32, lo: f32, hi: f32, or: f32| if v.is_finite() { v.clamp(lo, hi) } else { or };
        (
            within(self.size, READING_SIZE_MIN, READING_SIZE_MAX, READING_SIZE),
            within(self.space, READING_GAP_MIN, READING_GAP_MAX, 0.0),
            within(self.adjust, -READING_ADJUST, READING_ADJUST, 0.0),
            within(self.distance, READING_GAP_MIN, READING_GAP_MAX, 0.0),
        )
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
    /// lines wrap at its width and what runs past its foot is hidden (measured); down the page
    /// the columns wrap at its height from its right side and what runs past its left is hidden.
    /// None: each line runs as long as it is typed.
    pub frame: Option<(f32, f32)>,
    /// How far the text is turned about its box's middle, radians, clockwise as it shows (the
    /// turning handle over the box's top, measured).
    pub angle: f32,
    /// A box's lines filled out to its width (measured: four choices under Wrap text at frame):
    /// 0, 1, 2 the last line of each paragraph left, centred or right; 3 every line filled.
    pub justify: Option<u8>,
    /// Set round a circle (its middle at `x`, `y`).
    pub circle: Option<TextCircle>,
    /// The circle it was last set round, kept while it runs across: turned round one again, it
    /// comes back as it was.
    pub circle_kept: Option<TextCircle>,
    /// Its readings, in the order of their runs (which never overlap).
    pub readings: Vec<Reading>,
}

/// Where a line (or column) starts: its first character's place in the text and the caret's
/// line there (canvas pixels, the text upright).
#[derive(Clone, Copy, Debug)]
struct LineMark {
    first: usize,
    from: (f32, f32),
    to: (f32, f32),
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

/// The face the app's own words are set in, its palettes' and dialogs' (the menus', the tabs', the
/// titles' and the tips' are in [`interface_face`]), when the app found the system's (none: the
/// interface's).
static WORDS: std::sync::OnceLock<&'static [u8]> = std::sync::OnceLock::new();

/// Sets the palettes' and dialogs' words in `face` (a font file's bytes); false when it isn't a font
/// or one is already set.
pub fn set_words_face(face: &'static [u8]) -> bool {
    FontRef::try_from_slice(face).is_ok() && WORDS.set(face).is_ok()
}

/// The face of the palettes' and dialogs' words: the one set, else the interface's.
pub fn words_face() -> &'static [u8] {
    WORDS.get().copied().unwrap_or_else(interface_face)
}

/// Whether the palettes' and dialogs' words are in the built-in face (no system face set for them).
pub fn words_face_is_built_in() -> bool {
    WORDS.get().is_none() && interface_face_is_built_in()
}

/// How wide one line of a palette's or a dialog's `text` is at `size` (its em), the same units: in a
/// face set for them with each letter's own advance (measured: no pair kerning).
pub fn words_advance(text: &str, size: f32) -> f32 {
    match WORDS.get() {
        Some(face) => face_advance(face, text, size, false).unwrap_or_else(|| advance(text, size)),
        None => interface_advance(text, size),
    }
}

/// How far a letter of a line moves the next one along, pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LetterAdvance {
    /// As Windows sets the line: whole pixels.
    pub whole: f32,
    /// As the face's outline has it.
    pub natural: f32,
}

/// The letters of one line of `text` in the font `face` (a font file's bytes) as Windows' own text
/// sets them at `px` pixels to the em: each advance in whole pixels, the face's own table of them for
/// that size (`hdmx`: the widths its hinted letters have) where it holds one, else its natural one
/// rounded (measured: every printable ASCII letter of the interface's two faces, 12 to 27 px, as the
/// system gives them). None when `face` isn't a font, hasn't one of the letters or one belongs to a
/// script whose letters join or stack.
pub fn pixel_advances(face: &[u8], text: &str, px: u8) -> Option<Vec<LetterAdvance>> {
    let font = FontRef::try_from_slice(face).ok()?;
    let scaled = font.as_scaled(em_scale(&font, f32::from(px)));
    let table = hdmx(face, px);
    text.chars()
        .map(|c| {
            let plain = (' '..'\u{300}').contains(&c) || ('\u{2010}'..='\u{2122}').contains(&c);
            let id = scaled.glyph_id(c);
            if !plain || id.0 == 0 {
                return None;
            }
            let natural = scaled.h_advance(id);
            let held = table.and_then(|t| t.get(usize::from(id.0))).map(|w| f32::from(*w));
            Some(LetterAdvance { whole: held.unwrap_or_else(|| (natural + 0.5).floor()), natural })
        })
        .collect()
}

/// The advances in whole pixels a font file's `hdmx` table holds for `px` pixels to the em, by glyph
/// (the OpenType specification: a version, how many sizes, each one's length, then for each size its
/// pixels to the em, its widest glyph and every glyph's width).
fn hdmx(face: &[u8], px: u8) -> Option<&[u8]> {
    let short = |at: usize| Some(usize::from(u16::from_be_bytes(*face.get(at..)?.first_chunk()?)));
    let long = |at: usize| usize::try_from(u32::from_be_bytes(*face.get(at..)?.first_chunk()?)).ok();
    // the file's list of tables: 16 bytes each, its name, checksum, place and length
    let entry = (0..short(4)?).map(|i| 12 + 16 * i).find(|&at| face.get(at..at + 4) == Some(b"hdmx"))?;
    let (from, len) = (long(entry + 8)?, long(entry + 12)?);
    let table = face.get(from..from.checked_add(len)?)?;
    let (sizes, each) = (short(from + 2)?, long(from + 4)?);
    table.get(8..)?.chunks_exact(each.max(2)).take(sizes).find(|r| r.first() == Some(&px))?.get(2..)
}

/// How wide one line of `text` is in the interface's face at `size` (its em), the same units.
pub fn interface_advance(text: &str, size: f32) -> f32 {
    face_advance(interface_face(), text, size, true).unwrap_or_else(|| advance(text, size))
}

/// The same with each letter's own advance, no pair kerning (as the app we match measures its
/// menus and palette tabs: measured, the kerned widths miss them by up to 1.5 px).
pub fn interface_advance_unkerned(text: &str, size: f32) -> f32 {
    face_advance(interface_face(), text, size, false).unwrap_or_else(|| advance(text, size))
}

/// How wide one line of `text` is set in the font `face` (a font file's bytes) at `size` (its em),
/// the same units, with the face's pair kerning or without; none when `face` isn't a font.
pub fn face_advance(face: &[u8], text: &str, size: f32, kerned: bool) -> Option<f32> {
    let font = FontRef::try_from_slice(face).ok()?;
    if !(size.is_finite() && size > 0.0) {
        return Some(0.0);
    }
    let scaled = font.as_scaled(em_scale(&font, size));
    Some(line_advance(&scaled, text, size, kerned))
}

/// How wide one line of `text` is set in the built-in font at `size` (its em, as the apps' text
/// sizes go), the same units.
pub fn advance(text: &str, size: f32) -> f32 {
    let Ok(font) = FontRef::try_from_slice(fonts::BUILT_IN) else { return 0.0 };
    if !(size.is_finite() && size > 0.0) {
        return 0.0;
    }
    let scaled = font.as_scaled(em_scale(&font, size));
    line_advance(&scaled, text, size, true)
}

/// The glyph scale that makes a face's em `px` (ab_glyph's scale is its height, ascent to
/// descent).
fn em_scale(font: &impl Font, px: f32) -> PxScale {
    let em = font.units_per_em().unwrap_or(1.0).max(1.0);
    PxScale::from(px * font.height_unscaled() / em)
}

/// Whether the interface's faces have character `c` (if not, the system's own faces draw it).
pub fn interface_has(c: char) -> bool {
    let has = |face: &[u8]| FontRef::try_from_slice(face).is_ok_and(|f| f.glyph_id(c).0 != 0);
    has(interface_face()) || has(words_face())
}

/// How far a character none of our faces has moves the next one along in the face the system sets it in,
/// ems: a full-width one and an emoji its whole em, one that joins the one before nothing, any other as
/// a letter does (GUESS: about the middle of the systems' Thai, Hebrew and Arabic letters).
pub fn stand_in_advance(c: char) -> f32 {
    match unicode_width::UnicodeWidthChar::width(c) {
        None | Some(0) => 0.0,
        Some(1) => 0.55,
        Some(_) => 1.0,
    }
}

/// How wide `text` runs in `scaled`, a face at `size` to the em; a character it hasn't as
/// [`stand_in_advance`] has it.
fn line_advance<F: Font>(scaled: &ab_glyph::PxScaleFont<&F>, text: &str, size: f32, kerned: bool) -> f32 {
    let mut x = 0.0;
    let mut prev: Option<GlyphId> = None;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if id.0 == 0 {
            prev = None;
            x += size * stand_in_advance(ch);
            continue;
        }
        if let Some(p) = prev
            && kerned
        {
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
    /// Turned about its baseline origin by this much, radians clockwise (a text on a circle).
    spin: f32,
    /// Lying on its side in a column round a circle (its spin takes the quarter turn).
    side: bool,
    /// A reading's character (`index` its run's first: it takes that character's colour).
    ruby: bool,
}

impl Placed {
    /// A point `along` the glyph's baseline and `down` from it (in its own upright frame) where it
    /// shows.
    fn at(&self, along: f32, down: f32) -> (f32, f32) {
        let (s, c) = self.spin.sin_cos();
        (self.x + along * c - down * s, self.y + along * s + down * c)
    }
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
    /// The slot of the face that stands in for a slot's which hasn't the character.
    others: HashMap<(usize, char), usize>,
}

impl<'a> Faces<'a> {
    fn font(&self, slot: usize) -> Option<&FontRef<'a>> {
        self.fonts
            .get(slot)
            .and_then(Option::as_ref)
            .or_else(|| self.fonts.get(self.main).and_then(Option::as_ref))
            .map(|f| &f.0)
    }

    /// The slot character `c` of `slot`'s style is drawn from: its own, or that of the face standing in.
    fn drawn(&self, slot: usize, c: char) -> usize {
        self.others.get(&(slot, c)).copied().unwrap_or(slot)
    }

    /// Finds a face of the system's for character `c` when `slot`'s hasn't it, thickened and slanted as
    /// `slot`'s style says.
    fn stand_in(&mut self, slot: usize, c: char) {
        let shows = !c.is_whitespace() && !c.is_control() && stand_in_advance(c) > 0.0;
        if !shows || self.others.contains_key(&(slot, c)) || self.font(slot).is_none_or(|f| f.glyph_id(c).0 != 0) {
            return;
        }
        let found = fonts::standing_in(c).and_then(Face::data);
        let Some(font) = found.and_then(|(d, i)| FontRef::try_from_slice_and_index(d, i).ok()) else { return };
        if font.glyph_id(c).0 != 0 {
            self.others.insert((slot, c), self.fonts.len());
            self.fonts.push(Some((font, slot & 1 != 0, slot & 2 != 0)));
        }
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
            circle: None,
            circle_kept: None,
            readings: Vec::new(),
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

    /// The box's width and height when it is one (across or down; a text on a circle has none),
    /// canvas pixels.
    pub fn frame_size(&self) -> Option<(f32, f32)> {
        self.frame.filter(|(w, h)| self.circle.is_none() && w.is_finite() && h.is_finite() && *w > 0.0 && *h > 0.0)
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
        if self.styles.is_empty() && self.readings.is_empty() {
            text.clone_into(&mut self.text);
            return;
        }
        let old: Vec<char> = self.text.chars().collect();
        let new: Vec<char> = text.chars().collect();
        let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let room = old.len().min(new.len()) - prefix;
        let suffix = old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| a == b).count();
        let typed = new.len() - prefix - suffix;
        self.follow_edit(prefix, old.len() - suffix, typed);
        if self.styles.is_empty() {
            text.clone_into(&mut self.text);
            return;
        }
        let like = if prefix > 0 { self.style_at(prefix - 1) } else { self.style_at(old.len() - suffix) };
        let mut styles = Vec::with_capacity(new.len());
        styles.extend(self.styles.iter().take(prefix).copied());
        styles.extend(std::iter::repeat_n(like, typed));
        styles.extend(self.styles.iter().skip(old.len() - suffix).copied());
        text.clone_into(&mut self.text);
        self.styles = styles;
        self.tidy_styles();
    }

    /// The characters from `from` to `to` replaced by `typed` new ones: the readings after them
    /// move with them, one whose run holds the change grows or shrinks with it (and goes when its
    /// run is left empty), and one the change cuts into goes.
    fn follow_edit(&mut self, from: usize, to: usize, typed: usize) {
        let gone = to - from;
        self.readings.retain_mut(|r| {
            let end = r.end();
            if end <= from {
                return true;
            }
            if r.start >= to && !(gone == 0 && r.start == from && typed == 0) {
                r.start = r.start + typed - gone;
                return true;
            }
            if r.start <= from && end >= to && (gone > 0 || r.start < from) {
                r.len = (r.len + typed).saturating_sub(gone);
                return r.len > 0;
            }
            false
        });
    }

    /// The reading over exactly the characters from `start` to `end`, if any.
    pub fn reading_over(&self, start: usize, end: usize) -> Option<&Reading> {
        let (a, b) = (start.min(end), start.max(end));
        self.readings.iter().find(|r| r.start == a && r.end() == b)
    }

    /// The first reading over any of the characters from `start` to `end` (nothing selected: the
    /// one over the character there or before it).
    pub fn reading_at(&self, start: usize, end: usize) -> Option<&Reading> {
        let (a, b) = (start.min(end), start.max(end));
        if a == b {
            return self.readings.iter().find(|r| (r.start <= a && a < r.end()) || (a > 0 && r.end() == a));
        }
        self.readings.iter().find(|r| r.start < b && r.end() > a)
    }

    /// The characters from `start` to `end` read `text` (none: no reading), set as `like`; the
    /// readings over any of them go first. False when nothing changed.
    pub fn set_reading(&mut self, start: usize, end: usize, text: &str, like: &Reading) -> bool {
        let n = self.text.chars().count();
        let (a, b) = (start.min(end).min(n), start.max(end).min(n));
        let text: String = text.chars().filter(|c| !c.is_control()).take(1000).collect();
        if a == b {
            return false;
        }
        let before = self.readings.clone();
        self.readings.retain(|r| r.end() <= a || r.start >= b);
        if !text.is_empty() {
            let r = Reading { start: a, len: b - a, text, ..like.clone() };
            let at = self.readings.iter().position(|x| x.start > a).unwrap_or(self.readings.len());
            self.readings.insert(at, r);
        }
        self.readings != before
    }

    /// Changes the readings over any of the characters from `start` to `end` by `f` (nothing
    /// selected: every reading). False when nothing changed.
    pub fn change_readings(&mut self, start: usize, end: usize, f: impl Fn(&mut Reading)) -> bool {
        let (a, b) = (start.min(end), start.max(end));
        let before = self.readings.clone();
        for r in &mut self.readings {
            if a == b || (r.start < b && r.end() > a) {
                f(r);
            }
        }
        self.readings != before
    }

    /// The readings' characters placed over (across) or beside (down the page) their runs as
    /// `out`'s characters and `marks`' lines are set: each in its run's face at its own size,
    /// its characters spread by its spacing, lined up along the run's first line or column,
    /// moved along by its adjustment and away by its distance.
    fn place_readings(&self, faces: &Faces, dpi: u32, out: &mut Vec<Placed>, marks: &[LineMark]) {
        let main_ascent = faces.font(faces.main).map_or(0.0, |f| f.as_scaled(em_scale(f, self.size_px(dpi))).ascent());
        let px = self.size_px(dpi);
        let mut placed = Vec::new();
        for r in &self.readings {
            let chars: Vec<char> = r.text.chars().filter(|c| !c.is_control()).collect();
            let Some(first) = out.iter().find(|p| !p.ruby && p.index >= r.start && p.index < r.end()) else {
                continue;
            };
            // the run's characters on the line (or column) its first one is on
            let Some(line) = marks.iter().rposition(|m| m.first <= first.index) else { continue };
            let next = marks.get(line + 1).map_or(usize::MAX, |m| m.first);
            let run: Vec<&Placed> = out
                .iter()
                .filter(|p| !p.ruby && p.index >= r.start && p.index < r.end().min(next) && p.index >= first.index)
                .collect();
            let own = self.style_at(first.index);
            let own = face_slot(own.font, own.bold, own.italic);
            let (Some(font), Some(mark)) = (faces.font(own), marks.get(line)) else { continue };
            let (size, space, adjust, distance) = r.kept();
            let rpx = first.px * size / 100.0;
            let scaled = font.as_scaled(em_scale(font, rpx));
            let (ascent, descent) = (scaled.ascent(), -scaled.descent());
            let advance =
                |p: &Placed| faces.font(p.face).map_or(0.0, |f| f.as_scaled(em_scale(f, p.px)).h_advance(p.id));
            // the run's extent along its line (or column), and each reading character's length
            let (lo, hi) = run.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                let (a, b) = if p.turned {
                    (p.y, p.y + advance(p))
                } else if self.vertical {
                    (p.y - main_ascent, p.y - main_ascent + px)
                } else {
                    (p.x, p.x + advance(p))
                };
                (lo.min(a), hi.max(b))
            });
            if !(lo.is_finite() && hi.is_finite()) {
                continue;
            }
            // (each in its run's face, or the one that stands in for it)
            let ids: Vec<(GlyphId, usize)> = chars
                .iter()
                .map(|c| {
                    let face = faces.drawn(own, *c);
                    (faces.font(face).map_or(GlyphId(0), |f| f.glyph_id(*c)), face)
                })
                .collect();
            let across = |(id, face): (GlyphId, usize)| {
                faces.font(face).map_or(0.0, |f| f.as_scaled(em_scale(f, rpx)).h_advance(id))
            };
            let kern = |(id, face): (GlyphId, usize), next: Option<&(GlyphId, usize)>| match next {
                Some((next, with)) if *with == face => {
                    faces.font(face).map_or(0.0, |f| f.as_scaled(em_scale(f, rpx)).kern(id, *next))
                }
                _ => 0.0,
            };
            let lens: Vec<f32> = ids
                .iter()
                .enumerate()
                .map(|(k, id)| {
                    if self.vertical {
                        // down the page each stands upright in a cell its size long
                        rpx
                    } else {
                        // its advance, kerned with the next
                        across(*id) + kern(*id, ids.get(k + 1))
                    }
                })
                .collect();
            let n = lens.len();
            let room = hi - lo;
            let plain: f32 = lens.iter().sum();
            // the gap after each character but the last: Free its own, else the room left over a
            // longer run shared out (nothing squeezed)
            let per_point = dpi.max(1) as f32 / 72.0;
            let gap = match r.spacing & 3 {
                0 => space * per_point,
                s if n >= 2 && room > plain => {
                    let parts = match s {
                        1 => n - 1,
                        2 => n + 1,
                        _ => n,
                    };
                    (room - plain) / parts as f32
                }
                _ => 0.0,
            };
            let wide = plain + gap * n.saturating_sub(1) as f32;
            let lead = match r.align {
                1 => (room - wide) / 2.0,
                2 => room - wide,
                _ => 0.0,
            } + adjust * per_point;
            let away = distance * per_point;
            let mut along = lo + lead;
            for ((id, face), len) in ids.into_iter().zip(lens) {
                let (x, y) = if self.vertical {
                    // a column of its own right of the run's, its characters upright down it
                    let axis = mark.to.0 + away + rpx / 2.0;
                    (axis - across((id, face)) / 2.0, along + ascent)
                } else {
                    // over the line's top, its characters' feet on it
                    (along, mark.from.1 - away - descent)
                };
                placed.push(Placed {
                    id,
                    x,
                    y,
                    turned: false,
                    face,
                    index: r.start,
                    px: rpx,
                    spin: 0.0,
                    side: false,
                    ruby: true,
                });
                along += len + gap;
            }
        }
        out.extend(placed);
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
        let mut faces = Faces { fonts, main, others: HashMap::new() };
        if !(self.text.is_ascii() && self.readings.iter().all(|r| r.text.is_ascii())) {
            for (i, c) in self.text.chars().enumerate().filter(|(_, c)| !c.is_ascii()) {
                let s = self.style_at(i);
                faces.stand_in(face_slot(s.font, s.bold, s.italic), c);
            }
            for r in &self.readings {
                let s = self.style_at(r.start);
                for c in r.text.chars() {
                    faces.stand_in(face_slot(s.font, s.bold, s.italic), c);
                }
            }
        }
        faces
    }

    /// Each character's face slot and size in pixels (the text's own where it has none).
    fn slots(&self, dpi: u32) -> Vec<(usize, f32)> {
        let n = self.text.chars().count();
        (0..n)
            .map(|i| self.style_at(i))
            .map(|s| (face_slot(s.font, s.bold, s.italic), points_px(s.size, dpi)))
            .collect()
    }

    /// Sets the text out: the glyphs placed, the box they fill (x0, y0, x1, y1) and where each
    /// line starts, canvas pixels. A line's characters share one baseline, as far under its top as
    /// its biggest characters' ascent (measured); lines stand the spacing of their biggest size
    /// apart.
    fn set_out(&self, faces: &Faces, dpi: u32) -> (Vec<Placed>, [f32; 4], Vec<LineMark>) {
        let px = self.size_px(dpi);
        let Some(main) = faces.font(faces.main) else {
            return (Vec::new(), [self.x, self.y, self.x, self.y], Vec::new());
        };
        let scaled_main = main.as_scaled(em_scale(main, px));
        let (ascent, descent) = (scaled_main.ascent(), -scaled_main.descent());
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
                let face = faces.drawn(face, *ch);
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
                    out.push(Placed {
                        id,
                        x,
                        y: along,
                        turned,
                        face,
                        index,
                        px: cpx,
                        spin: 0.0,
                        side: false,
                        ruby: false,
                    });
                } else {
                    x = along;
                    out.push(Placed { id, x, y, turned, face, index, px: cpx, spin: 0.0, side: false, ruby: false });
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
        let mut marks = Vec::new();
        // round a circle: the first line (or column) alone, set from the stretch's start (lined
        // up in it, or spread evenly over it), each character's middle on the circle at its place
        // along, turned to follow it: across, clockwise standing outside, else inside; down the
        // page, the column running along the circle (a quarter turn back, or on)
        if let Some(c) = self.circle {
            let (first, line) = lines.first().cloned().unwrap_or((0, Vec::new()));
            // the line's pieces along it: each with its middle and length along (before any
            // spreading), whether it is a space, and its glyphs: placed in its own frame (along
            // to the right, across down) from its middle, with any quarter turn of their own
            struct Unit {
                mid: f32,
                space: bool,
                glyphs: Vec<(Placed, (f32, f32), bool)>,
            }
            let is_space = |ch: Option<&char>| matches!(ch, Some(' ' | '\u{a0}'));
            let mut units: Vec<Unit> = Vec::new();
            let w = if self.vertical {
                // down: an em-tall upright cell for each character (or short half-width run side
                // by side), a long half-width run on its side, a piece a character
                let mut along = 0.0f32;
                let mut k = 0;
                while let Some(&ch) = line.get(k) {
                    let half = half_width(ch);
                    let end = if half {
                        line.iter().skip(k).position(|c| !half_width(*c)).map_or(line.len(), |n| k + n)
                    } else {
                        k + 1
                    };
                    if !(half && end - k > UPRIGHT_RUN) {
                        let run = line.get(k..end).unwrap_or_default();
                        let mut cell = Vec::new();
                        place_run(&mut cell, run, first + k, -width_of(run, first + k) / 2.0, 0.0, false);
                        let glyphs = cell.into_iter().map(|g| (g, (g.x, ascent - px / 2.0), false)).collect();
                        let space = run.iter().all(|c| is_space(Some(c)));
                        units.push(Unit { mid: along + px / 2.0, space, glyphs });
                        along += px;
                        k = end;
                        continue;
                    }
                    for i in k..end {
                        let mut one = Vec::new();
                        let adv =
                            place_run(&mut one, line.get(i..i + 1).unwrap_or_default(), first + i, 0.0, 0.0, false);
                        let glyphs =
                            one.into_iter().map(|g| (g, (-(ascent - descent) / 2.0, -adv / 2.0), true)).collect();
                        units.push(Unit { mid: along + adv / 2.0, space: is_space(line.get(i)), glyphs });
                        along += adv;
                    }
                    k = end;
                }
                along
            } else {
                let mut across = Vec::new();
                let w = place_run(&mut across, &line, first, 0.0, 0.0, false);
                for g in across {
                    let adv = faces.font(g.face).map_or(0.0, |f| f.as_scaled(em_scale(f, g.px)).h_advance(g.id));
                    let space = is_space(line.get(g.index.saturating_sub(first)));
                    units.push(Unit { mid: g.x + adv / 2.0, space, glyphs: vec![(g, (-adv / 2.0, 0.0), false)] });
                }
                w
            };
            let room = c.room();
            let n = units.len();
            // spread evenly: what room is left goes to the spaces when the line has any (its last
            // piece aside), else between the pieces; nothing is squeezed
            let mut extra = vec![0.0f32; n];
            let offset = if c.even {
                let left = (room - w).max(0.0);
                let spaces: Vec<usize> =
                    (0..n.saturating_sub(1)).filter(|&i| units.get(i).is_some_and(|u| u.space)).collect();
                let gaps: Vec<usize> = if spaces.is_empty() { (0..n.saturating_sub(1)).collect() } else { spaces };
                if !gaps.is_empty() {
                    for &i in &gaps {
                        if let Some(e) = extra.get_mut(i) {
                            *e = left / gaps.len() as f32;
                        }
                    }
                }
                0.0
            } else {
                match self.align {
                    TextAlign::Left => 0.0,
                    TextAlign::Centre => (room - w) / 2.0,
                    TextAlign::Right => room - w,
                }
            };
            let (cx, cy) = (self.x, self.y);
            // the turn a piece takes at angle theta, and its frame's axes there
            let quarter = std::f32::consts::FRAC_PI_2;
            let turn_at = |theta: f32| -> f32 {
                match (self.vertical, c.clockwise) {
                    (false, true) => theta,
                    (false, false) => theta - std::f32::consts::PI,
                    (true, true) => theta - quarter,
                    (true, false) => theta + quarter,
                }
            };
            let mut before = 0.0f32;
            for (u, more) in units.into_iter().zip(extra) {
                let theta = c.angle_at(offset + u.mid + before);
                before += more;
                let phi = turn_at(theta);
                let (mx, my) = c.point(cx, cy, theta, 0.0);
                let (sn, cs) = phi.sin_cos();
                for (g, (vx, vy), on_side) in u.glyphs {
                    let spin = if on_side { phi + quarter } else { phi };
                    out.push(Placed { x: mx + vx * cs - vy * sn, y: my + vx * sn + vy * cs, spin, side: on_side, ..g });
                }
            }
            let theta = c.angle_at(offset);
            let (inner, outer) = if self.vertical {
                (-px / 2.0, px / 2.0)
            } else if c.clockwise {
                (-descent, ascent)
            } else {
                (-ascent, descent)
            };
            marks.push(LineMark { first, from: c.point(cx, cy, theta, inner), to: c.point(cx, cy, theta, outer) });
            let r = c.r() + px;
            return (out, [cx - r, cy - r, cx + r, cy + r], marks);
        }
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
                    marks.push(LineMark { first: *first, from: (x, baseline - a), to: (x, baseline + d) });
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
                marks.push(LineMark { first: *first, from: (x, baseline - a), to: (x, baseline + d) });
                place_run(&mut out, line, *first, x, baseline, false);
            }
            let bottom = if lines.is_empty() { self.y + ascent + descent } else { baseline + last_descent };
            // a box keeps its own size whatever it holds (measured)
            let bottom = self.frame_size().map_or(bottom, |f| self.y + f.1);
            self.place_readings(faces, dpi, &mut out, &marks);
            return (out, [self.x, self.y, self.x + wide, bottom], marks);
        }
        // down: columns right to left, each from the top (a box's from its right side, wrapping at
        // its foot: after the last space a run on its side fits, else before the character that
        // doesn't), lined up top, middle or bottom in the box (as tall as the longest)
        let frame = self.frame_size();
        let limit = frame.map(|f| f.1);
        // a column's pieces: its line, the characters from and to, standing upright (an em-tall
        // cell) or on their side, and their length down the column
        struct Piece {
            line: usize,
            from: usize,
            to: usize,
            upright: bool,
            len: f32,
        }
        let mut columns: Vec<(usize, Vec<Piece>, f32)> = Vec::new();
        for (li, (first, chars)) in lines.iter().enumerate() {
            let mut col: Vec<Piece> = Vec::new();
            let (mut len, mut col_first) = (0.0f32, *first);
            let mut k = 0;
            while let Some(&c) = chars.get(k) {
                let half = half_width(c);
                let end = if half {
                    chars.iter().skip(k).position(|c| !half_width(*c)).map_or(chars.len(), |n| k + n)
                } else {
                    k + 1
                };
                if !(half && end - k > UPRIGHT_RUN) {
                    if limit.is_some_and(|h| len + px > h) && !col.is_empty() {
                        columns.push((col_first, std::mem::take(&mut col), len));
                        (len, col_first) = (0.0, first + k);
                    }
                    col.push(Piece { line: li, from: k, to: end, upright: true, len: px });
                    len += px;
                    k = end;
                    continue;
                }
                let mut from = k;
                while from < end {
                    let room = limit.map_or(f32::INFINITY, |h| h - len);
                    let mut to = end;
                    let mut piece = width_of(chars.get(from..end).unwrap_or_default(), first + from);
                    if piece > room {
                        let mut fit = from;
                        while fit < end && width_of(chars.get(from..fit + 1).unwrap_or_default(), first + from) <= room
                        {
                            fit += 1;
                        }
                        if fit == from && !col.is_empty() {
                            // nothing fits: the next column
                            columns.push((col_first, std::mem::take(&mut col), len));
                            (len, col_first) = (0.0, first + from);
                            continue;
                        }
                        let fit = fit.max(from + 1);
                        to = match chars.get(from..fit).and_then(|seg| seg.iter().rposition(|c| *c == ' ')) {
                            Some(sp) if sp > 0 => from + sp + 1,
                            _ => fit,
                        };
                        piece = width_of(chars.get(from..to).unwrap_or_default(), first + from);
                    }
                    col.push(Piece { line: li, from, to, upright: false, len: piece });
                    len += piece;
                    from = to;
                    if from < end {
                        columns.push((col_first, std::mem::take(&mut col), len));
                        (len, col_first) = (0.0, first + from);
                    }
                }
                k = end;
            }
            columns.push((col_first, col, len));
        }
        let longest = columns.iter().map(|c| c.2).fold(0.0f32, f32::max);
        let tall = limit.unwrap_or(longest.max(px));
        // each column as wide as its biggest character's size (whole pixels), the next one that
        // width times the spacing on from its right side; the first's right side the box's, or
        // half its width right of its middle (a quarter em left of the press)
        let widths: Vec<f32> = columns
            .iter()
            .map(|(_, pieces, _)| {
                let big = pieces
                    .iter()
                    .filter_map(|p| lines.get(p.line).map(|(first, _)| (first + p.from)..(first + p.to)))
                    .flatten()
                    .map(|i| slot_of(i).1)
                    .fold(0.0f32, f32::max);
                (if big > 0.0 { big } else { px }).round().max(1.0)
            })
            .collect();
        let first_width = widths.first().copied().unwrap_or_else(|| px.round().max(1.0));
        let right = match frame {
            Some((w, _)) => self.x + w,
            None => self.x - DOWN_PRESS_RIGHT * px + first_width / 2.0,
        };
        let (mut edge, mut left) = (right, right - first_width);
        for (i, (col_first, pieces, len)) in columns.iter().enumerate() {
            let width = widths.get(i).copied().unwrap_or(first_width);
            let axis = edge - width / 2.0;
            left = edge - width;
            edge -= width * space;
            let mut y = self.y
                + match self.align {
                    TextAlign::Left => 0.0,
                    TextAlign::Centre => (tall - len) / 2.0,
                    TextAlign::Right => tall - len,
                };
            marks.push(LineMark { first: *col_first, from: (axis - width / 2.0, y), to: (axis + width / 2.0, y) });
            for p in pieces {
                let Some((first, chars)) = lines.get(p.line) else { continue };
                let run = chars.get(p.from..p.to).unwrap_or_default();
                if p.upright {
                    // upright, side by side in an em-tall cell centred on the column
                    let w = width_of(run, first + p.from);
                    place_run(&mut out, run, first + p.from, axis - w / 2.0, y + ascent, false);
                } else {
                    // on its side, its height (ascent and descent) centred on the column
                    place_run(&mut out, run, first + p.from, axis - (ascent - descent) / 2.0, y, true);
                }
                y += p.len;
            }
        }
        let bounds = match frame {
            // a box keeps its own size whatever it holds
            Some((w, h)) => [self.x, self.y, self.x + w, self.y + h],
            // from the last column's left side to the first's right
            None => [left, self.y, right, self.y + longest.max(px)],
        };
        self.place_readings(faces, dpi, &mut out, &marks);
        (out, bounds, marks)
    }

    /// The box the text fills, canvas pixels at `dpi`: (x0, y0, x1, y1).
    pub fn bounds(&self, dpi: u32) -> [f32; 4] {
        self.set_out(&self.faces(), dpi).1
    }

    /// How far its readings may stand out of its box, canvas pixels at `dpi` (none without).
    fn readings_reach(&self, dpi: u32) -> f32 {
        self.readings
            .iter()
            .map(|r| {
                let (size, _, adjust, distance) = r.kept();
                (self.size_px(dpi) * size / 100.0 + points_px(distance.max(0.0).max(adjust.abs()), dpi)) * 1.5
            })
            .fold(0.0, f32::max)
    }

    /// Where the characters of the readings are placed: each one's box (x0, y0, x1, y1), canvas
    /// pixels at `dpi`, as set upright.
    pub fn reading_boxes(&self, dpi: u32) -> Vec<[f32; 4]> {
        let faces = self.faces();
        let (placed, ..) = self.set_out(&faces, dpi);
        placed
            .iter()
            .filter(|p| p.ruby)
            .filter_map(|p| {
                let m = faces.font(p.face)?.as_scaled(em_scale(faces.font(p.face)?, p.px));
                Some([p.x, p.y - m.ascent(), p.x + m.h_advance(p.id), p.y - m.descent()])
            })
            .collect()
    }

    /// The box of each character from `start` to `end` (a selection, in characters; line breaks
    /// have none), canvas pixels at `dpi`: (x0, y0, x1, y1).
    pub fn char_boxes(&self, start: usize, end: usize, dpi: u32) -> Vec<[f32; 4]> {
        let (a, b) = (start.min(end), start.max(end));
        let faces = self.faces();
        let (placed, ..) = self.set_out(&faces, dpi);
        placed
            .iter()
            .filter(|p| !p.ruby && p.index >= a && p.index < b)
            .filter_map(|p| {
                let font = faces.font(p.face)?;
                let m = font.as_scaled(em_scale(font, p.px));
                let (ascent, descent, adv) = (m.ascent(), -m.descent(), m.h_advance(p.id));
                Some(if p.turned {
                    [p.x - descent, p.y, p.x + ascent, p.y + adv]
                } else if p.spin != 0.0 {
                    // turned on a circle: the box round its turned corners
                    let pts = [p.at(0.0, -ascent), p.at(adv, -ascent), p.at(adv, descent), p.at(0.0, descent)];
                    pts.iter().fold(
                        [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY],
                        |[x0, y0, x1, y1], (x, y)| [x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y)],
                    )
                } else {
                    [p.x, p.y - ascent, p.x + adv, p.y + descent]
                })
            })
            .collect()
    }

    /// The caret's line before character `index` (the character count: after the last), canvas
    /// pixels as the text shows (turned as it is): across a line's band at the character's
    /// leading side (or the one before's trailing side), across a column at a character's top,
    /// at a line's start when it holds nothing.
    pub fn caret(&self, index: usize, dpi: u32) -> ((f32, f32), (f32, f32)) {
        let faces = self.faces();
        let (placed, _, marks) = self.set_out(&faces, dpi);
        let px = self.size_px(dpi);
        let edge = |p: &Placed, after: bool| -> Option<((f32, f32), (f32, f32))> {
            let font = faces.font(p.face)?;
            let m = font.as_scaled(em_scale(font, p.px));
            let (ascent, descent, adv) = (m.ascent(), -m.descent(), m.h_advance(p.id));
            let along = if after { adv } else { 0.0 };
            Some(if p.turned {
                ((p.x - descent, p.y + along), (p.x + ascent, p.y + along))
            } else if self.vertical && !p.side {
                // upright in a column (round a circle too): across it at its em-tall cell's top
                // or foot
                let top = -ascent + if after { p.px } else { 0.0 };
                (p.at(adv / 2.0 - p.px / 2.0, top), p.at(adv / 2.0 + p.px / 2.0, top))
            } else {
                (p.at(along, -ascent), p.at(along, descent))
            })
        };
        let seg = placed
            .iter()
            .find(|p| !p.ruby && p.index == index)
            .and_then(|p| edge(p, false))
            .or_else(|| {
                index
                    .checked_sub(1)
                    .and_then(|i| placed.iter().find(|p| !p.ruby && p.index == i))
                    .and_then(|p| edge(p, true))
            })
            .or_else(|| marks.iter().rev().find(|m| m.first <= index).map(|m| (m.from, m.to)))
            .unwrap_or(((self.x, self.y), (self.x, self.y + px)));
        let show = |(x, y): (f32, f32)| if self.turn() != 0.0 { self.turned_point(x, y, dpi) } else { (x, y) };
        (show(seg.0), show(seg.1))
    }

    /// The place between characters nearest canvas point (`x`, `y`) at `dpi` (0 before the
    /// first, the character count after the last): on the line under the point, the nearer side
    /// of the character it falls on (a turned text read upright).
    pub fn index_at(&self, x: f32, y: f32, dpi: u32) -> usize {
        let (x, y) = if self.turn() != 0.0 { self.upright_point(x, y, dpi) } else { (x, y) };
        let n = self.text.chars().count();
        let faces = self.faces();
        let (placed, ..) = self.set_out(&faces, dpi);
        let mut best: Option<(f32, usize)> = None;
        for p in placed.iter().filter(|p| !p.ruby) {
            let Some(font) = faces.font(p.face) else { continue };
            let m = font.as_scaled(em_scale(font, p.px));
            let (ascent, descent, adv) = (m.ascent(), -m.descent(), m.h_advance(p.id));
            // across the line (its band) and along it (which half of the character)
            let (across, along, start, len) = if p.turned {
                (((p.x - descent) - x).max(x - (p.x + ascent)).max(0.0), y, p.y, adv)
            } else if self.vertical && self.circle.is_some() && !p.side {
                // upright in a column round a circle: read in its own frame, along the column
                let (dx, dy) = (x - p.x, y - p.y);
                let (s, c) = p.spin.sin_cos();
                let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
                (((u - adv / 2.0).abs() - p.px / 2.0).max(0.0), v, -ascent, p.px)
            } else if p.spin != 0.0 {
                // on a circle: the point read in the character's own upright frame
                let (dx, dy) = (x - p.x, y - p.y);
                let (s, c) = p.spin.sin_cos();
                let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
                ((-ascent - v).max(v - descent).max(0.0), u, 0.0, adv)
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
        let margin = (self.size_px(dpi) * 0.5 + self.readings_reach(dpi)).ceil().max(4.0);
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
        // the middle it turns about, worked out once: it takes the whole text set out
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (sn, cs) = angle.sin_cos();
        for py in by0..by1 {
            for px in bx0..bx1 {
                let (ax, ay) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
                let (ux, uy) = (cx + ax * cs + ay * sn, cy - ax * sn + ay * cs);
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
        let (placed, ..) = self.set_out(&faces, dpi);
        // a box hides what runs past it (measured: a line past its foot cut at the box's edge;
        // down the page, a column past its left side)
        let clip = self.frame_size().map(|(w, h)| {
            let (x0, y0) = (self.x.floor() as i64, self.y.floor() as i64);
            (x0, y0, (self.x + w).ceil() as i64, (self.y + h).ceil() as i64)
        });
        let down = self.vertical;
        let mut plot = |c: Rgba, cx: i64, cy: i64, cover: f32, free: bool| {
            if let Some((x0, y0, x1, y1)) = clip.filter(|_| !free) {
                let out = if down {
                    cx < x0 || cy < y0 - 2 || cx >= x1 + 2 || cy >= y1 + 2
                } else {
                    cx < x0 - 2 || cy < y0 || cx >= x1 + 2 || cy >= y1
                };
                if out {
                    return;
                }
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
                    plot(c, ox - v - 1, oy + u, cover, p.ruby);
                });
            } else if p.spin != 0.0 {
                // turned on a circle: drawn upright from the origin, then each pixel it turns onto
                // looks back into that (bilinear)
                let Some(o) = font.outline_glyph(p.id.with_scale_and_position(scale, point(0.0, 0.0))) else {
                    continue;
                };
                let b = o.px_bounds();
                let (gw, gh) = (b.width().ceil().max(0.0) as usize + 1, b.height().ceil().max(0.0) as usize + 1);
                if gw * gh > 4_000_000 {
                    continue;
                }
                let mut cov = vec![0.0f32; gw * gh];
                o.draw(|gx, gy, cover| {
                    if let Some(v) = cov.get_mut(gy as usize * gw + gx as usize) {
                        *v = cover;
                    }
                });
                let at = |i: i64, j: i64| -> f32 {
                    if i < 0 || j < 0 || i >= gw as i64 || j >= gh as i64 {
                        return 0.0;
                    }
                    cov.get(j as usize * gw + i as usize).copied().unwrap_or(0.0)
                };
                let corners = [(b.min.x, b.min.y), (b.max.x, b.min.y), (b.max.x, b.max.y), (b.min.x, b.max.y)]
                    .map(|(u, v)| p.at(u, v));
                let (lx, ly, hx, hy) = corners.iter().fold(
                    (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
                    |(a, b, c, d), (x, y)| (a.min(*x), b.min(*y), c.max(*x), d.max(*y)),
                );
                if ![lx, ly, hx, hy].iter().all(|v| v.is_finite()) {
                    continue;
                }
                let (sn, cs) = p.spin.sin_cos();
                for py in (ly.floor() as i64 - 1)..=(hy.ceil() as i64) {
                    for qx in (lx.floor() as i64 - 1)..=(hx.ceil() as i64) {
                        let (dx, dy) = (qx as f32 + 0.5 - p.x, py as f32 + 0.5 - p.y);
                        let (u, v) = (dx * cs + dy * sn, -dx * sn + dy * cs);
                        let (fx, fy) = (u - b.min.x - 0.5, v - b.min.y - 0.5);
                        let (ix, iy) = (fx.floor() as i64, fy.floor() as i64);
                        let (tx, ty) = (fx - fx.floor(), fy - fy.floor());
                        let cover = at(ix, iy) * (1.0 - tx) * (1.0 - ty)
                            + at(ix + 1, iy) * tx * (1.0 - ty)
                            + at(ix, iy + 1) * (1.0 - tx) * ty
                            + at(ix + 1, iy + 1) * tx * ty;
                        if cover > 0.0 {
                            plot(c, qx, py, cover, p.ruby);
                        }
                    }
                }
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
                            plot(c, x + whole as i64, y, cover * (1.0 - part), p.ruby);
                            plot(c, x + whole as i64 + 1, y, cover * part, p.ruby);
                        } else {
                            plot(c, x, y, cover, p.ruby);
                        }
                    });
                }
            }
        }
        // underline and strike: a line under (or through) each character that has it (across
        // only), the characters' pieces joining up
        if !self.vertical && self.circle.is_none() {
            for p in placed.iter().filter(|p| !p.turned && !p.ruby) {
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
                            plot(c, x, y, 1.0, false);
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

    /// One of the system's fonts, where this is Windows and it has it.
    fn system_font(file: &str) -> Option<Vec<u8>> {
        let windows = std::env::var_os("WINDIR")?;
        std::fs::read(std::path::PathBuf::from(windows).join("Fonts").join(file)).ok()
    }

    #[test]
    fn a_fonts_own_table_of_whole_widths_is_read_by_size() {
        // a font file of one table, for two sizes of a font of three glyphs (each record padded to
        // whole words)
        let mut face = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        face.extend(*b"hdmx");
        face.extend([0, 0, 0, 0, 0, 0, 0, 28, 0, 0, 0, 24]);
        face.extend([0, 0, 0, 2, 0, 0, 0, 8, 12, 9, 5, 6, 9, 0, 0, 0, 18, 14, 8, 9, 14, 0, 0, 0]);
        assert_eq!(hdmx(&face, 12).map(|w| &w[..3]), Some(&[5, 6, 9][..]));
        assert_eq!(hdmx(&face, 18).map(|w| &w[..3]), Some(&[8, 9, 14][..]));
        assert_eq!(hdmx(&face, 16), None, "a size it doesn't hold");
        // cut short or not a font: nothing, never a crash
        for len in 0..face.len() {
            let _ = hdmx(&face[..len], 18);
        }
        assert_eq!(hdmx(b"not a font at all", 18), None);
        assert_eq!(pixel_advances(b"not a font at all", "Layer", 18), None);
    }

    #[test]
    fn letters_stand_on_whole_pixels_as_the_system_sets_them() {
        let widths = |face: &[u8], text: &str, px: u8| {
            let letters = pixel_advances(face, text, px).expect("the face has the letters");
            assert!(
                letters.iter().all(|l| l.whole.fract() == 0.0 && (l.whole - l.natural).abs() <= 1.1),
                "{letters:?}"
            );
            letters.iter().map(|l| l.whole).collect::<Vec<_>>()
        };
        // the built-in face holds no such table: each advance rounded
        let natural = pixel_advances(fonts::BUILT_IN, "Layer 1", 18).expect("letters");
        assert!(natural.iter().all(|l| l.whole == (l.natural + 0.5).floor()) && natural.len() == 7);
        widths(fonts::BUILT_IN, "Layer 1", 18);
        // letters a line can't be set in one by one are left to the app's own setting
        assert_eq!(pixel_advances(fonts::BUILT_IN, "a\u{301}", 18), None);
        assert_eq!(pixel_advances(fonts::BUILT_IN, "\u{5e7}", 18), None);
        // the system's two faces, as the system says each letter's width (its own hinted ones at 18 px
        // in the words' face: T 12 for 11.0, I 4 for 5.0, M 14 for 15.0)
        let (Some(menus), Some(words)) = (system_font("segoeui.ttf"), system_font("micross.ttf")) else {
            eprintln!("no system faces: their widths left unchecked");
            return;
        };
        assert_eq!(widths(&words, "TIMz", 18), [12.0, 4.0, 14.0, 8.0]);
        assert_eq!(widths(&words, "Layer 1", 18).iter().sum::<f32>(), 60.0);
        assert_eq!(widths(&words, "Default color set", 18).iter().sum::<f32>(), 130.0);
        assert_eq!(widths(&menus, "JCT", 12), [4.0, 8.0, 7.0]);
        assert_eq!(widths(&menus, "JCT", 18), [6.0, 11.0, 9.0]);
    }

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
    fn letters_the_faces_havent_are_measured_as_the_system_sets_them() {
        let near = |text: &str, wide: f32| {
            for w in [advance(text, 10.0), interface_advance_unkerned(text, 10.0), words_advance(text, 10.0)] {
                assert!((w - wide).abs() < 0.01, "{text:?}: {w}, not {wide}");
            }
        };
        assert!(interface_has('A') && !interface_has('ブ') && !interface_has('刷'));
        // Japanese, Chinese, Korean and an emoji: an em each
        near("ブラシ", 30.0);
        near("笔刷设置", 40.0);
        near("브러시", 30.0);
        near("🎨", 10.0);
        // Thai: the vowels over and under the letters take none
        near("ที่", 5.5);
        near("עברית", 27.5);
        // beside letters it has: those as before
        near("ブラシ 12", 30.0 + advance(" 12", 10.0));
    }

    #[test]
    fn a_letter_its_face_hasnt_is_drawn_from_another_the_system_has() {
        // a face listed that has one sign alone, drawn as the built-in face's A
        let c = '\u{F0F62}';
        let dir = std::env::temp_dir().join(format!("craftpaint-text-stand-in-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        std::fs::write(dir.join("one.ttf"), fonts::face_with(c, "Other")).expect("a file");
        fonts::register_folders(std::slice::from_ref(&dir), 1);
        let set = |text: &str, f: &dyn Fn(&mut TextBox)| {
            let mut t = TextBox::new(text, 10.0, 10.0, 30.0, Rgba::BLACK);
            f(&mut t);
            (t.bounds(72), t.render(200, 200, 72))
        };
        let same = |text: &str, f: &dyn Fn(&mut TextBox)| {
            let plain = text.replace(c, "A");
            assert!(set(text, f) == set(&plain, f), "{text:?} isn't drawn as {plain:?}");
        };
        let _ = set(&c.to_string(), &|_| {});
        // (read once: its file isn't asked for its letters again)
        let _ = std::fs::remove_dir_all(&dir);
        same(&format!("x{c} {c}y"), &|_| {});
        same(&format!("x{c}\n{c}"), &|t| t.vertical = true);
        same(&format!("{c}{c}"), &|t| (t.bold, t.italic) = (true, true));
        // a reading over its run
        let reading = |text: &str| {
            let text = text.to_owned();
            move |t: &mut TextBox| {
                t.readings = vec![Reading {
                    start: 0,
                    len: 2,
                    text: text.clone(),
                    size: 50.0,
                    align: 0,
                    spacing: 0,
                    space: 0.0,
                    adjust: 0.0,
                    distance: 0.0,
                }];
            }
        };
        assert!(set("Hi", &reading(&c.to_string())) == set("Hi", &reading("A")));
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
            let (placed, ..) = t.set_out(&t.faces(), 72);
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
        let (placed, ..) = t.set_out(&t.faces(), 72);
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

    /// A run's first and last characters' sides and its line's top, canvas pixels at 72 dpi.
    fn run_span(t: &TextBox, from: usize, to: usize) -> (f32, f32, f32) {
        let run = t.char_boxes(from, to, 72);
        let (first, last) = (run.first().copied().unwrap_or_default(), run.last().copied().unwrap_or_default());
        (first[0], last[2], run.iter().map(|b| b[1]).fold(f32::INFINITY, f32::min))
    }

    #[test]
    fn a_reading_stands_over_its_run_at_its_size_lined_up_along_it() {
        let mut t = TextBox::new("Hello world", 10.0, 40.0, 30.0, Rgba::BLACK);
        let plain = t.bounds(72);
        // the tool's stored look: half the size, at the run's start, Free spacing of 0
        assert!(t.set_reading(6, 11, "wd", &Reading::new(0, 0, "")));
        assert_eq!((t.readings.len(), t.readings[0].start, t.readings[0].len), (1, 6, 5));
        // it takes no room while the spacing is a percentage: the box as without it
        assert_eq!(t.bounds(72), plain);
        let (x0, x1, top) = run_span(&t, 6, 11);
        let rb = t.reading_boxes(72);
        assert_eq!(rb.len(), 2);
        // over the line, its feet on the line's top; half the run's height
        assert!(rb.iter().all(|b| (b[3] - top).abs() < 0.01), "{rb:?} {top}");
        let run_h = t.char_boxes(6, 7, 72)[0];
        assert!(((rb[0][3] - rb[0][1]) / (run_h[3] - run_h[1]) - 0.5).abs() < 0.01);
        // lined up at the run's start, its middle or its end
        assert!((rb[0][0] - x0).abs() < 0.01, "{rb:?} {x0}");
        assert!(t.change_readings(0, 0, |r| r.align = 1));
        let rb = t.reading_boxes(72);
        assert!(((rb[0][0] - x0) - (x1 - rb[1][2])).abs() < 0.01, "{rb:?} {x0} {x1}");
        t.change_readings(0, 0, |r| r.align = 2);
        assert!((t.reading_boxes(72)[1][2] - x1).abs() < 0.01);
        // moved along by its adjustment and away by its distance (points: pixels at 72 dpi)
        t.change_readings(0, 0, |r| {
            r.align = 0;
            r.adjust = 3.0;
            r.distance = 2.0;
        });
        let rb = t.reading_boxes(72);
        assert!((rb[0][0] - x0 - 3.0).abs() < 0.01 && (rb[0][3] - (top - 2.0)).abs() < 0.01, "{rb:?}");
        // drawn above the line, in a box too (not cut at its top)
        assert!(ink(&t.render(300, 120, 72)).y0 < top as i32 - 4);
        t.frame = Some((280.0, 60.0));
        let (_, _, top) = run_span(&t, 6, 11);
        assert!(ink(&t.render(300, 120, 72)).y0 < top as i32 - 4);
        // the caret and the hits know nothing of it: the text's own places
        assert_eq!(t.char_boxes(0, 11, 72).len(), 11);
        // never round a circle
        t.circle = Some(TextCircle::new(80.0, true, false, TextAlign::Left, false));
        assert!(t.reading_boxes(72).is_empty());
    }

    #[test]
    fn a_readings_characters_spread_over_a_longer_run_as_its_spacing_says() {
        let mut t = TextBox::new("Hello world", 10.0, 40.0, 30.0, Rgba::BLACK);
        let spread = |t: &mut TextBox, spacing: u8, align: u8| -> (f32, f32, f32, f32) {
            t.change_readings(0, 0, |r| {
                r.spacing = spacing;
                r.align = align;
            });
            let rb = t.reading_boxes(72);
            let (x0, x1, _) = run_span(t, 0, 11);
            (rb[0][0] - x0, rb[1][0] - rb[0][2], rb[2][0] - rb[1][2], x1 - rb[2][2])
        };
        assert!(t.set_reading(0, 11, "iii", &Reading::new(0, 0, "")));
        // Even 1: from the run's start to its end, the room shared between them
        let (lead, g1, g2, tail) = spread(&mut t, 1, 0);
        assert!(
            lead.abs() < 0.01 && tail.abs() < 0.01 && (g1 - g2).abs() < 0.01 && g1 > 20.0,
            "{lead} {g1} {g2} {tail}"
        );
        // Even 2 centred: a part at each end as between them
        let (lead, g1, g2, tail) = spread(&mut t, 2, 1);
        assert!((lead - g1).abs() < 0.01 && (tail - g2).abs() < 0.01 && (g1 - g2).abs() < 0.01, "{lead} {g1} {tail}");
        // Even 3 centred: half a part at each end
        let (lead, g1, _, tail) = spread(&mut t, 3, 1);
        assert!((lead - g1 / 2.0).abs() < 0.01 && (tail - g1 / 2.0).abs() < 0.01, "{lead} {g1} {tail}");
        // Free: its own spacing (points), lined up as it says
        t.change_readings(0, 0, |r| r.space = 4.0);
        let (lead, g1, g2, _) = spread(&mut t, 0, 0);
        assert!(lead.abs() < 0.01 && (g1 - 4.0).abs() < 0.01 && (g2 - 4.0).abs() < 0.01, "{g1} {g2}");
        // a shorter run squeezes nothing: centred, it overhangs both ends alike
        assert!(t.set_reading(0, 1, "wide reading", &Reading { spacing: 1, align: 1, ..Reading::new(0, 0, "") }));
        let rb = t.reading_boxes(72);
        let (x0, x1, _) = run_span(&t, 0, 1);
        let (a, b) = (rb[0][0], rb.last().map_or(0.0, |r| r[2]));
        assert!(a < x0 && b > x1 && ((x0 - a) - (b - x1)).abs() < 0.01, "{a} {b} {x0} {x1}");
        // the tool's spacing codes: 1, 2, 3 the even ways, 4 Free (stored 4)
        assert_eq!((Reading::spacing_from_tool(4), Reading::spacing_from_tool(2)), (0, 2));
        assert_eq!((Reading::spacing_to_tool(0), Reading::spacing_to_tool(3)), (4, 3));
    }

    #[test]
    fn readings_follow_the_text_typed_round_them_and_go_when_cut_into() {
        let mut t = TextBox::new("ab cd ef", 0.0, 0.0, 30.0, Rgba::BLACK);
        assert!(t.set_reading(3, 5, "x", &Reading::new(0, 0, "")));
        let run = |t: &TextBox| t.readings.first().map(|r| (r.start, r.len));
        // typed before it: it moves on; inside it: it grows; after it: as it was
        t.replace_text("Xab cd ef");
        assert_eq!(run(&t), Some((4, 2)));
        t.replace_text("Xab cYd ef");
        assert_eq!(run(&t), Some((4, 3)));
        t.replace_text("Xab cYd e");
        assert_eq!(run(&t), Some((4, 3)));
        // typed at its start: before it
        t.replace_text("Xab ZcYd e");
        assert_eq!(run(&t), Some((5, 3)));
        // its own characters deleted: it shrinks, and goes once none is left
        t.replace_text("Xab Zd e");
        assert_eq!(run(&t), Some((5, 1)));
        // a deletion cutting into it from outside: it goes
        let mut u = TextBox::new("ab cd ef", 0.0, 0.0, 30.0, Rgba::BLACK);
        u.set_reading(3, 5, "x", &Reading::new(0, 0, ""));
        u.replace_text("ab ef");
        assert!(u.readings.is_empty());
        u.set_reading(0, 2, "y", &Reading::new(0, 0, ""));
        u.replace_text("a ef");
        assert_eq!(u.readings.first().map(|r| (r.start, r.len)), Some((0, 1)));
        u.replace_text(" ef");
        assert!(u.readings.is_empty());
        // set again over the same characters: replaced; none: taken off
        t.set_reading(5, 8, "z", &Reading::new(0, 0, ""));
        assert_eq!((t.readings.len(), t.reading_over(5, 8).map(|r| r.text.as_str())), (1, Some("z")));
        assert!(t.set_reading(5, 8, "", &Reading::new(0, 0, "")) && t.readings.is_empty());
    }

    #[test]
    fn a_reading_down_the_page_stands_right_of_its_column() {
        let mut t = TextBox::new("\u{6f22}\u{5b57}", 100.0, 20.0, 30.0, Rgba::BLACK);
        t.vertical = true;
        assert!(t.set_reading(0, 2, "\u{304b}\u{3093}", &Reading::new(0, 0, "")));
        let rb = t.reading_boxes(72);
        let col = t.char_boxes(0, 2, 72);
        let right = col.iter().map(|b| b[2]).fold(f32::NEG_INFINITY, f32::max);
        // the column's middle a quarter em left of the press, its right side half an em right of that
        let col_right = 100.0 - 0.25 * 30.0 + 15.0;
        assert!(rb.len() == 2 && rb.iter().all(|b| b[0] >= col_right - 0.01 && b[0] >= right - 15.0), "{rb:?}");
        // its characters upright down it from the run's top, each a cell its size long
        assert!((rb[0][1] - 20.0).abs() < 0.01 && (rb[1][1] - rb[0][1] - 15.0).abs() < 0.01, "{rb:?}");
    }

    #[test]
    fn a_column_is_as_wide_as_its_biggest_character_and_the_next_steps_on_by_that() {
        // two columns, the second holding a character twice the size
        let mut t = TextBox::new("\u{6f22}\n\u{5b57}\u{5b57}", 100.0, 20.0, 30.0, Rgba::BLACK);
        t.vertical = true;
        t.set_size(3, 4, 60.0);
        let middle = |t: &TextBox, i: usize| mid(t.char_boxes(i, i + 1, 72)[0]).0;
        // the first column's middle a quarter em left of the press (measured), its right side half
        // its width on; the second's right side 1.2 x the first's width further left, its middle
        // half its own width in from that
        assert!((middle(&t, 0) - 92.5).abs() < 0.01, "{}", middle(&t, 0));
        assert!((middle(&t, 2) - (107.5 - 36.0 - 30.0)).abs() < 0.01, "{}", middle(&t, 2));
        let b = t.bounds(72);
        assert!((b[0] - (107.5 - 36.0 - 60.0)).abs() < 0.01 && (b[2] - 107.5).abs() < 0.01, "{b:?}");
        // in a box: the first column's right side the box's
        t.frame = Some((200.0, 300.0));
        assert!((middle(&t, 0) - 285.0).abs() < 0.01 && (middle(&t, 2) - (300.0 - 36.0 - 30.0)).abs() < 0.01);
        // the same size throughout: columns the size apart times the spacing, as before
        let mut u = TextBox::new("\u{6f22}\n\u{5b57}", 100.0, 20.0, 30.0, Rgba::BLACK);
        u.vertical = true;
        assert!((middle(&u, 0) - middle(&u, 2) - 36.0).abs() < 0.01);
    }

    /// The middle of a character's box.
    fn mid(b: [f32; 4]) -> (f32, f32) {
        ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0)
    }

    #[test]
    fn a_box_down_the_page_wraps_its_columns_at_its_foot_from_its_right_side() {
        // ten full-width characters down a box 200 wide and 100 tall at 30 px: three em-tall
        // cells a column, four columns from the box's right side, 36 px apart
        let words: String = "あいうえおかきくけこ".into();
        let mut t = TextBox::new(&words, 20.0, 10.0, 30.0, Rgba::BLACK);
        t.vertical = true;
        t.frame = Some((200.0, 100.0));
        assert_eq!(t.frame_size(), Some((200.0, 100.0)));
        let boxes = t.char_boxes(0, 10, 72);
        assert_eq!(boxes.len(), 10);
        let xs: Vec<f32> = boxes.iter().map(|b| mid(*b).0).collect();
        let ys: Vec<f32> = boxes.iter().map(|b| b[1]).collect();
        // the first column's middle half its width (an em) in from the box's right side
        assert!((xs[0] - (20.0 + 200.0 - 15.0)).abs() < 1.0, "{xs:?}");
        for (k, (x, y)) in xs.iter().zip(&ys).enumerate() {
            let (col, row) = (k / 3, k % 3);
            assert!((x - (xs[0] - 36.0 * col as f32)).abs() < 1.0, "{k}: {xs:?}");
            assert!((y - (ys[0] + 30.0 * row as f32)).abs() < 1.0, "{k}: {ys:?}");
        }
        // every cell inside the box's height; the box keeps its own size
        assert!(boxes.iter().all(|b| b[3] <= 110.0 + 0.5), "{boxes:?}");
        assert_eq!(t.bounds(72), [20.0, 10.0, 220.0, 110.0]);
        // a box too narrow for all: what runs past its left side is hidden
        let mut narrow = t.clone();
        narrow.frame = Some((80.0, 100.0));
        let ink = narrow.render(300, 200, 72).painted_bounds();
        assert!(!ink.is_empty() && ink.x0 >= 20 && ink.x1 <= 102, "{ink:?}");
        // a run of Latin letters lies on its side and breaks after a space at the foot
        let mut latin = TextBox::new("abcdef ghijkl", 20.0, 10.0, 30.0, Rgba::BLACK);
        latin.vertical = true;
        latin.frame = Some((200.0, 140.0));
        let b = latin.char_boxes(0, 13, 72);
        let col = |k: usize| mid(b[k]).0;
        assert!((col(0) - col(5)).abs() < 1.0 && col(7) < col(0) - 30.0, "{b:?}");
        // lined up at the foot: the columns end at the box's foot
        let mut foot = t.clone();
        foot.text = "あい".into();
        foot.align = TextAlign::Right;
        let fb = foot.char_boxes(0, 2, 72);
        assert!((fb[1][1] + 30.0 - 110.0).abs() < 1.0, "{fb:?}");
    }

    #[test]
    fn a_text_round_a_circle_stands_on_it_turned_to_follow_it() {
        // its stretch's middle at the top (clockwise, 330 degrees round), centred
        let mut t = TextBox::new("ABC", 200.0, 200.0, 30.0, Rgba::BLACK);
        t.align = TextAlign::Centre;
        t.circle = Some(TextCircle::new(100.0, true, false, TextAlign::Centre, false));
        let b = t.char_boxes(0, 3, 72);
        assert_eq!(b.len(), 3);
        let (bx, by) = mid(b[1]);
        // the middle letter over the circle's top, standing outside it
        assert!((bx - 200.0).abs() < 2.0 && by < 100.0 && by > 70.0, "{b:?}");
        // the others either side of it, lower down as the circle falls away, turned
        let ((ax, ay), (cx, cy)) = (mid(b[0]), mid(b[2]));
        assert!(ax < bx - 10.0 && cx > bx + 10.0 && ay > by && cy > by, "{b:?}");
        assert!((ay - cy).abs() < 1.5 && ((200.0 - ax) - (cx - 200.0)).abs() < 1.5, "{b:?}");
        // counter-clockwise: the stretch's middle at the bottom, the letters inside the circle
        t.circle = Some(TextCircle::new(100.0, false, false, TextAlign::Centre, false));
        let b = t.char_boxes(0, 3, 72);
        let (bx, by) = mid(b[1]);
        assert!((bx - 200.0).abs() < 2.0 && by < 300.0 && by > 270.0, "{b:?}");
        // reading left to right along the bottom
        assert!(mid(b[0]).0 < bx && mid(b[2]).0 > bx, "{b:?}");
        // only the first line shows
        t.text = "AB\nCD".into();
        assert_eq!(t.char_boxes(0, 5, 72).len(), 2);
        // the box round the circle, its middle the text's point (what it turns about)
        assert_eq!(t.pivot(72), (200.0, 200.0));
        // drawn: ink at the bottom, none at the top
        let r = t.render(400, 400, 72);
        let ink = r.painted_bounds();
        assert!(ink.y0 > 250 && ink.y1 <= 302, "{ink:?}");
    }

    #[test]
    fn a_circles_stretch_runs_from_its_start_to_its_end_the_way_the_text_runs() {
        let c =
            |start: f32, end: f32, clockwise: bool| TextCircle { radius: 100.0, clockwise, start, end, even: false };
        // the same start and end: all the way round
        assert_eq!((c(0.0, 0.0, true).span(), c(30.0, 30.0, false).span()), (360.0, 360.0));
        assert_eq!((c(0.0, 90.0, true).span(), c(0.0, 90.0, false).span()), (90.0, 270.0));
        assert_eq!((c(350.0, 10.0, true).span(), c(-90.0, 450.0, true).span()), (20.0, 180.0));
        // its length rounded up to a whole pixel
        assert_eq!(c(0.0, 90.0, true).room(), (100.0 * std::f32::consts::FRAC_PI_2).ceil());
        // the radius as used: 5 to 50,000 pixels (the Radius row's range)
        let r = |radius: f32| TextCircle { radius, ..c(0.0, 0.0, true) }.r();
        assert_eq!((r(2.0), r(5.0), r(20_000.0), r(60_000.0), r(f32::NAN)), (5.0, 5.0, 20_000.0, 50_000.0, 100.0));
        // a place along it: clockwise from the start, or back the other way
        assert!((c(90.0, 0.0, true).angle_at(100.0) - (90f32.to_radians() + 1.0)).abs() < 1e-5);
        assert!((c(90.0, 0.0, false).angle_at(100.0) - (90f32.to_radians() - 1.0)).abs() < 1e-5);
        // spaced evenly over a half circle from its left to its right: the first letter near the
        // start, the last near the end
        let mut t = TextBox::new("AB", 200.0, 200.0, 30.0, Rgba::BLACK);
        t.circle = Some(TextCircle { even: true, ..c(-90.0, 90.0, true) });
        let b = t.char_boxes(0, 2, 72);
        let ((ax, ay), (bx, by)) = (mid(b[0]), mid(b[1]));
        assert!(ax < 115.0 && ay > 170.0 && bx > 285.0 && by > 170.0, "{b:?}");
        // lined up left instead: both near the start
        t.circle = Some(c(-90.0, 90.0, true));
        let b = t.char_boxes(0, 2, 72);
        assert!(mid(b[1]).0 < 150.0, "{b:?}");
    }

    #[test]
    fn the_caret_stands_at_a_place_between_characters_as_the_text_shows() {
        let t = TextBox::new("AB\n\nC", 10.0, 10.0, 30.0, Rgba::BLACK);
        let b = t.char_boxes(0, 6, 72);
        // before "A": its left side, across its line's band
        let (a0, a1) = t.caret(0, 72);
        assert!((a0.0 - b[0][0]).abs() < 1e-3 && (a1.0 - a0.0).abs() < 1e-3 && a1.1 > a0.1 + 20.0, "{a0:?} {a1:?}");
        // after "B": its right side
        let (e0, _) = t.caret(2, 72);
        assert!((e0.0 - b[1][2]).abs() < 1e-3, "{e0:?} {b:?}");
        // the empty line: its start, a line under the first
        let (l0, _) = t.caret(3, 72);
        assert!((l0.0 - 10.0).abs() < 1e-3 && l0.1 > a0.1 + 30.0, "{l0:?}");
        // a turned text's caret turned with it
        let mut turned = t.clone();
        turned.angle = std::f32::consts::FRAC_PI_2;
        let (u0, u1) = turned.caret(0, 72);
        assert!((u0.1 - u1.1).abs() < 1e-3 && (u0.0 - u1.0).abs() > 20.0, "{u0:?} {u1:?}");
        let want = turned.turned_point(a0.0, a0.1, 72);
        assert!((u0.0 - want.0).abs() < 1e-3 && (u0.1 - want.1).abs() < 1e-3);
        // down the page: across the column at a character's top
        let mut down = TextBox::new("あい", 100.0, 10.0, 30.0, Rgba::BLACK);
        down.vertical = true;
        let (d0, d1) = down.caret(1, 72);
        assert!((d0.1 - d1.1).abs() < 1e-3 && (d1.0 - d0.0 - 30.0).abs() < 1e-3, "{d0:?} {d1:?}");
        // round a circle: from the circle outwards
        let mut round = TextBox::new("A", 200.0, 200.0, 30.0, Rgba::BLACK);
        round.circle = Some(TextCircle::new(100.0, true, false, TextAlign::Centre, false));
        let (r0, r1) = round.caret(0, 72);
        let dist = |p: (f32, f32)| (p.0 - 200.0).hypot(p.1 - 200.0);
        assert!(dist(r0).min(dist(r1)) < 100.0 && dist(r0).max(dist(r1)) > 120.0, "{r0:?} {r1:?}");
    }

    /// Where a character's middle shows round a circle about (200, 200): its angle, degrees
    /// clockwise from the top, and its distance from the middle.
    fn round_at(b: [f32; 4]) -> (f32, f32) {
        let (x, y) = mid(b);
        let a = (x - 200.0).atan2(200.0 - y).to_degrees();
        (a.rem_euclid(360.0), (x - 200.0).hypot(y - 200.0))
    }

    #[test]
    fn a_new_circles_stretch_is_330_degrees_set_by_alignment_direction_and_spacing() {
        use TextAlign::{Centre, Left, Right};
        let s = TextCircle::stretch;
        // across: centred on the top (clockwise) or the bottom
        assert_eq!(s(true, false, Centre, false), (195.0, 165.0));
        assert_eq!(s(false, false, Centre, false), (345.0, 15.0));
        // right-aligned: ending at the circle's right
        assert_eq!(s(true, false, Right, false), (120.0, 90.0));
        assert_eq!(s(false, false, Right, false), (60.0, 90.0));
        // left-aligned or spaced evenly: starting at its left
        assert_eq!(s(true, false, Left, false), (270.0, 240.0));
        assert_eq!(s(false, false, Left, false), (270.0, 300.0));
        assert_eq!(s(true, true, Centre, false), (270.0, 240.0));
        assert_eq!(s(false, true, Right, false), (270.0, 300.0));
        // down the page a quarter on: centred on the right (left), ending at the bottom, from the top
        assert_eq!(s(true, false, Centre, true), (285.0, 255.0));
        assert_eq!(s(false, false, Centre, true), (75.0, 105.0));
        assert_eq!(s(true, false, Right, true), (210.0, 180.0));
        assert_eq!(s(false, false, Right, true), (150.0, 180.0));
        assert_eq!(s(true, false, Left, true), (0.0, 330.0));
        assert_eq!(s(false, true, Left, true), (0.0, 30.0));
        // every one 330 degrees round the way its text runs
        for cw in [true, false] {
            for v in [true, false] {
                for (a, e) in [(Left, false), (Centre, false), (Right, false), (Centre, true)] {
                    let c = TextCircle::new(100.0, cw, e, a, v);
                    assert!((c.span() - NEW_STRETCH).abs() < 1e-3, "{c:?}");
                }
            }
        }
        // the direction changed: the start and the end change places, the stretch kept
        let mut c = TextCircle::new(100.0, true, false, Left, false);
        c.set_clockwise(false);
        assert_eq!((c.clockwise, c.start, c.end), (false, 240.0, 270.0));
        assert_eq!(c.span(), NEW_STRETCH);
        c.set_clockwise(false);
        assert_eq!((c.start, c.end), (240.0, 270.0));
    }

    #[test]
    fn spaced_evenly_the_room_goes_to_the_spaces_else_between_the_characters_never_squeezing() {
        let c = |start: f32, end: f32, even: bool| TextCircle { radius: 100.0, clockwise: true, start, end, even };
        let angles =
            |t: &TextBox, n: usize| -> Vec<f32> { t.char_boxes(0, n, 72).into_iter().map(|b| round_at(b).0).collect() };
        // words: the space alone grows, the letters of a word stay as close as set
        let mut t = TextBox::new("AA AA", 200.0, 200.0, 30.0, Rgba::BLACK);
        t.circle = Some(c(270.0, 90.0, false));
        let tight = angles(&t, 5);
        t.circle = Some(c(270.0, 90.0, true));
        let spread = angles(&t, 5);
        let step = |v: &[f32], i: usize| (v[i + 1] - v[i]).rem_euclid(360.0);
        assert!((step(&spread, 0) - step(&tight, 0)).abs() < 0.5, "{tight:?} {spread:?}");
        assert!((step(&spread, 3) - step(&tight, 3)).abs() < 0.5, "{tight:?} {spread:?}");
        assert!(step(&spread, 1) + step(&spread, 2) > step(&tight, 1) + step(&tight, 2) + 60.0, "{spread:?}");
        // no spaces: every gap between characters the same
        let mut t = TextBox::new("AAAA", 200.0, 200.0, 30.0, Rgba::BLACK);
        t.circle = Some(c(270.0, 90.0, true));
        let v = angles(&t, 4);
        assert!((step(&v, 0) - step(&v, 1)).abs() < 0.2 && (step(&v, 1) - step(&v, 2)).abs() < 0.2, "{v:?}");
        // the first from the start, the last up to the end (n - 1 gaps, even all the way round)
        t.circle = Some(c(0.0, 0.0, true));
        let v = angles(&t, 4);
        let back = (v[0] - v[3]).rem_euclid(360.0);
        assert!(back < step(&v, 0) - 20.0, "{v:?}");
        // a text longer than its stretch is not squeezed: as lined up left
        let mut long = TextBox::new("AAAAAAAA", 200.0, 200.0, 30.0, Rgba::BLACK);
        long.circle = Some(c(0.0, 30.0, true));
        let left = angles(&long, 8);
        long.circle = Some(c(0.0, 30.0, true)).map(|k| TextCircle { even: true, ..k });
        let even = angles(&long, 8);
        assert!(left.iter().zip(&even).all(|(a, b)| (a - b).abs() < 1e-3), "{left:?} {even:?}");
    }

    #[test]
    fn a_column_round_a_circle_runs_along_it_each_character_standing_in_it() {
        let mut t = TextBox::new("あい", 200.0, 200.0, 30.0, Rgba::BLACK);
        t.vertical = true;
        t.align = TextAlign::Centre;
        // clockwise: centred on the circle's right, running down it
        t.circle = Some(TextCircle::new(100.0, true, false, TextAlign::Centre, true));
        let b = t.char_boxes(0, 2, 72);
        let ((a0, r0), (a1, r1)) = (round_at(b[0]), round_at(b[1]));
        assert!(a0 < 90.0 && a1 > 90.0 && (a0 + a1 - 180.0).abs() < 5.0, "{a0} {a1}");
        assert!((r0 - 100.0).abs() < 3.0 && (r1 - 100.0).abs() < 3.0, "{r0} {r1}");
        // an em apart along it
        let gap = (a1 - a0).to_radians() * 100.0;
        assert!((gap - 30.0).abs() < 1.0, "{gap}");
        // the caret across the column between them: from the circle's inside out
        let (c0, c1) = t.caret(1, 72);
        let dist = |p: (f32, f32)| (p.0 - 200.0).hypot(p.1 - 200.0);
        assert!(((c0.1 + c1.1) / 2.0 - 200.0).abs() < 3.0 && (dist(c0) - dist(c1)).abs() > 25.0, "{c0:?} {c1:?}");
        // drawn: ink at the right, a character there standing upright in its column (a line's
        // would lie on its side there): a hyphen (upright alone in its cell) stays wide
        let ink = t.render(400, 400, 72).painted_bounds();
        assert!(ink.x0 > 260 && ink.x1 < 340, "{ink:?}");
        let mut one = TextBox::new("-", 200.0, 200.0, 30.0, Rgba::BLACK);
        (one.vertical, one.align) = (true, TextAlign::Centre);
        one.circle = t.circle.map(|_| TextCircle::new(100.0, true, false, TextAlign::Centre, true));
        let ink = one.render(400, 400, 72).painted_bounds();
        assert!(ink.x0 > 260 && (ink.x1 - ink.x0) > 2 * (ink.y1 - ink.y0), "{ink:?}");
        // counter-clockwise: centred on its left, running down it too
        t.circle = Some(TextCircle::new(100.0, false, false, TextAlign::Centre, true));
        let b = t.char_boxes(0, 2, 72);
        let ((a0, _), (a1, _)) = (round_at(b[0]), round_at(b[1]));
        assert!(a0 > 270.0 && a1 < 270.0 && (a0 + a1 - 540.0).abs() < 5.0, "{a0} {a1}");
        assert!(mid(b[0]).1 < mid(b[1]).1);
        // a long half-width run lies on its side in the column, centred on it
        let mut run = TextBox::new("ABCD", 200.0, 200.0, 30.0, Rgba::BLACK);
        (run.vertical, run.align) = (true, TextAlign::Centre);
        run.circle = Some(TextCircle::new(100.0, true, false, TextAlign::Centre, true));
        let b = run.char_boxes(0, 4, 72);
        assert!(b.iter().all(|c| (round_at(*c).1 - 100.0).abs() < 3.0), "{b:?}");
        assert!(b.windows(2).all(|w| mid(w[0]).1 < mid(w[1]).1), "{b:?}");
    }
}
