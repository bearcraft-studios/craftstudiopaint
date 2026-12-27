//! Works of many pages in the interface: New's comic page (a work of pages in a folder of its
//! own), the page manager (a tab of the work's pages by spread, or a strip beside an open page),
//! the Story menu's page commands, the pages opened in tabs and saved into the work's folder, and
//! File › Export multiple pages over the pages (Batch export's page range, one PDF of them all).
//! Writing them: `story_save`.
//! Facts and GUESSES: `measurements/story.md`.

use std::collections::HashMap;
use std::sync::Arc;

use super::batch::CompExport;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, ScrollId};
use super::icons::Icon;
use super::layout::TEXT;
use super::outside::Seen;
use super::story_save::{Placing, Then};
use super::theme::Theme;
use super::{Dialog, FileKind, Ui, UiRequest, folio, webtoon};
use crate::clip::losses::{self, Loss};
use crate::editor::Editor;
use crate::pagefile::PageFile;
use crate::story::{self, Binding, PageSetup, Range, Side, Work};
use craftstudiopaint_engine::document::{Document, LayerId};

/// A page manager's picture of a page: this plus the work's number (16 bits up) and the file's
/// place.
pub const PAGE_THUMB: u64 = 1 << 44;

/// What a document tab shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TabKind {
    /// A document of its own.
    #[default]
    Document,
    /// A page of an open work: the work and the page's file.
    Page { work: u64, file: String },
    /// An open work's page manager.
    Manager { work: u64 },
}

/// Where the page manager stands while a page is open (Story › Page Manager Layout; measured:
/// Left ticked; Tab keeps it a tab of its own).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ManagerLayout {
    Tab,
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

impl ManagerLayout {
    pub const ALL: [ManagerLayout; 5] =
        [ManagerLayout::Tab, ManagerLayout::Left, ManagerLayout::Right, ManagerLayout::Top, ManagerLayout::Bottom];
    pub const NAMES: [&'static str; 5] = ["Tab", "Left", "Right", "Top(U)", "Bottom"];
}

/// The Story menu's page commands and the page manager's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoryAction {
    OpenPage,
    OpenPageTab,
    First,
    Previous,
    Next,
    Last,
    Specific,
    Add,
    AddAdvanced,
    Duplicate,
    Delete,
    Combine,
    Split,
    ProjectSettings,
    /// Change page settings: with no work open it leads to the story folder dialog (a work's own
    /// page settings are not built).
    PageSettings,
    SortNames,
    /// Import Page(s): files picked become pages after the chosen one.
    Import,
    PageManager,
    Layout(u8),
    AutoScroll,
    /// Page Reordering: by Ctrl + drag (else by drag).
    Reorder(bool),
    /// The page manager's zoom out (false) or in.
    Zoom(bool),
    /// The page manager's Fit to Navigator.
    Fit,
    /// New's project kinds (their place in the strip).
    Kind(u8),
    /// New's comic page: Save to's folder button, Combine into two-page spreads, the binding and
    /// the first page's side.
    SaveTo,
    Spreads,
    /// New's and the project's Cover page check.
    CoverPage,
    Bind(bool),
    StartRight(bool),
    /// Batch export's page range (0 all, 2 the body pages) and Split spread pages.
    BatchRange(u8),
    BatchSplit,
    /// Its Export layer comps, and Include layer comp in file names.
    BatchComps,
    BatchCompNames,
    /// Apply layer comps..., and its dialog's Selected pages (else All pages).
    ApplyComps,
    ApplySelected(bool),
    /// Combine Pages' Delete empty layers.
    DropEmpty,
    /// View › Crop marks/Inner border.
    CropMarks,
    /// View › Story Information.
    Information,
    /// A tick of the page numbers' rows (`folio`).
    FolioTick(u8),
    /// View: Webtoon (else page by page), and its reading direction (from right to left).
    View(bool),
    WebtoonWay(bool),
    /// File › Export webtoon, and its dialog's buttons and ticks (`webtoon`).
    ExportWebtoon,
    WebtoonTick(u8),
}

/// An open work.
#[derive(Clone, Debug)]
pub struct OpenWork {
    pub id: u64,
    pub work: Work,
    /// Each of its files as last read or written here, by name.
    pub(super) seen: HashMap<String, Seen>,
    /// Files of pages taken out, to be removed once all else is written.
    pub(super) gone: Vec<String>,
    /// The page manager's pages' height, units.
    pub zoom: f32,
    /// Fit to Navigator on: the cells fitted to the manager's width.
    pub fit: bool,
}

/// What a file written into a folder holds.
#[derive(Clone, Debug)]
pub enum Job {
    /// This file of the work's.
    Bytes(PageFile),
    /// A page's export (`range`: the export settings' Export range).
    Export { work: u64, item: PageItem, kind: FileKind, options: Box<crate::files::ExportOptions>, range: u8 },
    /// A single document with this layer comp applied, exported.
    Picture { document: Arc<Document>, comp: String, kind: FileKind, options: Box<crate::files::ExportOptions> },
    /// One file of the work's pages as a strip.
    Strip { work: u64, settings: Arc<story::webtoon::Settings>, parts: Vec<story::webtoon::Part> },
    /// One PDF of the work's pages.
    Pdf { work: u64, items: Vec<PageItem>, options: Box<crate::files::ExportOptions>, range: u8 },
}

/// A page to export, and the layer comp applied to it first.
#[derive(Clone, Debug, PartialEq)]
pub struct PageItem {
    pub item: story::ExportItem,
    pub comp: Option<String>,
}

/// What waits on a file written.
#[derive(Clone, Debug, PartialEq)]
pub enum After {
    Nothing,
    /// A page saved: its tab clean at this count of edits, and what it was saved without.
    PageSaved {
        work: u64,
        file: String,
        edits: u64,
        lost: Vec<Loss>,
    },
    /// The last of a batch: says so.
    BatchDone,
}

/// A file to write into a folder (`name` may lead with the work's own folder).
#[derive(Clone, Debug)]
pub struct FolderJob {
    pub folder: String,
    pub name: String,
    pub job: Job,
    pub after: After,
    /// The work whose file it is (none for an export).
    pub work: Option<u64>,
    /// The app has its bytes and is writing them.
    pub(super) taken: bool,
    /// It waits for an answer about the file that is there (`outside`).
    pub(super) held: bool,
    /// It goes over whatever is there (answered so).
    pub(super) sure: bool,
}

impl FolderJob {
    pub(super) fn new(folder: String, name: String, job: Job, after: After) -> FolderJob {
        FolderJob { folder, name, job, after, work: None, taken: false, held: false, sure: false }
    }
}

/// A work being read: its folder, its name, its listing and the pages' files as they arrive.
#[derive(Clone, Debug)]
pub struct Reading {
    pub name: String,
    pub folder: String,
    pub listing: Option<story::Listing>,
    pub files: Vec<Option<PageFile>>,
    /// Each file read, as it was.
    pub(super) seen: HashMap<String, Seen>,
}

/// Batch export over a work's pages: which, and whether spreads are cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BatchPages {
    pub work: u64,
    pub range: Range,
    pub split: bool,
}

/// The interface's works.
#[derive(Clone, Debug)]
pub struct StoryState {
    pub works: Vec<OpenWork>,
    next_id: u64,
    /// What the shown tab is.
    pub shown: TabKind,
    pub layout: ManagerLayout,
    pub auto_scroll: bool,
    /// Page Reordering: Ctrl + drag (measured: Drag ticked).
    pub reorder_ctrl: bool,
    pub jobs: Vec<FolderJob>,
    pub reading: Option<Reading>,
    /// The page being read to be opened: its work and file.
    asked: Option<(u64, String)>,
    /// The last press on a page: its work, file and time (a second soon after opens it).
    last_press: Option<(u64, usize, f64)>,
    /// A page dragged in the manager: the file pressed and where the pointer is.
    pub page_drag: Option<(usize, (f32, f32))>,
    /// Batch export of a work under way, and the layer comps of one.
    pub batch: Option<BatchPages>,
    pub(super) batch_comps: CompExport,
    /// The pages a layer comp wasn't applied to, by their files, and why.
    pub(super) comp_left: Vec<(String, String)>,
    /// Batch export's Split spread pages (measured: ticked at first, kept).
    pub split: bool,
    /// The export settings' Export range for a work's pages (0 all, 1 to the bleed, 2 to the trim;
    /// kept: ours).
    pub range: u8,
    /// A folder is being asked for to open a work in (its management file's name).
    pub open_in: Option<String>,
    /// A work being put into a folder it isn't in yet.
    pub(super) placing: Option<Placing>,
    /// View › Crop marks/Inner border: a page's marks shown over its canvas (measured: shown on a
    /// new work's pages; ticked at first and kept for the session: GUESS).
    pub marks: bool,
    /// View › Story Information: a page's number outside its bleed shown (GUESS: ticked at first,
    /// kept for the session).
    pub information: bool,
    /// An export of a strip asking whether its files are there already, and the page made last in
    /// one under way.
    pub(super) strip: Option<webtoon::WebtoonExport>,
    pub(super) strip_page: Arc<std::sync::Mutex<webtoon::LastPage>>,
}

impl Default for StoryState {
    fn default() -> StoryState {
        StoryState {
            works: Vec::new(),
            next_id: 1,
            shown: TabKind::Document,
            layout: ManagerLayout::default(),
            auto_scroll: true,
            reorder_ctrl: false,
            jobs: Vec::new(),
            reading: None,
            asked: None,
            last_press: None,
            page_drag: None,
            batch: None,
            batch_comps: CompExport::default(),
            comp_left: Vec::new(),
            split: true,
            range: 0,
            open_in: None,
            placing: None,
            marks: true,
            information: true,
            strip: None,
            strip_page: Arc::default(),
        }
    }
}

impl StoryState {
    pub fn work(&self, id: u64) -> Option<&OpenWork> {
        self.works.iter().find(|w| w.id == id)
    }

    pub fn work_mut(&mut self, id: u64) -> Option<&mut OpenWork> {
        self.works.iter_mut().find(|w| w.id == id)
    }

    /// The work the shown tab belongs to (its manager or one of its pages).
    pub fn shown_work(&self) -> Option<u64> {
        match &self.shown {
            TabKind::Page { work, .. } | TabKind::Manager { work } => Some(*work),
            TabKind::Document => None,
        }
    }

    /// A work opened, its files as `seen`: its number.
    /// The place among work `id`'s pages of the one being read to be opened.
    fn page_asked(&self, id: u64) -> Option<usize> {
        let (_, file) = self.asked.as_ref().filter(|(w, _)| *w == id)?;
        self.work(id)?.work.pages.iter().position(|p| p.file == *file)
    }

    /// Whether page `file` of work `id` is still the one to open (another was asked for since).
    pub(crate) fn still_asked(&self, id: u64, file: &str) -> bool {
        self.asked.as_ref().is_some_and(|(w, f)| *w == id && f == file)
    }

    pub(super) fn add(&mut self, work: Work, seen: HashMap<String, Seen>) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.works.push(OpenWork { id, work, seen, gone: Vec::new(), zoom: PM_PAGE_H, fit: false });
        id
    }
}

// ---------------------------------------------------------------- the page manager's look

/// Measured at 150 % (units are 1.5 px): the background, the cells, their lines, the chosen
/// page's ground and the numbers.
pub const PM_BACK: u32 = 0x2D2D2D;
pub const PM_CELL: u32 = 0x3F3F3F;
pub const PM_LINE: u32 = 0x222222;
pub const PM_SHADOW: u32 = 0x262626;
pub const PM_CHOSEN: u32 = 0x606A80;
pub const PM_NUMBER: u32 = 0xDADADA;
/// The open page's ground's rim (GUESS: a lighter line, its colour ours).
pub const PM_OPEN_RIM: u32 = 0xA9AFBB;

/// The page manager's colours, in the order above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManagerLook {
    pub back: u32,
    pub cell: u32,
    pub line: u32,
    pub shadow: u32,
    pub chosen: u32,
    pub number: u32,
    pub open_rim: u32,
}

/// Those in `th` (the light interface's not measured there, GUESS: its canvas window's ground, its
/// lists' and its chosen rows').
pub fn manager_look(th: &Theme) -> ManagerLook {
    ManagerLook {
        back: th.pick(PM_BACK, th.surround),
        cell: th.pick(PM_CELL, th.list),
        line: th.pick(PM_LINE, th.divider),
        shadow: th.pick(PM_SHADOW, 0xB2B2B2),
        chosen: th.pick(PM_CHOSEN, th.chosen_row),
        number: th.pick(PM_NUMBER, th.text),
        open_rim: th.pick(PM_OPEN_RIM, 0x6E8FB2),
    }
}

/// The first cell's distance from the area's corner, the gap between cells, a page's distance
/// from its cell's side, the gap between a spread's pages, its distance from the cell's top and
/// the room under it for its number (measured: 8, 17, 14, 15, 29 and 30 px).
pub const PM_MARGIN: f32 = 8.0 / 1.5;
pub const PM_GAP: f32 = 17.0 / 1.5;
pub const PM_SIDE: f32 = 14.0 / 1.5;
pub const PM_BETWEEN: f32 = 15.0 / 1.5;
pub const PM_TOP: f32 = 29.0 / 1.5;
pub const PM_FOOT: f32 = 30.0 / 1.5;
/// A page's height at first (measured: an A4 page 124 px tall).
pub const PM_PAGE_H: f32 = 124.0 / 1.5;
/// The chosen page's ground: beyond the page on either side, and in from the cell's top and foot
/// (measured: 5 and 4 px).
pub const PM_CHOSEN_SIDE: f32 = 5.0 / 1.5;
pub const PM_CHOSEN_IN: f32 = 4.0 / 1.5;
/// The manager's foot bar (measured: 28 px).
pub const PM_BAR: f32 = 28.0 / 1.5;
/// The strip beside an open page (measured: about 263 px across with Left; Top and Bottom one row
/// of cells: GUESS).
pub const PM_STRIP: f32 = 263.0 / 1.5;
/// The zoom's limits (measured: the first and last stops).
pub const PM_ZOOM: (f32, f32) = (54.0 / 1.5, 736.0 / 1.5);

/// A page laid out in the manager: its file, its picture's place, and its numbers' boxes.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub file: usize,
    pub page: R,
    pub numbers: Vec<(u32, R)>,
    /// The chosen ground's box.
    pub ground: R,
}

/// The manager's cells in `area` (units) for `work` at page height `zoom`, scrolled down `scroll`:
/// each cell's box and its pages; and how tall they all are.
pub fn lay_out(work: &Work, area: R, zoom: f32, scroll: f32, column: bool) -> (Vec<(R, Vec<Placed>)>, f32) {
    if work.webtoon {
        return webtoon::lay_strip(work, area, zoom, scroll, column);
    }
    let (cw, ch) = work.setup.canvas;
    let aspect = if ch > 0.0 { (cw / ch) as f32 } else { 0.7 };
    let ph = zoom;
    // (measured: an A4 page 88 px across beside its 124: the width on whole pixels at 150 %)
    let pw = ((ph * aspect.clamp(0.05, 20.0) * 1.5).round() / 1.5).max(1.0 / 1.5);
    let cell_w = 2.0 * PM_SIDE + 2.0 * pw + PM_BETWEEN;
    let cell_h = PM_TOP + ph + PM_FOOT;
    let room = area.w - 2.0 * PM_MARGIN;
    let per_row = if column { 1 } else { (((room + PM_GAP) / (cell_w + PM_GAP)).floor() as usize).max(1) };
    let cells = work.cells();
    let rows = cells.len().div_ceil(per_row).max(1);
    let lead = work.binding.leading();
    let mut out = Vec::new();
    for (k, c) in cells.iter().enumerate() {
        let (row, col) = (k / per_row, k % per_row);
        // bound on the right the cells run from the area's right edge leftwards (measured: the
        // first cell 8 px in from the right, the spread's first page on its right half)
        let x = if work.binding == Binding::Right && !column {
            area.right() - PM_MARGIN - cell_w - col as f32 * (cell_w + PM_GAP)
        } else {
            area.x + PM_MARGIN + col as f32 * (cell_w + PM_GAP)
        };
        let y = area.y + PM_MARGIN + row as f32 * (cell_h + PM_GAP) - scroll;
        let cell = R::new(x, y, cell_w, cell_h);
        let half = |side: Side| {
            let left = side == Side::Left;
            R::new(if left { x + PM_SIDE } else { x + PM_SIDE + pw + PM_BETWEEN }, y + PM_TOP, pw, ph)
        };
        let ground = |page: R| {
            R::new(
                page.x - PM_CHOSEN_SIDE,
                y + PM_CHOSEN_IN,
                page.w + 2.0 * PM_CHOSEN_SIDE,
                cell_h - 2.0 * PM_CHOSEN_IN,
            )
        };
        let number_box = |page: R| R::new(page.x, page.bottom(), page.w, PM_FOOT);
        let mut pages = Vec::new();
        match (c.first, c.second) {
            (Some(i), None) if work.pages.get(i).is_some_and(|p| p.spread) => {
                // a spread file: one picture across both halves, a number under each
                let page = R::new(x + PM_SIDE, y + PM_TOP, 2.0 * pw + PM_BETWEEN, ph);
                let (a, b) = work.numbers(i);
                let (l, r) = (half(Side::Left), half(Side::Right));
                let (first, second) = if lead == Side::Left { (l, r) } else { (r, l) };
                let mut numbers = vec![(a, number_box(first))];
                if let Some(b) = b {
                    numbers.push((b, number_box(second)));
                }
                pages.push(Placed { file: i, page, numbers, ground: ground(page) });
            }
            (first, second) => {
                for (slot, side) in [(first, lead), (second, lead.other())] {
                    if let Some(i) = slot {
                        let page = half(side);
                        pages.push(Placed {
                            file: i,
                            page,
                            numbers: vec![(work.number(i), number_box(page))],
                            ground: ground(page),
                        });
                    }
                }
            }
        }
        out.push((cell, pages));
    }
    let height = PM_MARGIN * 2.0 + rows as f32 * cell_h + rows.saturating_sub(1) as f32 * PM_GAP;
    (out, height)
}

