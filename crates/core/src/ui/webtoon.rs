//! A work's pages as a strip in the interface: the page manager's Webtoon view, and the Export
//! webtoon dialog with the files it writes.
//!
//! Facts: the dialog's rows, their places and sizes (read), the View and reading direction lines.
//! GUESSES: the strip's columns in the page manager, the dialog's first values, that page numbers
//! stay out of a strip, and that several files go into a folder of their own.

use std::sync::{Arc, PoisonError};

use super::draw::{Align, Out, R};
use super::hits::{Action, FieldId};
use super::icons::Icon;
use super::layout::TEXT;
use super::story::{
    After, FolderJob, Job, PM_GAP, PM_MARGIN, PM_SIDE, Placed, StoryAction, StoryDialog, TabKind, check, field_box,
    frame, label, list_box, ok_cancel, radio,
};
use super::story_save::Then;
use super::theme::Theme;
use super::{Dialog, FileKind, Ui, UiRequest};
use crate::editor::Editor;
use crate::story::Work;
use crate::story::webtoon::{self, FORMATS, Part, Plan, Settings, file_name};
use craftstudiopaint_engine::document::MAX_SIDE;
use craftstudiopaint_engine::raster::Raster;

// ---------------------------------------------------------------- the page manager's strip

/// The room left of a page for its number, units (GUESS).
const NUMBER_W: f32 = 30.0;

/// The page manager's Webtoon view (GUESS): the pages one under the other with no gap, each as wide
/// as the others, a new column begun where the next wouldn't fit under the last, the columns
/// running the reading direction's way and on in rows below.
pub(super) fn lay_strip(work: &Work, area: R, zoom: f32, scroll: f32, column: bool) -> (Vec<(R, Vec<Placed>)>, f32) {
    let (cw, ch) = work.setup.canvas;
    let aspect = if ch > 0.0 { (cw / ch) as f32 } else { 0.7 };
    let pw = (zoom * aspect.clamp(0.05, 20.0)).max(1.0);
    let col_w = NUMBER_W + pw + PM_SIDE;
    let tall = area.h - 2.0 * PM_MARGIN;
    let cols =
        if column { 1 } else { (((area.w - 2.0 * PM_MARGIN + PM_GAP) / (col_w + PM_GAP)).floor() as usize).max(1) };
    // (with room for one alone it isn't broken off: the pages run on to the last)
    let column = column || cols == 1;
    let (mut col, mut y, mut row_top, mut row_h) = (0, 0.0f32, 0.0f32, 0.0f32);
    let mut out = Vec::new();
    for (i, p) in work.pages.iter().enumerate() {
        let own = p.preview.as_ref().filter(|v| v.width > 0).map(|v| v.height as f32 / v.width as f32);
        let h = (pw * own.unwrap_or(1.0 / aspect)).max(1.0);
        if !column && y > 0.0 && y + h > tall {
            (col, y) = (col + 1, 0.0);
            if col == cols {
                row_top += row_h + PM_GAP;
                (col, row_h) = (0, 0.0);
            }
        }
        let across = col as f32 * (col_w + PM_GAP);
        let x = if work.wrap_left { area.right() - PM_MARGIN - col_w - across } else { area.x + PM_MARGIN + across };
        let cell = R::new(x, area.y + PM_MARGIN + row_top + y - scroll, col_w, h);
        let page = R::new(x + NUMBER_W, cell.y, pw, h);
        let (a, b) = work.numbers(i);
        let mut numbers = vec![(a, R::new(x, cell.y, NUMBER_W, 18.0))];
        numbers.extend(b.map(|b| (b, R::new(x, cell.y + 18.0, NUMBER_W, 18.0))));
        out.push((cell, vec![Placed { file: i, page, numbers, ground: cell }]));
        y += h;
        row_h = row_h.max(y);
    }
    (out, 2.0 * PM_MARGIN + row_top + row_h)
}

/// The line between each two pages of a strip that follow each other, one of the screen's pixels
/// tall and on a whole one (`density` pixels a unit) at every zoom.
pub(super) fn joins(cells: &[(R, Vec<Placed>)], density: f32) -> Vec<R> {
    let d = density.max(1e-3);
    let pages: Vec<R> = cells.iter().flat_map(|(_, p)| p.iter().map(|p| p.page)).collect();
    let next = pages.iter().zip(pages.iter().skip(1));
    let joined = next.filter(|(a, b)| a.x == b.x && (b.y - a.bottom()).abs() < 0.5);
    joined.map(|(_, b)| R::new(b.x, (b.y * d).round() / d, b.w, 1.0 / d)).collect()
}

