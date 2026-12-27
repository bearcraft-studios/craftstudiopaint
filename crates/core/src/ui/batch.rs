//! File › Export multiple pages (measured): the Batch export dialog (where, which format, the
//! files' names, which pages), the Export PDF format dialog that follows a PDF's settings, and
//! the export preview that follows an export's settings when its preview is ticked.

use super::FileKind;
use super::dialog::ExportSettings;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, SliderId};
use super::icons::Icon;
use super::layout::TEXT;
use super::story::StoryAction;
use super::theme::Theme;

/// The Batch export dialog's state (measured defaults: the document's name as the prefix, PNG).
#[derive(Clone, Debug, PartialEq)]
pub struct BatchExport {
    pub kind: FileKind,
    /// The folder chosen (the system's address for it) and how it shows.
    pub folder: Option<String>,
    pub shown: String,
    pub prefix: String,
    /// OK was pressed before a folder was chosen: it goes on once one is.
    pub waiting: bool,
    /// A work's pages' count (its page range then live), none for a single document.
    pub pages: Option<u32>,
    /// The page range: 0 all, 2 the body pages from `start` to `end` (measured rows; 1, the
    /// cover, greyed without one).
    pub range: u8,
    pub start: u32,
    pub end: u32,
    /// The work has a cover (the cover page range is live then).
    pub cover: bool,
    /// Split spread pages (measured: ticked at first, kept).
    pub split: bool,
    pub comps: CompExport,
}

/// Batch export's layer comps rows: each comp's pictures go into a folder named after it (the official
/// help).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompExport {
    /// Export layer comps (measured: unticked).
    pub on: bool,
    /// The comps there are in the pages, by name, each once.
    pub names: Vec<String>,
    /// The one written (none: all of them).
    pub one: Option<usize>,
    /// Pages without the comp are written as they stand (else not at all: measured first).
    pub others: bool,
    /// Include layer comp in file names (measured: unticked), and before the page's number.
    pub named: bool,
    pub name_first: bool,
}

impl CompExport {
    pub fn of(names: Vec<String>) -> CompExport {
        CompExport { names, ..CompExport::default() }
    }

    /// The comps written: each one's name and its folder's.
    pub fn wanted(&self) -> Vec<(String, String)> {
        if !self.on {
            return Vec::new();
        }
        let folders = comp_folders(&self.names);
        let all = self.names.iter().cloned().zip(folders).enumerate();
        all.filter(|(k, _)| self.one.is_none_or(|one| one == *k)).map(|(_, c)| c).collect()
    }

    /// The name, without its ending, of the file of a page of comp folder `folder` (`number`: the page's, none
    /// for a PDF; the parts joined as the names measured are).
    pub fn file_stem(&self, prefix: &str, number: Option<&str>, folder: &str) -> String {
        let comp = self.named.then_some(folder);
        let parts = if self.name_first { [Some(prefix), comp, number] } else { [Some(prefix), number, comp] };
        parts.into_iter().flatten().collect::<Vec<_>>().join("_")
    }
}

/// The folders for comps of `names`, in the same order: what a file system takes, no two alike.
fn comp_folders(names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in names {
        let bad = |c: char| c.is_control() || "/\\:*?\"<>|".contains(c);
        let plain: String = name.chars().map(|c| if bad(c) { '_' } else { c }).take(80).collect();
        let plain = plain.trim().trim_matches('.').trim();
        let plain = if plain.is_empty() { "Layer comp" } else { plain };
        let taken = |n: &String| out.iter().any(|o| o.to_lowercase() == n.to_lowercase());
        let more = (2..).map(|n| format!("{plain} {n}"));
        let free = std::iter::once(plain.to_owned()).chain(more).find(|n| !taken(n));
        out.push(free.unwrap_or_default());
    }
    out
}

/// The formats Batch export writes (measured list order), with their names in it.
pub const BATCH_FORMATS: [(FileKind, &str); 9] = [
    (FileKind::Bmp, ".bmp (BMP)"),
    (FileKind::Jpeg, ".jpg (JPEG)"),
    (FileKind::Png, ".png (PNG)"),
    (FileKind::Tiff, ".tif (TIFF)"),
    (FileKind::Tga, ".tga (Targa)"),
    (FileKind::Webp, ".webp (WebP)"),
    (FileKind::Psb, ".psb(Photoshop Big Document)"),
    (FileKind::Psd, ".psd(Photoshop Document)"),
    (FileKind::Pdf, ".pdf(PDF format)"),
];
pub const BATCH_FORMAT_LIST: u8 = 120;
pub const PDF_LAYOUT_LIST: u8 = 121;
pub const PDF_COMPRESSION_LIST: u8 = 122;
/// The layer comps rows' lists: the comp, the pages without one, and what comes first in the names.
pub const COMP_LIST: u8 = 123;
pub const COMP_OTHERS_LIST: u8 = 124;
pub const COMP_NAMES_LIST: u8 = 125;
pub const COMP_OTHERS: [&str; 2] = ["Do not export", "Export in current state"];
pub const COMP_NAMES: [&str; 2] = ["Page number + layer comp name", "Layer comp name + page number"];

