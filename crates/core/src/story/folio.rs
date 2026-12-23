//! A work's page numbers: the folio each page carries by its inner border, the blind folio by the
//! gutter, and the page number that stands outside the bleed with the story's information; how the
//! management file keeps them, where they stand on a page, and their pictures.
//!
//! Facts: the settings, their first values and the lists' order (measured). The places in detail
//! are GUESSES, each marked.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::Document;
use craftstudiopaint_engine::fills::Border;
use craftstudiopaint_engine::fonts;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::text::TextBox;

use super::{PageKind, Side, Work};
use crate::clip::sqlite::Value;

/// The folio's places, in their list's order (stored 1 to 6; the foot's middle at first).
pub const PLACES: [&str; 6] = ["Top inside", "Top", "Top outside", "Bottom inside", "Bottom", "Bottom outside"];
/// The story information's places, in their list's order (stored 1 to 3).
pub const NUMBER_PLACES: [&str; 3] = ["Bottom left", "Bottom", "Bottom right"];
pub const COLOURS: [&str; 2] = ["Black", "White"];

/// The limits of what is typed (GUESS).
pub const START: (i64, i64) = (0, 9999);
pub const SIZE: (f64, f64) = (1.0, 100.0);
pub const EDGE: (f64, f64) = (0.01, 5.0);
pub const GAP: (f64, f64) = (-100.0, 100.0);
/// The most characters before and after the number (GUESS).
pub const AFFIX: usize = 20;

/// The blind folio's size, points, and how far from the gutter it stands, millimetres (GUESS).
const BLIND_SIZE: f32 = 6.0;
const BLIND_IN: f64 = 1.0;
/// The story information's page number: its size, points, and how far under the bleed it stands,
/// millimetres (GUESS).
const NUMBER_SIZE: f32 = 8.0;
const NUMBER_UNDER: f64 = 2.0;

/// A length as the file keeps it: its number and its unit (0 px, 1 cm, 2 mm, 3 in, 5 pt).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length {
    pub value: f64,
    pub unit: i64,
}

impl Length {
    pub fn of_mm(value: f64) -> Length {
        Length { value, unit: 2 }
    }

    /// In millimetres at `dpi`.
    pub fn mm(self, dpi: u32) -> f64 {
        let v = match self.unit {
            0 => self.value * 25.4 / f64::from(dpi.max(1)),
            1 => self.value * 10.0,
            3 => self.value * 25.4,
            5 => self.value * 25.4 / 72.0,
            _ => self.value,
        };
        if v.is_finite() { v } else { 0.0 }
    }
}

/// How a work numbers its pages.
#[derive(Clone, Debug, PartialEq)]
pub struct Folio {
    /// The first page's number.
    pub start: i64,
    /// White digits (else black).
    pub white: bool,
    /// Put edges: a line round the digits, and its width.
    pub edged: bool,
    pub edge: Length,
    /// The folio shows; its place (1 to 6: [`PLACES`]).
    pub shown: bool,
    pub place: u8,
    /// What stands before and after the number.
    pub before: String,
    pub after: String,
    /// The gap from the inner border: down (or up) and across.
    pub gap: (Length, Length),
    /// The face's family, and its PostScript name when the file has one.
    pub font: String,
    pub postscript: Option<String>,
    /// Points.
    pub size: f64,
    /// The blind folio shows.
    pub blind: bool,
    /// The story information's page number: shown, the first page's, its place (1 to 3).
    pub number: bool,
    pub number_start: i64,
    pub number_place: u8,
}

impl Default for Folio {
    /// As a new work has it (measured: everything off).
    fn default() -> Folio {
        Folio {
            start: 1,
            white: false,
            edged: false,
            edge: Length::of_mm(0.3),
            shown: false,
            place: 5,
            before: String::new(),
            after: String::new(),
            gap: (Length::of_mm(5.0), Length::of_mm(0.0)),
            font: "Tahoma".to_owned(),
            postscript: None,
            size: 9.0,
            blind: false,
            number: false,
            number_start: 1,
            number_place: 3,
        }
    }
}