/// The zoom that fits the cells across `width` (Fit to Navigator), one to a row at most.
pub fn fitted_zoom(work: &Work, width: f32) -> f32 {
    if work.webtoon {
        return webtoon::fitted(work, width).clamp(PM_ZOOM.0, PM_ZOOM.1);
    }
    let (cw, ch) = work.setup.canvas;
    let aspect = if ch > 0.0 { (cw / ch) as f32 } else { 0.7 };
    let room = width - 2.0 * PM_MARGIN - 2.0 * PM_SIDE - PM_BETWEEN;
    (room / (2.0 * aspect.max(0.05))).clamp(PM_ZOOM.0, PM_ZOOM.1)
}

/// The page manager's zoom stops, a page's height in px at 150 % (measured with - and +: 54, the
/// first 124, then 250, 331, 500, 623, 736; the larger ones read from the pages' white, within a
/// few px).
pub const PM_STOPS: [f32; 7] = [54.0, 124.0, 250.0, 331.0, 500.0, 623.0, 736.0];

/// The page manager's next zoom stop in (`up`) or out from `zoom` (a page's height, units); the
/// last stays.
pub fn zoom_step(zoom: f32, up: bool) -> f32 {
    let stops = PM_STOPS.map(|v| v / 1.5);
    let next = if up {
        stops.iter().copied().find(|z| *z > zoom + 1e-3).or(stops.last().copied())
    } else {
        stops.iter().rev().copied().find(|z| *z < zoom - 1e-3).or(stops.first().copied())
    };
    next.unwrap_or(zoom)
}

/// The page manager drawn in `area` (its foot bar inside it when `bar`): the cells, the pages'
/// pictures (`pictures`: each file's image id and version), the chosen pages' ground, the open
/// page's rim, the numbers, and the drop mark of a page being dragged; `density` pixels a unit.
#[allow(clippy::too_many_arguments)]
pub fn draw_manager(
    out: &mut Out,
    w: &OpenWork,
    area: R,
    scroll: f32,
    column: bool,
    open: Option<usize>,
    pictures: &[(u64, u64)],
    drag: Option<(usize, (f32, f32))>,
    bar: bool,
    density: f32,
    th: &Theme,
) -> f32 {
    let look = manager_look(th);
    let (foot, view) = if bar { area.split_bottom(PM_BAR) } else { (R::new(area.x, area.bottom(), area.w, 0.0), area) };
    out.rect(view, look.back);
    out.hit(view, Hit::Scroll(ScrollId::Pages));
    out.hit(view, Hit::PageArea);
    let (cells, height) = lay_out(&w.work, view, w.zoom, scroll, column);
    out.clip(view);
    let px = 1.0 / 1.5;
    for (cell, pages) in &cells {
        if cell.bottom() < view.y || cell.y > view.bottom() {
            continue;
        }
        // its line along the top and left, its shadow under and to the right (a strip's join)
        if !w.work.webtoon {
            out.rect(R::new(cell.x - px, cell.y - px, cell.w + px, px), look.line);
            out.rect(R::new(cell.x - px, cell.y, px, cell.h), look.line);
            out.rect(R::new(cell.right(), cell.y + 2.0 * px, 4.0 * px, cell.h), look.shadow);
            out.rect(R::new(cell.x + 2.0 * px, cell.bottom(), cell.w, 4.0 * px), look.shadow);
        }
        out.rect(*cell, look.cell);
        for p in pages {
            if w.work.selected.contains(&p.file) {
                out.rect(p.ground, look.chosen);
                if open == Some(p.file) {
                    out.outline(p.ground, look.open_rim, px, 0.0);
                }
            }
            // (a strip's pages have theirs once all are drawn: the next page covered some)
            if !w.work.webtoon {
                out.rect(R::new(p.page.x - px, p.page.y - px, p.page.w + 2.0 * px, p.page.h + 2.0 * px), look.line);
            }
            out.rect(p.page, 0xFFFFFF);
            if let Some((id, version)) = pictures.get(p.file) {
                out.image(p.page, *id, *version);
            }
            // its crop marks and inner border over its picture, a pixel wide (measured: drawn on
            // each page; the file's own preview is the page alone)
            // (a strip's pages without them: GUESS)
            if let Some(page) = w.work.pages.get(p.file).filter(|_| !w.work.webtoon) {
                let (pw, ph) = w.work.setup.pixels(page.spread);
                let (sx, sy) = (p.page.w / pw.max(1) as f32, p.page.h / ph.max(1) as f32);
                out.clip(p.page);
                for ((x0, y0), (x1, y1), c) in page_marks(&w.work.setup, pw, ph) {
                    out.line(p.page.x + x0 * sx, p.page.y + y0 * sy, p.page.x + x1 * sx, p.page.y + y1 * sy, c, px);
                }
                out.unclip();
            }
            for (n, b) in &p.numbers {
                out.text(*b, n.to_string(), TEXT, look.number, Align::Centre);
            }
            out.hit(p.ground, Hit::Page(p.file.min(u16::MAX as usize) as u16));
        }
    }
    if w.work.webtoon {
        for line in webtoon::joins(&cells, density) {
            out.rect(line, look.line);
        }
    }
    // where a dragged page would land: a line before the cell under the pointer (ours)
    if let Some((_, (x, y))) = drag
        && let Some((cell, _)) = cells.iter().find(|(c, _)| c.contains(x, y))
    {
        let line = if w.work.webtoon {
            R::new(cell.x, cell.y - px, cell.w, 2.0 * px)
        } else {
            R::new(cell.x - PM_GAP / 2.0 - px, cell.y, 2.0 * px, cell.h)
        };
        out.rect(line, 0xD03030);
    }
    out.unclip();
    if bar {
        out.rect(foot, th.pick(0x434343, th.header));
        out.hit(foot, Hit::Block);
        let left = R::new(foot.x, foot.y, (foot.w).min(300.0 / 1.5), foot.h);
        out.rect(left, th.bar);
        let b = |x: f32| R::new(foot.x + x / 1.5 - 9.0, foot.y + (foot.h - 18.0) / 2.0, 18.0, 18.0);
        // (measured at 150 %: the wedge from 452 to 551 px, -, + at 578 and 620, Fit to Navigator at 665, 3D
        // Preview for Binding at 712; the wedge ours as the canvas's)
        let wedge = R::new(foot.x + 6.0 / 1.5, foot.y + 6.0 / 1.5, 99.0 / 1.5, foot.h - 12.0 / 1.5);
        out.rect(wedge, th.pick(0x222222, th.track));
        let k = ((w.zoom - PM_ZOOM.0) / (PM_ZOOM.1 - PM_ZOOM.0)).clamp(0.0, 1.0);
        out.rect(
            R::new(wedge.x + k * (wedge.w - 4.0 * px), wedge.y - 2.0 * px, 4.0 * px, wedge.h + 4.0 * px),
            th.pick(0x8A8A8A, 0x6B6B6B),
        );
        for (x, icon, action, live) in [
            (578.0 - 440.0 + 6.0, Icon::ZoomOut, Some(StoryAction::Zoom(false)), true),
            (620.0 - 440.0 + 6.0, Icon::ZoomIn, Some(StoryAction::Zoom(true)), true),
            (665.0 - 440.0 + 6.0, Icon::FitNavigator, Some(StoryAction::Fit), true),
            (712.0 - 440.0 + 6.0, Icon::ImageList, None, false),
        ] {
            let r = b(x);
            if action == Some(StoryAction::Fit) && w.fit {
                out.rect(r.inset(-2.0), th.chosen);
            }
            out.icon(r, icon, 14.0, if live { th.icon } else { th.icon_disabled });
            if let Some(a) = action {
                out.hit(r, Hit::Act(Action::Story(a)));
            }
        }
    }
    height
}

// ---------------------------------------------------------------- New's comic page and the story dialogs

/// New's trim sizes (ours: the common page sizes, GUESS; measured: B5 Size 182 x 257 mm first),
/// in millimetres.
pub const TRIM_SIZES: [(&str, f64, f64); 5] = [
    ("A4 Size", 210.0, 297.0),
    ("A5 Size", 148.0, 210.0),
    ("B4 Size", 257.0, 364.0),
    ("B5 Size", 182.0, 257.0),
    ("B6 Size", 128.0, 182.0),
];
/// The bleed widths offered (the manual: 5 mm or 3 mm).
pub const BLEEDS: [f64; 2] = [5.0, 3.0];
/// The resolutions offered (the manual: monochrome 600 or 1200 dpi, colour or grey 350 or 600).
pub fn resolutions(expression: usize) -> [u32; 2] {
    if expression == 2 { [600, 1200] } else { [350, 600] }
}
/// Number of pages' list (ours: GUESS).
pub const PAGE_COUNTS: [u32; 9] = [1, 2, 4, 8, 12, 16, 24, 32, 48];
/// The most pages a work starts with (ours: GUESS).
pub const MOST_PAGES: u32 = 999;

/// The canvas round a trim size and its inner border (GUESS: the measured B5's margins kept, the
/// canvas 28 x 40 mm bigger, the inner border 33 x 38 mm smaller).
pub fn setup_for(trim: (f64, f64), bleed: f64, dpi: u32, expression: usize) -> PageSetup {
    PageSetup {
        canvas: (trim.0 + 28.0, trim.1 + 40.0),
        dpi,
        trim,
        bleed,
        inner: ((trim.0 - 33.0).max(1.0), (trim.1 - 38.0).max(1.0)),
        expression: expression.min(2) as u8,
        paper: true,
    }
}

/// New's comic page's body: its rows' height and its view's (measured: the rows from 269 to 1300
/// px, the view 967 px tall), units.
pub const NEW_BODY: (f32, f32) = (1031.0 / 1.5, 967.0 / 1.5);

/// How much a dialog of New's comic page (or Change project settings, `project`) `h` units tall lacks
/// of its own height.
fn new_low(project: bool, h: f32) -> f32 {
    (if project { NEW_TALL[1] } else { NEW_TALL[0] } - h).max(0.0)
}

/// Their heights (measured), units.
const NEW_TALL: [f32; 2] = [1297.0 / 1.5, 1264.0 / 1.5];

/// The body's height and as much of it as shows in a dialog `h` units tall.
pub(crate) fn new_body(project: bool, h: f32) -> (f32, f32) {
    (NEW_BODY.0, (NEW_BODY.1 - new_low(project, h)).max(0.0))
}

pub const SIZE_LIST: u8 = 140;
pub const BLEED_LIST: u8 = 141;
pub const DPI_LIST: u8 = 142;
pub const EXPRESSION_LIST: u8 = 143;
pub const PAGES_LIST: u8 = 144;
/// Apply layer comps' list.
pub const COMP_LIST: u8 = 151;

/// New's comic page (measured rows and first values: B5, 5 mm, 600 dpi, monochrome, 8 pages, no
/// spreads, left binding, from the right). With `project` it is Change project settings: the
/// open work's pages' count and pairing (its other rows greyed).
#[derive(Clone, Debug, PartialEq)]
pub struct NewComic {
    pub name: String,
    /// Save to's folder (the system's address for it, and how it reads).
    pub folder: Option<(String, String)>,
    pub trim: (f64, f64),
    pub bleed: usize,
    pub dpi: u32,
    pub expression: usize,
    pub pages: u32,
    pub spreads: bool,
    /// Cover page: the start page then follows the binding (the cover alone on its side).
    pub cover: bool,
    pub binding: Binding,
    pub start: Side,
    /// OK pressed before a folder was chosen: it goes on once one is.
    pub waiting: bool,
    pub project: Option<u64>,
    /// How far its body is scrolled, units.
    pub scroll: f32,
    /// The page numbers' rows.
    pub folio: story::Folio,
}

impl NewComic {
    pub fn new(name: String) -> NewComic {
        NewComic {
            name,
            folder: None,
            trim: (182.0, 257.0),
            bleed: 0,
            dpi: 600,
            expression: 2,
            pages: 8,
            spreads: false,
            cover: false,
            binding: Binding::Left,
            start: Side::Right,
            waiting: false,
            project: None,
            scroll: 0.0,
            folio: story::Folio::default(),
        }
    }

    pub fn setup(&self) -> PageSetup {
        setup_for(self.trim, BLEEDS.get(self.bleed).copied().unwrap_or(5.0), self.dpi, self.expression)
    }

    pub fn size_name(&self) -> &'static str {
        TRIM_SIZES.iter().find(|s| (s.1, s.2) == self.trim).map_or("Custom", |s| s.0)
    }

    /// Save to's line: the work's own folder inside the one picked (measured).
    pub fn save_to(&self) -> String {
        self.folder.as_ref().map_or_else(String::new, |(_, shown)| {
            let sep = if shown.contains('\\') { '\\' } else { '/' };
            format!("{}{sep}{}", shown.trim_end_matches(['/', '\\']), self.name)
        })
    }
}

/// Add Page (Advanced) (measured: Number of pages to add 1, Combine into a two-page spread off).
#[derive(Clone, Debug, PartialEq)]
pub struct AddPages {
    pub count: u32,
    pub spread: bool,
}

/// What of the files `docs` were read from their pages laid out anew would lose, in one sentence (none:
/// nothing).
fn lost_remade(docs: &[&craftstudiopaint_engine::document::Document]) -> Option<String> {
    docs.iter().find_map(|d| {
        let lost = losses::remade(d);
        (!lost.is_empty()).then(|| losses::remade_reason(d, &lost))
    })
}

/// The Story menu's dialogs.
#[derive(Clone, Debug, PartialEq)]
pub enum StoryDialog {
    New(NewComic),
    AddPages(AddPages),
    /// Specific Page...: the page's number typed, and how many pages there are.
    Specific(String, u32),
    /// Change project settings' question when the new pairing would shift a spread: a page added
    /// at the start (measured), the settings then put in.
    AlignAsk(NewComic),
    /// Combine Pages...: the two pages' numbers and Delete empty layers (measured: ticked).
    Combine {
        first: u32,
        second: u32,
        drop_empty: bool,
    },
    /// Delete Page's question.
    Delete,
    /// The Create story folder dialog (a single illustration turned into a work).
    Create(super::story_create::CreateStory),
    /// File › Export webtoon.
    Webtoon(webtoon::WebtoonExport),
    ApplyComps(ApplyComps),
}

/// Story › Apply layer comps...: a comp's name chosen, and the pages it is applied to.
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyComps {
    /// The comps there are in the pages, by name, each once.
    pub names: Vec<String>,
    pub chosen: usize,
    /// Only to the chosen pages (else to all: the official help's first), and whether any of them has a comp.
    pub selected: bool,
    pub can_select: bool,
}

