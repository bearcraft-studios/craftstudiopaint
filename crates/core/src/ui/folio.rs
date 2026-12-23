//! A work's page numbers in the interface: their rows on New's comic page and Change project
//! settings (the desktop's and the phone's), and the numbers shown over an open page's canvas and
//! on the page manager's pages.
//! Facts and GUESSES: `measurements/story.md`, `story::folio`.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit};
use super::icons::Icon;
use super::layout::TEXT;
use super::story::{NewComic, StoryAction, TabKind, check, field_box, label, list_box};
use super::theme::Theme;
use super::{Ui, images};
use crate::editor::Editor;
use crate::story::folio::{self, COLOURS, Folio, Length, Mark, NUMBER_PLACES, PLACES};
use craftstudiopaint_engine::geom::{Affine, Vec2};

/// The rows' lists (`ChoiceId::AdjustList`).
pub const PLACE_LIST: u8 = 146;
pub const COLOUR_LIST: u8 = 147;
pub const FONT_LIST: u8 = 148;
pub const NUMBER_PLACE_LIST: u8 = 149;

/// Their boxes (`FieldId::Adjust`).
pub const START: u8 = 20;
pub const EDGE: u8 = 21;
pub const BEFORE: u8 = 22;
pub const AFTER: u8 = 23;
pub const GAP_DOWN: u8 = 24;
pub const GAP_ACROSS: u8 = 25;
pub const SIZE: u8 = 26;
pub const NUMBER_START: u8 = 27;

/// Their ticks (`StoryAction::FolioTick`).
pub const T_SHOWN: u8 = 0;
pub const T_EDGE: u8 = 1;
pub const T_BLIND: u8 = 2;
pub const T_NUMBER: u8 = 3;

/// The numbers' pictures: on the canvas from this, on the page manager's pages from
/// [`THUMB_MARK`] (between the pages' own pictures and the layers' thumbnails).
const CANVAS_MARK: u64 = 1 << 45;
const THUMB_MARK: u64 = 1 << 46;

fn mm(l: Length, dpi: u32) -> String {
    format!("{:.2}", l.mm(dpi))
}

/// Box `k`'s words.
pub fn field_text(n: &NewComic, k: u8) -> Option<String> {
    let f = &n.folio;
    Some(match k {
        START => f.start.to_string(),
        EDGE => mm(f.edge, n.dpi),
        BEFORE => f.before.clone(),
        AFTER => f.after.clone(),
        GAP_DOWN => mm(f.gap.0, n.dpi),
        GAP_ACROSS => mm(f.gap.1, n.dpi),
        SIZE => format!("{:.2}", f.size),
        NUMBER_START => f.number_start.to_string(),
        _ => return None,
    })
}

/// Box `k` typed: true when it is one of these.
pub fn set_field(n: &mut NewComic, k: u8, text: &str) -> bool {
    // (as it reads already: a length kept in another unit stays as the file has it)
    if field_text(n, k).as_deref() == Some(text) {
        return true;
    }
    let f = &mut n.folio;
    let affix = || text.chars().filter(|c| !c.is_control()).take(folio::AFFIX).collect::<String>();
    match k {
        BEFORE => f.before = affix(),
        AFTER => f.after = affix(),
        START | EDGE | GAP_DOWN | GAP_ACROSS | SIZE | NUMBER_START => {
            let Some(v) = crate::numbers::number(text).map(|v| (v * 100.0).round() / 100.0) else { return true };
            let whole = (v.round() as i64).clamp(folio::START.0, folio::START.1);
            let within = |(lo, hi): (f64, f64)| v.clamp(lo, hi);
            match k {
                START => f.start = whole,
                NUMBER_START => f.number_start = whole,
                EDGE => f.edge = Length::of_mm(within(folio::EDGE)),
                GAP_DOWN => f.gap.0 = Length::of_mm(within(folio::GAP)),
                GAP_ACROSS => f.gap.1 = Length::of_mm(within(folio::GAP)),
                _ => f.size = within(folio::SIZE),
            }
        }
        _ => return false,
    }
    true
}

