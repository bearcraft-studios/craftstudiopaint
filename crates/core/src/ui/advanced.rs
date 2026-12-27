//! The advanced tool settings window (the tool settings' wrench): the sub tool's stroke, its
//! categories at the left and the chosen one's rows at the right, each row with its eye (shown in
//! the tool settings palette or not), "Show category", and reset / save as default at its foot. It
//! floats over the window without holding it (measured: strokes can be drawn while it is open) and
//! is moved by its title bar.

use super::Ui;
use super::adjust::{button, checkbox};
use super::build::text_width;
use super::curve_edit;
use super::draw::{Align, Out, R, Shape, fit_across};
use super::hits::{Action, ChoiceId, Hit, ScrollId, SliderId, ToggleId};
use super::icons::Icon;
use super::images;
use super::layout::TEXT;
use super::mobile::{self, form};
use super::palettes::{BALL_ROW, scroll_list, setting_row};
use super::theme::Theme;
use crate::detail::{self, CATEGORIES};
use crate::editor::Editor;
use crate::panels::{self, Control};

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
/// The foot's buttons' height, and the reset picture's room at the left of its button.
const BUTTON_H: f32 = 18.7;
const RESET_ICON: f32 = 20.7;
const RESET: &str = "Reset all settings to default";
const SAVE: &str = "Save all settings as default";
/// Ours, not measured: on a screen narrower than the window it is as wide as the screen, its categories
/// this wide; on one lower than `LOW` (a phone on its side) it is `LOW_W` wide with a lower stroke's
/// band and no help box. The gap between the foot's parts there.
const NARROW_LIST: f32 = 104.0;
const LOW: f32 = 420.0;
const LOW_W: f32 = 480.0;
const LOW_PREVIEW: f32 = 36.0;
const FOOT_GAP: f32 = 6.0;

/// The window's state: where it is (from the area's top left) and the category shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Advanced {
    pub at: (f32, f32),
    pub category: u8,
}

impl Advanced {
    /// Opened in the middle of `area`.
    pub fn new(area: R) -> Advanced {
        let (w, h) = window_size(area);
        let at = (((area.w - w) / 2.0).max(0.0), ((area.h - h) / 2.0).max(0.0));
        Advanced { at, category: 0 }
    }

    /// The window's rectangle in `area`: its title bar kept inside, all of it on a `phone` (ours: it may
    /// have been opened, or moved, with the phone held the other way).
    pub fn rect(&self, area: R, phone: bool) -> R {
        let (w, h) = window_size(area);
        let (x, y) = (area.x + self.at.0, area.y + self.at.1);
        if phone {
            return R::new(x.min(area.right() - w).max(area.x), y.min(area.bottom() - h).max(area.y), w, h);
        }
        let x = x.clamp(area.x - w + 60.0, (area.right() - 60.0).max(area.x - w + 60.0));
        let y = y.clamp(area.y, (area.bottom() - TITLE).max(area.y));
        R::new(x, y, w, h)
    }
}

/// The window's size in `area`: as measured where that fits.
fn window_size(area: R) -> (f32, f32) {
    let w = if area.w < SIZE.0 {
        area.w
    } else if area.h < LOW {
        LOW_W.min(area.w)
    } else {
        SIZE.0
    };
    (w, SIZE.1.min(area.h))
}