impl StoryDialog {
    pub fn title(&self) -> &'static str {
        match self {
            StoryDialog::New(n) if n.project.is_some() => "Change project settings",
            StoryDialog::New(_) => "New",
            StoryDialog::AddPages(_) => "Add Page (Advanced)",
            StoryDialog::Specific(..) => "Specific Page",
            StoryDialog::AlignAsk(_) => crate::APP_NAME,
            StoryDialog::Combine { .. } => "Combine Pages",
            StoryDialog::Delete => crate::APP_NAME,
            StoryDialog::Create(_) => "Create story folder",
            StoryDialog::Webtoon(_) => "Export webtoon",
            StoryDialog::ApplyComps(_) => "Apply layer comps",
        }
    }

    /// Its size, units (measured at 150 %: New's comic page 1359 x 1297 px, Change project settings
    /// 1359 x 1264, Add Page (Advanced) 1359 x 1153, Combine Pages 786 x 249, the question 443 x
    /// 164; Specific Page ours).
    pub fn size(&self) -> (f32, f32) {
        let u = |w: f32, h: f32| (w / 1.5, h / 1.5);
        match self {
            StoryDialog::New(n) if n.project.is_some() => u(1359.0, 1264.0),
            StoryDialog::New(_) => u(1359.0, 1297.0),
            StoryDialog::AddPages(_) => u(1359.0, 1153.0),
            StoryDialog::Specific(..) => u(426.0, 152.0),
            StoryDialog::AlignAsk(_) => u(720.0, 164.0),
            StoryDialog::Combine { .. } => u(786.0, 249.0),
            StoryDialog::Delete => u(443.0, 164.0),
            StoryDialog::Create(_) => super::story_create::SIZE,
            StoryDialog::Webtoon(_) => webtoon::SIZE,
            // (the official help's picture, at 100 %)
            StoryDialog::ApplyComps(_) => (516.0, 134.0),
        }
    }

    pub fn field_text(&self, id: FieldId) -> Option<String> {
        match (self, id) {
            (StoryDialog::New(n), FieldId::DialogName) => Some(n.name.clone()),
            (StoryDialog::Create(c), FieldId::DialogName) => Some(c.name.clone()),
            (StoryDialog::Webtoon(x), id) => x.field_text(id),
            (StoryDialog::New(n), FieldId::DialogWidth) => Some(format!("{:.2}", n.trim.0)),
            (StoryDialog::New(n), FieldId::DialogHeight) => Some(format!("{:.2}", n.trim.1)),
            (StoryDialog::New(n), FieldId::DialogAmount) => Some(n.pages.to_string()),
            (StoryDialog::New(n), FieldId::Adjust(k)) => folio::field_text(n, k),
            (StoryDialog::AddPages(a), FieldId::DialogAmount) => Some(a.count.to_string()),
            (StoryDialog::Specific(t, _), FieldId::DialogAmount) => Some(t.clone()),
            _ => None,
        }
    }

    /// A field typed: true when it was one of these.
    pub fn set_field(&mut self, id: FieldId, text: &str) -> bool {
        match (self, id) {
            (StoryDialog::Webtoon(x), id) => return x.set_field(id, text),
            (StoryDialog::New(n), FieldId::DialogName) => {
                let clean: String = text.chars().filter(|c| !c.is_control()).take(200).collect();
                n.name = clean.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
            }
            (StoryDialog::Create(c), FieldId::DialogName) => {
                let clean: String = text.chars().filter(|c| !c.is_control()).take(200).collect();
                c.name = clean.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
            }
            (StoryDialog::New(n), FieldId::DialogWidth) => {
                if let Some(v) = crate::numbers::number(text) {
                    n.trim.0 = (v * 100.0).round() / 100.0;
                    n.trim.0 = n.trim.0.clamp(10.0, 1000.0);
                }
            }
            (StoryDialog::New(n), FieldId::DialogHeight) => {
                if let Some(v) = crate::numbers::number(text) {
                    n.trim.1 = ((v * 100.0).round() / 100.0).clamp(10.0, 1000.0);
                }
            }
            (StoryDialog::New(n), FieldId::DialogAmount) => {
                if let Some(v) = crate::numbers::number(text) {
                    n.pages = (v.round() as i64).clamp(1, i64::from(MOST_PAGES)) as u32;
                }
            }
            (StoryDialog::New(n), FieldId::Adjust(k)) => return folio::set_field(n, k, text),
            (StoryDialog::AddPages(a), FieldId::DialogAmount) => {
                if let Some(v) = crate::numbers::number(text) {
                    a.count = (v.round() as i64).clamp(1, i64::from(MOST_PAGES)) as u32;
                }
            }
            (StoryDialog::Specific(t, _), FieldId::DialogAmount) => {
                *t = crate::numbers::plain(text).chars().filter(char::is_ascii_digit).take(5).collect();
            }
            _ => return false,
        }
        true
    }

    pub fn choices(&self, id: ChoiceId) -> Option<(Vec<String>, Option<usize>)> {
        if let (StoryDialog::Webtoon(x), ChoiceId::AdjustList(k)) = (self, id) {
            return x.choices(k);
        }
        if let (StoryDialog::ApplyComps(a), ChoiceId::AdjustList(COMP_LIST)) = (self, id) {
            return Some((a.names.clone(), Some(a.chosen)));
        }
        let StoryDialog::New(n) = self else { return None };
        Some(match id {
            ChoiceId::AdjustList(SIZE_LIST) => (
                TRIM_SIZES.iter().map(|s| s.0.to_owned()).collect(),
                TRIM_SIZES.iter().position(|s| (s.1, s.2) == n.trim),
            ),
            ChoiceId::AdjustList(BLEED_LIST) => (BLEEDS.iter().map(|b| format!("{b} mm")).collect(), Some(n.bleed)),
            ChoiceId::AdjustList(DPI_LIST) => {
                let list = resolutions(n.expression);
                (list.iter().map(|d| format!("{d} dpi")).collect(), list.iter().position(|d| *d == n.dpi))
            }
            ChoiceId::AdjustList(EXPRESSION_LIST) => (
                craftstudiopaint_engine::fills::Expression::NAMES.iter().map(|s| (*s).to_owned()).collect(),
                Some(n.expression),
            ),
            ChoiceId::AdjustList(PAGES_LIST) => {
                (PAGE_COUNTS.iter().map(u32::to_string).collect(), PAGE_COUNTS.iter().position(|c| *c == n.pages))
            }
            ChoiceId::AdjustList(k) => return folio::choices(&n.folio, k),
            _ => return None,
        })
    }

    pub fn choose(&mut self, id: ChoiceId, i: usize) -> bool {
        if let (StoryDialog::Webtoon(x), ChoiceId::AdjustList(k)) = (&mut *self, id) {
            return x.choose(k, i);
        }
        if let (StoryDialog::ApplyComps(a), ChoiceId::AdjustList(COMP_LIST)) = (&mut *self, id) {
            a.chosen = i.min(a.names.len().saturating_sub(1));
            return true;
        }
        let StoryDialog::New(n) = self else { return false };
        match id {
            ChoiceId::AdjustList(SIZE_LIST) => {
                if let Some(s) = TRIM_SIZES.get(i) {
                    n.trim = (s.1, s.2);
                }
            }
            ChoiceId::AdjustList(BLEED_LIST) => n.bleed = i.min(BLEEDS.len() - 1),
            ChoiceId::AdjustList(DPI_LIST) => {
                if let Some(d) = resolutions(n.expression).get(i) {
                    n.dpi = *d;
                }
            }
            ChoiceId::AdjustList(EXPRESSION_LIST) => {
                n.expression = i.min(2);
                // a resolution the new list hasn't: its first (GUESS)
                let [first, _] = resolutions(n.expression);
                if !resolutions(n.expression).contains(&n.dpi) {
                    n.dpi = first;
                }
            }
            ChoiceId::AdjustList(PAGES_LIST) => {
                if let Some(c) = PAGE_COUNTS.get(i) {
                    n.pages = *c;
                }
            }
            ChoiceId::AdjustList(k) => return folio::choose(&mut n.folio, k, i),
            _ => return false,
        }
        true
    }

    /// Drawn in `r` (units).
    pub fn draw(&self, out: &mut Out, r: R, th: &Theme, field: Option<FieldId>) {
        frame(out, r, self.title(), th);
        match self {
            StoryDialog::New(n) => new_comic(out, r, n, th, field, n.scroll),
            StoryDialog::AddPages(a) => add_pages(out, r, a, th, field),
            StoryDialog::Create(c) => super::story_create::draw(out, r, c, th, field),
            StoryDialog::Webtoon(x) => x.draw(out, r, th, field),
            StoryDialog::Specific(t, count) => {
                // (measured at 150 %: "Page:" ending at 107 px, its box 123-183 x 52-88, the range
                // after it, OK and Cancel 288-407 at 51 and 97)
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
                label(out, at(0.0, 55.0, 107.0, 30.0), "Page:", true, th);
                field_box(out, at(123.0, 52.0, 60.0, 36.0), t.clone(), Some(FieldId::DialogAmount), field, th);
                out.text(at(191.0, 55.0, 90.0, 30.0), format!("(1-{count})"), TEXT, th.text, Align::Left);
                ok_cancel(out, at(288.0, 51.0, 119.0, 37.0), at(288.0, 97.0, 119.0, 36.0), th);
            }
            StoryDialog::AlignAsk(_) => {
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
                out.icon(at(20.0, 52.0, 44.0, 44.0), Icon::Question, 28.0, th.icon);
                let line = "Add a page at the start so the two-page spreads keep their sides?";
                out.text(at(80.0, 62.0, 630.0, 22.0), line.to_owned(), TEXT, th.text, Align::Left);
                ok_cancel(out, at(446.0, 115.0, 120.0, 34.0), at(581.0, 115.0, 120.0, 34.0), th);
            }
            StoryDialog::ApplyComps(a) => {
                // (laid out as in the official help's picture)
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x, r.y + y, w, h);
                label(out, at(4.0, 34.0, 106.0, 24.0), "Layer comp :", true, th);
                let name = a.names.get(a.chosen).map_or("", String::as_str);
                list_box(out, at(118.0, 34.0, 280.0, 24.0), name, Some(COMP_LIST), th);
                label(out, at(4.0, 68.0, 106.0, 24.0), "Apply to:", true, th);
                let (x, all) = (r.x + 126.0, Some(StoryAction::ApplySelected(false)));
                radio(out, x, r.y + 80.0, !a.selected, "All pages", all, th);
                let chosen = a.can_select.then_some(StoryAction::ApplySelected(true));
                radio(out, x, r.y + 106.0, a.selected, "Selected pages", chosen, th);
                ok_cancel(out, at(423.0, 34.0, 80.0, 24.0), at(423.0, 64.0, 80.0, 24.0), th);
            }
            StoryDialog::Combine { first, second, drop_empty } => {
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
                out.icon(at(20.0, 52.0, 44.0, 44.0), Icon::Question, 28.0, th.icon);
                let lines = [
                    format!("Pages {first} and {second} become one two-page spread."),
                    "Open pages are saved first. There is no undo.".to_owned(),
                ];
                for (k, l) in lines.iter().enumerate() {
                    out.text(at(72.0, 56.0 + 23.0 * k as f32, 560.0, 22.0), l.clone(), TEXT, th.text, Align::Left);
                }
                check(out, at(20.0, 136.0, 23.0, 23.0), true, "Align crop marks", None, th);
                label(out, at(20.0, 172.0, 115.0, 30.0), "Gap(D):", false, th);
                field_box(out, at(146.0, 166.0, 97.0, 37.0), "0.00".into(), None, field, th);
                out.text(at(286.0, 172.0, 60.0, 30.0), "mm", TEXT, th.text_disabled, Align::Left);
                check(
                    out,
                    at(20.0, 210.0, 23.0, 23.0),
                    *drop_empty,
                    "Delete empty layers",
                    Some(StoryAction::DropEmpty),
                    th,
                );
                ok_cancel(out, at(648.0, 51.0, 120.0, 37.0), at(648.0, 97.0, 120.0, 37.0), th);
            }
            StoryDialog::Delete => {
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
                out.icon(at(20.0, 52.0, 44.0, 44.0), Icon::Question, 28.0, th.icon);
                out.text(at(80.0, 56.0, 350.0, 22.0), "Delete the chosen pages?", TEXT, th.text, Align::Left);
                out.text(at(80.0, 79.0, 350.0, 22.0), "This can't be undone.", TEXT, th.text, Align::Left);
                ok_cancel(out, at(170.0, 115.0, 120.0, 34.0), at(305.0, 115.0, 120.0, 34.0), th);
            }
        }
    }
}

pub(super) fn frame(out: &mut Out, r: R, title: &str, th: &Theme) {
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let (bar, _) = r.split_top(24.0);
    out.rect(bar, th.header);
    out.system_words(bar, title.to_owned(), TEXT, th.text_dim, Align::Centre);
    let close = R::new(bar.right() - 24.0, bar.y, 24.0, 24.0);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
}

pub(super) fn ok_cancel(out: &mut Out, ok: R, cancel: R, th: &Theme) {
    super::adjust::button(out, ok, "OK", Some(Action::DialogOk), true, th);
    super::adjust::button(out, cancel, "Cancel", Some(Action::DialogCancel), false, th);
}

pub(super) fn label(out: &mut Out, b: R, text: &str, live: bool, th: &Theme) {
    out.text(b, text.to_owned(), TEXT, if live { th.text } else { th.text_disabled }, Align::Right);
}

pub(super) fn field_box(out: &mut Out, b: R, text: String, id: Option<FieldId>, typing: Option<FieldId>, th: &Theme) {
    out.rect(b, th.field);
    out.outline(b, th.splitter, 1.0 / 1.5, 0.0);
    if id.is_none() || typing != id {
        out.clip(b);
        let ink = if id.is_some() { th.text } else { th.text_disabled };
        out.text(R::new(b.x + 4.0, b.y, b.w - 6.0, b.h), text, TEXT, ink, Align::Left);
        out.unclip();
    }
    out.hit(b, id.map_or(Hit::Block, Hit::Field));
}

pub(super) fn list_box(out: &mut Out, b: R, text: &str, id: Option<u8>, th: &Theme) {
    out.rect(b, th.field);
    out.outline(b, th.splitter, 1.0 / 1.5, 0.0);
    let ink = if id.is_some() { th.text } else { th.text_disabled };
    out.text(R::new(b.x, b.y, b.w - 18.0, b.h), text.to_owned(), TEXT, ink, Align::Centre);
    out.icon(
        R::new(b.right() - 18.0, b.y, 16.0, b.h),
        Icon::ChevronDown,
        12.0,
        if id.is_some() { th.icon } else { th.icon_disabled },
    );
    out.hit(b, id.map_or(Hit::Block, |l| Hit::Choice(ChoiceId::AdjustList(l))));
}

pub(super) fn check(out: &mut Out, b: R, on: bool, text: &str, action: Option<StoryAction>, th: &Theme) {
    out.rect(b, th.field);
    let ink = if action.is_some() { th.text } else { th.text_disabled };
    if on {
        out.icon(b, Icon::Check, 12.0, ink);
    }
    let t = R::new(b.right() + 4.0, b.y - 3.0, super::build::text_width(text, TEXT) + 8.0, b.h + 6.0);
    out.text(t, text.to_owned(), TEXT, ink, Align::Left);
    if let Some(a) = action {
        out.hit(R::new(b.x, b.y, t.right() - b.x, b.h), Hit::Act(Action::Story(a)));
    }
}

pub(super) fn radio(out: &mut Out, cx: f32, cy: f32, on: bool, text: &str, action: Option<StoryAction>, th: &Theme) {
    let live = action.is_some();
    out.disc(cx, cy, 7.5, th.field);
    out.ring(cx, cy, 7.5, th.splitter, 1.0 / 1.5);
    if on {
        out.disc(cx, cy, 3.7, if live { th.text } else { th.text_disabled });
    }
    let t = R::new(cx + 10.5, cy - 10.0, super::build::text_width(text, TEXT) + 8.0, 20.0);
    out.text(t, text.to_owned(), TEXT, if live { th.text } else { th.text_disabled }, Align::Left);
    if let Some(a) = action {
        out.hit(R::new(cx - 8.0, cy - 10.0, t.right() - cx + 8.0, 20.0), Hit::Act(Action::Story(a)));
    }
}

fn heading(out: &mut Out, x: f32, y: f32, right: f32, text: &str, th: &Theme) {
    out.text(R::new(x, y - 10.0, 300.0, 20.0), text.to_owned(), TEXT, th.text, Align::Left);
    out.hline(x + super::build::text_width(text, TEXT) + 6.0, right, y, th.separator);
}