/// Whether box `k` takes words (the others take numbers).
pub fn takes_words(k: u8) -> bool {
    matches!(k, BEFORE | AFTER)
}

pub fn choices(f: &Folio, list: u8) -> Option<(Vec<String>, Option<usize>)> {
    let named = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect();
    Some(match list {
        PLACE_LIST => (named(&PLACES), Some(usize::from(f.place) - 1)),
        COLOUR_LIST => (named(&COLOURS), Some(usize::from(f.white))),
        NUMBER_PLACE_LIST => (named(&NUMBER_PLACES), Some(usize::from(f.number_place) - 1)),
        FONT_LIST => {
            let faces = craftstudiopaint_engine::fonts::faces();
            (faces.iter().map(|x| x.info.display()).collect(), Some(f.face()))
        }
        _ => return None,
    })
}

pub fn choose(f: &mut Folio, list: u8, i: usize) -> bool {
    match list {
        PLACE_LIST => f.place = i.min(PLACES.len() - 1) as u8 + 1,
        COLOUR_LIST => f.white = i == 1,
        NUMBER_PLACE_LIST => f.number_place = i.min(NUMBER_PLACES.len() - 1) as u8 + 1,
        FONT_LIST => f.set_face(i),
        _ => return false,
    }
    true
}

pub fn toggle(f: &mut Folio, tick: u8) {
    match tick {
        T_SHOWN => f.shown = !f.shown,
        T_EDGE => f.edged = !f.edged,
        T_BLIND => f.blind = !f.blind,
        T_NUMBER => f.number = !f.number,
        _ => {}
    }
}

fn place_name(f: &Folio) -> &'static str {
    PLACES.get(usize::from(f.place).saturating_sub(1)).copied().unwrap_or("Bottom")
}

fn number_place_name(f: &Folio) -> &'static str {
    NUMBER_PLACES.get(usize::from(f.number_place).saturating_sub(1)).copied().unwrap_or("Bottom right")
}