impl BatchExport {
    /// The file a page is written to (measured: the prefix and the page's number, "_001"; a PDF
    /// the prefix alone, its pages in one file).
    pub fn file_name(&self) -> String {
        let number = (self.kind != FileKind::Pdf).then_some("001");
        let comp = self.comps.wanted().into_iter().next().map(|c| c.1);
        let stem = comp.map_or_else(
            || CompExport::default().file_stem(&self.prefix, number, ""),
            |c| self.comps.file_stem(&self.prefix, number, &c),
        );
        format!("{stem}.{}", self.kind.extension())
    }

    fn format_name(&self) -> &'static str {
        BATCH_FORMATS.iter().find(|(k, _)| *k == self.kind).map_or(".png (PNG)", |f| f.1)
    }
}

/// The file a batch writes a page to from prefix `prefix` (see [`BatchExport::file_name`]).
pub fn batch_file_name(prefix: &str, kind: FileKind) -> String {
    BatchExport {
        kind,
        folder: None,
        shown: String::new(),
        prefix: prefix.to_owned(),
        waiting: false,
        pages: None,
        range: 0,
        start: 1,
        end: 1,
        cover: false,
        split: true,
        comps: CompExport::default(),
    }
    .file_name()
}

/// The Export PDF format dialog: the export's settings so far and the PDF's own.
#[derive(Clone, Debug, PartialEq)]
pub struct PdfDialog {
    pub settings: ExportSettings,
}

/// The export preview: the export about to be written, at a zoom (none: fitted).
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewDialog {
    pub settings: ExportSettings,
    pub zoom: Option<f32>,
    /// How far the picture is scrolled from the view's middle, units (across, down).
    pub scroll: (f32, f32),
    /// The first fit button: lit once pressed (measured), the picture fitted as it turns on and
    /// the zoom kept as it turns off.
    pub fit_lock: bool,
    /// The written file's size in bytes, for the formats whose quality the preview sets (none:
    /// shown as dashes, as measured for a PNG).
    pub size: Option<usize>,
    /// The quality's popup slider open (its button beside the field).
    pub quality_popup: bool,
}

impl PreviewDialog {
    /// The preview of the export `settings` describe, fitted, its file not yet sized.
    pub fn new(settings: ExportSettings) -> PreviewDialog {
        PreviewDialog { settings, zoom: None, scroll: (0.0, 0.0), fit_lock: false, size: None, quality_popup: false }
    }

    /// The quality the preview's field sets: a JPEG's, a WebP's when its file's size comes first
    /// (the field is live for those; greyed for the rest, as measured for a PNG).
    pub fn quality(&self) -> Option<u8> {
        let o = &self.settings.options;
        match self.settings.kind {
            FileKind::Jpeg => Some(o.quality),
            FileKind::Webp if o.small_webp => Some(o.webp_quality),
            _ => None,
        }
    }

    /// The field typed: the quality set (1 to 100, as the settings' own field).
    pub fn set_quality(&mut self, text: &str) {
        let Some(v) = crate::numbers::number(text) else { return };
        let q = v.round().clamp(1.0, 100.0) as u8;
        let o = &mut self.settings.options;
        match self.settings.kind {
            FileKind::Jpeg => o.quality = q,
            FileKind::Webp if o.small_webp => o.webp_quality = q,
            _ => {}
        }
    }

    /// The file size's line: kilobytes (1024 bytes) to two places, or dashes (the measured
    /// forms).
    pub fn size_text(&self) -> String {
        match (self.quality(), self.size) {
            (Some(_), Some(n)) => format!("{:4.2} [KByte]", n as f64 / 1024.0),
            _ => "----- [KByte]".to_owned(),
        }
    }
}

/// The preview's `Action::PreviewZoom` that opens or closes the quality's popup slider.
pub const QUALITY_POPUP: u8 = 6;