/// The foot: how tall it is, the check box's corner and the two buttons in `inner`, the window's inside. As
/// measured where the window is; else (`compact`) all on one line, or the buttons side by side under the
/// check box, or one under the other, as the words (`words` tall) leave room.
fn foot(inner: R, compact: bool, words: f32) -> (f32, (f32, f32), R, R) {
    let by = inner.bottom() - 2.0 - BUTTON_H;
    let check = |h: f32| (inner.x + 4.0, inner.bottom() - h + 3.0);
    if !compact {
        let button = |x: f32, w: f32| R::new(inner.x - FRAME + x, by, w, BUTTON_H);
        return (FOOT, check(FOOT), button(21.3, 178.0), button(205.3, 190.7));
    }
    let need = |label: &str| text_width(label, words) + 10.0;
    let (reset, save) = (need(RESET) + RESET_ICON, need(SAVE));
    let (x, room) = (inner.x + 4.0, inner.w - 8.0);
    let over = room - reset - save - FOOT_GAP;
    if over >= need("Show category") + 22.0 + FOOT_GAP {
        let s = R::new(x + room - save, by, save, BUTTON_H);
        let r = R::new(s.x - FOOT_GAP - reset, by, reset, BUTTON_H);
        return (BUTTON_H + 5.0, check(BUTTON_H + 3.0), r, s);
    }
    if over >= 0.0 {
        let r = R::new(x, by, reset + over / 2.0, BUTTON_H);
        let s = R::new(r.right() + FOOT_GAP, by, save + over / 2.0, BUTTON_H);
        return (FOOT, check(FOOT), r, s);
    }
    let h = FOOT + BUTTON_H + 4.0;
    let r = R::new(x, by - BUTTON_H - 4.0, room, BUTTON_H);
    (h, check(h), r, R::new(x, by, room, BUTTON_H))
}

/// The words' size: the phone layout's as its palettes have them.
fn words_size(phone: bool) -> f32 {
    if phone { mobile::PALETTE_WORDS } else { TEXT }
}