/// The Page number row and the Folio group (measured at 150 %, px in the dialog through `at`; a
/// row's boxes greyed while its tick is off).
pub(super) fn rows(
    out: &mut Out,
    n: &NewComic,
    at: impl Fn(f32, f32, f32, f32) -> R,
    typing: Option<FieldId>,
    th: &Theme,
) {
    let f = &n.folio;
    let tick = |k: u8| Some(StoryAction::FolioTick(k));
    let boxed = |out: &mut Out, r: R, k: u8, live: bool| {
        let shown = field_text(n, k).unwrap_or_default();
        field_box(out, r, shown, live.then_some(FieldId::Adjust(k)), typing, th);
    };
    let words = |out: &mut Out, right: f32, y: f32, text: &str, live: bool| {
        label(out, at(right - 300.0, y, 300.0, 37.0), text, live, th);
    };
    // the boxes' pop-up sliders (not built: greyed)
    let more = |out: &mut Out, x: f32, y: f32| {
        out.icon(at(x - 9.0, y, 18.0, 37.0), Icon::ChevronRight, 12.0, th.icon_disabled)
    };
    check(out, at(689.0, 843.0, 23.0, 23.0), f.number, "Page number", tick(T_NUMBER), th);
    list_box(out, at(884.0, 836.0, 135.0, 37.0), number_place_name(f), f.number.then_some(NUMBER_PLACE_LIST), th);
    words(out, 1147.0, 836.0, "Start number:", f.number);
    boxed(out, at(1155.0, 836.0, 59.0, 37.0), NUMBER_START, f.number);
    more(out, 1234.0, 836.0);
    // the folio
    words(out, 899.0, 918.0, "Start number:", true);
    boxed(out, at(907.0, 918.0, 59.0, 37.0), START, true);
    more(out, 992.0, 918.0);
    words(out, 899.0, 964.0, "Color:", true);
    let colour = COLOURS.get(usize::from(f.white)).copied().unwrap_or("Black");
    list_box(out, at(907.0, 964.0, 104.0, 37.0), colour, Some(COLOUR_LIST), th);
    check(out, at(1027.0, 971.0, 23.0, 23.0), f.edged, "Put edges", tick(T_EDGE), th);
    boxed(out, at(1155.0, 964.0, 85.0, 37.0), EDGE, f.edged);
    more(out, 1267.0, 964.0);
    let unit = |out: &mut Out, x: f32, y: f32, text: &str, live: bool| {
        let ink = if live { th.text } else { th.text_disabled };
        out.text(at(x, y, 40.0, 37.0), text.to_owned(), TEXT, ink, Align::Left);
    };
    unit(out, 1286.0, 964.0, "mm", true);
    let on = f.shown;
    check(out, at(704.0, 1017.0, 23.0, 23.0), on, "Folio(P)", tick(T_SHOWN), th);
    list_box(out, at(907.0, 1011.0, 157.0, 37.0), place_name(f), on.then_some(PLACE_LIST), th);
    words(out, 1140.0, 1011.0, "Format:", true);
    boxed(out, at(1146.0, 1011.0, 69.0, 37.0), BEFORE, on);
    out.text(at(1215.0, 1011.0, 30.0, 37.0), "1", TEXT, th.text, Align::Centre);
    boxed(out, at(1245.0, 1011.0, 67.0, 37.0), AFTER, on);
    words(out, 899.0, 1055.0, "Gap from inner border(S):", on);
    unit(out, 907.0, 1055.0, "H", on);
    boxed(out, at(951.0, 1055.0, 76.0, 37.0), GAP_DOWN, on);
    more(out, 1053.0, 1055.0);
    unit(out, 1080.0, 1055.0, "W", on);
    boxed(out, at(1125.0, 1055.0, 75.0, 37.0), GAP_ACROSS, on);
    more(out, 1226.0, 1055.0);
    unit(out, 1269.0, 1055.0, "mm", on);
    words(out, 899.0, 1103.0, "Font:", on);
    list_box(out, at(907.0, 1103.0, 186.0, 37.0), &f.font_name(), on.then_some(FONT_LIST), th);
    words(out, 1168.0, 1103.0, "Size:", on);
    boxed(out, at(1174.0, 1103.0, 67.0, 37.0), SIZE, on);
    more(out, 1262.0, 1103.0);
    unit(out, 1282.0, 1103.0, "pt", on);
    check(out, at(704.0, 1157.0, 23.0, 23.0), f.blind, "Blind folio(H)", tick(T_BLIND), th);
}

/// A number's picture as it shows: its box in the picture's pixels (cut to `within`), and what it
/// is made of (its version).
struct Shown {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    version: u64,
}

/// Where `m` (on a canvas at `dpi`) shows through `to` (canvas to screen pixels).
fn shown(m: &Mark, dpi: u32, to: Affine, within: [f32; 4]) -> Option<Shown> {
    let (x, y, w, h) = m.area(dpi);
    let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
    let corners = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)].map(|(x, y)| to.apply(Vec2::new(x, y)));
    let least = |v: fn(&Vec2) -> f32| corners.iter().map(v).fold(f32::INFINITY, f32::min);
    let most = |v: fn(&Vec2) -> f32| corners.iter().map(v).fold(f32::NEG_INFINITY, f32::max);
    let [wx0, wy0, wx1, wy1] = within;
    let (x0, y0) = (least(|p| p.x).max(wx0).floor(), least(|p| p.y).max(wy0).floor());
    let (x1, y1) = (most(|p| p.x).min(wx1).ceil(), most(|p| p.y).min(wy1).ceil());
    if !(x1 > x0 && y1 > y0) {
        return None;
    }
    let mut key = DefaultHasher::new();
    // (the part of a pixel it stands off by, not where it stands: a moved view keeps its pictures)
    let off = Affine { e: to.e - x0, f: to.f - y0, ..to };
    format!("{m:?} {dpi} {off:?} {} {}", x1 - x0, y1 - y0).hash(&mut key);
    Some(Shown { x: x0 as i32, y: y0 as i32, w: (x1 - x0) as u32, h: (y1 - y0) as u32, version: key.finish() })
}