/// The quality's popup slider's panel in the preview `r` (over the field, ours).
pub fn quality_popup_rect(r: R) -> R {
    R::new(r.x + 560.0 / 1.5, r.y + 488.0 / 1.5, 200.0 / 1.5 + 60.0, 50.0 / 1.5)
}

/// The popup slider's track (1 at its left end, 100 at its right).
pub fn quality_track(r: R) -> R {
    let p = quality_popup_rect(r);
    R::new(p.x + 10.0, p.y + 6.0, p.w - 20.0, p.h - 12.0)
}

/// The quality at `tx` along the popup slider's track (a whole number, 1 to 100).
pub fn quality_at(tx: f32) -> u8 {
    (1.0 + tx.clamp(0.0, 1.0) * 99.0).round() as u8
}

/// The preview's title: its zoom, with the picture's size and resolution when the output's size is
/// given in pixels or by its resolution (ours: when; the forms read).
pub fn preview_title(p: &PreviewDialog, picture: (u32, u32), zoom: f32) -> String {
    let o = &p.settings.options;
    match o.size {
        crate::files::OutputSize::Pixels(..) | crate::files::OutputSize::Dpi(_) => {
            let dpi = o.out_dpi(p.settings.doc.2);
            format!("Export preview({} x {}px {}dpi {:.1}%)", picture.0, picture.1, dpi, zoom * 100.0)
        }
        crate::files::OutputSize::Scale(_) => format!("Export preview({:.1}%)", zoom * 100.0),
    }
}

/// How far past the picture the preview scrolls on each side, a share of the view, with each
/// thumb `PREVIEW_THUMB_SHORT` shorter than its share of the track (fitted to four measured
/// thumbs of a 1600 × 1200 picture: 205 of 493 px across and 185 of 470 down at 39.2 %, 130 and
/// 113 at 100 %, all centred; each within half a pixel).
pub const PREVIEW_MARGIN: f32 = 0.75;
pub const PREVIEW_THUMB_SHORT: f32 = 2.0;

/// The zoom slider's knob middle, px at 150 % from the dialog's left: measured at 87.5 for 39.2 %
/// and 97.5 for 100 %; a log scale through both (the slider's ends not measured), kept on its
/// wedge.
pub fn preview_knob_px(zoom: f32) -> f32 {
    (97.5 + PREVIEW_KNOB_K * zoom.max(1e-4).ln()).clamp(PREVIEW_KNOB_ENDS.0, PREVIEW_KNOB_ENDS.1)
}

/// The knob's px (at 150 %) for each step of the zoom by e, and the ends its middle keeps to.
const PREVIEW_KNOB_K: f32 = 10.0 / 0.936_493;
const PREVIEW_KNOB_ENDS: (f32, f32) = (31.0, 133.0);

/// The zoom a press or drag at share `tx` along the slider's wedge (28 to 137 px at 150 %) sets:
/// the knob's scale undone, within the canvas's zoom limits (ours: the slider's ends not
/// measured).
pub fn preview_slider_zoom(tx: f32) -> f32 {
    let px = (28.0 + tx.clamp(0.0, 1.0) * 109.0).clamp(PREVIEW_KNOB_ENDS.0, PREVIEW_KNOB_ENDS.1);
    ((px - 97.5) / PREVIEW_KNOB_K).exp().clamp(crate::editor::MIN_ZOOM_STEP, crate::editor::MAX_ZOOM_STEP)
}

/// The zoom the third fit button sets: the picture at its print size, an inch of it an inch of
/// the screen at the display resolution set, else at 72 dpi (ours: the measured 100 % for a
/// 72 dpi picture with none set).
pub fn preview_print_zoom(display_dpi: Option<f32>, picture_dpi: u32) -> f32 {
    let screen = display_dpi.filter(|d| d.is_finite() && *d > 0.0).unwrap_or(72.0);
    (screen / picture_dpi.max(1) as f32).clamp(crate::editor::MIN_ZOOM_STEP, crate::editor::MAX_ZOOM_STEP)
}

/// The next zoom step in (`up`) or out from `now` on the scale list `steps` (ours: the canvas's
/// list, the preview's view being the canvas's kind), the list's end staying.
pub fn preview_step(steps: &[f32], now: f32, up: bool) -> f32 {
    let next = if up {
        steps.iter().copied().find(|z| *z > now * 1.001).or(steps.last().copied())
    } else {
        steps.iter().rev().copied().find(|z| *z < now / 1.001).or(steps.first().copied())
    };
    next.unwrap_or(now)
}