impl Folio {
    /// The settings a management file's row holds (`get`: its value by column name).
    pub(super) fn read<'a>(get: impl Fn(&str) -> Option<&'a Value>) -> Folio {
        let d = Folio::default();
        let int = |name: &str, or: i64| get(name).and_then(Value::as_int).unwrap_or(or);
        let real = |name: &str, or: f64| match get(name) {
            Some(Value::Real(r)) if r.is_finite() => *r,
            Some(v) => v.as_int().map_or(or, |i| i as f64),
            None => or,
        };
        let text = |name: &str| get(name).and_then(Value::as_text).unwrap_or_default().to_owned();
        let length =
            |name: &str, unit: &str, or: Length| Length { value: real(name, or.value), unit: int(unit, or.unit) };
        let place = |name: &str, most: i64, or: u8| {
            let v = int(name, i64::from(or));
            if (1..=most).contains(&v) { v as u8 } else { or }
        };
        Folio {
            start: int("ComicStoryNombreStart", d.start),
            white: int("ComicStoryNombreColor", 0) == 1,
            edged: int("ComicStoryNombreUseEdge", 0) != 0,
            edge: length("ComicStoryNombreEdgeWidth", "ComicStoryNombreEdgeUnit", d.edge),
            shown: int("ComicStoryUseShownNombre", 0) != 0,
            place: place("ComicStoryNombrePosition", 6, d.place),
            before: text("ComicStoryNombrePrefix"),
            after: text("ComicStoryNombreSuffix"),
            gap: (
                length("ComicStoryYPageNombreOffset", "ComicStoryYPageNombreOffsetUnit", d.gap.0),
                length("ComicStoryXPageNombreOffset", "ComicStoryXPageNombreOffsetUnit", d.gap.1),
            ),
            font: get("ComicStoryNombreFont").and_then(Value::as_text).map_or(d.font, str::to_owned),
            postscript: get("ComicStoryNombreFontPostScriptName").and_then(Value::as_text).map(str::to_owned),
            size: real("ComicStoryNombreFontSize", d.size),
            blind: int("ComicStoryUseHiddenNombre", 0) != 0,
            number: int("ComicStoryUsePageNumber", 0) != 0,
            number_start: int("ComicStoryPageNumberStart", d.number_start),
            number_place: place("ComicStoryPageNumberPosition", 3, d.number_place),
        }
    }

    /// The settings row's value for `column`, when it is one of these.
    pub(super) fn value(&self, column: &str) -> Option<Value> {
        let flag = |on: bool| Value::Int(i64::from(on));
        let text = |t: &str| Value::Text(t.to_owned());
        Some(match column {
            "ComicStoryNombreStart" => Value::Int(self.start),
            // (GUESS: white is 1, the second in its list)
            "ComicStoryNombreColor" => flag(self.white),
            "ComicStoryNombreUseEdge" => flag(self.edged),
            "ComicStoryNombreEdgeWidth" => Value::Real(self.edge.value),
            "ComicStoryNombreEdgeUnit" => Value::Int(self.edge.unit),
            "ComicStoryUseShownNombre" => flag(self.shown),
            "ComicStoryNombrePosition" => Value::Int(i64::from(self.place)),
            "ComicStoryNombrePrefix" => text(&self.before),
            "ComicStoryNombreSuffix" => text(&self.after),
            "ComicStoryYPageNombreOffset" => Value::Real(self.gap.0.value),
            "ComicStoryYPageNombreOffsetUnit" => Value::Int(self.gap.0.unit),
            "ComicStoryXPageNombreOffset" => Value::Real(self.gap.1.value),
            "ComicStoryXPageNombreOffsetUnit" => Value::Int(self.gap.1.unit),
            "ComicStoryNombreFont" => text(&self.font),
            "ComicStoryNombreFontPostScriptName" => self.postscript.as_deref().map_or(Value::Null, text),
            "ComicStoryNombreFontSize" => Value::Real(self.size),
            "ComicStoryUseHiddenNombre" => flag(self.blind),
            "ComicStoryUsePageNumber" => flag(self.number),
            "ComicStoryPageNumberStart" => Value::Int(self.number_start),
            "ComicStoryPageNumberPosition" => Value::Int(i64::from(self.number_place)),
            _ => return None,
        })
    }

    /// The face the folio is set in: the one of its PostScript name, else the first of its family
    /// (its regular one before the others), else the built-in one; its place in the font list.
    pub fn face(&self) -> usize {
        let faces = fonts::faces();
        let named = |n: &str| faces.iter().position(|f| f.info.postscript.eq_ignore_ascii_case(n));
        let family = |regular: bool| {
            faces.iter().position(|f| {
                f.info.family.eq_ignore_ascii_case(&self.font)
                    && (!regular || f.info.style.eq_ignore_ascii_case("Regular"))
            })
        };
        self.postscript.as_deref().and_then(named).or_else(|| family(true)).or_else(|| family(false)).unwrap_or(0)
    }

    /// The font as its list shows it: the face's name, or the kept family's where this device has no
    /// such face.
    pub fn font_name(&self) -> String {
        let faces = fonts::faces();
        match faces.get(self.face()) {
            Some(f) if f.info.family.eq_ignore_ascii_case(&self.font) => f.info.display(),
            Some(f) if self.postscript.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(&f.info.postscript)) => {
                f.info.display()
            }
            _ => self.font.clone(),
        }
    }

    /// Face `i` of the font list chosen.
    pub fn set_face(&mut self, i: usize) {
        if let Some(f) = fonts::faces().get(i) {
            self.font = f.info.family.clone();
            self.postscript = Some(f.info.postscript.clone());
        }
    }

    /// Page `n`'s folio (the first page is 1).
    pub fn words(&self, n: u32) -> String {
        format!("{}{}{}", self.before, self.start.saturating_add(i64::from(n) - 1), self.after)
    }
}