/// The picture itself (straight RGBA): each pixel the mean of the canvas under it.
fn drawn(m: &Mark, dpi: u32, to: Affine, s: &Shown) -> Vec<u8> {
    let Some(back) = to.inverse() else { return Vec::new() };
    let from = m.picture(dpi);
    let (ax, ay, ..) = m.area(dpi);
    let n = back.scale_factor().ceil().clamp(1.0, 8.0) as u32;
    let mut out = Vec::with_capacity(s.w as usize * s.h as usize * 4);
    for y in 0..s.h {
        for x in 0..s.w {
            let mut sum = [0u32; 4];
            for k in 0..n * n {
                let at = |i: u32| (i as f32 + 0.5) / n as f32;
                let p = back.apply(Vec2::new(s.x as f32 + x as f32 + at(k % n), s.y as f32 + y as f32 + at(k / n)));
                let c = from.pixel_at(p.x.floor() as i32 - ax, p.y.floor() as i32 - ay);
                for (s, v) in sum.iter_mut().zip(c) {
                    *s += u32::from(v);
                }
            }
            let [r, g, b, a] = sum;
            let un = |v: u32| (v * 255 + a / 2).checked_div(a).unwrap_or(0).min(255) as u8;
            out.extend_from_slice(&[un(r), un(g), un(b), ((a + n * n / 2) / (n * n)).min(255) as u8]);
        }
    }
    out
}

impl Ui {
    /// The open page's numbers as its canvas has them (none elsewhere).
    fn page_marks_shown(&self, e: &Editor) -> Vec<Mark> {
        let TabKind::Page { work, .. } = &self.story.shown else { return Vec::new() };
        let Some((w, i)) = self.story.work(*work).zip(self.story_page()) else { return Vec::new() };
        let (cw, ch) = e.canvas_size();
        let mut marks = w.work.marks(i, cw, ch, e.document().dpi);
        marks.retain(|m| !m.story || self.story.information);
        marks
    }

    fn within(&self, r: R) -> [f32; 4] {
        [r.x, r.y, r.right(), r.bottom()].map(|v| v * self.density)
    }

    /// The open page's numbers drawn over its canvas.
    pub(super) fn draw_page_numbers(&self, out: &mut Out, e: &Editor, canvas: R) {
        let d = self.density.max(1e-3);
        for (k, m) in self.page_marks_shown(e).iter().enumerate() {
            if let Some(s) = shown(m, e.document().dpi, e.to_screen(), self.within(canvas)) {
                let r = R::new(s.x as f32 / d, s.y as f32 / d, s.w as f32 / d, s.h as f32 / d);
                out.clip(canvas);
                out.image(r, CANVAS_MARK + k as u64, images::versioned(s.version, s.w, s.h));
                out.unclip();
            }
        }
    }

    /// The pictures [`Ui::draw_page_numbers`] names made, where they aren't yet.
    pub(super) fn make_page_numbers(&mut self, e: &Editor, canvas: R) {
        let (dpi, to, within) = (e.document().dpi, e.to_screen(), self.within(canvas));
        for (k, m) in self.page_marks_shown(e).iter().enumerate() {
            if let Some(s) = shown(m, dpi, to, within) {
                self.number_picture(CANVAS_MARK + k as u64, m, dpi, to, &s);
            }
        }
    }

