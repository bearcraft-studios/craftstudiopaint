//! The advanced tool settings window (the tool settings' wrench): the sub tool's stroke, its
//! categories at the left and the chosen one's rows at the right, each row with its eye (shown in
//! the tool settings palette or not), "Show category", and reset / save as default at its foot. It
//! floats over the window without holding it (measured: strokes can be drawn while it is open) and
//! is moved by its title bar.

use super::Ui;
use super::adjust::{button, checkbox};
use super::draw::{Align, Out, R};
use super::hits::{Action, Hit, ScrollId, ToggleId};
use super::icons::Icon;
use super::images;
use super::layout::TEXT;
use super::palettes::{scroll_list, setting_row};
use super::theme::Theme;
use crate::detail::{self, CATEGORIES};
use crate::editor::Editor;

/// The window at first (measured 608 × 870 px at 150 %), units.
pub const SIZE: (f32, f32) = (405.3, 580.0);
/// The title bar's and the frame's sizes (27 and 8 px).
const TITLE: f32 = 18.0;
const FRAME: f32 = 5.3;
/// The categories' rows (32 px apart, the chosen one 30 px tall) and the settings' rows (44 px
/// apart, 34 px tall), a separator's extra (8 px).
const CATEGORY_ROW: f32 = 21.3;
const ROW: f32 = 29.3;
const ROW_BOX: f32 = 22.7;
const SEPARATOR: f32 = 5.3;
/// The list's width (x 9…211 px) and the description band's height (75 px).
const LIST_W: f32 = 135.3;
const BAND: f32 = 50.0;
/// The stroke's band (98 px).
const PREVIEW: f32 = 65.3;
/// The help box under the rows, and the foot (the check and the two 28 px buttons).
const HELP: f32 = 70.0;
const FOOT: f32 = 44.0;

/// The window's state: where it is (from the area's top left) and the category shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Advanced {
    pub at: (f32, f32),
    pub category: u8,
}

impl Advanced {
    /// Opened in the middle of `area`.
    pub fn new(area: R) -> Advanced {
        let at = (((area.w - SIZE.0) / 2.0).max(0.0), ((area.h - SIZE.1) / 2.0).max(0.0));
        Advanced { at, category: 0 }
    }

    /// The window's rectangle in `area`, its title bar kept inside.
    pub fn rect(&self, area: R) -> R {
        let h = SIZE.1.min(area.h);
        let x = (area.x + self.at.0).clamp(area.x - SIZE.0 + 60.0, area.right() - 60.0);
        let y = (area.y + self.at.1).clamp(area.y, (area.bottom() - TITLE).max(area.y));
        R::new(x, y, SIZE.0, h)
    }
}

/// Our own few words on each category (the band over its rows).
const ABOUT: [&str; 19] = [
    "How big the tip is.",
    "How the paint goes onto the layer.",
    "How the colour wanders, dab by dab or stroke by stroke.",
    "How smooth the stroke's edge is.",
    "Saved tip shapes.",
    "The tip's picture, hardness, squash and angle.",
    "Tips scattered round the stroke.",
    "How tips follow one another along the stroke.",
    "A paper's grain in the paint.",
    "A second tip shaping the first.",
    "The second tip's picture and angle.",
    "The second tip scattered.",
    "How the second tip's dabs follow one another.",
    "A paper's grain in the second tip.",
    "A darker rim round the paint.",
    "What the eraser takes.",
    "How the pen's path is smoothed and finished.",
    "How strokes grow in and fade out.",
    "Keeping the paint inside lines.",
];