/// The zoom that fits a strip across `width`.
pub(super) fn fitted(work: &Work, width: f32) -> f32 {
    let (cw, ch) = work.setup.canvas;
    let aspect = if ch > 0.0 { (cw / ch) as f32 } else { 0.7 };
    (width - 2.0 * PM_MARGIN - NUMBER_W - PM_SIDE) / aspect.max(0.05)
}

// ---------------------------------------------------------------- the dialog

/// Its size, units (read: 530 x 560 under its title bar).
pub const SIZE: (f32, f32) = (530.0, 560.0 + TITLE);
const TITLE: f32 = 24.0;

pub const FORMAT_LIST: u8 = 150;

/// Its boxes (`FieldId::Adjust`).
pub const QUALITY: u8 = 30;
pub const SCALE: u8 = 31;
pub const WIDTH: u8 = 32;
pub const START: u8 = 33;
pub const END: u8 = 34;
pub const HEIGHT: u8 = 35;

/// Its radio buttons and ticks (`StoryAction::WebtoonTick`).
pub const T_SCALE: u8 = 0;
pub const T_WIDTH: u8 = 1;
pub const T_ALL: u8 = 2;
pub const T_SOME: u8 = 3;
pub const T_APART: u8 = 4;
pub const T_STRIP: u8 = 5;
pub const T_DIVIDE: u8 = 6;
pub const T_ICC: u8 = 7;

/// The Export webtoon dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct WebtoonExport {
    pub work: u64,
    pub name: String,
    /// Export to's folder (the system's address for it, and how it reads).
    pub folder: Option<(String, String)>,
    /// OK pressed before a folder was chosen: it goes on once one is.
    pub waiting: bool,
    pub settings: Settings,
    /// Each page file's size in pixels, in order (a spread's none).
    pub pages: Vec<Option<(u32, u32)>>,
}

fn format_name(kind: FileKind) -> &'static str {
    super::batch::BATCH_FORMATS.iter().find(|(k, _)| *k == kind).map_or("", |f| f.1)
}

impl WebtoonExport {
    pub fn plan(&self) -> Result<Plan, webtoon::Cant> {
        webtoon::plan(&self.settings, &self.pages)
    }

    pub fn field_text(&self, id: FieldId) -> Option<String> {
        let s = &self.settings;
        Some(match id {
            FieldId::DialogName => self.name.clone(),
            FieldId::Adjust(QUALITY) => s.quality.to_string(),
            FieldId::Adjust(SCALE) => format!("{:.0}", s.scale),
            FieldId::Adjust(WIDTH) => s.width.to_string(),
            FieldId::Adjust(START) => s.start.to_string(),
            FieldId::Adjust(END) => s.end.to_string(),
            FieldId::Adjust(HEIGHT) => s.height.to_string(),
            _ => return None,
        })
    }

    pub fn set_field(&mut self, id: FieldId, text: &str) -> bool {
        if id == FieldId::DialogName {
            let clean: String = text.chars().filter(|c| !c.is_control()).take(200).collect();
            self.name = clean.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
            return true;
        }
        if self.field_text(id).is_none() {
            return false;
        }
        let Some(v) = crate::numbers::number(text) else { return true };
        let within = |lo: u32, hi: u32| (v.round() as i64).clamp(i64::from(lo), i64::from(hi)) as u32;
        let pages = (self.pages.len() as u32).max(1);
        let s = &mut self.settings;
        match id {
            FieldId::Adjust(QUALITY) => s.quality = within(1, 100) as u8,
            FieldId::Adjust(SCALE) => s.scale = f64::from(within(1, 1000)),
            FieldId::Adjust(WIDTH) => s.width = within(1, MAX_SIDE),
            FieldId::Adjust(START) => s.start = within(1, pages),
            FieldId::Adjust(END) => s.end = within(1, pages),
            _ => s.height = within(1, MAX_SIDE),
        }
        true
    }