    fn number_picture(&mut self, id: u64, m: &Mark, dpi: u32, to: Affine, s: &Shown) -> u64 {
        let version = self.images.want(id, s.w as f32, s.h as f32, 1.0, s.version, 0.0);
        if !self.images.has(id, version) {
            self.images.provide(id, version, drawn(m, dpi, to, s));
        }
        version
    }

    /// File `i` of work `id`'s numbers on its page in the manager, `page` its picture's place: each
    /// one's place and picture.
    pub(super) fn thumb_numbers(&mut self, id: u64, i: usize, page: R, view: R) -> Vec<(R, u64, u64)> {
        let Some(w) = self.story.work(id) else { return Vec::new() };
        let setup = &w.work.setup;
        let (cw, ch) = setup.pixels(w.work.pages.get(i).is_some_and(|p| p.spread));
        let dpi = setup.dpi;
        let d = self.density.max(1e-3);
        let (kx, ky) = (page.w * d / cw.max(1) as f32, page.h * d / ch.max(1) as f32);
        let to = Affine { a: kx, b: 0.0, c: 0.0, d: ky, e: page.x * d, f: page.y * d };
        let mut marks = w.work.marks(i, cw, ch, dpi);
        marks.retain(|m| !m.story || self.story.information);
        let within = self.within(view);
        let mut out = Vec::new();
        for (k, m) in marks.iter().enumerate() {
            if let Some(s) = shown(m, dpi, to, within) {
                let pid = THUMB_MARK + (id << 24) + ((i as u64) << 4) + k as u64;
                let v = self.number_picture(pid, m, dpi, to, &s);
                out.push((R::new(s.x as f32 / d, s.y as f32 / d, s.w as f32 / d, s.h as f32 / d), pid, v));
            }
        }
        out
    }
}

/// The phone's rows (the tablet's, one under the other; ours).
pub(super) mod phone {
    use super::*;

    /// A row of the phone's page.
    pub enum Row {
        Number(&'static str, u8, bool),
        List(&'static str, String, u8, bool),
        Tick(&'static str, bool, u8),
    }

    pub fn number_rows(n: &NewComic) -> Vec<Row> {
        let f = &n.folio;
        vec![
            Row::Tick("Page number", f.number, T_NUMBER),
            Row::List("Place:", number_place_name(f).to_owned(), NUMBER_PLACE_LIST, f.number),
            Row::Number("Start number:", NUMBER_START, f.number),
        ]
    }

    pub fn folio_rows(n: &NewComic) -> Vec<Row> {
        let f = &n.folio;
        let on = f.shown;
        vec![
            Row::Number("Start number:", START, true),
            Row::List(
                "Color:",
                COLOURS.get(usize::from(f.white)).copied().unwrap_or("Black").to_owned(),
                COLOUR_LIST,
                true,
            ),
            Row::Tick("Put edges", f.edged, T_EDGE),
            Row::Number("Width (mm):", EDGE, f.edged),
            Row::Tick("Folio", on, T_SHOWN),
            Row::List("Place:", place_name(f).to_owned(), PLACE_LIST, on),
            Row::Number("Before:", BEFORE, on),
            Row::Number("After:", AFTER, on),
            Row::Number("Gap H (mm):", GAP_DOWN, on),
            Row::Number("Gap W (mm):", GAP_ACROSS, on),
            Row::List("Font:", f.font_name(), FONT_LIST, on),
            Row::Number("Size (pt):", SIZE, on),
            Row::Tick("Blind folio", f.blind, T_BLIND),
        ]
    }

    impl Row {
        pub fn tick(k: u8) -> Hit {
            Hit::Act(Action::Story(StoryAction::FolioTick(k)))
        }

        pub fn list(k: u8, live: bool) -> Option<ChoiceId> {
            live.then_some(ChoiceId::AdjustList(k))
        }

        pub fn field(k: u8, live: bool) -> Option<FieldId> {
            live.then_some(FieldId::Adjust(k))
        }
    }
}