/// The words drawn since shape `from`: as small as the phone's palettes', and in a `compact` window
/// squeezed sideways into their rooms (ours).
fn settle_words(out: &mut Out, from: usize, phone: bool, compact: bool) {
    if phone {
        mobile::small_words(&mut out.shapes, from);
    }
    if !compact {
        return;
    }
    for s in out.shapes.iter_mut().skip(from) {
        if let Shape::Text { text, size, w, scale_x, .. } = s {
            *scale_x = fit_across(text_width(text, *size), *w);
        }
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

/// Our own few words on a category by its name (a selection sub tool's, or a drawing one's).
fn about_of(name: &str) -> &'static str {
    match name {
        "Selection" => "How the shape joins what is selected, and whether the picture moves with it.",
        "Figure" => "The shape's proportions.",
        "Shape operation" => "How the shape is dragged out and turned.",
        "Lasso" => "How the lasso is drawn and what it holds to.",
        _ => CATEGORIES.iter().position(|c| c.0 == name).and_then(|i| ABOUT.get(i)).copied().unwrap_or(""),
    }
}

/// Draws the window when it is open.
pub fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, th: &Theme) {
    let Some(a) = ui.advanced else { return };
    let phone = ui.mobile_shown();
    let r = a.rect(ui.area, phone);
    let (narrow, low) = (ui.area.w < SIZE.0, ui.area.h < LOW);
    let (compact, words) = (narrow || low, words_size(phone));
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    out.hit(r, Hit::Block);
    let title = R::new(r.x, r.y, r.w, TITLE);
    out.system_words(title, "Advanced Tool Settings", TEXT, th.text_dim, Align::Centre);
    out.hit(title, Hit::AdvancedMove);
    let close = R::new(title.right() - TITLE - 2.0, title.y, TITLE, TITLE);
    out.icon(close, Icon::Close, 11.0, th.icon);
    out.hit(close, Hit::Act(Action::AdvancedClose));
    let from = out.shapes.len();
    let inner = R::new(r.x + FRAME, r.y + TITLE + 2.0, r.w - 2.0 * FRAME, r.h - TITLE - 2.0 - FRAME);
    out.rect(inner, th.bar);
    // the stroke: its left half on light grey, its right half on the body (measured)
    let band = R::new(inner.x + 1.0, inner.y, inner.w - 2.0, if low { LOW_PREVIEW } else { PREVIEW });
    out.rect(R::new(band.x, band.y, band.w / 2.0, band.h), 0xB4B4B4);
    let id = images::ADVANCED_PREVIEW;
    let v = ui.images.want_stroke(id, band.w, band.h, ui.density, e.tools().sub_tool(), ui.density, 0);
    out.image(band, id, v);
    // the object tool on a 3D layer: its own categories
    let on_3d = scene_shown(ui, e);
    let name = if on_3d { "Object".to_owned() } else { e.tools().sub_tool().name.clone() };
    let chip = R::new(band.x, band.y, (text_width(&name, words) + 6.0).min(band.w), 15.0);
    out.rect(chip, th.pick(0x5A5A5A, 0xD2D2D2));
    out.text(chip, name, TEXT, th.text, Align::Centre);
    let body_top = band.bottom() + 1.5;
    let (foot_h, check, reset, save) = foot(inner, compact, words);
    let foot_top = inner.bottom() - foot_h;
    // the categories
    let list = R::new(inner.x + 1.0, body_top, if narrow { NARROW_LIST } else { LIST_W }, foot_top - body_top);
    out.rect(list, th.list);
    let categories = if on_3d { panels::SCENE_CATEGORIES.map(|n| (n, false)).to_vec() } else { detail::categories(e) };
    // (a list lower than they are scrolls: ours)
    let tall = categories.len() as f32 * CATEGORY_ROW + 1.0;
    let scrolls = tall > list.h + 1.0;
    let mut up = 0.0;
    if scrolls {
        out.clip(list);
        up = scroll_list(out, ui, ScrollId::AdvancedCategories, list, tall, th);
    }
    let row_w = list.w - if scrolls && !phone { 11.0 } else { 2.6 };
    for (i, (label, indented)) in categories.iter().enumerate() {
        let row = R::new(list.x + 1.3, list.y + 1.0 + i as f32 * CATEGORY_ROW - up, row_w, CATEGORY_ROW - 1.3);
        if row.bottom() <= list.y || row.y >= list.bottom() {
            continue;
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
    if scrolls {
        out.unclip();
    }
    // the page: its band, its rows, the help box
    let page = R::new(list.right() + 1.0, body_top, inner.right() - list.right() - 2.0, foot_top - body_top);
    let c = usize::from(a.category).min(categories.len().saturating_sub(1));
    let name = categories.get(c).map_or("", |x| x.0);
    let about_words = R::new(page.x + 4.0, page.y + 4.0, page.w - 8.0, 18.0);
    // (on a small screen the words go on under one another, a low one's band no taller than they need)
    let lines =
        if compact { form::wrapped_at(about_of(name), words, about_words.w) } else { vec![about_of(name).into()] };
    let line_h = words * 1.4;
    let needs = 8.0 + lines.len() as f32 * line_h;
    let band_h = if low { needs } else { BAND.max(if compact { needs } else { 0.0 }) };
    let help_h = if low { 0.0 } else { HELP };
    let about = R::new(page.x, page.y, page.w, band_h);
    out.rect(about, th.bar);
    for (i, line) in lines.into_iter().enumerate() {
        let r = if compact { R { h: line_h, ..about_words } } else { about_words };
        out.text(R { y: r.y + i as f32 * line_h, ..r }, line, TEXT, th.text, Align::Left);
    }
    let rows_r = R::new(page.x, about.bottom(), page.w, (page.h - band_h - help_h).max(1.0));
    out.rect(rows_r, th.list);
    let rows = if on_3d { scene_details(e, c) } else { detail::rows(e, c) };
    let row_h = |r: &detail::DetailRow| if matches!(r.row.control, Control::Ball { .. }) { BALL_ROW } else { ROW };
    let content: f32 = rows.iter().map(|r| row_h(r) + if r.separated { SEPARATOR } else { 0.0 }).sum::<f32>() + 4.0;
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
        y += row_h(row);
        let mid = top + ROW_BOX / 2.0;
        if y < rows_r.y || top > rows_r.bottom() {
            last_mid = Some(mid);
            continue;
        }
        let item = row.row.item;
        // an object of the list: its own buttons alone
        if matches!(row.row.control, Control::Entry { .. }) {
            setting_row(out, ui, &row.row, rows_r.x - 8.0, top, w + 8.0, ROW, th);
            continue;
        }
        // the eye (shown in the tool settings palette) and the arrow (copying not built)
        let eye = R::new(rows_r.x + 2.7, top, 13.3, ROW_BOX);
        out.rect(eye, if row.shown { th.chosen } else { th.segment });
        if row.shown {
            out.icon(eye, Icon::Eye, 11.0, th.text);
        }
        out.hit(eye, Hit::AdvancedEye(item));
        let arrow = R::new(rows_r.x + 18.0, top, 8.7, ROW_BOX);
        out.rect(arrow, th.segment);
        out.icon(arrow, Icon::ChevronRight, 8.0, th.icon);
        if !on_3d {
            out.hit(arrow, Hit::Choice(ChoiceId::CopyValue(item)));
        }
        // the tree line joining a row to the one above
        if row.branch
            && let Some(m) = last_mid
        {
            let tx = rows_r.x + 31.0;
            out.vline(tx, m, mid, th.text_disabled);
            out.hline(tx, tx + 4.0, mid, th.text_disabled);
        }
        last_mid = Some(mid);
        // a setting with dynamics: its button at the row's right (measured)
        let dynamic = e.tools().op().is_none() && detail::effector(e.settings(), item).is_some();
        let dyn_w = if dynamic { DYN_BUTTON + 2.0 } else { 0.0 };
        let cell = R::new(rows_r.x + 27.0, top - 3.0, w - 27.0 - dyn_w, ROW);
        setting_row(out, ui, &row.row, cell.x, cell.y, cell.w, row_h(row), th);
        if dyn_w > 0.0 {
            dynamics_button(out, e, item, R::new(cell.right(), top, DYN_BUTTON, ROW_BOX), row.row.enabled, th);
        }
        if ui.hover.is_some_and(|h| hit_item(h) == Some(item)) {
            hovered = Some(row.row.label.clone());
        }
    }
    out.unclip();
    // the help box: the item under the pointer by name (our own: no help text)
    if help_h > 0.0 {
        let help = R::new(page.x, rows_r.bottom(), page.w, help_h);
        out.rect(help, th.bar);
        let i = R::new(help.x + 4.0, help.y + 6.0, 18.0, 18.0);
        out.round(i, th.pick(0x8A8A8A, th.icon_dim), 2.0);
        out.text(i, "i", TEXT + 2.0, th.bar, Align::Centre);
        let said = hovered.unwrap_or_else(|| name.to_owned());
        out.text(R::new(i.right() + 4.0, i.y, help.w - 30.0, 18.0), said, TEXT, th.text, Align::Left);
    }
    // the foot: "Show category", reset (its words clear of its picture) and save as default
    checkbox(out, check.0, check.1, ui.show_category, "Show category", ToggleId::ShowCategory, th);
    button(out, reset, "", Some(Action::AskReset), false, th);
    out.icon(R::new(reset.x + 2.7, reset.y, 18.0, reset.h), Icon::ResetRotation, 12.0, th.icon);
    let reset_words = R::new(reset.x + RESET_ICON, reset.y, reset.w - RESET_ICON - 2.0, reset.h);
    out.text(reset_words, RESET, TEXT, th.text, Align::Centre);
    button(out, save, SAVE, Some(Action::SaveSubToolDefault), false, th);
    settle_words(out, from, phone, compact);
    if phone {
        mobile::late_bars(out, ui);
    }
}

/// Whether the window shows a 3D layer's categories: the object tool in hand on one of ours.
fn scene_shown(ui: &Ui, e: &Editor) -> bool {
    super::palettes::slot_mode(ui.slot) == crate::touch::ToolMode::Operation(0)
        && ui.mode_sub == 0
        && e.scene().is_some_and(|s| !s.foreign)
}

/// Its category `c`'s rows, each eye lit while the tool settings show the row.
fn scene_details(e: &Editor, c: usize) -> Vec<detail::DetailRow> {
    let hidden = &e.scene_tools().hidden;
    let rows = panels::scene_rows(e, c).into_iter();
    rows.map(|row| detail::DetailRow { shown: !hidden.contains(&row.item), row, separated: false, branch: false })
        .collect()
}

/// A dynamics button's width (measured 25 px).
pub(super) const DYN_BUTTON: f32 = 16.7;

/// A setting's dynamics button: lit with a mark while an input drives it, slashed while none does;
/// a press opens its dynamics.
pub(super) fn dynamics_button(out: &mut Out, e: &Editor, item: u32, r: R, enabled: bool, th: &Theme) {
    let Some(f) = detail::effector(e.settings(), item) else { return };
    out.rect(r, th.segment);
    out.outline(r, th.segment_rim, 1.0, 0.0);
    let ink = if enabled { th.icon } else { th.icon_disabled };
    if f.is_on() {
        out.icon(R::new(r.x, r.y - 2.0, r.w, r.h / 2.0 + 2.0), Icon::ChevronDown, 10.0, ink);
        out.icon(R::new(r.x, r.y + r.h / 2.0 - 4.0, r.w, r.h / 2.0), Icon::ChevronDown, 10.0, ink);
    } else {
        let c = r.centred(9.0, 9.0);
        out.outline(c, ink, 1.0, 0.0);
        out.line(c.x, c.bottom(), c.right(), c.y, ink, 1.0);
    }
    if enabled {
        out.hit(r, Hit::DynamicsButton(item));
    }
}

/// The dynamics popup (measured 967 × 532 px): its inputs with their minimums (tilt's maximum too)
/// and the three curves; a press outside it closes it. Where the screen is much narrower or lower (ours,
/// not measured) the curves stand under one another and it scrolls; wherever it doesn't stand as measured
/// for want of height, or scrolls, it has a close button too: little of the screen is left outside it.
pub fn draw_dynamics(out: &mut Out, ui: &mut Ui, e: &Editor, th: &Theme) {
    use crate::detail::{DynNumber, INPUTS};
    use craftstudiopaint_engine::dynamics;
    let Some(item) = ui.dynamics else { return };
    let Some(f) = detail::effector(e.settings(), item).cloned() else { return };
    let label = crate::panels::find_row(e, item).map_or(String::new(), |r| r.label);
    out.hit(ui.area, Hit::Act(Action::DynamicsClose));
    let phone = ui.mobile_shown();
    let mut h = DYNAMICS.1.min(ui.area.h - 8.0);
    let w = DYNAMICS.0.min(ui.area.w - 8.0);
    let stacked = w < DYNAMICS_NARROW || h < DYNAMICS_LOW;
    let compact = stacked || h < DYNAMICS.1;
    if stacked {
        h = (18.0 + FRAME + CURVES_FROM + 3.0 * CURVE_MOST).min(ui.area.h - 8.0);
    }
    let r = ui.area.centred(w, h);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    out.hit(r, Hit::Block);
    out.text(R::new(r.x, r.y, r.w, 18.0), format!("{label} Dynamics"), TEXT, th.text, Align::Centre);
    if compact {
        close_button(out, r, Action::DynamicsClose, th);
    }
    let from = out.shapes.len();
    let body = R::new(r.x + FRAME, r.y + 18.0, r.w - 2.0 * FRAME, r.h - 18.0 - FRAME);
    out.rect(body, th.bar);
    let curve_h = ((body.h - CURVES_FROM) / 3.0 - 0.01).max(CURVE_LEAST);
    // the contents' top: the popup's, less what it is scrolled by
    let mut top = r.y;
    if stacked {
        out.clip(body);
        top -= scroll_list(out, ui, ScrollId::Dynamics, body, CURVES_FROM + 3.0 * curve_h, th);
    }
    out.text(
        R::new(r.x + 11.0, top + 20.0, 200.0, 16.0),
        format!("Input affecting {label}"),
        TEXT,
        th.text,
        Align::Left,
    );
    out.hline(r.x + 11.0, r.right() - 11.0, top + 36.0, th.separator);
    let track_r = r.right() - 52.0;
    let (what_x, track_x, least, most) = if stacked {
        let names = INPUTS.iter().map(|i| i.1);
        let (what, track, long) = columns(names, r.x + 46.0, track_r, words_size(phone));
        if long { (what, track, MINIMUM, MAXIMUM) } else { (what, track, "Min", "Max") }
    } else {
        (r.x + 108.0, r.x + 196.0, MINIMUM, MAXIMUM)
    };
    let mut y = top + 40.0;
    for (input, name) in INPUTS {
        let usable = f.available & input != 0;
        let on = f.uses(input);
        let ink = if usable { th.text } else { th.text_disabled };
        let b = R::new(r.x + 28.0, y + 3.0, 13.0, 13.0);
        out.rect(b, th.field);
        out.outline(b, th.button_rim, 0.7, 0.0);
        if on {
            out.icon(b, Icon::Check, 12.0, th.text);
        }
        out.text(R::new(r.x + 46.0, y, (what_x - r.x - 46.0).min(70.0), 19.0), name, TEXT, ink, Align::Left);
        if usable {
            out.hit(R::new(r.x + 24.0, y, 90.0, 19.0), Hit::Toggle(ToggleId::DynInput(item, input)));
        }
        let mut numbers = vec![(DynNumber::Min(input), least)];
        if input == dynamics::TILT {
            numbers.push((DynNumber::TiltMax, most));
        }
        for (n, what) in numbers {
            let live = on;
            let ink = if live { th.text } else { th.text_disabled };
            out.text(R::new(what_x, y, track_x - what_x - 2.0, 19.0), what, TEXT, ink, Align::Left);
            let track = R::new(track_x, y + 6.0, track_r - track_x, 6.7);
            out.rect(track, th.track);
            out.outline(track, th.segment_rim, 0.7, 0.0);
            let (lo, hi) = n.range();
            let v = n.value(&f);
            if live {
                let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
                out.rect(
                    R::new(track.x + t * track.w - 2.0, track.y - 3.0, 4.0, track.h + 6.0),
                    th.pick(0x676767, th.track_fill),
                );
                out.text(R::new(track.right() + 2.0, y, 30.0, 19.0), format!("{v:.0}"), TEXT, th.text, Align::Right);
                out.hit(R::new(track.x, y, track.w, 19.0), Hit::Slider(SliderId::Dyn(item, n)));
                let up = R::new(r.right() - 18.0, y + 1.0, 10.0, 8.0);
                let down = R::new(r.right() - 18.0, y + 10.0, 10.0, 8.0);
                out.icon(up, Icon::ChevronUp, 8.0, th.icon);
                out.icon(down, Icon::ChevronDown, 8.0, th.icon);
                out.hit(up, Hit::Spin(SliderId::Dyn(item, n), true));
                out.hit(down, Hit::Spin(SliderId::Dyn(item, n), false));
            }
            y += 20.0;
        }
    }
    // the three curves
    let graphs = [
        ("Pen pressure settings", dynamics::PRESSURE, &f.pressure_curve, ("0%", "Pen pressure", "100%")),
        ("Tilt settings", dynamics::TILT, &f.tilt_curve, ("Horizontal", "Tilt", "Vertical")),
        ("Velocity settings", dynamics::VELOCITY, &f.velocity_curve, ("Pause", "Velocity", "Fast")),
    ];
    let gw = (r.w - 24.0) / if stacked { 1.0 } else { 3.0 };
    for (k, (title, input, curve, foot)) in graphs.into_iter().enumerate() {
        let (across, down) = if stacked { (0.0, k as f32 * curve_h) } else { (k as f32 * gw, 0.0) };
        let (x0, gy) = (r.x + 12.0 + across, top + 18.0 + CURVES_FROM + down);
        let on = f.uses(input);
        let ink = if on { th.text } else { th.text_disabled };
        out.text(R::new(x0, gy, gw, 16.0), title, TEXT, ink, Align::Left);
        out.hline(x0 + text_width(title, words_size(phone)) + 4.0, x0 + gw - 6.0, gy + 8.0, th.separator);
        let foot_y = if stacked { gy + curve_h - 4.0 } else { r.bottom() - FRAME };
        let g = R::new(x0 + 38.0, gy + 20.0, (gw - 48.0).max(20.0), (foot_y - 18.0 - (gy + 20.0)).max(20.0));
        out.rect(g, th.pick(0x404040, th.list));
        let cross = if on { th.pick(0x8A8A8A, th.divider) } else { th.pick(0x555555, 0xD2D2D2) };
        for i in 1..4 {
            let t = i as f32 / 4.0;
            out.hline(g.x, g.right(), g.y + g.h * t, cross);
            out.vline(g.x + g.w * t, g.y, g.bottom(), cross);
        }
        out.outline(g, th.segment_rim, 1.0, 0.0);
        out.text(R::new(x0, g.y - 6.0, 36.0, 12.0), "100%", TEXT, ink, Align::Right);
        out.text(R::new(x0 - 4.0, g.y + g.h / 2.0 - 6.0, 40.0, 12.0), "Output", TEXT, ink, Align::Right);
        out.text(R::new(x0, g.bottom() - 6.0, 36.0, 12.0), "0%", TEXT, ink, Align::Right);
        out.text(R::new(g.x - 10.0, g.bottom() + 2.0, 60.0, 14.0), foot.0, TEXT, ink, Align::Left);
        out.text(R::new(g.x, g.bottom() + 2.0, g.w, 14.0), foot.1, TEXT, ink, Align::Centre);
        out.text(R::new(g.right() - 60.0, g.bottom() + 2.0, 64.0, 14.0), foot.2, TEXT, ink, Align::Right);
        if on {
            let pt = |t: f32| (g.x + g.w * t, g.bottom() - g.h * curve.eval(t).clamp(0.0, 1.0));
            let mut last = pt(0.0);
            for i in 1..=96 {
                let p = pt(i as f32 / 96.0);
                out.line(last.0, last.1, p.0, p.1, th.pick(0xFFFFFF, th.text), 1.0);
                last = p;
            }
            let id = SliderId::DynCurve(item, input);
            for (i, (px, py)) in curve.points().iter().enumerate() {
                let c = (g.x + g.w * px, g.bottom() - g.h * py);
                let held = ui.curve_grab == Some(i) && ui.press.is_some_and(|p| p.hit == Hit::Slider(id));
                out.rect(
                    R::new(c.0 - 2.5, c.1 - 2.5, 5.0, 5.0),
                    if held { 0xFF8080 } else { th.pick(0xA0A0FF, 0x5C5CE0) },
                );
            }
            curve_edit::graph(out, g, id);
        }
    }
    if stacked {
        out.unclip();
    }
    settle_words(out, from, phone, compact);
    if phone {
        mobile::late_bars(out, ui);
    }
}

/// The dynamics popup as measured; ours, not measured: narrower or lower than these its curves stand
/// under one another, each at least and at most so tall. The curves' top under the popup's title.
const DYNAMICS: (f32, f32) = (644.7, 354.7);
const DYNAMICS_NARROW: f32 = 560.0;
const DYNAMICS_LOW: f32 = 260.0;
const CURVE_LEAST: f32 = 110.0;
const CURVE_MOST: f32 = 150.0;
const CURVES_FROM: f32 = 127.0;
const MINIMUM: &str = "Minimum value";
const MAXIMUM: &str = "Maximum value";

/// Where a small screen's popup's columns stand (ours): "Minimum value" after the widest of the `names`
/// (from `x`), its track after it, up to `right`; false where that leaves too short a track, "Min" then.
fn columns<'a>(names: impl Iterator<Item = &'a str>, x: f32, right: f32, words: f32) -> (f32, f32, bool) {
    let what = x + names.map(|n| text_width(n, words)).fold(0.0, f32::max) + 8.0;
    let after = |label: &str| what + text_width(label, words).max(text_width("Max", words)) + 8.0;
    let track = after(MAXIMUM);
    if right - track >= 60.0 { (what, track, true) } else { (what, after("Min"), false) }
}