    pub fn choices(&self, list: u8) -> Option<(Vec<String>, Option<usize>)> {
        (list == FORMAT_LIST).then(|| {
            let names = FORMATS.iter().map(|k| format_name(*k).to_owned()).collect();
            (names, FORMATS.iter().position(|k| *k == self.settings.kind))
        })
    }

    pub fn choose(&mut self, list: u8, i: usize) -> bool {
        if list == FORMAT_LIST
            && let Some(k) = FORMATS.get(i)
        {
            self.settings.kind = *k;
        }
        list == FORMAT_LIST
    }

    pub fn tick(&mut self, k: u8) {
        let s = &mut self.settings;
        match k {
            T_SCALE | T_WIDTH => s.by_width = k == T_WIDTH,
            T_ALL | T_SOME => s.some = k == T_SOME,
            T_APART | T_STRIP => s.strip = k == T_STRIP,
            T_DIVIDE => s.divide = !s.divide,
            T_ICC => s.icc = !s.icc,
            _ => {}
        }
    }

    pub(super) fn draw(&self, out: &mut Out, r: R, th: &Theme, typing: Option<FieldId>) {
        frame(out, r, "Export webtoon", th);
        let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x, r.y + TITLE + y, w, h);
        let words = |out: &mut Out, x: f32, y: f32, w: f32, h: f32, text: &str, live: bool| {
            let ink = if live { th.text } else { th.text_disabled };
            out.text(at(x, y, w, h), text.to_owned(), TEXT, ink, Align::Left);
        };
        // a number's box with its pop-up slider's button (not built: greyed)
        let number = |out: &mut Out, x: f32, y: f32, k: u8, live: bool| {
            let id = FieldId::Adjust(k);
            let shown = self.field_text(id).unwrap_or_default();
            let w = if matches!(k, SCALE | WIDTH) {
                60.0
            } else if k == START || k == END {
                40.0
            } else {
                45.0
            };
            field_box(out, at(x, y, w, 25.0), shown, live.then_some(id), typing, th);
            out.icon(at(x + w, y, 25.0, 25.0), Icon::ChevronRight, 12.0, th.icon_disabled);
        };
        let head = |out: &mut Out, y: f32, text: &str| {
            let b = at(10.0, y, 400.0, 16.0);
            out.text(b, text.to_owned(), TEXT, th.text, Align::Left);
            let x = b.x + super::build::text_width(text, TEXT) + 6.0;
            out.hline(x, b.right(), b.y + 8.0, th.separator);
        };
        let act = |k: u8| Some(StoryAction::WebtoonTick(k));
        let dot = |out: &mut Out, y: f32, on: bool, text: &str, k: u8| {
            radio(out, r.x + 38.0, r.y + TITLE + y + 8.0, on, text, act(k), th);
        };
        let s = &self.settings;
        words(out, 10.0, 19.0, 200.0, 16.0, "Export to:", true);
        let to = self.folder.as_ref().map_or_else(String::new, |f| f.1.clone());
        field_box(out, at(10.0, 35.0, 370.0, 25.0), to, None, typing, th);
        let browse = Some(Action::Story(StoryAction::SaveTo));
        super::adjust::button(out, at(385.0, 35.0, 25.0, 25.0), "...", browse, false, th);
        words(out, 10.0, 75.0, 90.0, 20.0, "File format:", true);
        list_box(out, at(100.0, 70.0, 170.0, 25.0), format_name(s.kind), Some(FORMAT_LIST), th);
        let lossy = s.kind != FileKind::Png;
        label(out, at(280.0, 70.0, 55.0, 25.0), "Quality:", lossy, th);
        number(out, 340.0, 70.0, QUALITY, lossy);
        words(out, 10.0, 105.0, 80.0, 25.0, "File name:", true);
        field_box(out, at(100.0, 105.0, 170.0, 25.0), self.name.clone(), Some(FieldId::DialogName), typing, th);
        check(out, at(30.0, 140.0, 16.0, 16.0), s.icc, "Embed ICC profile", act(T_ICC), th);
        words(out, 30.0, 160.0, 145.0, 25.0, "ICC profile to embed:", s.icc);
        words(out, 180.0, 160.0, 250.0, 25.0, "sRGB IEC61966-2.1", s.icc);
        head(out, 190.0, "Output size");
        dot(out, 220.0, !s.by_width, "Scale ratio from original data", T_SCALE);
        number(out, 220.0, 215.0, SCALE, !s.by_width);
        words(out, 310.0, 215.0, 20.0, 25.0, "%", !s.by_width);
        dot(out, 250.0, s.by_width, "Specify width", T_WIDTH);
        number(out, 220.0, 245.0, WIDTH, s.by_width);
        words(out, 310.0, 245.0, 20.0, 25.0, "px", s.by_width);
        head(out, 280.0, "Page range");
        dot(out, 310.0, !s.some, "All pages", T_ALL);
        dot(out, 340.0, s.some, "Specify pages", T_SOME);
        label(out, at(160.0, 335.0, 70.0, 25.0), "Start page:", s.some, th);
        number(out, 240.0, 335.0, START, s.some);
        label(out, at(160.0, 365.0, 70.0, 25.0), "End page:", s.some, th);
        number(out, 240.0, 365.0, END, s.some);
        head(out, 400.0, "File export settings");
        dot(out, 430.0, !s.strip, "Export pages separately", T_APART);
        dot(out, 460.0, s.strip, "Export as one continuous page", T_STRIP);
        check(out, at(30.0, 490.0, 16.0, 16.0), s.divide, "Divide vertically", act(T_DIVIDE), th);
        number(out, 240.0, 485.0, HEIGHT, s.divide);
        words(out, 315.0, 485.0, 20.0, 25.0, "px", s.divide);
        let or_none = |v: Option<String>| v.unwrap_or_else(|| "-".to_owned());
        let files = or_none(self.plan().ok().map(|p| p.files.len().to_string()));
        let height = or_none(webtoon::total(s, &self.pages).ok().map(|h| h.to_string()));
        words(out, 120.0, 525.0, 75.0, 16.0, "No. of files:", true);
        words(out, 195.0, 525.0, 50.0, 16.0, &files, true);
        words(out, 270.0, 525.0, 75.0, 16.0, "Total height:", true);
        words(out, 345.0, 525.0, 55.0, 16.0, &height, true);
        words(out, 400.0, 525.0, 20.0, 16.0, "px", true);
        ok_cancel(out, at(440.0, 10.0, 80.0, 25.0), at(440.0, 40.0, 80.0, 25.0), th);
    }
}