/// New's comic page and Change project settings, laid out as measured at 150 % (px from the
/// dialog's corner; the body scrolls by `scroll`). The rows not built are drawn greyed.
fn new_comic(out: &mut Out, r: R, n: &NewComic, th: &Theme, field: Option<FieldId>, scroll: f32) {
    let project = n.project.is_some();
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
    // Change project settings' body starts higher (measured: Comic Settings at 213 px, not 288)
    let up = if project { 75.0 } else { 0.0 };
    // the project kinds: the illustration, then the comic chosen (the others not built)
    let (kinds, first): (&[Icon], u8) =
        if project { (&[Icon::FrameDivide, Icon::LauncherSettings], 2) } else { (&super::dialog::NEW_KINDS, 0) };
    label(out, at(0.0, 73.0, 127.0, 30.0), "Project:", true, th);
    let strip = at(if project { 160.0 } else { 152.0 }, 51.0, kinds.len() as f32 * 64.0 + 21.0, 75.0);
    out.rect(strip, th.field);
    for (k, icon) in kinds.iter().enumerate() {
        let b = R::new(strip.x + k as f32 * 64.0 / 1.5, strip.y, 64.0 / 1.5, strip.h);
        let place = first + k as u8;
        let chosen = place == 2;
        if chosen {
            out.rect(b, th.default_button);
        }
        let live = !project && matches!(place, 0 | 2 | 5);
        out.icon(
            b,
            *icon,
            26.0,
            if chosen {
                th.text_chosen
            } else if live {
                th.icon
            } else {
                th.icon_disabled
            },
        );
        out.hit(b, if live { Hit::Act(Action::Story(StoryAction::Kind(place))) } else { Hit::Block });
    }
    ok_cancel(out, at(1216.0, 51.0, 120.0, 37.0), at(1216.0, 97.0, 120.0, 37.0), th);
    if !project {
        label(out, at(0.0, 138.0, 127.0, 30.0), "File name:", true, th);
        field_box(out, at(143.0, 134.0, 1012.0, 37.0), n.name.clone(), Some(FieldId::DialogName), field, th);
        label(out, at(0.0, 182.0, 127.0, 30.0), "Save to(F):", true, th);
        field_box(out, at(143.0, 179.0, 1147.0, 37.0), n.save_to(), None, field, th);
        let pick = at(1298.0, 179.0, 37.0, 37.0);
        out.rect(pick, th.field);
        out.icon(pick, Icon::Open, 16.0, th.icon);
        out.hit(pick, Hit::Act(Action::Story(StoryAction::SaveTo)));
        label(out, at(0.0, 229.0, 127.0, 30.0), "Preset:", true, th);
        list_box(out, at(143.0, 225.0, 906.0, 37.0), "Custom", None, th);
        for (x, icon) in [(1058.0, Icon::DownloadTray), (1103.0, Icon::Delete)] {
            let b = at(x, 225.0, 37.0, 37.0);
            out.rect(b, th.field);
            out.icon(b, icon, 14.0, th.icon_disabled);
        }
    }
    out.text(at(1217.0, 229.0 - up, 120.0, 30.0), "Unit:  mm", TEXT, th.text, Align::Left);
    // the body: two columns, scrolled
    // (on a screen lower than the dialog less of it shows, and what is under it stays in the dialog)
    let low = new_low(project, r.h);
    let body = at(23.0, 269.0 - up, 1313.0, 967.0 + if project { 42.0 } else { 0.0 });
    let body = R::new(body.x, body.y, body.w, (body.h - low).max(0.0));
    out.rect(body, th.list);
    out.hit(body, Hit::Scroll(ScrollId::StoryDialog));
    out.clip(body);
    let dy = -up - scroll * 1.5;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + (y + dy) / 1.5, w / 1.5, h / 1.5);
    let lab = |out: &mut Out, right: f32, y: f32, text: &str, live: bool| {
        label(out, at(right - 300.0, y - 15.0, 300.0, 30.0), text, live, th);
    };
    let px = |v: f32| r.x + v / 1.5;
    let py = |v: f32| r.y + (v + dy) / 1.5;
    heading(out, px(32.0), py(288.0), px(658.0), "Comic Settings", th);
    out.hline(px(47.0), px(57.0), py(317.0), th.separator);
    heading(out, px(65.0), py(317.0), px(481.0), "Trim size", th);
    let swap = at(52.0, 345.0, 29.0, 58.0);
    out.rect(swap, th.field);
    lab(out, 235.0, 354.0, "Width:", true);
    field_box(out, at(243.0, 336.0, 126.0, 37.0), format!("{:.2}", n.trim.0), Some(FieldId::DialogWidth), field, th);
    lab(out, 235.0, 399.0, "Height:", true);
    field_box(out, at(243.0, 381.0, 126.0, 37.0), format!("{:.2}", n.trim.1), Some(FieldId::DialogHeight), field, th);
    list_box(out, at(422.0, 336.0, 203.0, 37.0), n.size_name(), Some(SIZE_LIST), th);
    lab(out, 235.0, 445.0, "Bleed width:", true);
    let bleed = BLEEDS.get(n.bleed).copied().unwrap_or(5.0);
    list_box(out, at(243.0, 426.0, 171.0, 37.0), &format!("{bleed} mm"), Some(BLEED_LIST), th);
    lab(out, 235.0, 490.0, "Resolution:", true);
    list_box(out, at(243.0, 471.0, 171.0, 37.0), &format!("{} dpi", n.dpi), Some(DPI_LIST), th);
    lab(out, 235.0, 535.0, "Basic expression color:", true);
    let names = craftstudiopaint_engine::fills::Expression::NAMES;
    list_box(
        out,
        at(243.0, 516.0, 174.0, 37.0),
        names.get(n.expression).copied().unwrap_or("Color"),
        Some(EXPRESSION_LIST),
        th,
    );
    lab(out, 235.0, 580.0, "Default frequency:", false);
    field_box(out, at(243.0, 561.0, 126.0, 37.0), "60.0".into(), None, field, th);
    // the page's picture: the canvas, the trim and the inner border (ours as measured: blue lines)
    let pic = at(585.0, 460.0, 74.0, 105.0);
    out.rect(pic, 0xFFFFFF);
    let s = n.setup();
    let k = pic.h / s.canvas.1 as f32;
    let inside = |w: f64, h: f64| pic.centred(w as f32 * k, h as f32 * k);
    out.outline(inside(s.trim.0 + 2.0 * s.bleed, s.trim.1 + 2.0 * s.bleed), 0x4040FF, 1.0 / 1.5, 0.0);
    out.outline(inside(s.trim.0, s.trim.1), 0x8080FF, 1.0 / 1.5, 0.0);
    out.outline(inside(s.inner.0, s.inner.1), 0x8080FF, 1.0 / 1.5, 0.0);
    check(out, at(47.0, 612.0, 23.0, 23.0), false, "Template", None, th);
    check(out, at(47.0, 716.0, 23.0, 23.0), false, "Align crop marks", None, th);
    check(out, at(32.0, 778.0, 23.0, 23.0), true, "Color profile", None, th);
    lab(out, 248.0, 828.0, "Working profile:", false);
    list_box(out, at(258.0, 810.0, 372.0, 37.0), "sRGB IEC61966-2.1 (Default)", None, th);
    heading(out, px(32.0), py(987.0), px(658.0), "Setting for fanzine", th);
    check(out, at(47.0, 1006.0, 23.0, 23.0), false, "Check whether to export fanzine printing data", None, th);
    if project {
        heading(out, px(32.0), py(1105.0), px(658.0), "Multiple pages", th);
    } else {
        check(out, at(32.0, 1105.0, 23.0, 23.0), true, "Multiple pages", None, th);
        out.hline(px(180.0), px(658.0), py(1116.0), th.separator);
    }
    lab(out, 219.0, 1155.0, "Number of pages:", true);
    field_box(out, at(227.0, 1136.0, 82.0, 37.0), n.pages.to_string(), Some(FieldId::DialogAmount), field, th);
    list_box(out, at(317.0, 1136.0, 37.0, 37.0), "", Some(PAGES_LIST), th);
    let spreads = (!project).then_some(StoryAction::Spreads);
    check(out, at(227.0, 1183.0, 23.0, 23.0), n.spreads, "Combine into two-page spreads", spreads, th);
    lab(out, 219.0, 1232.0, "Binding point:", true);
    radio(out, px(239.0), py(1232.0), n.binding == Binding::Left, "Left binding", Some(StoryAction::Bind(false)), th);
    radio(out, px(412.0), py(1232.0), n.binding == Binding::Right, "Right binding", Some(StoryAction::Bind(true)), th);
    lab(out, 219.0, 1269.0, "Start page:", true);
    // (not available with a cover: it stands alone on its own side)
    let start = |right: bool| (!n.cover).then_some(StoryAction::StartRight(right));
    radio(out, px(239.0), py(1269.0), n.start == Side::Left, "From left", start(false), th);
    radio(out, px(412.0), py(1269.0), n.start == Side::Right, "From right", start(true), th);
    // the right column (the story's name, its number, subtitle and author not built: greyed as drawn)
    out.vline(px(674.0), py(280.0), py(1300.0), th.separator);
    check(out, at(689.0, 279.0, 23.0, 23.0), n.cover, "Cover page", Some(StoryAction::CoverPage), th);
    // Change project settings has a group before it, all under it 82 px lower (measured)
    let lower = if project { 82.0 } else { 0.0 };
    if project {
        heading(out, px(689.0), py(638.0), px(1309.0), "Story Information/Folio", th);
        check(out, at(704.0, 657.0, 23.0, 23.0), false, "Reset setting changes page by page", None, th);
    }
    let at = |x: f32, y: f32, w: f32, h: f32| at(x, y + lower, w, h);
    let py = |v: f32| py(v + lower);
    let lab = |out: &mut Out, right: f32, y: f32, text: &str, live: bool| lab(out, right, y + lower, text, live);
    heading(out, px(689.0), py(638.0), px(1309.0), "Story Information", th);
    for (y, text, w) in [(675.0, "Story name:", 288.0), (765.0, "Subtitle:", 288.0), (811.0, "Author:", 288.0)] {
        lab(out, 876.0, y, text, false);
        field_box(out, at(884.0, y - 19.0, w, 37.0), String::new(), None, field, th);
    }
    list_box(out, at(1181.0, 656.0, 135.0, 37.0), "Bottom left", None, th);
    list_box(out, at(1181.0, 792.0, 135.0, 37.0), "Bottom", None, th);
    check(out, at(689.0, 708.0, 23.0, 23.0), false, "Number of stories", None, th);
    heading(out, px(689.0), py(900.0), px(1309.0), "Folio", th);
    folio::rows(out, n, at, field, th);
    out.unclip();
    // Record timelapse under the body (not built)
    let foot = if project { 1231.0 } else { 1264.0 } - low * 1.5;
    let name = R::new(r.x + 23.0 / 1.5, r.y + (foot - 15.0) / 1.5, 200.0 / 1.5, 20.0);
    out.text(name, "Record timelapse:", TEXT, th.text, Align::Left);
    let off = R::new(r.x + 338.0 / 1.5, r.y + (foot - 14.0) / 1.5, 269.0 / 1.5, 28.0 / 1.5);
    list_box(out, off, "Off", None, th);
}

/// Add Page (Advanced), as measured at 150 %: the pages' count and Combine into a two-page
/// spread live; the canvas and comic settings shown as the work's, greyed (ours: new pages take
/// the work's setup).
fn add_pages(out: &mut Out, r: R, a: &AddPages, th: &Theme, field: Option<FieldId>) {
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
    label(out, at(0.0, 55.0, 127.0, 30.0), "Preset:", false, th);
    list_box(out, at(143.0, 52.0, 906.0, 37.0), "Custom", None, th);
    out.text(at(8.0, 108.0, 180.0, 30.0), "Number of pages to add:", TEXT - 1.0, th.text, Align::Left);
    field_box(out, at(188.0, 104.0, 60.0, 37.0), a.count.to_string(), Some(FieldId::DialogAmount), field, th);
    check(out, at(54.0, 149.0, 23.0, 23.0), a.spread, "Combine into a two-page spread", Some(StoryAction::Spreads), th);
    out.text(at(1217.0, 145.0, 120.0, 30.0), "Unit:  mm", TEXT, th.text, Align::Left);
    ok_cancel(out, at(1216.0, 51.0, 120.0, 37.0), at(1216.0, 97.0, 120.0, 37.0), th);
    let body = at(23.0, 194.0, 1313.0, 899.0);
    out.rect(body, th.list);
    out.hit(body, Hit::Block);
    let px = |v: f32| r.x + v / 1.5;
    let py = |v: f32| r.y + v / 1.5;
    heading(out, px(32.0), py(213.0), px(658.0), "Canvas", th);
    out.text(
        at(60.0, 250.0, 560.0, 30.0),
        "New pages take the work's canvas and comic settings.".to_owned(),
        TEXT,
        th.text_disabled,
        Align::Left,
    );
    out.text(at(23.0, 1105.0, 200.0, 30.0), "Record timelapse:", TEXT, th.text, Align::Left);
    list_box(out, at(338.0, 1106.0, 269.0, 28.0), "Off", None, th);
}

// ---------------------------------------------------------------- the menu's state

/// What the Story menu's lines need to know.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MenuState {
    /// A work is shown (its manager or one of its pages).
    pub work: bool,
    /// A page is chosen in its manager, or open.
    pub page: bool,
    pub first: bool,
    pub last: bool,
    /// The chosen page shares its cell with another single page (Combine), or is a spread (Split).
    pub combine: bool,
    pub split: bool,
    pub layout: u8,
    pub auto_scroll: bool,
    pub reorder_ctrl: bool,
    /// A page is open in the shown tab (its crop marks can show), and whether they do.
    pub page_open: bool,
    pub marks: bool,
    /// Whether the open page's story information shows (none: it has none).
    pub information: Option<bool>,
    /// The work's view is the webtoon one, its reading direction from right to left.
    pub webtoon: bool,
    pub wrap_left: bool,
    /// One single illustration shows and no work: the page commands that make a work are live.
    pub single: bool,
    /// A page of the work has a layer comp.
    pub comps: bool,
}

/// Where a page's document comes from.
pub(crate) enum PageSource {
    Open(Box<Document>),
    File(PageFile),
}

impl PageSource {
    pub(crate) fn document(&self) -> Option<Document> {
        match self {
            PageSource::Open(d) => Some((**d).clone()),
            PageSource::File(file) => file.document().ok().map(|d| d.0),
        }
    }
}

impl Ui {
    /// The Story menu's state for the shown tab.
    pub(crate) fn story_menu(&self) -> MenuState {
        let Some(id) = self.story.shown_work() else {
            return MenuState {
                layout: self.story.layout as u8,
                auto_scroll: self.story.auto_scroll,
                marks: self.story.marks,
                single: matches!(self.story.shown, TabKind::Document),
                ..MenuState::default()
            };
        };
        let chosen = self.story_page();
        let w = self.story.work(id).map(|w| &w.work);
        let last = w.map_or(0, |w| w.pages.len().saturating_sub(1));
        MenuState {
            work: true,
            page: chosen.is_some(),
            first: chosen == Some(0),
            last: chosen == Some(last),
            combine: chosen.zip(w).is_some_and(|(i, w)| w.pair_of(i).is_some()),
            split: chosen.zip(w).is_some_and(|(i, w)| w.pages.get(i).is_some_and(|p| p.spread)),
            layout: self.story.layout as u8,
            auto_scroll: self.story.auto_scroll,
            reorder_ctrl: self.story.reorder_ctrl,
            page_open: matches!(self.story.shown, TabKind::Page { .. }),
            information: (matches!(self.story.shown, TabKind::Page { .. }) && w.is_some_and(|w| w.folio.number))
                .then_some(self.story.information),
            webtoon: w.is_some_and(|w| w.webtoon),
            wrap_left: w.is_some_and(|w| w.wrap_left),
            marks: self.story.marks,
            single: false,
            comps: false,
        }
    }

    /// The page the commands act on: the open page in a page tab, else the first chosen in the
    /// shown work's manager.
    pub(crate) fn story_page(&self) -> Option<usize> {
        match &self.story.shown {
            TabKind::Page { work, file } => {
                self.story.work(*work).and_then(|w| w.work.pages.iter().position(|p| &p.file == file))
            }
            TabKind::Manager { work } => self.story.work(*work).and_then(|w| w.work.chosen()),
            TabKind::Document => None,
        }
    }

    /// The page manager's rectangle in the frame and whether it is the whole tab (else a strip
    /// beside the open page); none when no manager shows.
    pub(crate) fn manager_area(&self, f: &super::layout::Frame) -> Option<(R, bool)> {
        // the phone layout: the whole canvas window, the manager's own tab only
        if self.mobile_shown() {
            return matches!(self.story.shown, TabKind::Manager { .. }).then(|| (self.canvas_rect(), true));
        }
        match &self.story.shown {
            TabKind::Manager { .. } => {
                let bottom = f.bottom_bar.bottom().max(f.canvas.bottom());
                let right = f.vscroll.right().max(f.canvas.right());
                Some((R::new(f.canvas.x, f.canvas.y, right - f.canvas.x, bottom - f.canvas.y), true))
            }
            TabKind::Page { .. } if self.story.layout != ManagerLayout::Tab => {
                let mut g = self.raw_frame();
                self.carve_strip(&mut g).map(|r| (r, false))
            }
            _ => None,
        }
    }