/// A small screen's popup's close button, in its title's right corner (ours).
fn close_button(out: &mut Out, r: R, action: Action, th: &Theme) {
    let b = R::new(r.right() - 26.0, r.y, 26.0, 18.0);
    out.icon(b, Icon::Close, 11.0, th.icon);
    out.hit(b, Hit::Act(action));
}

/// The starting and ending targets' popup (measured 675 × 654 px): a line a target, 30 px apart,
/// its check and its minimum; a press outside it closes it. On a smaller screen (ours, not measured) its
/// columns stand closer, its lines scroll and it has a close button.
pub fn draw_targets(out: &mut Out, ui: &mut Ui, e: &Editor, th: &Theme) {
    use crate::detail::TARGETS_LIST;
    if !ui.targets || e.tools().op().is_some() {
        return;
    }
    out.hit(ui.area, Hit::Act(Action::TargetsClose));
    let phone = ui.mobile_shown();
    let (w, h) = (TARGETS.0.min(ui.area.w - 8.0), TARGETS.1.min(ui.area.h - 8.0));
    let (narrow, low) = (w < TARGETS.0, h < TARGETS.1);
    let r = ui.area.centred(w, h);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    out.hit(r, Hit::Block);
    out.text(R::new(r.x, r.y, r.w, 18.0), "Starting and ending effect dynamics", TEXT, th.text, Align::Centre);
    if narrow || low {
        close_button(out, r, Action::TargetsClose, th);
    }
    let from = out.shapes.len();
    let body = R::new(r.x + FRAME, r.y + 18.0, r.w - 2.0 * FRAME, r.h - 18.0 - FRAME);
    out.rect(body, th.bar);
    let mut top = r.y;
    if low {
        out.clip(body);
        let content = 12.0 + TARGETS_LIST.len() as f32 * 20.0;
        top -= scroll_list(out, ui, ScrollId::Targets, body, content, th);
    }
    let (what_x, track, least) = if narrow {
        let right = r.right() - 46.0;
        let names = TARGETS_LIST.iter().map(|t| t.1);
        let (what, track, long) = columns(names, r.x + 29.0, right, words_size(phone));
        (what, (track, right - track), if long { MINIMUM } else { "Min" })
    } else {
        (r.x + 244.7, (r.x + 331.3, 70.0), MINIMUM)
    };
    let s = e.settings();
    for (k, (t, name)) in TARGETS_LIST.iter().enumerate() {
        let y = top + 24.0 + k as f32 * 20.0;
        let (on, min) = crate::detail::target_state(s, *t);
        let b = R::new(r.x + 11.0, y + 2.0, 14.0, 14.0);
        out.rect(b, th.field);
        out.outline(b, th.button_rim, 0.7, 0.0);
        if on {
            out.icon(b, Icon::Check, 12.0, th.text);
        }
        out.text(
            R::new(b.right() + 4.0, y, (what_x - b.right() - 4.0).min(150.0), 18.0),
            *name,
            TEXT,
            th.text,
            Align::Left,
        );
        out.hit(R::new(r.x + 8.0, y, (what_x - r.x - 8.0).min(170.0), 18.0), Hit::Toggle(ToggleId::Target(*t)));
        let ink = if on { th.text } else { th.text_disabled };
        out.text(R::new(what_x, y, (track.0 - what_x - 2.0).min(80.0), 18.0), least, TEXT, ink, Align::Left);
        let track = R::new(track.0, y + 5.0, track.1, 7.3);
        out.rect(track, th.track);
        out.outline(track, th.segment_rim, 0.7, 0.0);
        if on {
            out.rect(R::new(track.x, track.y, track.w * (min / 100.0).clamp(0.0, 1.0), track.h), th.icon);
            out.text(R::new(track.right(), y, 22.0, 18.0), format!("{min:.0}"), TEXT, th.text, Align::Right);
            out.hit(R::new(track.x, y, track.w, 18.0), Hit::Slider(SliderId::TargetMin(*t)));
            let up = R::new(r.right() - 16.0, y, 10.0, 8.0);
            let down = R::new(r.right() - 16.0, y + 9.0, 10.0, 8.0);
            out.icon(up, Icon::ChevronUp, 8.0, th.icon);
            out.icon(down, Icon::ChevronDown, 8.0, th.icon);
            out.hit(up, Hit::Spin(SliderId::TargetMin(*t), true));
            out.hit(down, Hit::Spin(SliderId::TargetMin(*t), false));
        }
    }
    if low {
        out.unclip();
    }
    settle_words(out, from, phone, narrow || low);
    if phone {
        mobile::late_bars(out, ui);
    }
}

/// The targets' popup as measured.
const TARGETS: (f32, f32) = (450.0, 436.0);

/// The setting a hit belongs to (for the help box).
fn hit_item(h: Hit) -> Option<u32> {
    match h {
        Hit::Slider(SliderId::Prop(i))
        | Hit::Spin(SliderId::Prop(i), _)
        | Hit::Toggle(ToggleId::Prop(i) | ToggleId::Check(i))
        | Hit::Choice(ChoiceId::Prop(i))
        | Hit::PropButton(i, _)
        | Hit::AdvancedEye(i)
        | Hit::DynamicsButton(i) => Some(i),
        _ => None,
    }
}