/// Draws the window when it is open.
pub fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, th: &Theme) {
    let Some(a) = ui.advanced else { return };
    let r = a.rect(ui.area);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    out.hit(r, Hit::Block);
    let title = R::new(r.x, r.y, r.w, TITLE);
    out.text(title, "Advanced Tool Settings", TEXT, th.text_dim, Align::Centre);
    out.hit(title, Hit::AdvancedMove);
    let close = R::new(title.right() - TITLE - 2.0, title.y, TITLE, TITLE);
    out.icon(close, Icon::Close, 11.0, th.icon);
    out.hit(close, Hit::Act(Action::AdvancedClose));
    let inner = R::new(r.x + FRAME, r.y + TITLE + 2.0, r.w - 2.0 * FRAME, r.h - TITLE - 2.0 - FRAME);
    out.rect(inner, th.bar);
    // the stroke: its left half on light grey, its right half on the body (measured)
    let band = R::new(inner.x + 1.0, inner.y, inner.w - 2.0, PREVIEW);
    out.rect(R::new(band.x, band.y, band.w / 2.0, band.h), 0xB4B4B4);
    let v = ui.images.want(images::ADVANCED_PREVIEW, band.w, band.h, ui.density, e.revision() / 64, 0.0);
    out.image(band, images::ADVANCED_PREVIEW, v);
    let name = e.tools().sub_tool().name.clone();
    let chip = R::new(band.x, band.y, super::build::text_width(&name, TEXT) + 6.0, 15.0);
    out.rect(chip, 0x5A5A5A);
    out.text(chip, name, TEXT, th.text, Align::Centre);
    let body_top = band.bottom() + 1.5;
    let foot_top = inner.bottom() - FOOT;
    // the categories
    let list = R::new(inner.x + 1.0, body_top, LIST_W, foot_top - body_top);
    out.rect(list, th.list);
    for (i, (label, indented)) in CATEGORIES.iter().enumerate() {
        let row = R::new(list.x + 1.3, list.y + 1.0 + i as f32 * CATEGORY_ROW, list.w - 2.6, CATEGORY_ROW - 1.3);
        if row.bottom() > list.bottom() {
            break;
        }
        let hit = Hit::AdvancedCategory(i as u8);
        if i == usize::from(a.category) {
            out.rect(row, th.chosen);
        } else if ui.hover == Some(hit) {
            out.rect(row, th.hover);
        }
        let x = row.x + if *indented { 8.0 } else { 2.0 };
        out.text(R::new(x, row.y, row.right() - x, row.h), *label, TEXT, th.text, Align::Left);
        out.hit(row, hit);
    }
    // the page: its band, its rows, the help box
    let page = R::new(list.right() + 1.0, body_top, inner.right() - list.right() - 2.0, foot_top - body_top);
    let about = R::new(page.x, page.y, page.w, BAND);
    out.rect(about, th.bar);
    let c = usize::from(a.category).min(CATEGORIES.len() - 1);
    out.text(
        R::new(about.x + 4.0, about.y + 4.0, about.w - 8.0, 18.0),
        ABOUT.get(c).copied().unwrap_or(""),
        TEXT,
        th.text,
        Align::Left,
    );
    let rows_r = R::new(page.x, about.bottom(), page.w, page.h - BAND - HELP);
    out.rect(rows_r, th.list);
    let rows = detail::rows(e, c);
    let content: f32 = rows.iter().map(|r| ROW + if r.separated { SEPARATOR } else { 0.0 }).sum::<f32>() + 4.0;
    out.clip(rows_r);
    let offset = scroll_list(out, ui, ScrollId::Advanced, rows_r, content, th);
    let w = rows_r.w - 8.0;
    let mut y = rows_r.y + 2.0 - offset;
    let mut last_mid: Option<f32> = None;
    let mut hovered = None;
    for row in &rows {
        if row.separated {
            out.hline(rows_r.x + 4.0, rows_r.x + w, y + SEPARATOR / 2.0, th.separator);
            y += SEPARATOR;
        }
        let top = y;
        y += ROW;
        let mid = top + ROW_BOX / 2.0;
        if top + ROW < rows_r.y || top > rows_r.bottom() {
            last_mid = Some(mid);
            continue;
        }
        let item = row.row.item;
        // the eye (shown in the tool settings palette) and the arrow (copying not built)
        let eye = R::new(rows_r.x + 2.7, top, 13.3, ROW_BOX);
        out.rect(eye, if row.shown { th.chosen } else { th.segment });
        if row.shown {
            out.icon(eye, Icon::Eye, 11.0, th.text);
        }
        out.hit(eye, Hit::AdvancedEye(item));
        let arrow = R::new(rows_r.x + 18.0, top, 8.7, ROW_BOX);
        out.rect(arrow, th.segment);
        out.icon(arrow, Icon::ChevronRight, 8.0, th.icon_disabled);
        // the tree line joining a row to the one above
        if row.branch
            && let Some(m) = last_mid
        {
            let tx = rows_r.x + 31.0;
            out.vline(tx, m, mid, th.text_disabled);
            out.hline(tx, tx + 4.0, mid, th.text_disabled);
        }
        last_mid = Some(mid);
        let cell = R::new(rows_r.x + 27.0, top - 3.0, w - 27.0, ROW);
        setting_row(out, ui, &row.row, cell.x, cell.y, cell.w, ROW, th);
        if ui.hover.is_some_and(|h| hit_item(h) == Some(item)) {
            hovered = Some(row.row.label.clone());
        }
    }
    out.unclip();
    // the help box: the item under the pointer by name (our own: no help text)
    let help = R::new(page.x, rows_r.bottom(), page.w, HELP);
    out.rect(help, th.bar);
    let i = R::new(help.x + 4.0, help.y + 6.0, 18.0, 18.0);
    out.round(i, 0x8A8A8A, 2.0);
    out.text(i, "i", TEXT + 2.0, th.bar, Align::Centre);
    out.text(
        R::new(i.right() + 4.0, i.y, help.w - 30.0, 18.0),
        hovered.unwrap_or_else(|| CATEGORIES.get(c).map_or(String::new(), |x| x.0.to_owned())),
        TEXT,
        th.text,
        Align::Left,
    );
    // the foot: "Show category", reset and save as default
    checkbox(out, inner.x + 4.0, foot_top + 3.0, ui.show_category, "Show category", ToggleId::ShowCategory, th);
    let by = inner.bottom() - 20.7;
    button(
        out,
        R::new(r.x + 21.3, by, 178.0, 18.7),
        "Reset all settings to default",
        Some(Action::AskReset),
        false,
        th,
    );
    out.icon(R::new(r.x + 24.0, by, 18.0, 18.7), Icon::ResetRotation, 12.0, th.icon);
    button(
        out,
        R::new(r.x + 205.3, by, 190.7, 18.7),
        "Save all settings as default",
        Some(Action::SaveSubToolDefault),
        false,
        th,
    );
}

/// The setting a hit belongs to (for the help box).
fn hit_item(h: Hit) -> Option<u32> {
    use super::hits::{ChoiceId, SliderId};
    match h {
        Hit::Slider(SliderId::Prop(i))
        | Hit::Spin(SliderId::Prop(i), _)
        | Hit::Toggle(ToggleId::Prop(i) | ToggleId::Check(i))
        | Hit::Choice(ChoiceId::Prop(i))
        | Hit::PropButton(i, _)
        | Hit::AdvancedEye(i) => Some(i),
        _ => None,
    }
}
