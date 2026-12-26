//! Works of many pages: the pages in order (each a document file of its own, a two-page spread
//! one file twice as wide), how they pair into spreads by the binding and the first page's side,
//! what the pages are numbered, and the management file (`.cmc`) that lists them, as the format
//! keeps it: a SQLite database of the work's settings (one row) and its pages (a list chained
//! from a root row, each naming its file).

use std::collections::BTreeSet;
use std::sync::Arc;

use craftstudiopaint_engine::document::{Document, LayerId};
use craftstudiopaint_engine::fills::Expression;

use crate::clip::sqlite::{self, Value};
use crate::clip::sqlitewrite::{self, NewTable};
use crate::pagefile::PageFile;

mod book;
pub mod folio;
pub mod webtoon;

pub use folio::Folio;

/// The management file's extension.
pub const MANAGEMENT_EXTENSION: &str = "cmc";

/// The page files' names: "page" and the file's number to four places (measured).
pub fn page_file(n: u32) -> String {
    format!("page{n:04}.clip")
}

/// Which edge the pages are bound on: left (pages read left to right) or right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Left,
    Right,
}

/// A page's side of a spread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

impl Binding {
    /// The side read first in a spread: the left page when bound on the left.
    pub fn leading(self) -> Side {
        match self {
            Binding::Left => Side::Left,
            Binding::Right => Side::Right,
        }
    }
}

/// A page's size and kind (lengths in millimetres): the canvas, its resolution, the trim size
/// inside it with the bleed round it, the inner border, the basic expression colour (0 colour, 1
/// grey, 2 monochrome) and whether it has its paper.
#[derive(Clone, Debug, PartialEq)]
pub struct PageSetup {
    pub canvas: (f64, f64),
    pub dpi: u32,
    pub trim: (f64, f64),
    pub bleed: f64,
    pub inner: (f64, f64),
    pub expression: u8,
    pub paper: bool,
}

impl Default for PageSetup {
    /// As a new comic is set up (measured: an A4 canvas at 600 dpi, monochrome, a B5 trim with
    /// 5 mm of bleed, an inner border 149 x 219 mm).
    fn default() -> PageSetup {
        PageSetup {
            canvas: (210.0, 297.0),
            dpi: 600,
            trim: (182.0, 257.0),
            bleed: 5.0,
            inner: (149.0, 219.0),
            expression: 2,
            paper: true,
        }
    }
}

/// Millimetres at `dpi` as whole pixels (measured: 210 mm at 600 dpi is 4961 px, 297 mm 7016,
/// 420 mm 9921).
pub fn mm_to_px(mm: f64, dpi: u32) -> u32 {
    let px = mm * f64::from(dpi) / 25.4;
    if px.is_finite() {
        px.round().clamp(1.0, f64::from(craftstudiopaint_engine::document::MAX_SIDE)) as u32
    } else {
        1
    }
}

impl PageSetup {
    /// A page's canvas in pixels; a spread's twice as wide.
    pub fn pixels(&self, spread: bool) -> (u32, u32) {
        let w = if spread { self.canvas.0 * 2.0 } else { self.canvas.0 };
        (mm_to_px(w, self.dpi), mm_to_px(self.canvas.1, self.dpi))
    }

    /// The setup of a page that is one single illustration (Story's commands on a document with no
    /// work): its canvas at its resolution, no bleed, the trim and the inner border the canvas
    /// itself (GUESS: the illustration has no crop frame).
    pub fn of_document(doc: &Document) -> PageSetup {
        let mm = |px: u32| (f64::from(px) * 25.4 / f64::from(doc.dpi.max(1)) * 100.0).round() / 100.0;
        let canvas = (mm(doc.width), mm(doc.height));
        PageSetup {
            canvas,
            dpi: doc.dpi.max(1),
            trim: canvas,
            bleed: 0.0,
            inner: canvas,
            expression: doc.basic.index().min(2) as u8,
            paper: doc.paper.visible,
        }
    }

    /// A blank page as its file: the canvas, its paper and one clear layer, expressed as the
    /// setup says.
    pub fn blank(&self, spread: bool) -> Vec<u8> {
        let (w, h) = self.pixels(spread);
        let mut doc = Document::expressed(w, h, self.dpi, Expression::from_index(usize::from(self.expression)));
        doc.paper.visible = self.paper;
        let first = doc.layers.last().map_or(0, |l| l.id);
        crate::clip::write(&doc, first)
    }
}

/// A small picture of a page (straight RGBA).
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The longest side a page's kept picture has, pixels.
pub const PREVIEW_SIDE: u32 = 256;

impl Preview {
    /// The picture a page file opens with (its preview), made smaller to keep; none if it has
    /// none.
    pub fn of_file(bytes: &[u8]) -> Option<Preview> {
        let png = crate::clip::preview_png(bytes)?;
        let mut d = png::Decoder::new(std::io::Cursor::new(png));
        d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = d.read_info().ok()?;
        let (w, h) = (reader.info().width, reader.info().height);
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 1 << 24 {
            return None;
        }
        let mut buf = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut buf).ok()?;
        let (colour, _) = reader.output_color_type();
        let src = buf.get(..frame.buffer_size())?;
        let px = |i: usize| -> [u8; 4] {
            let get = |k: usize| src.get(k).copied().unwrap_or(0);
            match colour {
                png::ColorType::Rgba => [get(i * 4), get(i * 4 + 1), get(i * 4 + 2), get(i * 4 + 3)],
                png::ColorType::Rgb => [get(i * 3), get(i * 3 + 1), get(i * 3 + 2), 255],
                png::ColorType::GrayscaleAlpha => [get(i * 2), get(i * 2), get(i * 2), get(i * 2 + 1)],
                png::ColorType::Grayscale => [get(i), get(i), get(i), 255],
                png::ColorType::Indexed => [0, 0, 0, 0],
            }
        };
        let k = (f64::from(PREVIEW_SIDE) / f64::from(w.max(h))).min(1.0);
        let (pw, ph) = (((f64::from(w) * k).round() as u32).max(1), ((f64::from(h) * k).round() as u32).max(1));
        let mut rgba = Vec::with_capacity(pw as usize * ph as usize * 4);
        for y in 0..ph {
            for x in 0..pw {
                let sx = (u64::from(x) * u64::from(w) / u64::from(pw)).min(u64::from(w - 1)) as usize;
                let sy = (u64::from(y) * u64::from(h) / u64::from(ph)).min(u64::from(h - 1)) as usize;
                rgba.extend_from_slice(&px(sy * w as usize + sx));
            }
        }
        Some(Preview { width: pw, height: ph, rgba })
    }
}

/// One file of a work: a page, or a two-page spread.
#[derive(Clone, Debug)]
pub struct Page {
    /// Its file's name in the work's folder.
    pub file: String,
    pub spread: bool,
    /// The file as last saved (or made).
    pub bytes: PageFile,
    /// Its picture for the page manager (made from the file's own preview).
    pub preview: Option<Arc<Preview>>,
    /// Changed since it was written to the work's folder.
    pub unwritten: bool,
    /// Its rows in the management file read: its own first, then those of pages since put into it
    /// (empty for a page new since).
    pub nodes: Vec<i64>,
}

impl Page {
    fn new(file: String, spread: bool, bytes: PageFile) -> Page {
        let preview = bytes.preview();
        Page { file, spread, bytes, preview, unwritten: true, nodes: Vec::new() }
    }

    /// A new blank page of the work's (its file and picture shared with the other blank pages).
    fn blank(file: String, spread: bool, blank: &PageFile) -> Page {
        Page::new(file, spread, blank.clone())
    }
}

/// A cell of the page manager: the pages of one spread, the one read first and the other (a
/// spread file fills it alone, as the first).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub first: Option<usize>,
    pub second: Option<usize>,
}

/// What a change to the pages couldn't do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A spread would no longer start on its spread's first side.
    SpreadSplit,
    /// Nothing chosen, or not what the command takes.
    Nothing,
    /// A work with a cover keeps an even number of pages, four at least.
    Uneven,
    /// A page's file couldn't be made whole (see [`crate::whole`]).
    Damaged,
}

/// What a page of a work with a cover is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    Body,
    Cover,
    InsideCover,
    InsideBack,
    Back,
}

/// The fewest pages a work with a cover has: the cover, its inside, the inside of the back and the
/// back (GUESS: the manual says an odd count can't have one and too few pages can't be replaced).
pub const MOST_COVER_PAGES: u32 = 4;

/// Whether a work of `count` pages can have a cover.
pub fn can_cover(count: u32) -> bool {
    count >= MOST_COVER_PAGES && count.is_multiple_of(2)
}

/// The management file a work was read from, kept for what of it this app doesn't read.
#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    bytes: Arc<Vec<u8>>,
    /// Everything in it can go back.
    whole: bool,
}

/// A work of many pages.
#[derive(Clone, Debug)]
pub struct Work {
    pub name: String,
    pub binding: Binding,
    /// The first page's side.
    pub start: Side,
    /// It has a cover (the first two pages and the last two are its four: the cover, its inside,
    /// the inside of the back, the back); the pages then count even, and the cover stands alone on
    /// the side the binding doesn't lead from.
    pub cover: bool,
    pub setup: PageSetup,
    /// How its pages are numbered.
    pub folio: Folio,
    /// The page manager shows its pages as a strip (View: Webtoon), its columns running from right
    /// to left or from left to right (Webtoon reading direction).
    pub webtoon: bool,
    pub wrap_left: bool,
    pub pages: Vec<Page>,
    /// The highest number a page file has had (new files go on from it).
    pub max_file: u32,
    /// Where its files are: the folder as the system names it, and the work's own folder inside
    /// it (none: that folder is the work's own).
    pub folder: Option<String>,
    pub sub: Option<String>,
    /// The pages chosen in the page manager (places in `pages`) and the one a Shift press runs
    /// from.
    pub selected: BTreeSet<usize>,
    pub anchor: Option<usize>,
    /// The management file changed since it was written.
    pub unwritten: bool,
    /// Counts every change (the page manager's pictures follow it).
    pub version: u64,
    /// A blank page's file and picture, made once (a single page's, a spread's).
    blanks: [Option<PageFile>; 2],
    /// Its management file as read or last written (none for a work made here).
    book: Option<Book>,
}