/// The preview's inner view (inside its scroll bars) and its two tracks (across, down), measured
/// at 150 %: the across bar 18 px tall from 252 to 744 px under a view from 24, the down bar 12 px
/// wide.
pub fn preview_bars(view: R) -> (R, R, R) {
    let inner = R::new(view.x, view.y, view.w - 8.0, view.h - 12.0);
    let across = R::new(view.x + 228.0 / 1.5, inner.bottom(), inner.right() - view.x - 228.0 / 1.5, 12.0);
    (inner, across, R::new(inner.right(), view.y, 8.0, inner.h))
}

/// The scroll limits and thumb of one axis: the picture `p` long in a view `v` long, scrolled
/// `s` from the middle; gives the scroll kept in bounds and the thumb's start and end as shares.
pub fn preview_axis(p: f32, v: f32, s: f32) -> (f32, f32, f32) {
    let margin = PREVIEW_MARGIN * v;
    let extent = (p + 2.0 * margin).max(v).max(1e-3);
    let reach = ((extent - v) / 2.0).max(0.0);
    let s = s.clamp(-reach, reach);
    let start = (extent - v) / 2.0 - s;
    let share = |x: f32| (x / extent).clamp(0.0, 1.0);
    (s, share(start), share(start + v))
}

/// A drag of `d` units along a track `track` long moves the scroll by the extent's share.
pub fn preview_scrolled(p: f32, v: f32, s: f32, d: f32, track: f32) -> f32 {
    let extent = (p + 2.0 * PREVIEW_MARGIN * v).max(v);
    preview_axis(p, v, s - d * extent / track.max(1.0)).0
}

/// The preview's view box inside a dialog at `r` (measured: from 24, 52 to 757, 540 px at 150 %).
pub fn preview_view(r: R) -> R {
    R::new(r.x + 16.0, r.y + 34.7, 488.7, 325.3)
}

/// How much the preview shows of the picture, device pixels a pixel: as zoomed, else fitted in
/// the view inside its scroll bars (measured: 39.2 % for 1600 × 1200 at 150 %).
pub fn preview_zoom(p: &PreviewDialog, view: R, picture: (u32, u32), density: f32) -> f32 {
    p.zoom.unwrap_or_else(|| {
        let (w, h) = (picture.0.max(1) as f32, picture.1.max(1) as f32);
        let inner = preview_bars(view).0;
        (inner.w * density / w).min(inner.h * density / h).max(0.001)
    })
}