    /// Takes the page manager's strip out of the canvas window while a work's page shows beside it
    /// (Page Manager Layout: Left, Right, Top or Bottom): its rectangle.
    pub(crate) fn carve_strip(&self, f: &mut super::layout::Frame) -> Option<R> {
        // (the phone layout keeps the manager a tab of its own)
        if !matches!(self.story.shown, TabKind::Page { .. }) || self.simple || self.mobile_shown() {
            return None;
        }
        let c = f.canvas;
        let bottom = f.bottom_bar.bottom().max(c.bottom());
        let tall = bottom - c.y;
        // (Top and Bottom: one row of cells, GUESS)
        let row = self
            .story
            .shown_work()
            .and_then(|id| self.story.work(id))
            .map_or(140.0, |w| PM_TOP + w.zoom + PM_FOOT + 2.0 * PM_MARGIN + PM_BAR);
        let strip = match self.story.layout {
            ManagerLayout::Tab => return None,
            ManagerLayout::Left => {
                let w = PM_STRIP.min(c.w / 2.0);
                f.canvas = R::new(c.x + w, c.y, c.w - w, c.h);
                f.bottom_bar =
                    R::new(f.bottom_bar.x + w, f.bottom_bar.y, (f.bottom_bar.w - w).max(0.0), f.bottom_bar.h);
                R::new(c.x, c.y, w, tall)
            }
            ManagerLayout::Right => {
                let w = PM_STRIP.min(c.w / 2.0);
                f.canvas = R::new(c.x, c.y, c.w - w, c.h);
                f.vscroll = R::new(f.vscroll.x - w, f.vscroll.y, f.vscroll.w, f.vscroll.h);
                f.bottom_bar = R::new(f.bottom_bar.x, f.bottom_bar.y, (f.bottom_bar.w - w).max(0.0), f.bottom_bar.h);
                R::new(f.vscroll.right().max(f.canvas.right()), c.y, w, tall)
            }
            ManagerLayout::Top => {
                let h = row.min(c.h / 2.0);
                f.canvas = R::new(c.x, c.y + h, c.w, c.h - h);
                f.vscroll = R::new(f.vscroll.x, f.vscroll.y + h, f.vscroll.w, (f.vscroll.h - h).max(0.0));
                R::new(c.x, c.y, c.w + f.vscroll.w, h)
            }
            ManagerLayout::Bottom => {
                let h = row.min(c.h / 2.0);
                f.canvas = R::new(c.x, c.y, c.w, c.h - h);
                f.vscroll = R::new(f.vscroll.x, f.vscroll.y, f.vscroll.w, (f.vscroll.h - h).max(0.0));
                f.bottom_bar = R::new(f.bottom_bar.x, f.bottom_bar.y - h, f.bottom_bar.w, f.bottom_bar.h);
                R::new(c.x, bottom - h, c.w + f.vscroll.w, h)
            }
        };
        Some(strip)
    }
}

// ---------------------------------------------------------------- what the interface does

impl Ui {
    /// The page manager drawn where it shows (over the canvas window in its own tab, else in its
    /// strip), with its pictures asked for.
    pub(crate) fn draw_story(&mut self, out: &mut Out, f: &super::layout::Frame, th: &Theme) {
        let Some((area, whole)) = self.manager_area(f) else { return };
        self.draw_manager_in(out, area, whole, th);
    }

    /// The phone layout's page manager: its own tab over the whole canvas window, never a strip beside
    /// a page (GUESS: not seen on a phone).
    pub(crate) fn draw_story_phone(&mut self, out: &mut Out, th: &Theme) {
        let f = self.layout_frame();
        self.draw_story(out, &f, th);
    }

    /// The shown work's page manager drawn in `area`: the whole canvas window (`whole`) or a strip.
    fn draw_manager_in(&mut self, out: &mut Out, area: R, whole: bool, th: &Theme) {
        let Some(id) = self.story.shown_work() else { return };
        let open = match &self.story.shown {
            TabKind::Page { file, .. } => {
                self.story.work(id).and_then(|w| w.work.pages.iter().position(|p| &p.file == file))
            }
            _ => None,
        };
        let column = !whole && matches!(self.story.layout, ManagerLayout::Left | ManagerLayout::Right);
        let Some(w) = self.story.work_mut(id) else { return };
        if w.fit {
            w.zoom = fitted_zoom(&w.work, area.w);
        }
        let w = w.clone();
        // the pictures: each page's own (made from its file's preview)
        let mut pictures = Vec::new();
        let (cells, _) = lay_out(&w.work, area, w.zoom, 0.0, column);
        let mut sizes = vec![(1.0, 1.0); w.work.pages.len()];
        for (_, pages) in &cells {
            for p in pages {
                if let Some(s) = sizes.get_mut(p.file) {
                    *s = (p.page.w, p.page.h);
                }
            }
        }
        for (i, p) in w.work.pages.iter().enumerate() {
            let pid = PAGE_THUMB + (id << 16) + i as u64;
            let (pw, ph) = sizes.get(i).copied().unwrap_or((1.0, 1.0));
            let version = w.work.version ^ p.bytes.id().rotate_left(17);
            let v = self.images.want(pid, pw, ph, self.density, version, 0.0);
            if let Some(pre) = &p.preview {
                self.images.set_page(pid, pre.clone());
            }
            pictures.push((pid, v));
        }
        let scroll = self.scroll.get(&ScrollId::Pages).copied().unwrap_or(0.0);
        // the numbers on the pages in sight, over their pictures
        let (view, _) = area.split_top((area.h - PM_BAR).max(0.0));
        let mut numbers = Vec::new();
        for p in lay_out(&w.work, view, w.zoom, scroll, column).0.iter().flat_map(|(_, pages)| pages) {
            if !w.work.webtoon && p.page.bottom() > view.y && p.page.y < view.bottom() {
                numbers.extend(self.thumb_numbers(id, p.file, p.page, view));
            }
        }
        let drag = self.story.page_drag;
        let height = draw_manager(out, &w, area, scroll, column, open, &pictures, drag, true, self.density, th);
        out.clip(view);
        for (r, id, version) in numbers {
            out.image(r, id, version);
        }
        out.unclip();
        self.extents.insert(ScrollId::Pages, (height, (area.h - PM_BAR).max(0.0)));
    }

    /// A press on a page in the manager: chosen (Ctrl adds, Shift runs), a second press soon after
    /// opens it in a tab (measured: a double press).
    pub(crate) fn press_page(&mut self, e: &mut Editor, i: usize, ctrl: bool, shift: bool) {
        let Some(id) = self.story.shown_work() else { return };
        let again = self.story.last_press.is_some_and(|(w, j, t)| w == id && j == i && self.now - t < 0.5);
        if let Some(w) = self.story.work_mut(id) {
            w.work.press(i, ctrl, shift);
        }
        self.story.last_press = Some((id, i, self.now));
        if again && !ctrl && !shift {
            self.story.last_press = None;
            // in a tab of its own each time, or (Preferences) in place of the page shown
            self.open_page(e, id, i, e.prefs().more.page_tabs);
        }
        self.bump();
    }

    /// The page manager's background pressed: nothing chosen.
    pub(crate) fn press_page_area(&mut self) {
        if let Some(id) = self.story.shown_work()
            && let Some(w) = self.story.work_mut(id)
        {
            w.work.selected.clear();
        }
        self.bump();
    }

    /// A page dragged and let go at `at`: the chosen pages (the one dragged among them) moved
    /// before the cell under the pointer, or after the last (refused when a spread would start on
    /// the wrong side).
    pub(crate) fn drop_page(&mut self, from: usize, at: (f32, f32)) {
        let Some(id) = self.story.shown_work() else { return };
        let f = self.layout_frame();
        let Some((area, whole)) = self.manager_area(&f) else { return };
        let column = !whole && matches!(self.story.layout, ManagerLayout::Left | ManagerLayout::Right);
        let scroll = self.scroll.get(&ScrollId::Pages).copied().unwrap_or(0.0);
        let Some(w) = self.story.work_mut(id) else { return };
        let (_, view) = area.split_bottom(PM_BAR);
        let (cells, _) = lay_out(&w.work, view, w.zoom, scroll, column);
        let to = cells
            .iter()
            .find(|(c, _)| c.contains(at.0, at.1))
            .or_else(|| cells.iter().find(|(c, _)| c.y <= at.1 && at.1 <= c.bottom() && at.0 < c.x))
            .and_then(|(_, pages)| pages.iter().map(|p| p.file).min())
            .unwrap_or(w.work.pages.len());
        if !w.work.selected.contains(&from) {
            w.work.press(from, false, false);
        }
        let moved = w.work.move_selected(to);
        match moved {
            Ok(()) => self.write_work(id, &[]),
            Err(story::Refused::SpreadSplit) => self.tell(SPREAD_TEXT.to_owned()),
            Err(story::Refused::Uneven) => self.tell(UNEVEN_TEXT.to_owned()),
            Err(story::Refused::Damaged) => self.tell(crate::DAMAGED_TEXT.to_owned()),
            Err(story::Refused::Nothing) => {}
        }
        self.refresh_page_names();
        self.bump();
    }

    /// New's comic picture pressed: the comic page (from the illustration's name and values, GUESS
    /// for the name: "Comic" and the date, measured).
    pub(crate) fn comic_kind(&mut self, place: u8) {
        match (place, self.dialog.take()) {
            (2, Some(Dialog::NewCanvas(_))) => {
                let base = format!("Comic {}", super::dialog::today());
                let (names, _) = self.doc_names();
                let name = if names.contains(&base) {
                    (2..).map(|k| format!("{base} {k}")).find(|n| !names.contains(n)).unwrap_or(base)
                } else {
                    base
                };
                let mut n = NewComic::new(name);
                n.folder = self.story_folder.clone();
                self.dialog = Some(Dialog::Story(Box::new(StoryDialog::New(n))));
            }
            (0, Some(Dialog::Story(d))) if matches!(*d, StoryDialog::New(_)) => {
                self.dialog = Some(self.new_dialog());
            }
            // the animation kind: New's animation form (`ui::animation`)
            (5, Some(Dialog::Story(d))) if matches!(*d, StoryDialog::New(_)) => {
                let mut d = self.new_dialog();
                if let Dialog::NewCanvas(n) = &mut d {
                    n.animation = Some(crate::editor::animating::AnimationWork::default());
                    n.name = format!("Animation {}", super::dialog::today());
                }
                self.dialog = Some(d);
            }
            (_, d) => self.dialog = d,
        }
        self.scroll.insert(ScrollId::StoryDialog, 0.0);
        self.bump();
    }

    /// A Story action.
    pub(crate) fn story_action(&mut self, e: &mut Editor, a: StoryAction) {
        // no work open: the commands that make one ask for its folder first
        if self.story_single(a) {
            self.bump();
            return;
        }
        let id = self.story.shown_work();
        let chosen = self.story_page();
        match a {
            StoryAction::Kind(k) => self.comic_kind(k),
            StoryAction::SaveTo => self.ask_folder(),
            StoryAction::Spreads => {
                if let Some(Dialog::Story(d)) = self.dialog.as_mut() {
                    match d.as_mut() {
                        StoryDialog::New(n) => n.spreads = !n.spreads,
                        StoryDialog::AddPages(p) => p.spread = !p.spread,
                        _ => {}
                    }
                }
            }
            StoryAction::CoverPage => {
                if let Some(Dialog::Story(d)) = self.dialog.as_mut()
                    && let StoryDialog::New(n) = d.as_mut()
                {
                    n.cover = !n.cover;
                    if n.cover {
                        n.pages = n.pages.max(story::MOST_COVER_PAGES).next_multiple_of(2);
                        n.start = n.binding.leading().other();
                    }
                }
            }
            StoryAction::Bind(right) => {
                if let Some(Dialog::Story(d)) = self.dialog.as_mut() {
                    match d.as_mut() {
                        StoryDialog::New(n) => {
                            n.binding = if right { Binding::Right } else { Binding::Left };
                            if n.cover {
                                n.start = n.binding.leading().other();
                            }
                        }
                        StoryDialog::Create(c) => c.binding = if right { Binding::Right } else { Binding::Left },
                        _ => {}
                    }
                }
            }
            StoryAction::StartRight(right) => {
                if let Some(Dialog::Story(d)) = self.dialog.as_mut() {
                    match d.as_mut() {
                        StoryDialog::New(n) => n.start = if right { Side::Right } else { Side::Left },
                        StoryDialog::Create(c) => c.start = if right { Side::Right } else { Side::Left },
                        _ => {}
                    }
                }
            }
            StoryAction::DropEmpty => {
                if let Some(Dialog::Story(d)) = self.dialog.as_mut()
                    && let StoryDialog::Combine { drop_empty, .. } = d.as_mut()
                {
                    *drop_empty = !*drop_empty;
                }
            }
            StoryAction::BatchRange(r) => {
                if let Some(Dialog::BatchExport(b)) = self.dialog.as_mut()
                    && b.pages.is_some()
                {
                    b.range = r;
                }
            }
            StoryAction::BatchSplit => {
                if let Some(Dialog::BatchExport(b)) = self.dialog.as_mut()
                    && b.pages.is_some()
                {
                    b.split = !b.split;
                }
            }
            StoryAction::BatchComps => {
                if let Some(Dialog::BatchExport(b)) = self.dialog.as_mut()
                    && !b.comps.names.is_empty()
                {
                    b.comps.on = !b.comps.on;
                }
            }
            StoryAction::BatchCompNames => {
                if let Some(Dialog::BatchExport(b)) = self.dialog.as_mut()
                    && b.comps.on
                {
                    b.comps.named = !b.comps.named;
                }
            }
            StoryAction::ApplyComps => self.ask_apply_comps(e),
            StoryAction::ApplySelected(on) => {
                if let Some(Dialog::Story(d)) = self.dialog.as_mut()
                    && let StoryDialog::ApplyComps(a) = d.as_mut()
                {
                    a.selected = on && a.can_select;
                }
            }
            StoryAction::Layout(k) => {
                self.story.layout = ManagerLayout::ALL.get(usize::from(k)).copied().unwrap_or_default();
                self.sync_viewport(e);
            }
            StoryAction::AutoScroll => self.story.auto_scroll = !self.story.auto_scroll,
            StoryAction::CropMarks => self.story.marks = !self.story.marks,
            StoryAction::Information => self.story.information = !self.story.information,
            StoryAction::View(webtoon) => {
                if let Some(Dialog::Story(d)) = self.dialog.as_mut() {
                    if let StoryDialog::Create(c) = d.as_mut() {
                        c.webtoon = webtoon;
                    }
                } else if let Some(w) = id.and_then(|id| self.story.work_mut(id)) {
                    let way = w.work.wrap_left;
                    w.work.set_view(webtoon, way);
                    let id = w.id;
                    self.scroll.insert(ScrollId::Pages, 0.0);
                    self.write_work(id, &[]);
                }
            }
            StoryAction::WebtoonWay(left) => {
                if let Some(w) = id.and_then(|id| self.story.work_mut(id)) {
                    let webtoon = w.work.webtoon;
                    w.work.set_view(webtoon, left);
                    let id = w.id;
                    self.write_work(id, &[]);
                }
            }
            StoryAction::ExportWebtoon => self.ask_webtoon(e),
            StoryAction::WebtoonTick(k) => {
                if let Some(Dialog::Story(d)) = self.dialog.as_mut()
                    && let StoryDialog::Webtoon(x) = d.as_mut()
                {
                    x.tick(k);
                }
            }
            StoryAction::FolioTick(k) => {
                if let Some(Dialog::Story(d)) = self.dialog.as_mut()
                    && let StoryDialog::New(n) = d.as_mut()
                {
                    folio::toggle(&mut n.folio, k);
                }
            }
            StoryAction::Reorder(ctrl) => self.story.reorder_ctrl = ctrl,
            StoryAction::Zoom(up) => {
                if let Some(w) = id.and_then(|id| self.story.work_mut(id)) {
                    w.fit = false;
                    w.zoom = zoom_step(w.zoom, up);
                }
            }
            StoryAction::Fit => {
                if let Some(w) = id.and_then(|id| self.story.work_mut(id)) {
                    w.fit = !w.fit;
                }
            }
            StoryAction::PageManager => {
                if let Some(id) = id {
                    self.show_manager(e, id);
                }
            }
            StoryAction::OpenPage | StoryAction::OpenPageTab => {
                if let (Some(id), Some(i)) = (id, chosen) {
                    self.open_page(e, id, i, a == StoryAction::OpenPageTab);
                }
            }
            StoryAction::First | StoryAction::Previous | StoryAction::Next | StoryAction::Last => {
                if let Some(id) = id {
                    let count = self.story.work(id).map_or(0, |w| w.work.pages.len());
                    // (from the page still being read, where one is)
                    let chosen = self.story.page_asked(id).or(chosen);
                    let to = match a {
                        StoryAction::First => Some(0),
                        StoryAction::Previous => chosen.and_then(|i| i.checked_sub(1)),
                        StoryAction::Next => chosen.map(|i| i + 1).filter(|i| *i < count),
                        _ => count.checked_sub(1),
                    };
                    if let Some(to) = to {
                        self.go_to_page(e, id, to);
                    }
                }
            }
            StoryAction::Specific => {
                if let Some(id) = id {
                    // (measured: the box holds the page chosen or open, the range after it)
                    let w = self.story.work(id).map(|w| &w.work);
                    let now = chosen.zip(w).map_or(1, |(i, w)| w.number(i));
                    let count = w.map_or(1, Work::count);
                    self.dialog = Some(Dialog::Story(Box::new(StoryDialog::Specific(now.to_string(), count))));
                }
            }
            StoryAction::Add => {
                if let (Some(id), Some(i)) = (id, chosen) {
                    if let Some(w) = self.story.work_mut(id) {
                        let made = w.work.add_pages(Some(i), 1, false);
                        w.work.selected = made.first().copied().into_iter().collect();
                    }
                    self.write_work(id, &[]);
                }
            }
            StoryAction::Import => {
                if id.is_some() && chosen.is_some() {
                    self.requests.push(UiRequest::ImportPages);
                }
            }
            StoryAction::AddAdvanced => {
                if id.is_some() && chosen.is_some() {
                    self.dialog =
                        Some(Dialog::Story(Box::new(StoryDialog::AddPages(AddPages { count: 1, spread: false }))));
                }
            }
            StoryAction::Duplicate => {
                if let Some(id) = id {
                    self.choose_shown_page(id);
                    if let Some(w) = self.story.work_mut(id)
                        && w.work.duplicate_selected().is_ok()
                    {
                        self.write_work(id, &[]);
                    }
                }
            }
            StoryAction::Delete => {
                if id.is_some() && chosen.is_some() {
                    self.dialog = Some(Dialog::Story(Box::new(StoryDialog::Delete)));
                }
            }
            StoryAction::Combine => {
                if let (Some(id), Some(i)) = (id, chosen)
                    && let Some((a, b)) = self.story.work(id).and_then(|w| w.work.pair_of(i))
                    && let Some(w) = self.story.work(id)
                {
                    let (first, second) = (w.work.number(a), w.work.number(b));
                    self.dialog =
                        Some(Dialog::Story(Box::new(StoryDialog::Combine { first, second, drop_empty: true })));
                }
            }
            StoryAction::Split => {
                if let (Some(id), Some(i)) = (id, chosen) {
                    self.split_page(e, id, i, false);
                }
            }
            StoryAction::ProjectSettings => {
                if let Some(id) = id
                    && let Some(w) = self.story.work(id)
                {
                    let s = &w.work.setup;
                    let mut n = NewComic::new(w.work.name.clone());
                    n.trim = s.trim;
                    n.bleed = BLEEDS.iter().position(|b| (*b - s.bleed).abs() < 1e-6).unwrap_or(0);
                    n.dpi = s.dpi;
                    n.expression = usize::from(s.expression);
                    n.pages = w.work.count();
                    n.binding = w.work.binding;
                    n.start = w.work.start;
                    n.cover = w.work.cover;
                    n.folio = w.work.folio.clone();
                    n.project = Some(id);
                    self.dialog = Some(Dialog::Story(Box::new(StoryDialog::New(n))));
                    self.scroll.insert(ScrollId::StoryDialog, 0.0);
                }
            }
            StoryAction::PageSettings => {}
            StoryAction::SortNames => {
                if let Some(id) = id
                    && let Some(w) = self.story.work_mut(id)
                {
                    // the open pages' tabs follow their files to their new names
                    let old: Vec<String> = w.work.pages.iter().map(|p| p.file.clone()).collect();
                    let gone = w.work.sort_file_names();
                    let new: Vec<String> = w.work.pages.iter().map(|p| p.file.clone()).collect();
                    self.rename_page_tabs(id, &old, &new);
                    self.write_work(id, &gone);
                }
            }
        }
        self.bump();
    }