impl Work {
    /// A blank page's file and picture (a spread's when `spread`).
    fn blank_page(&mut self, spread: bool) -> PageFile {
        let k = usize::from(spread);
        if let Some(Some(b)) = self.blanks.get(k) {
            return b.clone();
        }
        let made = PageFile::new(self.setup.blank(spread));
        if let Some(slot) = self.blanks.get_mut(k) {
            *slot = Some(made.clone());
        }
        made
    }

    /// A new work of `count` pages (spreads where two pages meet when `spreads`), blank as
    /// `setup` says, named `name`.
    pub fn new(name: &str, setup: PageSetup, binding: Binding, start: Side, count: u32, spreads: bool) -> Work {
        Work::new_with(name, setup, binding, start, count, spreads, false)
    }

    fn new_with(
        name: &str,
        setup: PageSetup,
        binding: Binding,
        start: Side,
        count: u32,
        spreads: bool,
        covered: bool,
    ) -> Work {
        let mut w = Work {
            name: name.to_owned(),
            binding,
            start,
            cover: false,
            setup,
            folio: Folio::default(),
            webtoon: false,
            wrap_left: false,
            pages: Vec::new(),
            max_file: 0,
            folder: None,
            sub: None,
            selected: BTreeSet::new(),
            anchor: None,
            unwritten: true,
            version: 1,
            blanks: [None, None],
            book: None,
        };
        let single = w.blank_page(false);
        let double = if spreads && count > 1 { Some(w.blank_page(true)) } else { None };
        let mut k = 1;
        while k <= count.max(1) {
            let n = w.next_file();
            // (a cover's pages stay single: the first two and the last two)
            let body = !covered || (k >= 3 && k + 3 <= count);
            let pair = double.as_ref().filter(|_| body && k < count && w.side_of(k) == binding.leading());
            match pair {
                Some(b) => {
                    w.pages.push(Page::blank(page_file(n), true, b));
                    k += 2;
                }
                None => {
                    w.pages.push(Page::blank(page_file(n), false, &single));
                    k += 1;
                }
            }
        }
        w
    }

    /// A new work with a cover: `count` pages made even and four at least, the cover alone on the
    /// side the binding doesn't lead from (the start page isn't asked), the cover pages never
    /// part of a spread.
    pub fn new_covered(name: &str, setup: PageSetup, binding: Binding, count: u32, spreads: bool) -> Work {
        let count = count.max(MOST_COVER_PAGES).next_multiple_of(2);
        let start = binding.leading().other();
        let mut w = Work::new_with(name, setup, binding, start, count, spreads, true);
        w.cover = true;
        w
    }

    /// A work of one page, `file` (an open illustration the story's commands turn into
    /// a work), named `name`.
    pub fn from_page(name: &str, setup: PageSetup, binding: Binding, start: Side, file: PageFile) -> Work {
        let mut w = Work::new(name, setup, binding, start, 1, false);
        w.set_page(0, file);
        w
    }

    /// What page number `n` is: the cover's four when the work has one, else a body page.
    pub fn kind_of(&self, n: u32) -> PageKind {
        let last = self.count();
        match (self.cover, n) {
            (false, _) => PageKind::Body,
            (true, 1) => PageKind::Cover,
            (true, 2) => PageKind::InsideCover,
            (true, k) if k == last => PageKind::Back,
            (true, k) if k + 1 == last => PageKind::InsideBack,
            _ => PageKind::Body,
        }
    }

    /// A blank page put at `at` when a work with a cover would count odd.
    fn even_up(&mut self, at: usize) -> Option<usize> {
        if !self.cover || self.count().is_multiple_of(2) {
            return None;
        }
        let single = self.blank_page(false);
        let f = self.next_file();
        let at = at.min(self.pages.len());
        self.pages.insert(at, Page::blank(page_file(f), false, &single));
        Some(at)
    }

    /// The cover turned on or off. On: the cover pages are added round the pages (`replace` off:
    /// two blank pages before and two after) or the first two pages and the last two become them
    /// (`replace` on: no page is added); refused when the count would be odd or too small, or a
    /// spread would be split. Off: the cover pages are body pages from now on.
    pub fn set_cover(&mut self, on: bool, replace: bool) -> Result<(), Refused> {
        if !on {
            if self.cover {
                self.cover = false;
                self.changed();
            }
            return Ok(());
        }
        if self.cover {
            return Ok(());
        }
        let mut next = self.clone();
        next.start = next.binding.leading().other();
        next.cover = true;
        if !replace {
            let single = next.blank_page(false);
            for k in 0..2 {
                let f = next.next_file();
                next.pages.insert(k, Page::blank(page_file(f), false, &single));
                let f = next.next_file();
                next.pages.push(Page::blank(page_file(f), false, &single));
            }
        }
        if !can_cover(next.count()) {
            return Err(Refused::Uneven);
        }
        if !next.aligned() {
            return Err(Refused::SpreadSplit);
        }
        next.selected.clear();
        next.anchor = None;
        next.changed();
        *self = next;
        Ok(())
    }

    fn next_file(&mut self) -> u32 {
        self.max_file += 1;
        while self.pages.iter().any(|p| p.file == page_file(self.max_file)) {
            self.max_file += 1;
        }
        self.max_file
    }

    /// View: the strip or page by page; and Webtoon reading direction.
    pub fn set_view(&mut self, webtoon: bool, wrap_left: bool) {
        if (self.webtoon, self.wrap_left) != (webtoon, wrap_left) {
            (self.webtoon, self.wrap_left) = (webtoon, wrap_left);
            self.changed();
        }
    }

    fn changed(&mut self) {
        self.unwritten = true;
        self.version += 1;
    }

    /// How many page numbers the work has (a spread two).
    pub fn count(&self) -> u32 {
        self.pages.iter().map(|p| if p.spread { 2 } else { 1 }).sum()
    }

    /// The first page number of file `i` (1 for the first).
    pub fn number(&self, i: usize) -> u32 {
        1 + self.pages.iter().take(i).map(|p| if p.spread { 2 } else { 1 }).sum::<u32>()
    }

    /// The page numbers file `i` holds (a spread's two).
    pub fn numbers(&self, i: usize) -> (u32, Option<u32>) {
        let n = self.number(i);
        (n, self.pages.get(i).filter(|p| p.spread).map(|_| n + 1))
    }

    /// The file holding page number `n`, and whether it is a spread's second page.
    pub fn file_of(&self, n: u32) -> Option<(usize, bool)> {
        let mut k = 1;
        for (i, p) in self.pages.iter().enumerate() {
            let width = if p.spread { 2 } else { 1 };
            if n >= k && n < k + width {
                return Some((i, n > k));
            }
            k += width;
        }
        None
    }

    /// The side page number `n` stands on: the first page's, then every other.
    pub fn side_of(&self, n: u32) -> Side {
        if n % 2 == 1 { self.start } else { self.start.other() }
    }

    /// The pages in their cells: a spread's two pages share one (the one read first, then the
    /// other); a page on the second side with no first page before it stands alone, as does a
    /// first page with none after it.
    pub fn cells(&self) -> Vec<Cell> {
        let lead = self.binding.leading();
        let mut cells: Vec<Cell> = Vec::new();
        for (i, p) in self.pages.iter().enumerate() {
            if p.spread {
                cells.push(Cell { first: Some(i), second: None });
                continue;
            }
            let side = self.side_of(self.number(i));
            let joins = side != lead
                && cells.last().is_some_and(|c| {
                    c.second.is_none() && c.first.is_some_and(|f| self.pages.get(f).is_some_and(|q| !q.spread))
                });
            match (side == lead, joins, cells.last_mut()) {
                (false, true, Some(c)) => c.second = Some(i),
                (true, _, _) => cells.push(Cell { first: Some(i), second: None }),
                _ => cells.push(Cell { first: None, second: Some(i) }),
            }
        }
        cells
    }

    /// Every spread starts on its spread's first side.
    pub fn aligned(&self) -> bool {
        let lead = self.binding.leading();
        (0..self.pages.len())
            .filter(|&i| self.pages.get(i).is_some_and(|p| p.spread))
            .all(|i| self.side_of(self.number(i)) == lead)
    }

    /// `n` blank pages put after file `after` (at the start when none). One more is added when
    /// the pages after would no longer start their spreads on the right side (measured: two
    /// added before a spread). Gives the new pages' places.
    pub fn add_pages(&mut self, after: Option<usize>, n: u32, spread: bool) -> Vec<usize> {
        let at = after.map_or(0, |a| (a + 1).min(self.pages.len()));
        let blank = self.blank_page(spread);
        let mut made = Vec::new();
        for k in 0..n.max(1) {
            let f = self.next_file();
            self.pages.insert(at + k as usize, Page::blank(page_file(f), spread, &blank));
            made.push(at + k as usize);
        }
        if !self.aligned() {
            let single = self.blank_page(false);
            let f = self.next_file();
            let at = at + made.len();
            self.pages.insert(at, Page::blank(page_file(f), false, &single));
            made.push(at);
        }
        let end = made.last().map_or(at, |l| l + 1);
        if let Some(k) = self.even_up(end) {
            made.push(k);
        }
        self.selected.clear();
        self.changed();
        made
    }

    /// A page made from `bytes` (a document's file) put after file `after` (at the end when none),
    /// a new file; a blank page after it when a spread after would start on the wrong side (as
    /// Add Page). Gives its place.
    pub fn insert_page(&mut self, after: Option<usize>, bytes: PageFile) -> usize {
        let at = after.map_or(self.pages.len(), |a| (a + 1).min(self.pages.len()));
        let f = self.next_file();
        self.pages.insert(at, Page::new(page_file(f), false, bytes));
        let mut end = at + 1;
        if !self.aligned() {
            let single = self.blank_page(false);
            let f = self.next_file();
            self.pages.insert(at + 1, Page::blank(page_file(f), false, &single));
            end += 1;
        }
        self.even_up(end);
        self.changed();
        at
    }