fn title_bar(out: &mut Out, r: R, title: &str, th: &Theme) {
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

fn button(out: &mut Out, b: R, label: &str, action: Option<Action>, chosen: bool, th: &Theme) {
    out.round(b, if chosen { th.chosen } else { th.field }, 2.0);
    out.text(b, label.to_owned(), TEXT, if action.is_some() { th.text } else { th.text_disabled }, Align::Centre);
    match action {
        Some(a) => out.hit(b, Hit::Act(a)),
        None => out.hit(b, Hit::Block),
    }
}

fn field_box(out: &mut Out, b: R, text: String, id: Option<FieldId>, typing: Option<FieldId>, th: &Theme) {
    out.rect(b, if id.is_some() { th.list } else { th.field });
    if id.is_some() {
        out.outline(b, th.splitter, 1.0, 0.0);
    }
    if id.is_none() || typing != id {
        let colour = if id.is_some() { th.text } else { th.text_disabled };
        out.clip(b);
        out.text(R::new(b.x + 4.0, b.y, b.w - 6.0, b.h), text, TEXT, colour, Align::Left);
        out.unclip();
    }
    if let Some(id) = id {
        out.hit(b, Hit::Field(id));
    }
}

fn dropdown(out: &mut Out, b: R, text: &str, id: Option<ChoiceId>, th: &Theme) {
    out.round(b, th.field, 2.0);
    let colour = if id.is_some() { th.text } else { th.text_disabled };
    out.text(R::new(b.x, b.y, b.w - 18.0, b.h), text.to_owned(), TEXT, colour, Align::Centre);
    out.icon(R::new(b.right() - 20.0, b.y, 18.0, b.h), Icon::ChevronDown, 14.0, th.icon);
    match id {
        Some(c) => out.hit(b, Hit::Choice(c)),
        None => out.hit(b, Hit::Block),
    }
}

fn check(out: &mut Out, x: f32, y: f32, on: bool, label: &str, th: &Theme) {
    let b = R::new(x, y - 7.3, 14.7, 14.7);
    out.rect(b, th.field);
    if on {
        out.icon(b, Icon::Check, 12.0, th.text_disabled);
    }
    out.text(R::new(x + 17.3, y - 9.0, 300.0, 18.0), label.to_owned(), TEXT, th.text_disabled, Align::Left);
}

fn header(out: &mut Out, x: f32, y: f32, right: f32, label: &str, th: &Theme) {
    out.text(R::new(x, y - 9.0, 260.0, 18.0), label.to_owned(), TEXT, th.text, Align::Left);
    out.hline(x + super::build::text_width(label, TEXT) + 2.0, right, y, th.separator);
}

/// The Batch export dialog, laid out as measured (849 × 1004 px at 150 %).
pub fn batch(out: &mut Out, r: R, b: &BatchExport, th: &Theme, typing: Option<FieldId>) {
    let u = |px: f32| px / 1.5;
    title_bar(out, r, "Batch export", th);
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + u(x), r.y + u(y), u(w), u(h));
    out.rect(at(22.0, 52.0, 668.0, 931.0), th.list);
    button(out, at(706.0, 52.0, 120.0, 36.0), "OK", Some(Action::DialogOk), true, th);
    button(out, at(706.0, 97.0, 120.0, 36.0), "Cancel", Some(Action::DialogCancel), false, th);
    let (lx, right) = (r.x + u(39.0), r.x + u(652.0));
    let label = |out: &mut Out, x_right: f32, y: f32, text: &str, live: bool| {
        out.text(
            R::new(r.x + u(x_right) - 220.0, r.y + u(y) - 9.0, 220.0, 18.0),
            text.to_owned(),
            TEXT,
            if live { th.text } else { th.text_disabled },
            Align::Right,
        );
    };
    out.text(R::new(lx, r.y + u(80.0) - 9.0, 200.0, 18.0), "Export folder:".to_owned(), TEXT, th.text, Align::Left);
    field_box(out, at(39.0, 98.0, 555.0, 36.0), b.shown.clone(), None, typing, th);
    let pick = at(602.0, 98.0, 36.0, 36.0);
    out.round(pick, th.field, 2.0);
    out.icon(pick, Icon::Open, 16.0, th.icon);
    out.hit(pick, Hit::Act(Action::BatchFolder));
    header(out, lx, r.y + u(162.0), right, "File settings", th);
    label(out, 218.0, 200.0, "File format:", true);
    dropdown(out, at(227.0, 181.0, 374.0, 36.0), b.format_name(), Some(ChoiceId::AdjustList(BATCH_FORMAT_LIST)), th);
    check(out, r.x + u(229.0), r.y + u(238.0), true, "Combine and export image", th);
    check(out, r.x + u(229.0), r.y + u(275.0), false, "Write text to file", th);
    label(out, 218.0, 319.0, "File name:", true);
    let shown_name = b.file_name();
    let shown_name = shown_name.rsplit_once('.').map_or(shown_name.clone(), |(stem, _)| stem.to_owned());
    field_box(out, at(227.0, 300.0, 419.0, 37.0), shown_name, None, typing, th);
    label(out, 218.0, 371.0, "File prefix:", true);
    field_box(out, at(227.0, 353.0, 419.0, 36.0), b.prefix.clone(), Some(FieldId::DialogName), typing, th);
    // layer comps (measured: unticked, the rows under it greyed until it is ticked; ours: nothing to tick
    // where no page has one)
    let c = &b.comps;
    let any = (!c.names.is_empty()).then_some(StoryAction::BatchComps);
    let lc = at(40.0, 406.0, 22.0, 22.0);
    super::story::check(out, lc, c.on, "Export layer comps", any, th);
    out.hline(
        lc.right() + 4.0 + super::build::text_width("Export layer comps", TEXT) + 4.0,
        right,
        lc.y + lc.h / 2.0,
        th.separator,
    );
    label(out, 222.0, 462.0, "Layer comp :", c.on);
    let list = |live: bool, id: u8| live.then_some(ChoiceId::AdjustList(id));
    let one = c.one.and_then(|k| c.names.get(k)).map_or("All", String::as_str);
    dropdown(out, at(231.0, 444.0, 415.0, 36.0), if c.on { one } else { "" }, list(c.on, COMP_LIST), th);
    label(out, 293.0, 515.0, "Pages without layer comps:", c.on);
    let others = if c.others { COMP_OTHERS[1] } else { COMP_OTHERS[0] };
    dropdown(out, at(302.0, 496.0, 344.0, 37.0), others, list(c.on, COMP_OTHERS_LIST), th);
    let named = c.on.then_some(StoryAction::BatchCompNames);
    let row = at(70.0, 550.0, 22.0, 22.0);
    super::story::check(out, row, c.named, "Include layer comp in file names", named, th);
    let format = c.on && c.named;
    label(out, 263.0, 605.0, "File name format(Y):", format);
    let names = if c.name_first { COMP_NAMES[1] } else { COMP_NAMES[0] };
    dropdown(out, at(272.0, 587.0, 374.0, 36.0), names, list(format, COMP_NAMES_LIST), th);
    // the pages: a single document's one page, all of it; a work's range live (measured: All,
    // the cover greyed without one, the body pages from and to; Split spread pages)
    header(out, lx, r.y + u(650.0), right, "Page range", th);
    let work = b.pages.is_some();
    for (y, name, k) in [(687.0, "All", 0u8), (725.0, "Only cover page", 1), (800.0, "Only body pages", 2)] {
        let (cx, cy) = (r.x + u(81.0), r.y + u(y));
        let on = b.range == k;
        let live = k == 0 || (work && (k == 2 || (k == 1 && b.cover)));
        out.ring(cx, cy, 6.7, if live { th.icon } else { th.separator }, 1.0);
        if on {
            out.disc(cx, cy, 3.7, th.text);
        }
        let words = R::new(r.x + u(96.0), cy - 9.0, 200.0, 18.0);
        out.text(words, name.to_owned(), TEXT, if live { th.text } else { th.text_disabled }, Align::Left);
        if live && work {
            let w = super::build::text_width(name, TEXT) + 4.0;
            out.hit(
                R::new(cx - 8.0, cy - 9.0, words.x - cx + 8.0 + w, 18.0),
                Hit::Act(Action::Story(StoryAction::BatchRange(k))),
            );
        }
    }
    dropdown(out, at(107.0, 744.0, 314.0, 35.0), "", None, th);
    let body = work && b.range == 2;
    label(out, 258.0, 843.0, "Start page(B):", body);
    let (start, end) = if work { (b.start, b.end) } else { (1, 1) };
    let id = |k: u8| body.then_some(FieldId::Adjust(k));
    field_box(out, at(264.0, 826.0, 74.0, 35.0), start.to_string(), id(0), typing, th);
    label(out, 258.0, 897.0, "End page:", body);
    field_box(out, at(264.0, 878.0, 74.0, 35.0), end.to_string(), id(1), typing, th);
    if work {
        let x = r.x + u(64.0);
        let y = r.y + u(943.0);
        let bx = R::new(x, y - 7.3, 14.7, 14.7);
        out.rect(bx, th.field);
        if b.split {
            out.icon(bx, Icon::Check, 12.0, th.text);
        }
        let words = "Split spread pages";
        out.text(R::new(x + 17.3, y - 9.0, 300.0, 18.0), words.to_owned(), TEXT, th.text, Align::Left);
        let w = 17.3 + super::build::text_width(words, TEXT) + 4.0;
        out.hit(R::new(x, y - 9.0, w, 18.0), Hit::Act(Action::Story(StoryAction::BatchSplit)));
    } else {
        check(out, r.x + u(64.0), r.y + u(943.0), false, "Split spread pages", th);
    }
}