/// A number set on a page: its text placed on the canvas and the line round it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub text: TextBox,
    pub edge: Option<(f32, Rgba)>,
    /// The story information's page number (else a folio).
    pub story: bool,
}

/// The biggest picture a mark has, pixels a side.
const MOST_SIDE: f32 = 8192.0;

impl Mark {
    /// The pixels its picture covers on a canvas at `dpi`: its corner and its size.
    pub fn area(&self, dpi: u32) -> (i32, i32, u32, u32) {
        let [x0, y0, x1, y1] = self.text.bounds(dpi);
        // (room for what of the letters stands out of their box, and the line round them)
        let room = self.text.size_px(dpi) * 0.4 + self.edge.map_or(0.0, |e| e.0) + 2.0;
        let (x, y) = ((x0 - room).floor(), (y0 - room).floor());
        let side = |a: f32, b: f32| (b + room - a).ceil().clamp(1.0, MOST_SIDE) as u32;
        (x as i32, y as i32, side(x, x1), side(y, y1))
    }

    /// Its picture (premultiplied), its corner at [`Mark::area`]'s.
    pub fn picture(&self, dpi: u32) -> Raster {
        let (x, y, w, h) = self.area(dpi);
        let mut t = self.text.clone();
        t.x -= x as f32;
        t.y -= y as f32;
        let ink = t.render(w, h, dpi);
        let Some((thickness, colour)) = self.edge else { return ink };
        let mut d = Document::new(w, h, dpi);
        d.paper.present = false;
        let id = d.add_layer();
        if let Some(l) = d.layer_mut(id) {
            l.pixels = ink;
            l.border = Border { on: true, thickness, colour };
        }
        crate::files::flattened(&d)
    }
}

/// A number set in `size` points, its box put where `place` says for its width and height.
fn set(words: &str, size: f32, font: &str, colour: Rgba, dpi: u32, place: impl Fn(f32, f32) -> (f32, f32)) -> TextBox {
    let mut t = TextBox::new(words, 0.0, 0.0, size, colour);
    font.clone_into(&mut t.font);
    let [x0, y0, x1, y1] = t.bounds(dpi);
    let (x, y) = place(x1 - x0, y1 - y0);
    (t.x, t.y) = (x - x0, y - y0);
    t
}