    /// The chosen pages taken out (gives their files' names, to be removed from the folder);
    /// refused when a spread would start on the wrong side, or every page would go.
    pub fn delete_selected(&mut self) -> Result<Vec<String>, Refused> {
        if self.selected.is_empty() || self.selected.len() >= self.pages.len() {
            return Err(Refused::Nothing);
        }
        let mut next = self.clone();
        let gone: Vec<String> =
            self.selected.iter().filter_map(|&i| self.pages.get(i).map(|p| p.file.clone())).collect();
        for &i in self.selected.iter().rev() {
            if i < next.pages.len() {
                next.pages.remove(i);
            }
        }
        if next.cover && !can_cover(next.count()) {
            return Err(Refused::Uneven);
        }
        if !next.aligned() {
            return Err(Refused::SpreadSplit);
        }
        next.selected.clear();
        next.anchor = None;
        *self = next;
        self.changed();
        Ok(gone)
    }

    /// The chosen pages copied in after the last of them (new files); a blank page follows when
    /// a spread after them would start on the wrong side (the manual). Gives the copies' places.
    pub fn duplicate_selected(&mut self) -> Result<Vec<usize>, Refused> {
        let picked: Vec<usize> = self.selected.iter().copied().filter(|&i| i < self.pages.len()).collect();
        let Some(&last) = picked.last() else { return Err(Refused::Nothing) };
        let mut at = last + 1;
        let mut made = Vec::new();
        for i in picked {
            let Some(p) = self.pages.get(i).cloned() else { continue };
            let f = self.next_file();
            self.pages.insert(at, Page { file: page_file(f), unwritten: true, nodes: Vec::new(), ..p });
            made.push(at);
            at += 1;
        }
        if !self.aligned() {
            let single = self.blank_page(false);
            let f = self.next_file();
            self.pages.insert(at, Page::blank(page_file(f), false, &single));
            made.push(at);
            at += 1;
        }
        if let Some(k) = self.even_up(at) {
            made.push(k);
        }
        self.selected = made.iter().copied().collect();
        self.changed();
        Ok(made)
    }

    /// The chosen pages moved to stand before file `to` (after the last when `to` is past it),
    /// in their order; refused when a spread would start on the wrong side.
    pub fn move_selected(&mut self, to: usize) -> Result<(), Refused> {
        if self.selected.is_empty() {
            return Err(Refused::Nothing);
        }
        let mut moving = Vec::new();
        let mut rest = Vec::new();
        let mut insert = None;
        for (i, p) in self.pages.iter().enumerate() {
            if i == to && insert.is_none() {
                insert = Some(rest.len());
            }
            if self.selected.contains(&i) { moving.push(p.clone()) } else { rest.push(p.clone()) }
        }
        let at = insert.unwrap_or(rest.len()).min(rest.len());
        let count = moving.len();
        let mut pages = rest;
        for (k, p) in moving.into_iter().enumerate() {
            pages.insert(at + k, p);
        }
        let before = std::mem::replace(&mut self.pages, pages);
        if !self.aligned() {
            self.pages = before;
            return Err(Refused::SpreadSplit);
        }
        self.selected = (at..at + count).collect();
        self.changed();
        Ok(())
    }

    /// The two pages sharing file `i`'s cell, when both are single pages: the one read first,
    /// then the other.
    pub fn pair_of(&self, i: usize) -> Option<(usize, usize)> {
        self.cells().into_iter().find_map(|c| match (c.first, c.second) {
            (Some(a), Some(b)) if a == i || b == i => Some((a, b)),
            _ => None,
        })
    }

    /// The pages of file `i`'s cell put into one spread (measured: one file, the second page's;
    /// the first's taken out): `first` and `second` their documents. The page read first stands on
    /// its side (the left when bound on the left). Empty layers are left out when `drop_empty`.
    #[cfg(test)]
    pub(crate) fn combine(
        &mut self,
        i: usize,
        first: &Document,
        second: &Document,
        drop_empty: bool,
    ) -> Result<(), Refused> {
        let spread = self.combined_file(first, second, drop_empty)?;
        self.put_combined(i, spread)
    }

    /// The spread's file, made before anything of the work changes.
    pub(crate) fn combined_file(
        &self,
        first: &Document,
        second: &Document,
        drop_empty: bool,
    ) -> Result<PageFile, Refused> {
        // (measured: a spread of two A4 pages at 600 dpi 9921 px wide, the 420 mm's own pixels)
        let single = self.setup.pixels(false).0;
        let width = if first.width == single && second.width == single {
            self.setup.pixels(true).0
        } else {
            first.width + second.width
        };
        let doc = combined(first, second, self.binding, drop_empty, width);
        let chosen = doc.layers.last().map_or(0, |l| l.id);
        Ok(PageFile::new(crate::whole(crate::clip::write(&doc, chosen)).map_err(|_| Refused::Damaged)?))
    }

    /// [`Work::combine`] with the spread's file made.
    pub(crate) fn put_combined(&mut self, i: usize, spread: PageFile) -> Result<(), Refused> {
        let (a, b) = self.pair_of(i).ok_or(Refused::Nothing)?;
        let file = self.pages.get(b).map(|p| p.file.clone()).ok_or(Refused::Nothing)?;
        // its row in the management file, then the other's (its notes go along)
        let nodes = [b, a].iter().filter_map(|k| self.pages.get(*k)).flat_map(|p| p.nodes.clone()).collect();
        if let Some(p) = self.pages.get_mut(b) {
            *p = Page { nodes, ..Page::new(file, true, spread) };
        }
        self.pages.remove(a);
        self.selected = [a.min(self.pages.len().saturating_sub(1))].into_iter().collect();
        self.changed();
        Ok(())
    }

    /// Spread `i` cut into its two pages (`doc` its document): the page read first keeps the
    /// file, the other gets a new one (ours).
    #[cfg(test)]
    pub(crate) fn split(&mut self, i: usize, doc: &Document) -> Result<(), Refused> {
        let pages = self.halved_files(doc)?;
        self.put_halves(i, pages)
    }

    /// The two pages' files, made before anything of the work changes.
    pub(crate) fn halved_files(&self, doc: &Document) -> Result<(PageFile, PageFile), Refused> {
        let (first, second) = halves(doc, self.binding);
        let write = |d: &Document| {
            let made = crate::clip::write(d, d.layers.last().map_or(0, |l| l.id));
            crate::whole(made).map(PageFile::new).map_err(|_| Refused::Damaged)
        };
        Ok((write(&first)?, write(&second)?))
    }

    /// [`Work::split`] with the pages' files made.
    pub(crate) fn put_halves(&mut self, i: usize, (first, second): (PageFile, PageFile)) -> Result<(), Refused> {
        if !self.pages.get(i).is_some_and(|p| p.spread) {
            return Err(Refused::Nothing);
        }
        let file = self.pages.get(i).map(|p| p.file.clone()).unwrap_or_default();
        let f = self.next_file();
        if let Some(p) = self.pages.get_mut(i) {
            let nodes = std::mem::take(&mut p.nodes);
            *p = Page { nodes, ..Page::new(file, false, first) };
        }
        self.pages.insert(i + 1, Page::new(page_file(f), false, second));
        self.selected = [i].into_iter().collect();
        self.changed();
        Ok(())
    }

    /// File `i` saved: its new bytes (and picture).
    pub fn set_page(&mut self, i: usize, bytes: PageFile) {
        if let Some(p) = self.pages.get_mut(i) {
            p.preview = bytes.preview();
            p.bytes = bytes;
            p.unwritten = true;
        }
        self.version += 1;
    }

    /// The files named in the pages' order (manual: Sort page file names; a spread "pageNNNN-
    /// pageNNNN.clip" by its two numbers). Gives the old names no page keeps.
    pub fn sort_file_names(&mut self) -> Vec<String> {
        let old: Vec<String> = self.pages.iter().map(|p| p.file.clone()).collect();
        let mut max = 0;
        for i in 0..self.pages.len() {
            let (a, b) = self.numbers(i);
            let name = match b {
                Some(b) => format!("page{a:04}-page{b:04}.clip"),
                None => page_file(a),
            };
            max = max.max(b.unwrap_or(a));
            if let Some(p) = self.pages.get_mut(i)
                && p.file != name
            {
                p.file = name;
                p.unwritten = true;
            }
        }
        self.max_file = self.max_file.max(max);
        self.changed();
        old.into_iter().filter(|o| !self.pages.iter().any(|p| &p.file == o)).collect()
    }

    /// The page manager's choice after a press on file `i`: alone, added or taken away (Ctrl), or
    /// the run from the last one pressed (Shift) (the manual).
    pub fn press(&mut self, i: usize, ctrl: bool, shift: bool) {
        if i >= self.pages.len() {
            self.selected.clear();
            return;
        }
        match (shift, self.anchor) {
            (true, Some(a)) => {
                self.selected = (a.min(i)..=a.max(i)).collect();
            }
            _ if ctrl => {
                if !self.selected.remove(&i) {
                    self.selected.insert(i);
                }
                self.anchor = Some(i);
            }
            _ => {
                self.selected = [i].into_iter().collect();
                self.anchor = Some(i);
            }
        }
    }

    /// The first file chosen.
    pub fn chosen(&self) -> Option<usize> {
        self.selected.iter().next().copied()
    }

    /// A page document's tab name (measured: "Comic 20261217 2/4"; a spread by its first number).
    pub fn tab_name(&self, i: usize) -> String {
        format!("{} {}/{}", self.name, self.number(i), self.count())
    }
}