impl BatchExport {
    /// The range's page numbers typed (`k`: 0 the start, 1 the end), kept within the work's pages.
    pub fn set_page(&mut self, k: u8, text: &str) {
        let Some(count) = self.pages else { return };
        let Some(v) = crate::numbers::number(text).filter(|v| *v >= 0.0).map(|v| v.round() as u32) else { return };
        let v = v.clamp(1, count.max(1));
        if k == 0 {
            self.start = v;
        } else {
            self.end = v;
        }
    }
}

/// The Export PDF format dialog, laid out as measured (906 × 323 px at 150 %).
pub fn pdf(out: &mut Out, r: R, p: &PdfDialog, th: &Theme, typing: Option<FieldId>) {
    let u = |px: f32| px / 1.5;
    title_bar(out, r, "Export PDF format", th);
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + u(x), r.y + u(y), u(w), u(h));
    button(out, at(774.0, 45.0, 119.0, 28.0), "OK", Some(Action::DialogOk), true, th);
    button(out, at(774.0, 84.0, 119.0, 26.0), "Cancel", Some(Action::DialogCancel), false, th);
    let info = &p.settings.options.pdf;
    let rows = [
        ("Title:", &info.title, 45.0),
        ("Subject:", &info.subject, 92.0),
        ("Author:", &info.author, 138.0),
        ("Keywords:", &info.keywords, 185.0),
    ];
    for (i, (name, value, y)) in rows.into_iter().enumerate() {
        out.text(
            R::new(r.x + u(12.0), r.y + u(y + 18.0) - 9.0, 80.0, 18.0),
            name.to_owned(),
            TEXT,
            th.text,
            Align::Left,
        );
        field_box(out, at(128.0, y, 636.0, 37.0), value.clone(), Some(FieldId::Adjust(i as u8)), typing, th);
    }
    out.text(
        R::new(r.x + u(12.0), r.y + u(247.0) - 9.0, 80.0, 18.0),
        "Page Layout:".to_owned(),
        TEXT,
        th.text,
        Align::Left,
    );
    let layout = crate::pdf::LAYOUTS.get(usize::from(info.layout)).map_or("Single Page", |l| l.0);
    dropdown(out, at(128.0, 231.0, 636.0, 32.0), layout, Some(ChoiceId::AdjustList(PDF_LAYOUT_LIST)), th);
    out.text(
        R::new(r.x + u(12.0), r.y + u(291.0) - 9.0, 80.0, 18.0),
        "Compression(D):".to_owned(),
        super::layout::words_text(TEXT - 1.0),
        th.text,
        Align::Left,
    );
    let comp = crate::pdf::COMPRESSIONS.get(usize::from(info.compression)).map_or("ZIP", |c| c.0);
    dropdown(out, at(128.0, 275.0, 636.0, 32.0), comp, Some(ChoiceId::AdjustList(PDF_COMPRESSION_LIST)), th);
}