    /// In a page tab the page commands act on the open page: it is the one chosen.
    fn choose_shown_page(&mut self, id: u64) {
        if let TabKind::Page { file, .. } = self.story.shown.clone()
            && let Some(w) = self.story.work_mut(id)
            && let Some(i) = w.work.pages.iter().position(|p| p.file == file)
        {
            w.work.press(i, false, false);
        }
    }

    /// The story dialog's OK.
    pub(crate) fn story_ok(&mut self, e: &mut Editor, d: StoryDialog) {
        let id = self.story.shown_work();
        match d {
            StoryDialog::New(n) if n.project.is_some() => {
                let Some(id) = n.project else { return };
                let Some(w) = self.story.work_mut(id) else { return };
                let backup = w.work.clone();
                w.work.folio = n.folio.clone();
                w.work.binding = n.binding;
                w.work.start = n.start;
                let covered = if n.cover == w.work.cover { Ok(()) } else { w.work.set_cover(n.cover, false) };
                if w.work.cover {
                    w.work.start = w.work.binding.leading().other();
                }
                if let Err(why) = covered {
                    w.work = backup;
                    self.tell(if why == story::Refused::Uneven { UNEVEN_TEXT } else { SPREAD_TEXT }.to_owned());
                    return;
                }
                if !w.work.aligned() {
                    // measured: asked whether a page goes in at the start to keep the spreads
                    w.work = backup;
                    self.dialog = Some(Dialog::Story(Box::new(StoryDialog::AlignAsk(n))));
                    return;
                }
                // more pages: added at the end; fewer: not taken (ours: Delete Page takes pages)
                let count = w.work.count();
                if n.pages > count {
                    let last = w.work.pages.len().checked_sub(1);
                    w.work.add_pages(last, n.pages - count, false);
                }
                w.work.version += 1;
                w.work.unwritten = true;
                self.write_work(id, &[]);
                self.refresh_page_names();
            }
            StoryDialog::New(mut n) => match n.folder.clone() {
                // measured: the folder is asked for before the work is made
                None => {
                    n.waiting = true;
                    self.dialog = Some(Dialog::Story(Box::new(StoryDialog::New(n))));
                    self.ask_folder();
                }
                Some((folder, _)) => self.place_new(n, folder),
            },
            StoryDialog::AddPages(a) => {
                if let (Some(id), Some(i)) = (id, self.story_page()) {
                    if let Some(w) = self.story.work_mut(id) {
                        let made = w.work.add_pages(Some(i), a.count, a.spread);
                        w.work.selected = made.first().copied().into_iter().collect();
                    }
                    self.write_work(id, &[]);
                    self.refresh_page_names();
                }
            }
            StoryDialog::ApplyComps(a) => self.apply_comps(e, &a),
            StoryDialog::Specific(t, _) => {
                if let Some(id) = id
                    && let Some(n) = t.parse::<u32>().ok()
                    && let Some((i, _)) = self.story.work(id).and_then(|w| w.work.file_of(n))
                {
                    self.go_to_page(e, id, i);
                }
            }
            StoryDialog::AlignAsk(n) => {
                // a blank page first (measured: page0007.clip at the start), then the settings
                if let Some(id) = n.project
                    && let Some(w) = self.story.work_mut(id)
                {
                    w.work.folio = n.folio;
                    w.work.binding = n.binding;
                    w.work.start = n.start;
                    w.work.add_pages(None, 1, false);
                    w.work.version += 1;
                    w.work.unwritten = true;
                    self.write_work(id, &[]);
                    self.refresh_page_names();
                }
            }
            StoryDialog::Combine { drop_empty, .. } => {
                if let (Some(id), Some(i)) = (id, self.story_page()) {
                    self.combine_pages(e, id, i, drop_empty, false);
                }
            }
            StoryDialog::Delete => {
                if let Some(id) = id {
                    self.choose_shown_page(id);
                    self.delete_pages(e, id);
                }
            }
            StoryDialog::Create(c) => self.create_story_ok(e, c),
            StoryDialog::Webtoon(x) => self.webtoon_ok(e, x),
        }
        self.bump();
    }

    /// The folder asked for by New's comic page or for a work to open: true when it was theirs.
    pub(crate) fn story_folder_chosen(&mut self, e: &mut Editor, location: &str, shown: &str) -> bool {
        if let Some(cmc) = self.story.open_in.take() {
            self.read_work(cmc, location.to_owned());
            return true;
        }
        if self.place_folder(location) {
            return true;
        }
        let Some(Dialog::Story(d)) = self.dialog.as_mut() else { return false };
        if let StoryDialog::Create(c) = d.as_mut() {
            c.folder = Some((location.to_owned(), shown.to_owned()));
            self.story_folder = c.folder.clone();
            if c.waiting {
                c.waiting = false;
                if let Some(Dialog::Story(d)) = self.dialog.take() {
                    self.story_ok(e, *d);
                }
            }
            self.bump();
            return true;
        }
        if let StoryDialog::Webtoon(x) = d.as_mut() {
            x.folder = Some((location.to_owned(), shown.to_owned()));
            if std::mem::take(&mut x.waiting)
                && let Some(Dialog::Story(d)) = self.dialog.take()
            {
                self.story_ok(e, *d);
            }
            self.bump();
            return true;
        }
        let StoryDialog::New(n) = d.as_mut() else { return false };
        n.folder = Some((location.to_owned(), shown.to_owned()));
        self.story_folder = n.folder.clone();
        if n.waiting {
            n.waiting = false;
            if let Some(Dialog::Story(d)) = self.dialog.take() {
                self.story_ok(e, *d);
            }
        }
        self.bump();
        true
    }

    /// The work's page manager shown (its tab opened when it has none).
    pub(crate) fn show_manager(&mut self, e: &mut Editor, id: u64) {
        let kind = TabKind::Manager { work: id };
        if self.story.shown == kind {
            return;
        }
        if let Some(i) = self.tab_of(&kind) {
            self.switch_doc(e, i);
            self.story.shown = kind;
            return;
        }
        let name = self.story.work(id).map_or_else(String::new, |w| w.work.name.clone());
        // the manager's tab holds a canvas of its own the manager covers (ours)
        let doc = craftstudiopaint_engine::document::Document::new(1, 1, 72);
        self.add_doc(e, doc, &name, true, None, FileKind::Clip);
        self.set_shown_kind(kind);
    }

    /// The tab showing `kind`, when one does.
    pub(crate) fn tab_of(&self, kind: &TabKind) -> Option<usize> {
        if &self.story.shown == kind {
            return Some(self.active_tab);
        }
        self.tabs.iter().position(|t| &t.kind == kind)
    }

    /// The shown tab is `kind` (it and its entry in the tab bar).
    pub(crate) fn set_shown_kind(&mut self, kind: TabKind) {
        if let Some(t) = self.tabs.get_mut(self.active_tab) {
            t.kind = kind.clone();
        }
        self.story.shown = kind;
    }

    /// Page `i` of work `id` opened: in its own tab (`new_tab`, or when no page of the work shows),
    /// else in place of the page shown (measured: Open page changes the window to the page),
    /// that one kept open when it isn't saved.
    pub(crate) fn open_page(&mut self, e: &mut Editor, id: u64, i: usize, new_tab: bool) {
        let Some(file) = self.story.work(id).and_then(|w| w.work.pages.get(i)).map(|p| p.file.clone()) else {
            return;
        };
        let kind = TabKind::Page { work: id, file: file.clone() };
        // the page left for this one saved first, when Preferences asks; a save with something to ask
        // stays with it
        let leaving =
            matches!(&self.story.shown, TabKind::Page { work, .. } if *work == id) && self.story.shown != kind;
        let stored = leaving && e.prefs().more.save_page_left && self.unsaved(e);
        if stored {
            self.save_page(e);
            if self.dialog.is_some() {
                return;
            }
        }
        if let Some(t) = self.tab_of(&kind) {
            self.switch_doc(e, t);
            self.story.shown = kind;
            self.after_page_shown(e, id, i);
            return;
        }
        let Some(page) = self.story.work(id).and_then(|w| w.work.pages.get(i)).map(|p| p.bytes.clone()) else {
            return;
        };
        // (its file read, and the page made of it, while the interface goes on)
        if self.page_store.is_some() && !page.at_hand() {
            self.story.asked = Some((id, file.clone()));
            self.requests.push(UiRequest::ReadPage { work: id, file, new_tab });
            return;
        }
        self.page_read(e, id, &file, new_tab, stored, page.document());
    }

    /// Page `file` of work `id` as its file reads, opened as [`Ui::open_page`] asked (`stored`: the page shown
    /// was saved for it).
    pub(crate) fn page_read(
        &mut self,
        e: &mut Editor,
        id: u64,
        file: &str,
        new_tab: bool,
        stored: bool,
        read: Result<(Document, LayerId), String>,
    ) {
        self.story.asked = None;
        // (the work may have changed since it was asked for)
        let Some(w) = self.story.work(id) else { return };
        let Some(i) = w.work.pages.iter().position(|p| p.file == file) else { return };
        let (name, file) = (w.work.tab_name(i), file.to_owned());
        let kind = TabKind::Page { work: id, file: file.clone() };
        if let Some(t) = self.tab_of(&kind) {
            self.switch_doc(e, t);
            self.story.shown = kind;
            self.after_page_shown(e, id, i);
            return;
        }
        let doc = match read {
            Ok((doc, _)) => doc,
            Err(reason) => {
                self.tell(reason);
                return;
            }
        };
        let replace = !new_tab
            && matches!(&self.story.shown, TabKind::Page { work, .. } if *work == id)
            && (stored || !self.unsaved(e))
            && !self.tabs.is_empty();
        let old = self.active_tab;
        self.add_doc(e, doc, &name, true, None, FileKind::Clip);
        self.set_shown_kind(kind);
        if replace {
            self.replace_doc(e, old);
            self.story.shown = TabKind::Page { work: id, file };
        }
        self.after_page_shown(e, id, i);
    }

    fn after_page_shown(&mut self, e: &mut Editor, id: u64, i: usize) {
        if let Some(w) = self.story.work_mut(id) {
            w.work.press(i, false, false);
        }
        self.sync_viewport(e);
        e.fit();
    }

    /// Story › First / Previous / Next / Last / Specific Page: the page opened where a page shows,
    /// else chosen in the manager (the manual).
    fn go_to_page(&mut self, e: &mut Editor, id: u64, i: usize) {
        if matches!(self.story.shown, TabKind::Page { .. }) {
            self.open_page(e, id, i, false);
        } else {
            self.open_page(e, id, i, true);
        }
    }

    /// The pages' tabs named again (their numbers move as pages come and go).
    pub(crate) fn refresh_page_names(&mut self) {
        let name_of = |story: &StoryState, kind: &TabKind| match kind {
            TabKind::Page { work, file } => story
                .work(*work)
                .and_then(|w| w.work.pages.iter().position(|p| &p.file == file).map(|i| w.work.tab_name(i))),
            _ => None,
        };
        if let Some(n) = name_of(&self.story, &self.story.shown.clone()) {
            self.name = n;
        }
        for k in 0..self.tabs.len() {
            let kind = self.tabs.get(k).map(|t| t.kind.clone()).unwrap_or_default();
            if let Some(n) = name_of(&self.story, &kind)
                && let Some(t) = self.tabs.get_mut(k)
            {
                t.name = n;
            }
        }
    }

    /// After Sort page file names: the open pages' tabs follow their pages to their new names.
    fn rename_page_tabs(&mut self, id: u64, old: &[String], new: &[String]) {
        let follow = |kind: &mut TabKind| {
            if let TabKind::Page { work, file } = kind
                && *work == id
                && let Some(k) = old.iter().position(|o| o == file)
                && let Some(n) = new.get(k)
            {
                *file = n.clone();
            }
        };
        follow(&mut self.story.shown);
        for t in &mut self.tabs {
            follow(&mut t.kind);
        }
        self.refresh_page_names();
    }

    /// A document brought in by Import Page(s): a new page after the chosen one (each import after
    /// the last; the manual: the file copied into the work's folder as a page, the original left).
    #[cfg(test)]
    pub(crate) fn import_page(&mut self, doc: &craftstudiopaint_engine::document::Document, chosen: LayerId) {
        self.import_page_file(PageFile::new(crate::clip::write(doc, chosen)));
    }

    /// The same of a page's file.
    pub(crate) fn import_page_file(&mut self, bytes: PageFile) {
        let Some(id) = self.story.shown_work() else { return };
        let after = self.story_page();
        let Some(w) = self.story.work_mut(id) else { return };
        let i = w.work.insert_page(after, bytes);
        w.work.selected = [i].into_iter().collect();
        self.write_work(id, &[]);
        self.refresh_page_names();
        self.bump();
    }

    /// The chosen pages deleted (asked first), their files removed from the work's folder; an open
    /// page among them closes (refused while it isn't saved).
    fn delete_pages(&mut self, e: &mut Editor, id: u64) {
        let open_unsaved = self.story.work(id).is_some_and(|w| {
            w.work.selected.iter().any(|&i| {
                w.work.pages.get(i).is_some_and(|p| {
                    let kind = TabKind::Page { work: id, file: p.file.clone() };
                    self.tab_of(&kind).is_some_and(|t| self.doc_unsaved(e, t))
                })
            })
        });
        if open_unsaved {
            self.tell(OPEN_UNSAVED_TEXT.to_owned());
            return;
        }
        let Some(w) = self.story.work_mut(id) else { return };
        match w.work.delete_selected() {
            Ok(gone) => {
                for f in &gone {
                    self.close_page_tab(e, id, f);
                }
                self.write_work(id, &gone);
                self.refresh_page_names();
            }
            Err(story::Refused::SpreadSplit) => self.tell(SPREAD_TEXT.to_owned()),
            Err(story::Refused::Uneven) => self.tell(UNEVEN_TEXT.to_owned()),
            Err(story::Refused::Damaged) => self.tell(crate::DAMAGED_TEXT.to_owned()),
            Err(story::Refused::Nothing) => self.tell(LAST_PAGE_TEXT.to_owned()),
        }
    }