/// Two pages' documents side by side as one spread twice as wide: the one read first on its side
/// (the left when bound on the left), the other's layers above its own, without the other's paper.
pub fn combined(first: &Document, second: &Document, binding: Binding, drop_empty: bool, width: u32) -> Document {
    use craftstudiopaint_engine::canvas::resized;
    let h = first.height.max(second.height);
    let (left, right) = match binding {
        Binding::Left => (first, second),
        Binding::Right => (second, first),
    };
    // (the anchor: 0 left / top, 1 middle, 2 right / bottom)
    let mut doc = resized(left, width, h, (0, 1));
    let other = resized(right, width, h, (2, 1));
    let mut layers = other.layers.clone();
    if drop_empty {
        fn keep(list: &mut Vec<craftstudiopaint_engine::document::Layer>) {
            for l in list.iter_mut() {
                keep(&mut l.children);
            }
            list.retain(|l| {
                !(matches!(l.kind, craftstudiopaint_engine::document::LayerKind::Raster)
                    && l.pixels.is_clear()
                    && l.children.is_empty())
            });
        }
        keep(&mut doc.layers);
        keep(&mut layers);
    }
    for l in layers {
        let top = doc.layers.last().map(|t| t.id);
        doc.insert_above(top, l);
    }
    doc
}

/// A spread's document cut into its two pages: the one read first, then the other.
pub fn halves(doc: &Document, binding: Binding) -> (Document, Document) {
    use craftstudiopaint_engine::canvas::resized;
    // each half the page's own width (measured: a 9921 px spread's halves 4961 px each)
    let half = doc.width.div_ceil(2).max(1);
    let left = resized(doc, half, doc.height, (0, 1));
    let right = resized(doc, half, doc.height, (2, 1));
    match binding {
        Binding::Left => (left, right),
        Binding::Right => (right, left),
    }
}

// ---------------------------------------------------------------- the management file

/// The settings table's columns as a new work writes them (measured), in order.
const PROJECT_COLUMNS: [&str; 87] = [
    "ProjectInternalVersion",
    "ProjectRootCanvasNode",
    "ComicBindPosition",
    "ComicStartPage",
    "ComicBindAndStartPageIndeterminate",
    "ComicShowStyle",
    "ComicWebtoonWrapDirection",
    "ComicCoverExist",
    "ComicStoryStoryName",
    "ComicStoryUseStoryIndex",
    "ComicStoryStoryIndex",
    "ComicStorySubTitle",
    "ComicStoryStoryPosition",
    "ComicStoryAuthorName",
    "ComicStoryAuthorPosition",
    "ComicStoryUsePageNumber",
    "ComicStoryPageNumberStart",
    "ComicStoryPageNumberPosition",
    "ComicStoryNombreStart",
    "ComicStoryNombreFont",
    "ComicStoryNombreFontSize",
    "ComicStoryNombreFontPostScriptName",
    "ComicStoryUseShownNombre",
    "ComicStoryNombrePosition",
    "ComicStoryNombrePrefix",
    "ComicStoryNombreSuffix",
    "ComicStoryUseHiddenNombre",
    "ComicStoryNombreColor",
    "ComicStoryNombreUseEdge",
    "ComicStoryNombreEdgeWidth",
    "ComicStoryNombreEdgeUnit",
    "ComicStoryYPageNombreOffset",
    "ComicStoryYPageNombreOffsetUnit",
    "ComicStoryXPageNombreOffset",
    "ComicStoryXPageNombreOffsetUnit",
    "DefaultPageUnit",
    "DefaultPageWidth",
    "DefaultPageHeight",
    "DefaultPageResolution",
    "DefaultPageChannelBytes",
    "DefaultPageChannelOrder",
    "DefaultPageColorType",
    "DefaultPageBlackChecked",
    "DefaultPageWhiteChecked",
    "DefaultPageToneLine",
    "DefaultPageUsePaper",
    "DefaultPagePaperRed",
    "DefaultPagePaperGreen",
    "DefaultPagePaperBlue",
    "DefaultPageUseTemplate",
    "DefaultPageTemplatePath",
    "DefaultPageTemplatePath2",
    "DefaultPageTemplateName",
    "DefaultPageIsUserTemplate",
    "DefaultPageDoublePage",
    "DefaultPagePresetID",
    "DefaultPageCheckBookBinding",
    "DefaultSrcPageColorProfile",
    "DefaultSimulatePageColorProfile",
    "DefaultPageCelUseTemplate",
    "DefaultPageCelTemplatePath",
    "DefaultPageCelTemplatePath2",
    "DefaultPageCelTemplateName",
    "DefaultPageCelTemplateUUID",
    "DefaultPageCelIsUserTemplate",
    "DefaultPageCropOptionFlag",
    "DefaultPageCropWidth",
    "DefaultPageCropHeight",
    "DefaultPageCropDitch",
    "DefaultPageCropOffsetX",
    "DefaultPageCropOffsetY",
    "DefaultPageCropInnerWidth",
    "DefaultPageCropInnerHeight",
    "DefaultPageCropInnerOffsetX",
    "DefaultPageCropInnerOffsetY",
    "DefaultPageSafeMarginLeft",
    "DefaultPageSafeMarginTop",
    "DefaultPageSafeMarginRight",
    "DefaultPageSafeMarginBottom",
    "DefaultPageCropMergeDitch",
    "DefaultPageUseCropFrame",
    "DefaultPageTemplateUUID",
    "DefaultPageUseDefaultCoverInfo",
    "DefaultPageSettingType",
    "DefaultPageRecordTimeLapse",
    "DefaultPageTimeLapseCodec",
    "MaxCanvasFileIndex",
];

/// The pages table's columns as a new work writes them (measured), after the row's id.
const NODE_COLUMNS: [&str; 12] = [
    "MainId",
    "Type",
    "NextIndex",
    "FirstChildIndex",
    "SelectedIndex",
    "CanvasIndex",
    "PageFlag",
    "Memo",
    "BookBindMemo",
    "BookBindWarning",
    "BookBindWarningDef",
    "LinkPath",
];

/// The column's declared type: names ending as the format's text columns do are TEXT, its real
/// numbers REAL, its colour profiles BLOB, the rest INTEGER (as measured).
fn column_type(name: &str) -> &'static str {
    const TEXT: [&str; 7] = ["Name", "Font", "Prefix", "Suffix", "Path", "Path2", "Title"];
    const REAL: [&str; 21] = [
        "NombreFontSize",
        "NombreEdgeWidth",
        "PageNombreOffset",
        "PageWidth",
        "PageHeight",
        "PageResolution",
        "PageToneLine",
        "CropWidth",
        "CropHeight",
        "CropDitch",
        "CropOffsetX",
        "CropOffsetY",
        "CropInnerWidth",
        "CropInnerHeight",
        "CropInnerOffsetX",
        "CropInnerOffsetY",
        "SafeMarginLeft",
        "SafeMarginTop",
        "SafeMarginRight",
        "SafeMarginBottom",
        "CropMergeDitch",
    ];
    if name.ends_with("ColorProfile") {
        "BLOB"
    } else if name == "ComicStoryNombreFontPostScriptName" {
        "NULL"
    } else if matches!(
        name,
        "ProjectInternalVersion"
            | "ComicStorySubTitle"
            | "DefaultPagePresetID"
            | "DefaultPageCelTemplateUUID"
            | "DefaultPageTemplateUUID"
            | "DefaultPageSettingType"
            | "Memo"
            | "BookBindMemo"
            | "LinkPath"
    ) || TEXT.iter().any(|t| name.ends_with(t))
    {
        "TEXT"
    } else if REAL.iter().any(|t| name.ends_with(t)) {
        "REAL"
    } else {
        "INTEGER"
    }
}

impl Work {
    /// The settings row's value for `column` (measured values of a new work where ours has none).
    fn project_value(&self, column: &str) -> Value {
        let s = &self.setup;
        let int = Value::Int;
        let real = Value::Real;
        let text = |t: &str| Value::Text(t.to_owned());
        if let Some(v) = self.folio.value(column) {
            return v;
        }
        match column {
            "ProjectInternalVersion" => text("1.1.0"),
            "ProjectRootCanvasNode" => int(1),
            "ComicBindPosition" => int(i64::from(self.binding == Binding::Right)),
            "ComicStartPage" => int(i64::from(self.start == Side::Right)),
            "ComicCoverExist" => int(i64::from(self.cover)),
            "ComicShowStyle" => int(i64::from(self.webtoon)),
            "ComicWebtoonWrapDirection" => int(i64::from(!self.wrap_left)),
            "ComicStoryStoryIndex" | "ComicStoryStoryPosition" => int(1),
            "ComicStoryAuthorPosition" => int(2),
            "DefaultPageUnit" => int(2),
            "DefaultPageWidth" => real(s.canvas.0),
            "DefaultPageHeight" => real(s.canvas.1),
            "DefaultPageResolution" => real(f64::from(s.dpi)),
            "DefaultPageChannelBytes" => int(1),
            "DefaultPageChannelOrder" => int(if s.expression == 0 { 33 } else { 17 }),
            "DefaultPageColorType" => int(i64::from(s.expression.min(2))),
            "DefaultPageBlackChecked" | "DefaultPageWhiteChecked" | "DefaultPageUseCropFrame" => int(1),
            "DefaultPageToneLine" => real(60.0),
            "DefaultPageUsePaper" => int(i64::from(s.paper)),
            "DefaultPagePaperRed" | "DefaultPagePaperGreen" | "DefaultPagePaperBlue" => int(4_294_967_295),
            "DefaultSrcPageColorProfile" | "DefaultSimulatePageColorProfile" => Value::Blob(Vec::new()),
            "DefaultPageCropWidth" => real(s.trim.0),
            "DefaultPageCropHeight" => real(s.trim.1),
            "DefaultPageCropDitch" => real(s.bleed),
            "DefaultPageCropInnerWidth" => real(s.inner.0),
            "DefaultPageCropInnerHeight" => real(s.inner.1),
            "DefaultPageSettingType" => text("Comic"),
            "MaxCanvasFileIndex" => int(i64::from(self.max_file)),
            c => match column_type(c) {
                "TEXT" => text(""),
                "REAL" => real(0.0),
                _ => int(0),
            },
        }
    }

    /// The management file: the one read with what the work changed, all else of it as it was; or a
    /// new work's.
    pub fn cmc_bytes(&self) -> Vec<u8> {
        self.cmc().0
    }