/// The export preview, laid out as measured (916 × 644 px at 150 %): the picture in a dark view
/// with its zoom under it, the format's quality and file size greyed beside, OK and Cancel.
pub fn preview(
    out: &mut Out,
    r: R,
    p: &PreviewDialog,
    picture: (u32, u32),
    density: f32,
    image: Option<(u64, u64)>,
    th: &Theme,
    typing: Option<FieldId>,
) {
    let u = |px: f32| px / 1.5;
    let zoom = preview_zoom(p, preview_view(r), picture, density);
    title_bar(out, r, &preview_title(p, picture, zoom), th);
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + u(x), r.y + u(y), u(w), u(h));
    button(out, at(773.0, 52.0, 119.0, 28.0), "OK", Some(Action::DialogOk), true, th);
    button(out, at(773.0, 97.0, 119.0, 28.0), "Cancel", Some(Action::DialogCancel), false, th);
    let view = preview_view(r);
    out.rect(view, th.pick(0x2C2C2C, th.surround));
    out.outline(view, th.splitter, 1.0, 0.0);
    // the scroll bars: their tracks and thumbs (where the view sits along all it can scroll over)
    let (inner, across, down) = preview_bars(view);
    let (w, h) = (picture.0 as f32 * zoom / density, picture.1 as f32 * zoom / density);
    let (sx, h0, h1) = preview_axis(w, inner.w, p.scroll.0);
    let (sy, v0, v1) = preview_axis(h, inner.h, p.scroll.1);
    let (inset, short) = (1.0 / 1.5, PREVIEW_THUMB_SHORT / 2.0);
    out.rect(across, th.scroll_track);
    let thumb = R::new(
        across.x + across.w * h0 + short,
        across.y + inset,
        across.w * (h1 - h0) - 2.0 * short,
        across.h - 2.0 * inset,
    );
    out.round(thumb, th.scroll_thumb, thumb.h / 2.0);
    out.hit(across, Hit::Slider(SliderId::PreviewScroll(false)));
    out.rect(down, th.scroll_track);
    let thumb =
        R::new(down.x + inset, down.y + down.h * v0 + short, down.w - 2.0 * inset, down.h * (v1 - v0) - 2.0 * short);
    out.round(thumb, th.scroll_thumb, thumb.w / 2.0);
    out.hit(down, Hit::Slider(SliderId::PreviewScroll(true)));
    if let Some((id, version)) = image {
        let pic = R::new(inner.x + (inner.w - w) / 2.0 + sx, inner.y + (inner.h - h) / 2.0 + sy, w, h);
        out.clip(inner);
        out.image(pic, id, version);
        out.unclip();
    }
    // the zoom (measured at 150 %): a wedge from 28, 550 px to 136, 571 (rims #848484 top and
    // left, #7D7D7D right and bottom, a #313131 ramp rising to the right) under a 6 × 30 px knob
    // (#8A8A8A round #676767), its number, out, in, 100 %, and the three fits
    let wedge = at(28.0, 550.0, 109.0, 22.0);
    let px1 = u(1.0);
    for i in 0..107 {
        let top = wedge.bottom() - px1 - (wedge.h - 2.0 * px1) * (i as f32 + 0.5) / 107.0;
        out.rect(R::new(wedge.x + px1 * (1.0 + i as f32), top, px1, wedge.bottom() - px1 - top), th.track);
    }
    out.rect(R::new(wedge.x, wedge.y, wedge.w, px1), th.pick(0x848484, 0xA3A3A3));
    out.rect(R::new(wedge.x, wedge.y, px1, wedge.h), th.pick(0x848484, 0xA3A3A3));
    out.rect(R::new(wedge.right() - px1, wedge.y, px1, wedge.h), th.pick(0x7D7D7D, 0x959595));
    out.rect(R::new(wedge.x, wedge.bottom() - px1, wedge.w, px1), th.pick(0x7D7D7D, 0x959595));
    let knob = at(preview_knob_px(zoom) - 3.0, 546.0, 6.0, 30.0);
    let [rim, fill] = th.knob;
    out.rect(knob, rim);
    out.rect(knob.inset(px1), fill);
    out.hit(R::new(wedge.x, knob.y, wedge.w, knob.h), Hit::Slider(SliderId::PreviewZoom));
    out.text(at(150.0, 549.0, 60.0, 24.0), format!("{:.1}", zoom * 100.0), TEXT, th.text, Align::Centre);
    if p.fit_lock {
        out.rect(at(334.0, 546.0, 42.0, 30.0), th.chosen);
    }
    for (x, icon, action) in [
        (225.0, Icon::ZoomOut, Action::PreviewZoom(0)),
        (266.0, Icon::ZoomIn, Action::PreviewZoom(1)),
        (308.0, Icon::ActualSize, Action::PreviewZoom(2)),
        (354.0, Icon::Fit, Action::PreviewZoom(4)),
        (396.0, Icon::Fit, Action::PreviewZoom(3)),
        (432.0, Icon::Fit, Action::PreviewZoom(5)),
    ] {
        let b = R::new(r.x + u(x) - 11.0, r.y + u(561.0) - 11.0, 22.0, 22.0);
        out.icon(b, icon, 16.0, th.icon);
        out.hit(b, Hit::Act(action));
    }
    out.vline(r.x + u(457.0), r.y + u(545.0), r.y + u(625.0), th.separator);
    // the quality, live for the formats it changes, and the written file's size
    let quality = p.quality();
    let colour = if quality.is_some() { th.text } else { th.text_disabled };
    out.text(at(472.0, 552.0, 120.0, 26.0), "Quality:".to_owned(), TEXT, colour, Align::Left);
    let shown = quality.map_or_else(|| "100".to_owned(), |q| q.to_string());
    field_box(out, at(622.0, 545.0, 98.0, 37.0), shown, quality.map(|_| FieldId::Adjust(0)), typing, th);
    // the quality's popup slider: its button beside the field, the slider over it while open
    let pop = at(722.0, 545.0, 30.0, 37.0);
    out.round(pop, th.field, 2.0);
    out.icon(pop, Icon::ChevronDown, 14.0, if quality.is_some() { th.icon } else { th.text_disabled });
    out.hit(pop, if quality.is_some() { Hit::Act(Action::PreviewZoom(QUALITY_POPUP)) } else { Hit::Block });
    if let (Some(q), true) = (quality, p.quality_popup) {
        let panel = quality_popup_rect(r);
        out.rect_a(R::new(panel.x + 2.0, panel.y + 2.0, panel.w, panel.h), 0x5000_0000, 2.0);
        out.rect(panel, th.bar);
        out.outline(panel, th.menu_rim, 1.0, 0.0);
        let track = quality_track(r);
        out.rect(R::new(track.x, track.y + track.h / 2.0 - 2.0, track.w, 4.0), th.scroll_track);
        let kx = track.x + track.w * f32::from(q.saturating_sub(1)) / 99.0;
        out.round(R::new(kx - 4.0, track.y, 8.0, track.h), th.scroll_thumb, 2.0);
        out.hit(track, Hit::Slider(SliderId::PreviewQuality));
    }
    out.text(at(472.0, 597.0, 120.0, 26.0), "File size".to_owned(), TEXT, colour, Align::Left);
    out.text(at(607.0, 597.0, 160.0, 26.0), p.size_text(), TEXT, colour, Align::Left);
}