// ---------------------------------------------------------------- the export

/// The page picture made last in an export under way: the next file mostly begins in it.
pub type LastPage = Option<(u64, usize, (u32, u32), Arc<Raster>)>;

impl Ui {
    /// File › Export webtoon: the dialog over the shown work.
    pub(super) fn ask_webtoon(&mut self, e: &Editor) {
        let Some(id) = self.story.shown_work() else { return };
        let pages = self.strip_pages(e, id);
        let Some(w) = self.story.work(id) else { return };
        let width = pages.iter().flatten().next().map_or(1, |p| p.0);
        let d = WebtoonExport {
            work: id,
            name: w.work.name.clone(),
            folder: self.batch_folder.clone(),
            waiting: false,
            settings: Settings::new(pages.len() as u32, width),
            pages,
        };
        self.dialog = Some(Dialog::Story(Box::new(StoryDialog::Webtoon(d))));
    }

    /// Each page file of work `id`'s size in pixels as it stands (a spread's none).
    fn strip_pages(&self, e: &Editor, id: u64) -> Vec<Option<(u32, u32)>> {
        let Some(w) = self.story.work(id) else { return Vec::new() };
        let size = |p: &crate::story::Page| {
            if p.spread {
                return None;
            }
            // (an open page as it stands)
            let kind = TabKind::Page { work: id, file: p.file.clone() };
            let open = if self.story.shown == kind {
                Some(e.document())
            } else {
                self.tabs.iter().find(|t| t.kind == kind).and_then(|t| t.editor.as_ref()).map(|e| e.document())
            };
            open.map(|d| (d.width, d.height)).or_else(|| crate::clip::canvas_size(&p.bytes))
        };
        w.work.pages.iter().map(size).collect()
    }