    /// [`Work::cmc_bytes`], and whether nothing of the file read is lost in it: else it may not go
    /// over that file.
    pub fn cmc(&self) -> (Vec<u8>, bool) {
        let Some(b) = &self.book else { return (self.new_cmc(), true) };
        match book::written(self, &b.bytes) {
            Some(bytes) => (bytes, b.whole),
            None => (self.new_cmc(), false),
        }
    }

    /// The management file is now `bytes` (as just made by [`Work::cmc`]): what is written next starts
    /// from it.
    pub fn keep_cmc(&mut self, bytes: &[u8]) {
        let Ok(l) = read_cmc(bytes) else { return };
        for (p, n) in self.pages.iter_mut().zip(l.nodes) {
            p.nodes = vec![n];
        }
        self.book = l.book;
    }

    /// Whether something of it isn't in its folder yet.
    pub fn unsaved(&self) -> bool {
        self.unwritten || self.pages.iter().any(|p| p.unwritten)
    }

    /// A new work's management file: the settings row and the pages' list (a root row whose first child
    /// is the first page, each page's next the one after; a spread's flag 1; each names its file
    /// as ".:" and the name). No registry rows (the format opens without them: tested).
    fn new_cmc(&self) -> Vec<u8> {
        let project_cols = PROJECT_COLUMNS;
        let mut sql = String::from("CREATE TABLE Project(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT");
        for c in &project_cols {
            sql.push_str(&format!(", {c} {} DEFAULT NULL", column_type(c)));
        }
        sql.push(')');
        let mut row = vec![Value::Int(1)];
        row.extend(project_cols.iter().map(|c| self.project_value(c)));
        let mut node_sql = String::from("CREATE TABLE CanvasNode(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT");
        for c in NODE_COLUMNS {
            node_sql.push_str(&format!(", {c} {} DEFAULT NULL", column_type(c)));
        }
        node_sql.push(')');
        let n = self.pages.len() as i64;
        let mut nodes = vec![vec![
            Value::Int(1),
            Value::Int(1),
            Value::Int(0),
            Value::Int(0),
            Value::Int(if n > 0 { 2 } else { 0 }),
            Value::Int(if n > 0 { 2 } else { 0 }),
            Value::Int(0),
            Value::Int(0),
            Value::Text(String::new()),
            Value::Text(String::new()),
            Value::Int(0),
            Value::Int(0),
            Value::Null,
        ]];
        for (k, p) in self.pages.iter().enumerate() {
            let id = k as i64 + 2;
            nodes.push(vec![
                Value::Int(id),
                Value::Int(id),
                Value::Int(2),
                Value::Int(if (k as i64) + 1 < n { id + 1 } else { 0 }),
                Value::Int(0),
                Value::Int(0),
                Value::Int(0),
                Value::Int(i64::from(p.spread)),
                Value::Text(String::new()),
                Value::Text(String::new()),
                Value::Int(0),
                Value::Int(1),
                Value::Text(format!(".:{}", p.file)),
            ]);
        }
        let seq = vec![
            vec![Value::Text("Project".into()), Value::Int(1)],
            vec![Value::Text("CanvasNode".into()), Value::Int(n + 1)],
        ];
        let seq_sql = "CREATE TABLE sqlite_sequence(name,seq)";
        let index_sql = "CREATE INDEX 'idxCanvasNode' on CanvasNode(MainId)";
        let seq_cols = [("name", ""), ("seq", "")];
        let tables = vec![
            NewTable { sql: Some(&sql), rowid: Some(0), ..NewTable::new("Project", &[], &[], vec![row]) },
            NewTable { sql: Some(seq_sql), ..NewTable::new("sqlite_sequence", &seq_cols, &[], seq) },
            NewTable {
                sql: Some(&node_sql),
                rowid: Some(0),
                index: Some(("idxCanvasNode", index_sql, 1)),
                ..NewTable::new("CanvasNode", &[], &[], nodes)
            },
        ];
        sqlitewrite::write(&tables)
    }
}

/// What a management file says: the work's settings and its page files in order (each its name
/// and whether it is a spread). The pages' files are read on their own.
#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    pub binding: Binding,
    pub start: Side,
    pub cover: bool,
    pub setup: PageSetup,
    pub folio: Folio,
    pub webtoon: bool,
    pub wrap_left: bool,
    pub max_file: u32,
    pub pages: Vec<(String, bool)>,
    /// Each page's row in the file, and the file itself (what of it isn't read here goes back with
    /// the next one written).
    pub nodes: Vec<i64>,
    pub book: Option<Book>,
}

/// Whether `bytes` are a management file (a database with the settings table and the pages').
pub fn is_cmc(bytes: &[u8]) -> bool {
    sqlite::open(bytes).is_some_and(|db| db.table("Project").is_some() && db.table("CanvasNode").is_some())
}

/// A management file read: its settings and pages (followed from the root's first child along
/// each page's next, each once; a page file's name after the ".:" mark).
pub fn read_cmc(bytes: &[u8]) -> Result<Listing, String> {
    let db = sqlite::open(bytes).ok_or("The management file couldn't be read.")?;
    let project = db.table("Project").ok_or("The management file has no settings.")?;
    let nodes = db.table("CanvasNode").ok_or("The management file has no pages.")?;
    let col = |t: &sqlite::Table, name: &str| t.columns.iter().position(|c| c == name);
    let row = project.rows.first().ok_or("The management file has no settings.")?;
    let get = |name: &str| col(&project, name).and_then(|i| row.get(i));
    let int = |name: &str| get(name).and_then(Value::as_int).unwrap_or(0);
    let real = |name: &str, or: f64| match get(name) {
        Some(Value::Real(r)) if r.is_finite() => *r,
        Some(v) => v.as_int().map_or(or, |i| i as f64),
        None => or,
    };
    let unit = int("DefaultPageUnit");
    // lengths kept in another unit than millimetres turned into them (1 cm, 2 mm, 3 in, 5 pt; px
    // by the resolution)
    let dpi = real("DefaultPageResolution", 600.0).clamp(1.0, 9999.0);
    let to_mm = |v: f64| match unit {
        1 => v * 10.0,
        3 => v * 25.4,
        5 => v * 25.4 / 72.0,
        0 => v * 25.4 / dpi,
        _ => v,
    };
    let d = PageSetup::default();
    let setup = PageSetup {
        canvas: (to_mm(real("DefaultPageWidth", d.canvas.0)), to_mm(real("DefaultPageHeight", d.canvas.1))),
        dpi: dpi.round() as u32,
        trim: (real("DefaultPageCropWidth", d.trim.0), real("DefaultPageCropHeight", d.trim.1)),
        bleed: real("DefaultPageCropDitch", d.bleed),
        inner: (real("DefaultPageCropInnerWidth", d.inner.0), real("DefaultPageCropInnerHeight", d.inner.1)),
        expression: int("DefaultPageColorType").clamp(0, 2) as u8,
        paper: int("DefaultPageUsePaper") != 0,
    };
    let id_col = col(&nodes, "MainId").or_else(|| col(&nodes, "_PW_ID")).unwrap_or(0);
    let node = |id: i64| nodes.rows.iter().find(|r| r.get(id_col).and_then(Value::as_int) == Some(id));
    let field = |r: &Vec<Value>, name: &str| col(&nodes, name).and_then(|i| r.get(i)).cloned().unwrap_or(Value::Null);
    let root_id = int("ProjectRootCanvasNode");
    let root = node(root_id)
        .or_else(|| nodes.rows.iter().find(|r| field(r, "Type").as_int() == Some(0)))
        .ok_or("The management file has no list of pages.")?;
    let mut pages = Vec::new();
    let mut page_nodes = Vec::new();
    let mut seen = BTreeSet::new();
    let mut at = field(root, "FirstChildIndex").as_int().unwrap_or(0);
    while at > 0 && seen.insert(at) {
        let Some(r) = node(at) else { break };
        let link = field(r, "LinkPath");
        let name = link.as_text().unwrap_or_default();
        let name = name.strip_prefix(".:").unwrap_or(name);
        // only a plain name inside the work's folder
        if !name.is_empty() && !name.contains(['/', '\\']) && name != "." && name != ".." {
            pages.push((name.to_owned(), field(r, "PageFlag").as_int().unwrap_or(0) & 1 == 1));
            page_nodes.push(at);
        }
        at = field(r, "NextIndex").as_int().unwrap_or(0);
    }
    if pages.is_empty() {
        return Err("The management file lists no pages.".to_owned());
    }
    Ok(Listing {
        binding: if int("ComicBindPosition") == 1 { Binding::Right } else { Binding::Left },
        start: if int("ComicStartPage") == 1 { Side::Right } else { Side::Left },
        cover: int("ComicCoverExist") == 1,
        setup,
        folio: Folio::read(get),
        // (0 page by page, measured; 1 the strip: GUESS)
        webtoon: int("ComicShowStyle") == 1,
        // (a new work's is 1: GUESS from left to right, 0 the other way)
        wrap_left: get("ComicWebtoonWrapDirection").and_then(Value::as_int) == Some(0),
        max_file: u32::try_from(int("MaxCanvasFileIndex")).unwrap_or(0),
        pages,
        nodes: page_nodes,
        book: Some(Book { bytes: Arc::new(bytes.to_vec()), whole: book::whole(bytes) }),
    })
}

impl Work {
    /// A work from its management file's listing and its pages' files (`files`: each page's
    /// bytes, in the listing's order). The highest file number goes on from the names when the
    /// listing's is lower.
    pub fn from_listing(name: &str, l: Listing, files: Vec<PageFile>) -> Work {
        let mut w = Work {
            name: name.to_owned(),
            binding: l.binding,
            start: l.start,
            cover: l.cover,
            setup: l.setup,
            folio: l.folio,
            webtoon: l.webtoon,
            wrap_left: l.wrap_left,
            pages: Vec::new(),
            max_file: l.max_file,
            folder: None,
            sub: None,
            selected: BTreeSet::new(),
            anchor: None,
            unwritten: false,
            version: 1,
            blanks: [None, None],
            book: l.book,
        };
        for (((file, spread), node), bytes) in l.pages.into_iter().zip(l.nodes).zip(files) {
            if let Some(n) = file.strip_prefix("page").and_then(|s| s.get(..4)).and_then(|s| s.parse::<u32>().ok()) {
                w.max_file = w.max_file.max(n);
            }
            let mut p = Page::new(file, spread, bytes);
            p.unwritten = false;
            p.nodes = vec![node];
            w.pages.push(p);
        }
        w
    }