    /// A page's tab closed when it is open (it was saved).
    fn close_page_tab(&mut self, e: &mut Editor, id: u64, file: &str) {
        let kind = TabKind::Page { work: id, file: file.to_owned() };
        if let Some(t) = self.tab_of(&kind)
            && self.switch_doc(e, t)
        {
            self.story.shown = kind;
            self.close_doc(e);
        }
    }

    /// The two pages of the chosen page's cell made one spread (their documents: open ones as they
    /// stand, saved first: measured), the open ones closed.
    /// What of their files this app doesn't read is lost in the spread: asked first, unless `sure`.
    pub(super) fn combine_pages(&mut self, e: &mut Editor, id: u64, i: usize, drop_empty: bool, sure: bool) {
        let Some((a, b)) = self.story.work(id).and_then(|w| w.work.pair_of(i)) else { return };
        let docs = [a, b].map(|k| self.page_document(e, id, k));
        let [Some(first), Some(second)] = docs else {
            self.tell("The pages couldn't be read.".to_owned());
            return;
        };
        if !sure && let Some(what) = lost_remade(&[&first, &second]) {
            let why = format!("{what} Combine the pages all the same?");
            self.dialog = Some(Dialog::WorkAsk { why, then: Then::Combine { drop_empty } });
            return;
        }
        // (the file first: the pages' tabs are closed once there is one)
        let Some(made) = self.story.work(id).map(|w| w.work.combined_file(&first, &second, drop_empty)) else { return };
        let Ok(spread) = made else {
            self.tell(crate::DAMAGED_TEXT.to_owned());
            return;
        };
        let files: Vec<String> = [a, b]
            .iter()
            .filter_map(|k| self.story.work(id).and_then(|w| w.work.pages.get(*k)).map(|p| p.file.clone()))
            .collect();
        for f in &files {
            self.close_page_tab(e, id, f);
        }
        let Some(w) = self.story.work_mut(id) else { return };
        if w.work.put_combined(a, spread).is_ok() {
            let gone: Vec<String> = files.into_iter().filter(|f| !w.work.pages.iter().any(|p| &p.file == f)).collect();
            self.write_work(id, &gone);
            self.refresh_page_names();
        }
    }

    /// The chosen spread cut into its two pages (its open tab closed first); asked first as
    /// [`Ui::combine_pages`].
    pub(super) fn split_page(&mut self, e: &mut Editor, id: u64, i: usize, sure: bool) {
        let Some(doc) = self.page_document(e, id, i) else { return };
        if !sure && let Some(what) = lost_remade(&[&doc]) {
            let why = format!("{what} Split the pages all the same?");
            self.dialog = Some(Dialog::WorkAsk { why, then: Then::Split });
            return;
        }
        let Some(made) = self.story.work(id).map(|w| w.work.halved_files(&doc)) else { return };
        let Ok(pages) = made else {
            self.tell(crate::DAMAGED_TEXT.to_owned());
            return;
        };
        let file = self.story.work(id).and_then(|w| w.work.pages.get(i)).map(|p| p.file.clone()).unwrap_or_default();
        self.close_page_tab(e, id, &file);
        if let Some(w) = self.story.work_mut(id)
            && w.work.put_halves(i, pages).is_ok()
        {
            self.write_work(id, &[]);
            self.refresh_page_names();
        }
    }

    /// Page `i`'s document as it stands: its open tab's (the shown editor's or a parked one's),
    /// else read from its file.
    pub(crate) fn page_document(&self, e: &Editor, id: u64, i: usize) -> Option<Document> {
        self.page_source(e, id, i)?.document()
    }

    /// [`Ui::page_document`], a page's file still to be read.
    pub(crate) fn page_source(&self, e: &Editor, id: u64, i: usize) -> Option<PageSource> {
        let w = self.story.work(id)?;
        let page = w.work.pages.get(i)?;
        let kind = TabKind::Page { work: id, file: page.file.clone() };
        if self.story.shown == kind {
            return Some(PageSource::Open(Box::new(e.document().clone())));
        }
        if let Some(ed) = self.tabs.iter().find(|t| t.kind == kind).and_then(|t| t.editor.as_ref()) {
            return Some(PageSource::Open(Box::new(ed.document().clone())));
        }
        Some(PageSource::File(page.bytes.clone()))
    }

    /// A work's management file opened (`location` where it was read: a path, or the system's
    /// address): its pages read from the same folder; where the folder can't be told from the
    /// address, it is asked for.
    pub(crate) fn open_work_file(&mut self, name: &str, location: &str, bytes: &[u8]) {
        let listing = match story::read_cmc(bytes) {
            Ok(l) => l,
            Err(reason) => {
                self.tell(reason);
                return;
            }
        };
        let file = std::path::Path::new(name).file_name().and_then(|s| s.to_str()).unwrap_or(name).to_owned();
        let folder = (!location.contains("://"))
            .then(|| std::path::Path::new(location).parent().map(|p| p.to_string_lossy().into_owned()))
            .flatten();
        match folder {
            Some(folder) => {
                let time = self.file_time.take();
                let cmc = (file.clone(), Seen::of(bytes, time));
                self.story.reading = Some(Reading {
                    seen: HashMap::from([cmc]),
                    name: stem(&file),
                    folder: folder.clone(),
                    files: vec![None; listing.pages.len()],
                    listing: Some(listing.clone()),
                });
                for (f, _) in &listing.pages {
                    self.requests.push(UiRequest::ReadInFolder { folder: folder.clone(), name: f.clone() });
                }
            }
            None => {
                self.tell(PICK_FOLDER_TEXT.to_owned());
                self.ask_folder();
                self.story.open_in = Some(file);
            }
        }
        self.bump();
    }

    /// A work's folder picked (to open it): its management file read first, then its pages.
    fn read_work(&mut self, cmc: String, folder: String) {
        self.dialog = None;
        self.story.reading = Some(Reading {
            name: stem(&cmc),
            folder: folder.clone(),
            listing: None,
            files: Vec::new(),
            seen: HashMap::new(),
        });
        self.requests.push(UiRequest::ReadInFolder { folder, name: cmc });
    }

    /// A file asked for by `UiRequest::ReadInFolder` (none: it couldn't be read).
    #[cfg(test)]
    pub fn read_in_folder(&mut self, e: &mut Editor, name: &str, bytes: Option<Vec<u8>>) {
        self.folder_file(e, name, bytes.map(|b| PageFile::taken(b, None)));
    }

    /// The same, the file taken in already.
    pub(crate) fn folder_file(&mut self, e: &mut Editor, name: &str, bytes: Option<PageFile>) {
        let time = self.file_time.take();
        if self.strip_answer(e, name, bytes.is_some()) || self.place_answer(e, name, bytes.is_some()) {
            return;
        }
        let Some(mut r) = self.story.reading.take() else { return };
        let Some(bytes) = bytes else {
            self.tell(format!("{name} couldn't be read."));
            return;
        };
        r.seen.insert(name.to_owned(), bytes.seen(time));
        if r.listing.is_none() {
            match bytes.bytes().and_then(|b| story::read_cmc(&b)) {
                Ok(l) => {
                    for (f, _) in &l.pages {
                        self.requests.push(UiRequest::ReadInFolder { folder: r.folder.clone(), name: f.clone() });
                    }
                    r.files = vec![None; l.pages.len()];
                    r.listing = Some(l);
                    self.story.reading = Some(r);
                }
                Err(reason) => self.tell(reason),
            }
            return;
        }
        let Some(l) = r.listing.clone() else { return };
        if let Some(k) = l.pages.iter().position(|(f, _)| f == name)
            && let Some(slot) = r.files.get_mut(k)
        {
            *slot = Some(bytes);
        }
        if r.files.iter().all(Option::is_some) {
            let files = r.files.into_iter().flatten().collect();
            let mut work = Work::from_listing(&r.name, l, files);
            work.folder = Some(r.folder);
            // (measured: a work opened with its first page chosen)
            work.press(0, false, false);
            let id = self.story.add(work, r.seen);
            self.show_manager(e, id);
        } else {
            self.story.reading = Some(r);
        }
        self.bump();
    }

    /// Batch export's OK for a work: the export settings next, then the pages written.
    pub(crate) fn batch_pages(&self, b: &super::batch::BatchExport) -> Option<BatchPages> {
        let pages = b.pages?;
        let id = self.story.shown_work()?;
        let range = match b.range {
            1 => Range::Cover,
            2 => Range::Body(b.start, b.end),
            _ => Range::All,
        };
        (pages > 0).then_some(BatchPages { work: id, range, split: b.split })
    }

    /// A work's batch export, its settings done: each page (or spread, or half) into the folder,
    /// named as measured; a PDF all of them in one file.
    pub(crate) fn export_pages(
        &mut self,
        e: &Editor,
        x: &super::dialog::ExportSettings,
        folder: String,
        bp: BatchPages,
    ) {
        let Some(w) = self.story.work(bp.work) else { return };
        let items = w.work.export_items(bp.range, bp.split);
        if items.is_empty() {
            self.tell("No pages are in the range.".to_owned());
            return;
        }
        let options = Box::new(x.options.clone());
        let range = x.range.unwrap_or(0);
        self.story.range = range;
        let comps = std::mem::take(&mut self.story.batch_comps);
        // each folder's pages (a batch without comps: the one folder, the pages as they stand)
        let mut parts: Vec<(Option<String>, Vec<PageItem>)> = Vec::new();
        if comps.on {
            let has: HashMap<usize, Vec<String>> =
                items.iter().map(|i| (i.file, self.page_comps(e, bp.work, i.file))).collect();
            for (comp, sub) in comps.wanted() {
                let page = |item: &story::ExportItem| {
                    let there = has.get(&item.file).is_some_and(|h| h.contains(&comp));
                    (there || comps.others).then(|| PageItem { item: *item, comp: there.then(|| comp.clone()) })
                };
                parts.push((Some(sub), items.iter().filter_map(page).collect()));
            }
        } else {
            parts.push((None, items.into_iter().map(|item| PageItem { item, comp: None }).collect()));
        }
        let ending = x.kind.extension();
        let mut files = Vec::new();
        for (sub, items) in parts.into_iter().filter(|(_, items)| !items.is_empty()) {
            let named = |number: Option<&str>| match &sub {
                Some(sub) => format!("{sub}/{}.{ending}", comps.file_stem(&x.name, number, sub)),
                None => format!("{}.{ending}", CompExport::default().file_stem(&x.name, number, "")),
            };
            if x.kind == FileKind::Pdf {
                files.push((named(None), Job::Pdf { work: bp.work, items, options: options.clone(), range }));
                continue;
            }
            for item in items {
                let name = named(Some(&story::page_number(item.item.numbers)));
                files.push((name, Job::Export { work: bp.work, item, kind: x.kind, options: options.clone(), range }));
            }
        }
        self.write_batch(folder, files);
    }

    /// The files of a batch, the last of them saying it is done.
    fn write_batch(&mut self, folder: String, files: Vec<(String, Job)>) {
        if files.is_empty() {
            self.tell("No pages in the range have the layer comp.".to_owned());
            return;
        }
        let last = files.len() - 1;
        for (k, (name, job)) in files.into_iter().enumerate() {
            let after = if k == last { After::BatchDone } else { After::Nothing };
            self.push_job(FolderJob::new(folder.clone(), name, job, after));
        }
    }

    /// A single document's batch, its settings done: its one page, or one of each layer comp asked for.
    pub(super) fn batch_document(&mut self, e: &Editor, x: &super::dialog::ExportSettings, folder: String) {
        let comps = std::mem::take(&mut self.story.batch_comps);
        if !comps.on {
            let name = super::batch::batch_file_name(&x.name, x.kind);
            self.requests.push(UiRequest::SaveInFolder { folder, name, kind: x.kind });
            return;
        }
        let document = Arc::new(e.document_to_keep());
        let number = (x.kind != FileKind::Pdf).then_some("001");
        let file = |(comp, sub): (String, String)| {
            let name = format!("{sub}/{}.{}", comps.file_stem(&x.name, number, &sub), x.kind.extension());
            let (document, options) = (Arc::clone(&document), Box::new(x.options.clone()));
            (name, Job::Picture { document, comp, kind: x.kind, options })
        };
        let files = comps.wanted().into_iter().map(file).collect();
        self.write_batch(folder, files);
    }
}

/// A line from one point to another, in a colour.
pub type Line = ((f32, f32), (f32, f32), u32);

/// A page's crop marks on its canvas (measured on an A4 page at 600 dpi: the bleed's line #ABABCD,
/// the trim's and the inner border's #BCBCCD, the marks #9A9ACD, a pixel wide at any zoom): lines
/// in canvas pixels, each with its colour.
pub fn page_marks(setup: &PageSetup, width: u32, height: u32) -> Vec<Line> {
    let k = setup.dpi as f32 / 25.4;
    let (w, h) = (width as f32, height as f32);
    // a spread: the trims joined across both pages (GUESS: Align crop marks with no gap), each
    // page its own inner border
    let pages = if w > h * 1.2 && setup.canvas.0 < setup.canvas.1 { 2 } else { 1 };
    let (tw, th) = (setup.trim.0 as f32 * k * pages as f32, setup.trim.1 as f32 * k);
    let bleed = setup.bleed as f32 * k;
    let (tx, ty) = ((w - tw) / 2.0, (h - th) / 2.0);
    let mut out = Vec::new();
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, c: u32, out: &mut Vec<_>| {
        out.push(((x0, y0), (x1, y0), c));
        out.push(((x1, y0), (x1, y1), c));
        out.push(((x1, y1), (x0, y1), c));
        out.push(((x0, y1), (x0, y0), c));
    };
    rect(tx - bleed, ty - bleed, tx + tw + bleed, ty + th + bleed, 0xABABCD, &mut out);
    rect(tx, ty, tx + tw, ty + th, 0xBCBCCD, &mut out);
    let half = w / pages as f32;
    for p in 0..pages {
        let (iw, ih) = (setup.inner.0 as f32 * k, setup.inner.1 as f32 * k);
        let x0 = half * p as f32 + (half - iw) / 2.0;
        rect(x0, (h - ih) / 2.0, x0 + iw, (h + ih) / 2.0, 0xBCBCCD, &mut out);
    }
    // the corner marks: from the bleed's line outward 10 mm, kept 3.8 mm inside the canvas
    // (measured on the A4 page: 10 mm above the trim, 5.2 mm beside it), and the middle crosses
    // (20 mm long, 10.2 mm out from the trim: measured)
    let mark = 10.0 * k;
    let keep = 3.8 * k;
    let mc = 0x9A9ACD;
    let (l, r, t, b) = (tx, tx + tw, ty, ty + th);
    for x in [l, r] {
        out.push(((x, (t - bleed - mark).max(keep)), (x, t - bleed), mc));
        out.push(((x, b + bleed), (x, (b + bleed + mark).min(h - keep)), mc));
    }
    for y in [t, b] {
        out.push((((l - bleed - mark).max(keep), y), (l - bleed, y), mc));
        out.push(((r + bleed, y), ((r + bleed + mark).min(w - keep), y), mc));
    }
    let arm = 10.0 * k;
    let out_by = 10.2 * k;
    let (cx, cy) = (w / 2.0, h / 2.0);
    for (y, edge) in [(t - out_by, t - bleed), (b + out_by, b + bleed)] {
        out.push(((cx - arm, y), (cx + arm, y), mc));
        let far = if y < cy { (edge - mark).max(0.0) } else { (edge + mark).min(h) };
        out.push(((cx, far), (cx, edge), mc));
    }
    for (x, edge) in [(l - out_by, l - bleed), (r + out_by, r + bleed)] {
        out.push(((x, cy - arm), (x, cy + arm), mc));
        let far = if x < cx { (edge - mark).max(0.0) } else { (edge + mark).min(w) };
        out.push(((far, cy), (edge, cy), mc));
    }
    out
}

impl Ui {
    /// The open page's crop marks drawn over its canvas (View › Crop marks/Inner border: shown on
    /// a work's pages, measured).
    pub(crate) fn draw_page_marks(&self, out: &mut Out, e: &Editor, canvas: R) {
        let TabKind::Page { work, .. } = &self.story.shown else { return };
        self.draw_page_numbers(out, e, canvas);
        let Some(w) = self.story.work(*work).filter(|_| self.story.marks) else { return };
        let d = self.density.max(1e-3);
        let m = e.to_screen();
        let (cw, ch) = e.canvas_size();
        out.clip(canvas);
        for ((x0, y0), (x1, y1), c) in page_marks(&w.work.setup, cw, ch) {
            let a = m.apply(craftstudiopaint_engine::geom::Vec2::new(x0, y0));
            let b = m.apply(craftstudiopaint_engine::geom::Vec2::new(x1, y1));
            out.line(a.x / d, a.y / d, b.x / d, b.y / d, c, 1.0 / d);
        }
        out.unclip();
    }
}