    /// The dialog's OK: the folder first when none is chosen; then what can't be done said over the
    /// dialog, else the files, once a file already there may be replaced.
    pub(super) fn webtoon_ok(&mut self, e: &Editor, mut d: WebtoonExport) {
        let Some((folder, shown)) = d.folder.clone() else {
            d.waiting = true;
            self.dialog = Some(Dialog::Story(Box::new(StoryDialog::Webtoon(d))));
            self.ask_folder();
            return;
        };
        d.pages = self.strip_pages(e, d.work);
        let plan = if d.name.trim().is_empty() {
            Err("The files need a name.".to_owned())
        } else {
            d.plan().map_err(webtoon::Cant::words)
        };
        match plan {
            Err(why) => {
                self.dialog = Some(Dialog::Story(Box::new(StoryDialog::Webtoon(d))));
                self.tell_over(why);
            }
            Ok(plan) => {
                self.batch_folder = Some((folder.clone(), shown));
                let name = file_name(&d.name, 0, plan.files.len(), d.settings.kind);
                self.story.strip = Some(d);
                self.requests.push(UiRequest::ReadInFolder { folder, name });
            }
        }
    }

    /// The answer whether the first file is there already ([`Ui::read_in_folder`]): asked about, or
    /// the export goes on. True when it was asked for here.
    pub(super) fn strip_answer(&mut self, e: &Editor, name: &str, there: bool) -> bool {
        let Some(d) = &self.story.strip else { return false };
        let Ok(plan) = d.plan() else { return false };
        if file_name(&d.name, 0, plan.files.len(), d.settings.kind) != name {
            return false;
        }
        if there {
            let why = if plan.files.len() > 1 {
                "Files of that name are in the folder already. Replace them?"
            } else {
                "A file of that name is in the folder already. Replace it?"
            };
            self.dialog = Some(Dialog::WorkAsk { why: why.to_owned(), then: Then::Strip });
            self.bump();
        } else {
            self.write_strip(e);
        }
        true
    }

    /// The export's files asked to be written.
    pub(super) fn write_strip(&mut self, e: &Editor) {
        let Some(d) = self.story.strip.take() else { return };
        let Some((folder, _)) = d.folder.clone() else { return };
        // (the pages as they are now: one may have changed while it was asked)
        let pages = self.strip_pages(e, d.work);
        let plan = match webtoon::plan(&d.settings, &pages) {
            Ok(p) => p,
            Err(why) => return self.tell(why.words()),
        };
        self.story.strip_page = Arc::default();
        let settings = Arc::new(d.settings);
        let count = plan.files.len();
        for (k, parts) in plan.files.into_iter().enumerate() {
            let name = file_name(&d.name, k, count, settings.kind);
            let after = if k + 1 == count { After::BatchDone } else { After::Nothing };
            let job = Job::Strip { work: d.work, settings: settings.clone(), parts };
            self.push_job(FolderJob::new(folder.clone(), name, job, after));
        }
        self.bump();
    }

    /// What makes one file's bytes, all it needs taken.
    pub(super) fn strip_making(
        &self,
        e: &Editor,
        work: u64,
        s: Arc<Settings>,
        parts: Vec<Part>,
    ) -> Result<super::Making, String> {
        let unread = "The page couldn't be read.";
        let mut sources = std::collections::BTreeMap::new();
        for p in &parts {
            if let std::collections::btree_map::Entry::Vacant(v) = sources.entry(p.page) {
                v.insert(self.page_source(e, work, p.page).ok_or(unread)?);
            }
        }
        let dpi = self.story.work(work).map_or(72, |w| w.work.setup.dpi);
        let kept = self.story.strip_page.clone();
        Ok(Box::new(move || {
            let mut last = kept.lock().unwrap_or_else(PoisonError::into_inner).take();
            let picture = webtoon::picture(&parts, |p| {
                if let Some((w, page, size, r)) = &last
                    && (*w, *page, *size) == (work, p.page, p.size)
                {
                    return Ok(r.clone());
                }
                let doc = sources.get(&p.page).and_then(super::story::PageSource::document).ok_or(unread)?;
                let r = Arc::new(crate::files::export_picture(&doc, &s.options(p.size)));
                last = Some((work, p.page, p.size, r.clone()));
                Ok(r)
            })?;
            *kept.lock().unwrap_or_else(PoisonError::into_inner) = last;
            crate::files::picture_bytes(picture, dpi, s.kind, &s.options((1, 1)))
        }))
    }
}