    /// File `i`'s document (read from its file); the layer chosen in it.
    pub fn document(&self, i: usize) -> Result<(Document, LayerId), String> {
        self.pages.get(i).ok_or("There is no such page.")?.bytes.document()
    }
}

// ---------------------------------------------------------------- exporting

/// Which pages an export takes (measured rows: all, or the body pages from one number to
/// another).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    All,
    Body(u32, u32),
    /// The cover's pages only (a work without a cover has none).
    Cover,
}

/// One picture of a multi-page export: the file it comes from, the half of a spread (none: the
/// file whole) and the page numbers its name carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportItem {
    pub file: usize,
    pub half: Option<Side>,
    pub numbers: (u32, Option<u32>),
}

impl Work {
    /// The pictures an export of `range` makes, in the pages' order: a spread whole (both its
    /// numbers), or cut into its two pages when `split` (measured); only the pages whose numbers
    /// fall in the range.
    pub fn export_items(&self, range: Range, split: bool) -> Vec<ExportItem> {
        let (lo, hi) = match range {
            Range::All => (1, self.count()),
            Range::Body(a, b) => (a.min(b).max(1), a.max(b)),
            Range::Cover => (1, self.count()),
        };
        let inside = |n: u32| {
            let body = self.kind_of(n) == PageKind::Body;
            n >= lo
                && n <= hi
                && matches!((range, body), (Range::All, _) | (Range::Body(..), true) | (Range::Cover, false))
        };
        let mut out = Vec::new();
        for i in 0..self.pages.len() {
            let (a, b) = self.numbers(i);
            match b {
                Some(b) if split => {
                    // the page read first stands on its binding's side
                    let lead = self.binding.leading();
                    if inside(a) {
                        out.push(ExportItem { file: i, half: Some(lead), numbers: (a, None) });
                    }
                    if inside(b) {
                        out.push(ExportItem { file: i, half: Some(lead.other()), numbers: (b, None) });
                    }
                }
                Some(b) if inside(a) || inside(b) => {
                    out.push(ExportItem { file: i, half: None, numbers: (a, Some(b)) })
                }
                None if inside(a) => out.push(ExportItem { file: i, half: None, numbers: (a, None) }),
                _ => {}
            }
        }
        out
    }
}

/// A multi-page export's file name for a picture (measured: the prefix, "_" and the page's
/// number to three places; a spread kept whole both numbers, "_004_005").
pub fn export_name(prefix: &str, numbers: (u32, Option<u32>), extension: &str) -> String {
    format!("{prefix}_{}.{extension}", page_number(numbers))
}

/// A page's number in such a name (a spread's two).
pub fn page_number(numbers: (u32, Option<u32>)) -> String {
    match numbers.1 {
        Some(b) => format!("{:03}_{b:03}", numbers.0),
        None => format!("{:03}", numbers.0),
    }
}

/// The half of a spread's document an export takes (the whole when none).
pub fn export_document(doc: &Document, half: Option<Side>) -> Document {
    match half {
        None => doc.clone(),
        Some(side) => {
            use craftstudiopaint_engine::canvas::resized;
            // each half the page's own width (measured: a 9921 px spread's halves 4961 each)
            let w = doc.width.div_ceil(2);
            let anchor = if side == Side::Left { (0, 1) } else { (2, 1) };
            resized(doc, w, doc.height, anchor)
        }
    }
}