impl Work {
    /// The numbers file `i` carries on its canvas of `w` x `h` pixels at `dpi`: each page's folio,
    /// blind folio and story page number, as the work's settings ask. A cover's pages carry no
    /// folio (GUESS).
    pub fn marks(&self, i: usize, w: u32, h: u32, dpi: u32) -> Vec<Mark> {
        let f = &self.folio;
        let mut out = Vec::new();
        if i >= self.pages.len() || !(f.shown || f.blind || f.number) {
            return out;
        }
        let k = f64::from(dpi) / 25.4;
        let px = |mm: f64| (mm * k) as f32;
        let s = &self.setup;
        let (first, second) = self.numbers(i);
        let spread = second.is_some();
        let page_w = if spread { w as f32 / 2.0 } else { w as f32 };
        let middle_y = h as f32 / 2.0;
        let (inner_w, inner_h) = (px(s.inner.0), px(s.inner.1));
        let (trim_w, trim_h) = (px(s.trim.0), px(s.trim.1));
        let ink = if f.white { Rgba::WHITE } else { Rgba::BLACK };
        // (GUESS: the line round the digits in the other colour)
        let round = if f.white { Rgba::BLACK } else { Rgba::WHITE };
        let edge = f.edged.then(|| (px(f.edge.mm(dpi)).max(1.0), round));
        let faces = fonts::faces();
        let font = faces.get(f.face()).map(|x| x.info.postscript.clone()).unwrap_or_default();
        for n in std::iter::once(first).chain(second) {
            let left = self.side_of(n) == Side::Left;
            let x0 = if spread && !left { page_w } else { 0.0 };
            let middle = x0 + page_w / 2.0;
            // the page's trim: a spread's two joined at its middle
            let trim_l = match (spread, left) {
                (false, _) => middle - trim_w / 2.0,
                (true, true) => page_w - trim_w,
                (true, false) => page_w,
            };
            let body = self.kind_of(n) == PageKind::Body;
            if f.shown && body {
                let (down, across) = (px(f.gap.0.mm(dpi)), px(f.gap.1.mm(dpi)));
                let (inner_l, inner_r) = (middle - inner_w / 2.0, middle + inner_w / 2.0);
                let top = f.place <= 3;
                // the side of the page it stands at: none in the middle; the inside is the
                // gutter's, the right of a left page
                let at_left = match (f.place - 1) % 3 {
                    0 => Some(!left),
                    1 => None,
                    _ => Some(left),
                };
                let text = set(&f.words(n), f.size as f32, &font, ink, dpi, |tw, th| {
                    // (GUESS: the gap between the inner border and the text's box; across, outward
                    // from the border's side, nothing in the middle)
                    let x = match at_left {
                        None => middle - tw / 2.0,
                        Some(true) => inner_l - across,
                        Some(false) => inner_r + across - tw,
                    };
                    let y = if top { middle_y - inner_h / 2.0 - down - th } else { middle_y + inner_h / 2.0 + down };
                    (x, y)
                });
                out.push(Mark { text, edge, story: false });
            }
            if f.blind && body {
                // (GUESS: small, by the gutter inside the trim, its foot at the inner border's)
                let words = f.start.saturating_add(i64::from(n) - 1).to_string();
                let text = set(&words, BLIND_SIZE, &font, ink, dpi, |tw, th| {
                    let x = if left { trim_l + trim_w - px(BLIND_IN) - tw } else { trim_l + px(BLIND_IN) };
                    (x, middle_y + inner_h / 2.0 - th)
                });
                out.push(Mark { text, edge, story: false });
            }
            if f.number {
                let words = f.number_start.saturating_add(i64::from(n) - 1).to_string();
                let text = set(&words, NUMBER_SIZE, "", Rgba::BLACK, dpi, |tw, _| {
                    let x = match f.number_place {
                        1 => trim_l,
                        2 => trim_l + (trim_w - tw) / 2.0,
                        _ => trim_l + trim_w - tw,
                    };
                    (x, middle_y + trim_h / 2.0 + px(s.bleed + NUMBER_UNDER))
                });
                out.push(Mark { text, edge: None, story: true });
            }
        }
        out
    }

    /// File `i`'s document with its numbers laid over it, each kind on a layer of its own (`folio`
    /// and `story`: which).
    pub fn numbered(&self, i: usize, doc: &Document, folio: bool, story: bool) -> Document {
        let mut d = doc.clone();
        let marks = self.marks(i, d.width, d.height, d.dpi);
        for (kind, name) in [(false, "Folio"), (true, "Story Information")] {
            let wanted = if kind { story } else { folio };
            let these: Vec<&Mark> = marks.iter().filter(|m| m.story == kind).collect();
            if !wanted || these.is_empty() {
                continue;
            }
            let mut pixels = Raster::new(d.width, d.height);
            for m in these {
                let (x0, y0, w, h) = m.area(d.dpi);
                let p = m.picture(d.dpi);
                for y in 0..h {
                    for x in 0..w {
                        let c = p.pixel(x, y);
                        let at = (u32::try_from(x0 + x as i32), u32::try_from(y0 + y as i32));
                        if let (Ok(px), Ok(py)) = at
                            && c[3] > 0
                            && px < d.width
                            && py < d.height
                        {
                            pixels.set_pixel(px, py, c);
                        }
                    }
                }
            }
            let id = d.add_layer();
            if let Some(l) = d.layer_mut(id) {
                name.clone_into(&mut l.name);
                l.pixels = pixels;
            }
        }
        d
    }
}

#[cfg(test)]
#[path = "folio_tests.rs"]
mod tests;