/// A tab's words with its unsaved star: a work's page's after the work's name, before its
/// number (measured: "Comic 20261217* 3/6").
pub fn with_star(name: &str, star: &str, page: bool) -> String {
    match name.rsplit_once(' ') {
        Some((work, number)) if page && !star.is_empty() && number.contains('/') => format!("{work}{star} {number}"),
        _ => format!("{name}{star}"),
    }
}

/// A canvas size's name in the window's title (measured: "A4"), and a trim's ("B5 Size").
fn paper_name(mm: (f64, f64)) -> Option<&'static str> {
    TRIM_SIZES.iter().find(|s| (s.1 - mm.0).abs() < 0.01 && (s.2 - mm.1).abs() < 0.01).map(|s| s.0)
}

impl Ui {
    /// Whether tab `i` (in the tab bar's order) shows a work's page.
    pub(crate) fn tab_is_page(&self, i: usize) -> bool {
        let kind = if i == self.active_tab || self.tabs.len() < 2 {
            &self.story.shown
        } else {
            self.tabs.get(i).map_or(&TabKind::Document, |t| &t.kind)
        };
        matches!(kind, TabKind::Page { .. })
    }

    /// The window's title over a work's page (measured: "Comic 20261217 2/4 (A4 210.00 x 297.00mm
    /// Trim size:B5 Size 182.00 x 257.00mm 600dpi 18.9%) - <app>"; the star after the work's name).
    pub(crate) fn page_title(&self, e: &Editor, star: &str) -> Option<String> {
        let TabKind::Page { work, .. } = &self.story.shown else { return None };
        let w = self.story.work(*work)?;
        let s = &w.work.setup;
        let d = e.document();
        // the setup's own millimetres where the page is its size (a spread twice as wide), else
        // from its pixels
        let k = 25.4 / f64::from(d.dpi.max(1));
        let (cw, ch) = if (d.width, d.height) == s.pixels(false) {
            s.canvas
        } else if (d.width, d.height) == s.pixels(true) {
            (s.canvas.0 * 2.0, s.canvas.1)
        } else {
            (f64::from(d.width) * k, f64::from(d.height) * k)
        };
        let named = |n: Option<&str>| n.map_or_else(String::new, |n| format!("{n} "));
        let canvas = named(paper_name((cw, ch)).map(|n| n.trim_end_matches(" Size")));
        let trim = named(paper_name(s.trim));
        Some(format!(
            "{} ({canvas}{cw:.2} x {ch:.2}mm Trim size:{trim}{:.2} x {:.2}mm {}dpi {:.1}%)  - {}",
            with_star(&self.name, star, true),
            s.trim.0,
            s.trim.1,
            d.dpi,
            e.zoom() * 100.0,
            crate::APP_NAME
        ))
    }
}

fn stem(file: &str) -> String {
    std::path::Path::new(file).file_stem().and_then(|s| s.to_str()).unwrap_or(file).to_owned()
}

/// Our notices (no facts on the reference's words).
pub const SPREAD_TEXT: &str = "A two-page spread would no longer start on its spread's first side.";
/// (Ours: the manual only says an odd count can't have a cover.)
pub const UNEVEN_TEXT: &str = "A work with a cover keeps an even number of pages, four at least.";
pub const LAST_PAGE_TEXT: &str = "A work keeps at least one page.";
pub const OPEN_UNSAVED_TEXT: &str = "Save the open pages first.";
pub const PAGES_OPEN_TEXT: &str = "Close the work's open pages first.";
pub const PICK_FOLDER_TEXT: &str = "Choose the work's folder to open it.";

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> PageSetup {
        PageSetup {
            canvas: (21.0, 29.7),
            dpi: 72,
            trim: (18.0, 25.0),
            bleed: 1.0,
            inner: (15.0, 21.0),
            ..Default::default()
        }
    }

    #[test]
    fn the_managers_cells_are_laid_as_measured() {
        // measured at 150 %: cells 219 x 183 px from 8 px in, 17 px apart; an A4 page 88 x 124 px,
        // 14 px from the cell's side, 15 px between a spread's two, 29 px down
        let w =
            Work::new("Comic", PageSetup { canvas: (210.0, 297.0), ..small() }, Binding::Left, Side::Right, 4, false);
        let area = R::new(0.0, 0.0, 1500.0 / 1.5, 900.0 / 1.5);
        let (cells, height) = lay_out(&w, area, PM_PAGE_H, 0.0, false);
        let px = |v: f32| (v * 1.5 * 10.0).round() / 10.0;
        assert_eq!(cells.len(), 3);
        let (c0, p0) = &cells[0];
        assert_eq!((px(c0.x), px(c0.y), px(c0.w), px(c0.h)), (8.0, 8.0, 219.0, 183.0));
        // page 1 alone on its cell's right
        assert_eq!(p0.len(), 1);
        assert_eq!(
            (px(p0[0].page.x), px(p0[0].page.y), px(p0[0].page.w), px(p0[0].page.h)),
            (125.0, 37.0, 88.0, 124.0)
        );
        let (c1, p1) = &cells[1];
        assert_eq!(px(c1.x), 8.0 + 219.0 + 17.0);
        assert_eq!(px(p1[0].page.x - c1.x), 14.0);
        assert_eq!(px(p1[1].page.x - p1[0].page.right()), 15.0);
        assert_eq!(p1.iter().map(|p| p.numbers[0].0).collect::<Vec<_>>(), [2, 3]);
        // page 4 on the last cell's left
        assert_eq!(px(cells[2].1[0].page.x - cells[2].0.x), 14.0);
        // the chosen ground: 5 px beyond the page, 4 px in from the cell's top and foot
        let g = p1[0].ground;
        assert_eq!((px(p1[0].page.x - g.x), px(g.y - c1.y), px(c1.bottom() - g.bottom())), (5.0, 4.0, 4.0));
        assert_eq!(px(height), 8.0 * 2.0 + 183.0);
        // a narrower area wraps the cells
        let (cells, _) = lay_out(&w, R::new(0.0, 0.0, 300.0, 600.0), PM_PAGE_H, 0.0, false);
        assert!(cells[1].0.y > cells[0].0.y);
        // a column stacks them, 17 px apart down
        let (cells, _) = lay_out(&w, area, PM_PAGE_H, 0.0, true);
        assert_eq!(px(cells[1].0.y - cells[0].0.bottom()), 17.0);
    }

    #[test]
    fn a_spread_file_fills_its_cell_with_a_number_under_each_half() {
        let w = Work::new("Comic", small(), Binding::Left, Side::Right, 4, true);
        let (cells, _) = lay_out(&w, R::new(0.0, 0.0, 1000.0, 600.0), PM_PAGE_H, 0.0, false);
        let (cell, pages) = &cells[1];
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].numbers.iter().map(|n| n.0).collect::<Vec<_>>(), [2, 3]);
        assert!((pages[0].page.w - (cell.w - 2.0 * PM_SIDE)).abs() < 1e-3);
        // bound on the right the page read first is on the right half
        let w = Work::new("Comic", small(), Binding::Right, Side::Left, 3, true);
        let (cells, _) = lay_out(&w, R::new(0.0, 0.0, 1000.0, 600.0), PM_PAGE_H, 0.0, false);
        let spread = &cells.iter().find(|(_, p)| p.first().is_some_and(|q| q.numbers.len() == 2)).unwrap().1[0];
        assert!(spread.numbers[0].1.x > spread.numbers[1].1.x);
    }

    #[test]
    fn new_comic_values_and_sizes_are_as_measured() {
        let n = NewComic::new("Comic 20261217".into());
        assert_eq!((n.trim, n.bleed, n.dpi, n.expression, n.pages), ((182.0, 257.0), 0, 600, 2, 8));
        assert_eq!((n.binding, n.start, n.spreads), (Binding::Left, Side::Right, false));
        assert_eq!(n.setup(), PageSetup::default());
        let mut d = StoryDialog::New(n);
        assert_eq!(d.size(), (1359.0 / 1.5, 1297.0 / 1.5));
        assert!(d.set_field(FieldId::DialogAmount, "4"));
        assert_eq!(d.field_text(FieldId::DialogAmount).as_deref(), Some("4"));
        assert!(d.set_field(FieldId::DialogAmount, "100000"));
        assert_eq!(d.field_text(FieldId::DialogAmount).as_deref(), Some("999"));
        // colour takes 350 or 600 dpi, monochrome 600 or 1200 (the manual)
        assert!(d.choose(ChoiceId::AdjustList(EXPRESSION_LIST), 0));
        assert_eq!(d.choices(ChoiceId::AdjustList(DPI_LIST)).unwrap().0, ["350 dpi", "600 dpi"]);
        assert!(d.choose(ChoiceId::AdjustList(SIZE_LIST), 0));
        let StoryDialog::New(n) = &d else { panic!() };
        assert_eq!(n.trim, (210.0, 297.0));
        let mut n = n.clone();
        n.folder = Some(("C:/works".into(), "C:\\works".into()));
        assert_eq!(n.save_to(), "C:\\works\\Comic 20261217");
    }

    #[test]
    fn a_pages_crop_marks_stand_as_measured() {
        // measured on an A4 page at 600 dpi (4961 x 7016): the bleed's line 9 mm in, the trim 14
        // mm, the inner border 30.5 mm; the marks above the trim from 5 mm down to the bleed
        let s = PageSetup::default();
        let lines = page_marks(&s, 4961, 7016);
        let k = 600.0 / 25.4;
        let near = |a: f32, b: f32| (a - b).abs() < 2.0;
        let vertical_at = |x: f32, c: u32| lines.iter().any(|l| l.2 == c && near(l.0.0, x) && near(l.1.0, x));
        assert!(vertical_at(9.0 * k, 0xABABCD));
        assert!(vertical_at(14.0 * k, 0xBCBCCD));
        assert!(vertical_at(30.5 * k + 0.5, 0xBCBCCD));
        assert!(
            lines
                .iter()
                .any(|l| l.2 == 0x9A9ACD && near(l.0.0, 14.0 * k) && near(l.0.1, 5.0 * k) && near(l.1.1, 15.0 * k))
        );
        // the top cross: 20 mm across at 9.8 mm down, in the middle
        assert!(lines.iter().any(|l| l.2 == 0x9A9ACD && near(l.0.1, 9.8 * k) && near(l.1.0 - l.0.0, 20.0 * k)));
        // a spread's trim across both pages
        let spread = page_marks(&s, 9921, 7016);
        let x = (9921.0 - 364.0 * k) / 2.0;
        assert!(spread.iter().any(|l| l.2 == 0xBCBCCD && near(l.0.0, x) && near(l.1.0, x)));
    }

    #[test]
    fn a_pages_tab_and_title_read_as_measured() {
        assert_eq!(with_star("Comic 20261217 3/6", "*", true), "Comic 20261217* 3/6");
        assert_eq!(with_star("Comic 20261217 3/6", "", true), "Comic 20261217 3/6");
        assert_eq!(with_star("Illustration 1", "*", false), "Illustration 1*");
        assert_eq!(paper_name((210.0, 297.0)), Some("A4 Size"));
        assert_eq!(paper_name((182.0, 257.0)), Some("B5 Size"));
        assert_eq!(paper_name((100.0, 100.0)), None);
    }

    #[test]
    fn the_manager_draws_a_cell_for_each_spread_with_its_pages_pictures_and_numbers() {
        let w = OpenWork {
            id: 1,
            work: Work::new("Comic", small(), Binding::Left, Side::Right, 4, false),
            seen: HashMap::new(),
            gone: Vec::new(),
            zoom: PM_PAGE_H,
            fit: false,
        };
        let mut out = Out::default();
        let area = R::new(100.0, 50.0, 900.0, 600.0);
        let th = super::super::theme::ThemeKind::Dark.colours();
        let pictures: Vec<(u64, u64)> = (0..4).map(|i| (PAGE_THUMB + i, 7)).collect();
        draw_manager(&mut out, &w, area, 0.0, false, None, &pictures, None, true, 1.0, th);
        let rects = |c: u32| {
            out.shapes
                .iter()
                .filter(|s| matches!(s, super::super::Shape::Rect { colour, .. } if colour & 0xFF_FFFF == c))
                .count()
        };
        assert_eq!(rects(PM_CELL), 3);
        assert_eq!(rects(PM_BACK), 1);
        // the ground over the area, the foot bar under it (measured: 28 px)
        let back = out
            .shapes
            .iter()
            .find_map(|s| match s {
                super::super::Shape::Rect { y, h, colour, .. } if colour & 0xFF_FFFF == PM_BACK => Some((*y, *h)),
                _ => None,
            })
            .unwrap();
        assert_eq!(back, (50.0, 600.0 - PM_BAR));
        let images = out.shapes.iter().filter(|s| matches!(s, super::super::Shape::Image { .. })).count();
        assert_eq!(images, 4);
        let pages = out.hits.iter().filter(|h| matches!(h.1, Hit::Page(_))).count();
        assert_eq!(pages, 4);
    }

    #[test]
    fn the_managers_pages_show_their_crop_marks_and_inner_border() {
        let setup = setup_for((182.0, 257.0), 5.0, 72, 0);
        let w = OpenWork {
            id: 1,
            work: Work::new("Comic", setup.clone(), Binding::Left, Side::Right, 4, false),
            seen: HashMap::new(),
            gone: Vec::new(),
            zoom: PM_PAGE_H,
            fit: false,
        };
        let mut out = Out::default();
        let th = super::super::theme::ThemeKind::Dark.colours();
        let pictures: Vec<(u64, u64)> = (0..4).map(|i| (PAGE_THUMB + i, 7)).collect();
        draw_manager(&mut out, &w, R::new(100.0, 50.0, 900.0, 600.0), 0.0, false, None, &pictures, None, true, 1.0, th);
        let pictures: Vec<R> = out
            .shapes
            .iter()
            .filter_map(|s| match s {
                super::super::Shape::Image { x, y, w, h, .. } => Some(R::new(*x, *y, *w, *h)),
                _ => None,
            })
            .collect();
        assert_eq!(pictures.len(), 4);
        let lines: Vec<Line> = out
            .shapes
            .iter()
            .filter_map(|s| match s {
                super::super::Shape::Line { x0, y0, x1, y1, colour, .. } => {
                    Some(((*x0, *y0), (*x1, *y1), colour & 0xFF_FFFF))
                }
                _ => None,
            })
            .filter(|l| [0xABABCD, 0xBCBCCD, 0x9A9ACD].contains(&l.2))
            .collect();
        // measured: the bleed's line, the trim and the inner border round each page, the marks
        assert_eq!(lines.iter().filter(|l| l.2 == 0xABABCD).count(), 4 * 4, "a bleed line round each page");
        assert_eq!(lines.iter().filter(|l| l.2 == 0xBCBCCD).count(), 4 * 8, "a trim and an inner border on each");
        assert_eq!(lines.iter().filter(|l| l.2 == 0x9A9ACD).count(), 4 * 16, "8 corner marks and 4 crosses on each");
        let inside = |p: (f32, f32)| pictures.iter().any(|r| r.inset(-0.01).contains(p.0, p.1));
        assert!(lines.iter().all(|l| inside(l.0) && inside(l.1)), "every line on its page");
        // the trim about each picture's middle, its width the trim's share of the canvas
        let first = pictures[0];
        let across: Vec<f32> = lines
            .iter()
            .filter(|l| l.2 == 0xBCBCCD && first.contains(l.0.0, l.0.1) && (l.0.1 - l.1.1).abs() < 1e-3)
            .map(|l| (l.1.0 - l.0.0).abs())
            .collect();
        let widest = across.iter().copied().fold(0.0f32, f32::max);
        let (pw, _) = setup.pixels(false);
        let want = first.w * (182.0 * 72.0 / 25.4) / pw as f32;
        assert!((widest - want).abs() < 0.05, "trim {widest} on a page {} wide, wanted {want}", first.w);
        let middle = lines
            .iter()
            .filter(|l| l.2 == 0xBCBCCD && first.contains(l.0.0, l.0.1) && (l.1.0 - l.0.0 - widest).abs() < 1e-3)
            .map(|l| (l.0.0 + l.1.0) / 2.0)
            .next()
            .unwrap_or(0.0);
        assert!((middle - (first.x + first.w / 2.0)).abs() < 0.05, "trim's middle {middle} in {first:?}");
    }

    #[test]
    fn zoom_steps_stay_in_their_limits() {
        assert!(zoom_step(PM_ZOOM.1, true) <= PM_ZOOM.1);
        assert!(zoom_step(PM_ZOOM.0, false) >= PM_ZOOM.0);
        assert!(zoom_step(PM_PAGE_H, true) > PM_PAGE_H);
    }
}