/// A page's document cut to its export range (the export settings' Export range: 1 to the bleed's
/// marks, 2 to the crop marks; else whole), about its middle (the setup's trim centred on the
/// canvas; a spread's trims joined across both pages: GUESS).
pub fn cropped(doc: &Document, setup: &PageSetup, range: u8) -> Document {
    if range == 0 {
        return doc.clone();
    }
    use craftstudiopaint_engine::canvas::resized;
    let pages = if doc.width as f64 > doc.height as f64 * 1.2 && setup.canvas.0 < setup.canvas.1 { 2.0 } else { 1.0 };
    let bleed = if range == 1 { setup.bleed * 2.0 } else { 0.0 };
    let w = mm_to_px(setup.trim.0 * pages + bleed, doc.dpi).min(doc.width);
    let h = mm_to_px(setup.trim.1 + bleed, doc.dpi).min(doc.height);
    resized(doc, w, h, (1, 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> PageSetup {
        PageSetup {
            canvas: (20.0, 30.0),
            dpi: 72,
            trim: (15.0, 25.0),
            bleed: 1.0,
            inner: (10.0, 20.0),
            ..Default::default()
        }
    }

    #[test]
    fn a_single_illustration_becomes_a_one_page_work_of_its_own_size() {
        // a canvas of 2100 x 2970 px at 254 dpi is 210 x 297 mm: no bleed, trim and inner border the canvas
        let doc = Document::expressed(2100, 2970, 254, Expression::Grey);
        let s = PageSetup::of_document(&doc);
        assert_eq!((s.canvas, s.dpi, s.expression, s.bleed), ((210.0, 297.0), 254, 1, 0.0));
        assert_eq!((s.trim, s.inner), (s.canvas, s.canvas));
        assert_eq!(s.pixels(false), (2100, 2970));
        let bytes = crate::clip::write(&doc, doc.layers.last().map_or(0, |l| l.id));
        let w = Work::from_page("Study", s, Binding::Left, Side::Right, PageFile::new(bytes.clone()));
        assert_eq!((w.count(), w.pages[0].file.as_str()), (1, "page0001.clip"));
        assert_eq!(*w.pages[0].bytes.bytes().unwrap(), bytes);
        assert!(w.pages[0].unwritten);
    }

    fn work(count: u32) -> Work {
        Work::new("Comic", small(), Binding::Left, Side::Right, count, false)
    }

    #[test]
    fn a_new_works_pages_are_numbered_files_and_left_binding_from_the_right_pairs_two_and_three() {
        let w = work(4);
        // measured: page0001.clip .. page0004.clip; page 1 alone on its cell's right, 2-3, then 4
        let files: Vec<&str> = w.pages.iter().map(|p| p.file.as_str()).collect();
        assert_eq!(files, ["page0001.clip", "page0002.clip", "page0003.clip", "page0004.clip"]);
        assert_eq!(w.max_file, 4);
        assert_eq!(
            w.cells(),
            vec![
                Cell { first: None, second: Some(0) },
                Cell { first: Some(1), second: Some(2) },
                Cell { first: Some(3), second: None }
            ]
        );
        assert_eq!(w.side_of(1), Side::Right);
        assert_eq!(w.side_of(2), Side::Left);
        // starting from the left, 1-2 and 3-4 share their cells
        let w = Work::new("Comic", small(), Binding::Left, Side::Left, 4, false);
        assert_eq!(w.cells().len(), 2);
        // bound on the right and starting from the left: page 1 alone (its cell's second side)
        let w = Work::new("Comic", small(), Binding::Right, Side::Left, 3, false);
        assert_eq!(w.cells(), vec![Cell { first: None, second: Some(0) }, Cell { first: Some(1), second: Some(2) }]);
    }

    #[test]
    fn new_pages_are_blank_documents_of_the_setups_size_and_kind() {
        let w = work(2);
        let (doc, _) = w.document(0).unwrap();
        // 20 x 30 mm at 72 dpi
        assert_eq!((doc.width, doc.height, doc.dpi), (57, 85, 72));
        assert_eq!(doc.basic.index(), 2);
        assert_eq!(doc.layers.len(), 1);
        assert!(doc.paper.visible);
        // measured sizes: A4 at 600 dpi 4961 x 7016, a spread 9921 wide
        let a4 = PageSetup::default();
        assert_eq!(a4.pixels(false), (4961, 7016));
        assert_eq!(a4.pixels(true), (9921, 7016));
        // every new page has its own picture to show, white paper
        let p = w.pages[0].preview.as_ref().unwrap();
        assert!(p.width > 0 && p.rgba.chunks(4).all(|px| px == [255, 255, 255, 255]), "{:?}", &p.rgba[..8]);
    }

    #[test]
    fn spreads_from_new_take_every_pair_and_count_as_two_numbers() {
        let w = Work::new("Comic", small(), Binding::Left, Side::Right, 8, true);
        // 1 alone, 2-3, 4-5, 6-7 spreads, 8 alone
        let spreads: Vec<bool> = w.pages.iter().map(|p| p.spread).collect();
        assert_eq!(spreads, [false, true, true, true, false]);
        assert_eq!(w.count(), 8);
        assert_eq!(w.numbers(1), (2, Some(3)));
        assert_eq!(w.file_of(5), Some((2, true)));
        assert_eq!(w.tab_name(2), "Comic 4/8");
        assert!(w.aligned());
        // 40 mm at 72 dpi: the spread's own pixels, one short of two pages' (measured: 9921 for 4961)
        let (doc, _) = w.document(1).unwrap();
        assert_eq!(doc.width, 113);
    }

    #[test]
    fn add_page_puts_one_after_the_chosen_and_two_before_a_spread() {
        let mut w = work(4);
        w.add_pages(Some(3), 1, false);
        assert_eq!(w.count(), 5);
        assert_eq!(w.pages[4].file, "page0005.clip");
        // measured: page 1 chosen with a spread after it: two pages added, the spread moved on
        let mut w = Work::new("Comic", small(), Binding::Left, Side::Right, 4, true);
        assert!(w.pages[1].spread);
        let made = w.add_pages(Some(0), 1, false);
        assert_eq!(made.len(), 2);
        assert_eq!(w.numbers(3), (4, Some(5)));
        assert!(w.aligned());
        let files: Vec<&str> = w.pages.iter().map(|p| p.file.as_str()).collect();
        assert_eq!(files[1..3], ["page0004.clip", "page0005.clip"]);
    }

    #[test]
    fn delete_takes_the_chosen_pages_unless_a_spread_would_start_on_the_wrong_side() {
        let mut w = work(4);
        w.press(3, false, false);
        assert_eq!(w.delete_selected().unwrap(), vec!["page0004.clip".to_owned()]);
        assert_eq!(w.count(), 3);
        let mut w = Work::new("Comic", small(), Binding::Left, Side::Right, 4, true);
        // taking page 1 would leave the spread 2-3 starting on the right
        w.press(0, false, false);
        assert_eq!(w.delete_selected(), Err(Refused::SpreadSplit));
        assert_eq!(w.count(), 4);
        // every page can't go
        let mut w = work(1);
        w.press(0, false, false);
        assert_eq!(w.delete_selected(), Err(Refused::Nothing));
    }

    #[test]
    fn presses_choose_one_add_with_ctrl_and_run_with_shift() {
        let mut w = work(6);
        w.press(1, false, false);
        w.press(3, true, false);
        assert_eq!(w.selected.iter().copied().collect::<Vec<_>>(), [1, 3]);
        w.press(3, true, false);
        assert_eq!(w.selected.iter().copied().collect::<Vec<_>>(), [1]);
        w.press(1, false, false);
        w.press(4, false, true);
        assert_eq!(w.selected.iter().copied().collect::<Vec<_>>(), [1, 2, 3, 4]);
    }

    #[test]
    fn duplicate_and_move_keep_spreads_on_their_side() {
        let mut w = work(3);
        w.press(1, false, false);
        let made = w.duplicate_selected().unwrap();
        assert_eq!(made, vec![2]);
        assert_eq!(w.pages[2].file, "page0004.clip");
        assert!(w.pages[2].bytes.same(&w.pages[1].bytes));
        // moving page 1 to the end
        let mut w = work(4);
        w.press(0, false, false);
        w.move_selected(4).unwrap();
        assert_eq!(w.pages[3].file, "page0001.clip");
        assert_eq!(w.selected.iter().copied().collect::<Vec<_>>(), [3]);
        // a move that would put a spread on the wrong side is refused, nothing moved
        let mut w = Work::new("Comic", small(), Binding::Left, Side::Right, 4, true);
        w.press(0, false, false);
        assert_eq!(w.move_selected(3), Err(Refused::SpreadSplit));
        assert_eq!(w.pages[0].file, "page0001.clip");
    }

    #[test]
    fn combining_makes_one_spread_file_and_splitting_gives_the_pages_back() {
        let mut w = work(4);
        let (a, _) = w.document(1).unwrap();
        let (b, _) = w.document(2).unwrap();
        w.combine(1, &a, &b, false).unwrap();
        // measured: the second page's file is the spread's, the first's gone
        assert_eq!(w.pages.len(), 3);
        assert_eq!(w.pages[1].file, "page0003.clip");
        assert!(w.pages[1].spread);
        let (doc, _) = w.document(1).unwrap();
        assert_eq!((doc.width, doc.height), (113, 85));
        // the first page and the last can't combine: their cells hold one page each
        assert_eq!(w.combine(0, &a, &b, false), Err(Refused::Nothing));
        w.split(1, &doc).unwrap();
        assert_eq!(w.pages.len(), 4);
        assert!(!w.pages[1].spread && !w.pages[2].spread);
        assert_eq!(w.document(2).unwrap().0.width, 57);
    }

    #[test]
    fn combined_pages_stand_on_their_sides_with_the_seconds_layers_above() {
        use craftstudiopaint_engine::colour::Rgba;
        let mut a = Document::new(10, 10, 72);
        let mut b = Document::new(10, 10, 72);
        let la = a.layers.last().unwrap().id;
        let lb = b.layers.last().unwrap().id;
        a.layer_mut(la).unwrap().pixels.set_pixel(1, 1, Rgba::from_rgb_hex(0xFF0000).premultiplied_bytes());
        b.layer_mut(lb).unwrap().pixels.set_pixel(1, 1, Rgba::from_rgb_hex(0x0000FF).premultiplied_bytes());
        let d = combined(&a, &b, Binding::Left, true, 20);
        assert_eq!((d.width, d.height), (20, 10));
        let pic = crate::files::flattened(&d);
        assert_eq!(pic.pixel(1, 1), [255, 0, 0, 255]);
        assert_eq!(pic.pixel(11, 1), [0, 0, 255, 255]);
        // bound on the right the page read first is on the right
        let d = combined(&a, &b, Binding::Right, true, 20);
        let pic = crate::files::flattened(&d);
        assert_eq!(pic.pixel(11, 1), [255, 0, 0, 255]);
        let (first, second) = halves(&d, Binding::Right);
        assert_eq!(crate::files::flattened(&first).pixel(1, 1), [255, 0, 0, 255]);
        assert_eq!(crate::files::flattened(&second).pixel(1, 1), [0, 0, 255, 255]);
    }

    #[test]
    fn the_management_file_lists_the_pages_in_order_as_measured_and_reads_back() {
        let mut w = Work::new("Comic", small(), Binding::Left, Side::Right, 4, true);
        w.max_file = 9;
        let bytes = w.cmc_bytes();
        assert!(is_cmc(&bytes));
        let db = sqlite::open(&bytes).unwrap();
        let p = db.table("Project").unwrap();
        let at = |n: &str| p.columns.iter().position(|c| c == n).unwrap();
        let row = &p.rows[0];
        assert_eq!(row[at("ProjectInternalVersion")], Value::Text("1.1.0".into()));
        assert_eq!(row[at("ComicBindPosition")], Value::Int(0));
        assert_eq!(row[at("ComicStartPage")], Value::Int(1));
        assert_eq!(row[at("DefaultPageWidth")], Value::Real(20.0));
        assert_eq!(row[at("DefaultPageCropDitch")], Value::Real(1.0));
        assert_eq!(row[at("DefaultPageColorType")], Value::Int(2));
        assert_eq!(row[at("DefaultPageSettingType")], Value::Text("Comic".into()));
        assert_eq!(row[at("MaxCanvasFileIndex")], Value::Int(9));
        // the columns as measured: the row's id and 87 more, of the measured types
        assert_eq!(p.columns.len(), 88);
        let mut kinds = std::collections::HashMap::new();
        for c in PROJECT_COLUMNS {
            *kinds.entry(column_type(c)).or_insert(0) += 1;
        }
        assert_eq!(kinds.get("INTEGER"), Some(&45));
        assert_eq!(kinds.get("REAL"), Some(&22));
        assert_eq!(kinds.get("TEXT"), Some(&17));
        assert_eq!(kinds.get("BLOB"), Some(&2));
        assert_eq!(kinds.get("NULL"), Some(&1));
        let n = db.table("CanvasNode").unwrap();
        assert_eq!(n.columns.len(), 13);
        // the root, then the pages chained by their next
        assert_eq!(n.rows[0][4], Value::Int(2));
        assert_eq!(n.rows[1][12], Value::Text(".:page0001.clip".into()));
        assert_eq!(n.rows[1][3], Value::Int(3));
        assert_eq!(n.rows[2][7], Value::Int(1));
        assert_eq!(n.rows.last().unwrap()[3], Value::Int(0));
        let l = read_cmc(&bytes).unwrap();
        assert_eq!(l.binding, Binding::Left);
        assert_eq!(l.start, Side::Right);
        assert_eq!(l.setup, small());
        assert_eq!(l.max_file, 9);
        let names: Vec<(String, bool)> = w.pages.iter().map(|p| (p.file.clone(), p.spread)).collect();
        assert_eq!(l.pages, names);
        let files = w.pages.iter().map(|p| p.bytes.clone()).collect();
        let back = Work::from_listing("Comic", l, files);
        assert_eq!(back.count(), 4);
        assert!(!back.unwritten && back.pages.iter().all(|p| !p.unwritten));
    }

    #[test]
    fn a_management_file_as_the_format_writes_it_is_read_from_its_list() {
        // the measured file's shape, its rows out of order and with a later column set
        let sql = "CREATE TABLE Project(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, ProjectRootCanvasNode INTEGER, ComicBindPosition INTEGER, ComicStartPage INTEGER, DefaultPageUnit INTEGER, DefaultPageWidth REAL, DefaultPageHeight REAL, DefaultPageResolution REAL, DefaultPageColorType INTEGER, DefaultPageUsePaper INTEGER, MaxCanvasFileIndex INTEGER)";
        let nsql = "CREATE TABLE CanvasNode(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, MainId INTEGER, Type INTEGER, NextIndex INTEGER, FirstChildIndex INTEGER, PageFlag INTEGER, LinkPath TEXT, LinkWidth REAL)";
        let project = vec![vec![
            Value::Int(1),
            Value::Int(1),
            Value::Int(1),
            Value::Int(0),
            Value::Int(2),
            Value::Real(210.0),
            Value::Real(297.0),
            Value::Real(600.0),
            Value::Int(0),
            Value::Int(1),
            Value::Int(6),
        ]];
        let node = |id: i64, ty: i64, next: i64, first: i64, flag: i64, link: Option<&str>| {
            vec![
                Value::Int(id),
                Value::Int(id),
                Value::Int(ty),
                Value::Int(next),
                Value::Int(first),
                Value::Int(flag),
                link.map_or(Value::Null, |l| Value::Text(l.into())),
                Value::Real(210.0),
            ]
        };
        let nodes = vec![
            node(1, 0, 0, 5, 0, None),
            node(2, 2, 0, 0, 0, Some(".:page0002.clip")),
            node(4, 2, 2, 0, 1, Some(".:page0003.clip")),
            node(5, 2, 4, 0, 0, Some(".:page0001.clip")),
        ];
        let bytes = sqlitewrite::write(&[
            NewTable { sql: Some(sql), rowid: Some(0), ..NewTable::new("Project", &[], &[], project) },
            NewTable { sql: Some(nsql), rowid: Some(0), ..NewTable::new("CanvasNode", &[], &[], nodes) },
        ]);
        let l = read_cmc(&bytes).unwrap();
        assert_eq!(l.binding, Binding::Right);
        assert_eq!(l.start, Side::Left);
        assert_eq!(l.setup.expression, 0);
        assert_eq!(l.setup.canvas, (210.0, 297.0));
        let names: Vec<&str> = l.pages.iter().map(|p| p.0.as_str()).collect();
        assert_eq!(names, ["page0001.clip", "page0003.clip", "page0002.clip"]);
        assert!(l.pages[1].1);
        // a loop in the list ends; a name outside the folder is left out
        assert!(read_cmc(b"not a database").is_err());
    }

    #[test]
    fn exports_name_pages_by_number_and_split_spreads_or_keep_them_whole() {
        // as measured
        assert_eq!(export_name("Comic 20261217", (1, None), "png"), "Comic 20261217_001.png");
        assert_eq!(export_name("Comic 20261217", (4, Some(5)), "png"), "Comic 20261217_004_005.png");
        let w = Work::new("Comic", small(), Binding::Left, Side::Left, 4, true);
        let whole = w.export_items(Range::All, false);
        assert_eq!(whole.len(), 2);
        assert_eq!(whole[1].numbers, (3, Some(4)));
        let split = w.export_items(Range::All, true);
        assert_eq!(split.len(), 4);
        assert_eq!(split[2], ExportItem { file: 1, half: Some(Side::Left), numbers: (3, None) });
        assert_eq!(split[3].half, Some(Side::Right));
        let some = w.export_items(Range::Body(2, 3), true);
        assert_eq!(some.iter().map(|x| x.numbers.0).collect::<Vec<_>>(), [2, 3]);
        let (doc, _) = w.document(1).unwrap();
        let half = export_document(&doc, Some(Side::Right));
        assert_eq!(half.width, 57);
    }

    #[test]
    fn a_sample_work_is_written_when_asked() {
        // (a check by hand: with CRAFT_STORY_SAMPLE set to a folder, a work of four pages is
        // written there, a red block on page 1, to be opened elsewhere)
        let Some(dir) = std::env::var_os("CRAFT_STORY_SAMPLE") else { return };
        let setup = PageSetup { dpi: 150, expression: 0, ..PageSetup::default() };
        let mut w = Work::new("Sample work", setup, Binding::Left, Side::Right, 4, true);
        let (mut doc, chosen) = w.document(0).unwrap();
        let layer = doc.layers.last().unwrap().id;
        for y in 300..700 {
            for x in 300..700 {
                doc.layer_mut(layer).unwrap().pixels.set_pixel(x, y, [255, 0, 0, 255]);
            }
        }
        w.set_page(0, PageFile::new(crate::clip::write(&doc, chosen)));
        let folder = std::path::Path::new(&dir).join("Sample work");
        std::fs::create_dir_all(&folder).unwrap();
        for p in &w.pages {
            std::fs::write(folder.join(&p.file), &*p.bytes.bytes().unwrap()).unwrap();
        }
        std::fs::write(folder.join("Sample work.cmc"), w.cmc_bytes()).unwrap();
    }

    #[test]
    fn export_ranges_crop_to_the_bleed_or_the_trim() {
        // an A4 page at 72 dpi: the B5 trim 182 x 257 mm, 5 mm of bleed
        let s = PageSetup { dpi: 72, ..PageSetup::default() };
        let doc = Document::new(mm_to_px(210.0, 72), mm_to_px(297.0, 72), 72);
        assert_eq!(cropped(&doc, &s, 0).width, doc.width);
        let b = cropped(&doc, &s, 1);
        assert_eq!((b.width, b.height), (mm_to_px(192.0, 72), mm_to_px(267.0, 72)));
        let t = cropped(&doc, &s, 2);
        assert_eq!((t.width, t.height), (mm_to_px(182.0, 72), mm_to_px(257.0, 72)));
        // a spread's trims side by side
        let spread = Document::new(mm_to_px(420.0, 72), mm_to_px(297.0, 72), 72);
        assert_eq!(cropped(&spread, &s, 2).width, mm_to_px(364.0, 72));
    }

    #[test]
    fn sorting_file_names_follows_the_pages_order() {
        let mut w = work(4);
        w.press(0, false, false);
        w.move_selected(4).unwrap();
        let gone = w.sort_file_names();
        let files: Vec<&str> = w.pages.iter().map(|p| p.file.as_str()).collect();
        assert_eq!(files, ["page0001.clip", "page0002.clip", "page0003.clip", "page0004.clip"]);
        assert!(gone.is_empty());
        let mut w = Work::new("Comic", small(), Binding::Left, Side::Right, 4, true);
        let gone = w.sort_file_names();
        assert_eq!(w.pages[1].file, "page0002-page0003.clip");
        assert_eq!(w.pages[2].file, "page0004.clip");
        assert_eq!(gone, vec!["page0002.clip".to_owned(), "page0003.clip".to_owned()]);
    }

    fn covered(count: u32, binding: Binding, spreads: bool) -> Work {
        Work::new_covered("Book", small(), binding, count, spreads)
    }

    #[test]
    fn a_work_with_a_cover_counts_even_and_the_cover_stands_alone_on_the_side_the_binding_does_not_lead_from() {
        let w = covered(5, Binding::Left, false);
        assert_eq!((w.count(), w.cover, w.start), (6, true, Side::Right));
        assert_eq!(covered(1, Binding::Left, false).count(), MOST_COVER_PAGES);
        let r = covered(6, Binding::Right, false);
        assert_eq!(r.start, Side::Left);
        // page 1 alone, then 2-3 and 4-5, the back alone
        let cells = w.cells();
        assert_eq!(cells[0], Cell { first: None, second: Some(0) });
        assert_eq!(cells[1], Cell { first: Some(1), second: Some(2) });
        assert_eq!(cells.last().copied(), Some(Cell { first: Some(5), second: None }));
        let kinds: Vec<PageKind> = (1..=6).map(|n| w.kind_of(n)).collect();
        assert_eq!(
            kinds,
            [
                PageKind::Cover,
                PageKind::InsideCover,
                PageKind::Body,
                PageKind::Body,
                PageKind::InsideBack,
                PageKind::Back
            ]
        );
        assert_eq!(work(6).kind_of(1), PageKind::Body);
    }

    #[test]
    fn the_cover_pages_never_join_a_spread() {
        for binding in [Binding::Left, Binding::Right] {
            let w = covered(8, binding, true);
            assert!(w.aligned());
            for i in [0, 1] {
                assert!(!w.pages[i].spread, "{binding:?} {i}");
            }
            let n = w.pages.len();
            assert!(!w.pages[n - 1].spread && !w.pages[n - 2].spread, "{binding:?}");
            assert!(w.pages.iter().any(|p| p.spread));
        }
    }

    #[test]
    fn adding_and_duplicating_keep_a_covered_work_even_and_deleting_cannot_make_it_odd() {
        let mut w = covered(6, Binding::Left, false);
        // one page asked: two come (the manual)
        let made = w.add_pages(Some(2), 1, false);
        assert_eq!((made.len(), w.count()), (2, 8));
        w.press(3, false, false);
        let made = w.duplicate_selected().unwrap();
        assert_eq!((made.len(), w.count()), (2, 10));
        w.press(3, false, false);
        assert_eq!(w.delete_selected(), Err(Refused::Uneven));
        assert_eq!(w.count(), 10);
        w.press(3, false, false);
        w.press(4, true, false);
        assert!(w.delete_selected().is_ok());
        assert_eq!(w.count(), 8);
        // a page imported: a blank one with it
        w.insert_page(Some(2), w.pages[0].bytes.clone());
        assert_eq!(w.count() % 2, 0);
        // not below four
        let mut small_one = covered(4, Binding::Left, false);
        small_one.press(2, false, false);
        small_one.press(3, true, false);
        assert_eq!(small_one.delete_selected(), Err(Refused::Uneven));
        // a work without a cover adds one page as before
        let mut plain = work(4);
        assert_eq!(plain.add_pages(Some(0), 1, false).len(), 1);
    }

    #[test]
    fn the_cover_is_turned_on_round_the_pages_or_over_the_first_and_last_two_and_off_again() {
        let mut w = work(6);
        w.set_cover(true, false).unwrap();
        assert_eq!((w.count(), w.cover, w.start), (10, true, Side::Right));
        w.set_cover(false, false).unwrap();
        assert!(!w.cover && w.count() == 10);
        let mut v = work(6);
        v.set_cover(true, true).unwrap();
        assert_eq!((v.count(), v.cover), (6, true));
        // an odd count or too few pages: refused, nothing changed
        let mut odd = work(5);
        assert_eq!(odd.set_cover(true, false), Err(Refused::Uneven));
        assert!(!odd.cover && odd.count() == 5);
        let mut few = work(2);
        assert_eq!(few.set_cover(true, true), Err(Refused::Uneven));
    }

    #[test]
    fn the_management_file_keeps_the_cover_and_a_work_read_from_it_has_it() {
        let w = covered(6, Binding::Left, false);
        let bytes = w.cmc_bytes();
        let db = sqlite::open(&bytes).unwrap();
        let p = db.table("Project").unwrap();
        let at = p.columns.iter().position(|c| c == "ComicCoverExist").unwrap();
        assert_eq!(p.rows[0][at], Value::Int(1));
        assert!(read_cmc(&bytes).unwrap().cover);
        assert!(!read_cmc(&work(4).cmc_bytes()).unwrap().cover);
    }

    #[test]
    fn exporting_only_the_cover_takes_its_four_pages_and_the_body_range_leaves_them_out() {
        let w = covered(8, Binding::Left, false);
        let nums = |r: Range| -> Vec<u32> { w.export_items(r, false).iter().map(|i| i.numbers.0).collect() };
        assert_eq!(nums(Range::Cover), [1, 2, 7, 8]);
        assert_eq!(nums(Range::Body(1, 8)), [3, 4, 5, 6]);
        assert_eq!(nums(Range::All).len(), 8);
        assert!(work(4).export_items(Range::Cover, false).is_empty());
    }
}
