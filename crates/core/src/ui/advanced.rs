//! The advanced tool settings window (the tool settings' wrench): the sub tool's stroke, its
//! categories at the left and the chosen one's rows at the right, each row with its eye (shown in
//! the tool settings palette or not), "Show category", and reset / save as default at its foot. It
//! floats over the window without holding it (measured: strokes can be drawn while it is open) and
//! is moved by its title bar.

use super::Ui;
use super::adjust::{button, checkbox};
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, Hit, ScrollId, SliderId, ToggleId};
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
    let r = a.rect(ui.area);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    out.hit(r, Hit::Block);
    let title = R::new(r.x, r.y, r.w, TITLE);
    out.system_words(title, "Advanced Tool Settings", TEXT, th.text_dim, Align::Centre);
    out.hit(title, Hit::AdvancedMove);
    let close = R::new(title.right() - TITLE - 2.0, title.y, TITLE, TITLE);
    out.icon(close, Icon::Close, 11.0, th.icon);
    out.hit(close, Hit::Act(Action::AdvancedClose));
    let inner = R::new(r.x + FRAME, r.y + TITLE + 2.0, r.w - 2.0 * FRAME, r.h - TITLE - 2.0 - FRAME);
    out.rect(inner, th.bar);
    // the stroke: its left half on light grey, its right half on the body (measured)
    let band = R::new(inner.x + 1.0, inner.y, inner.w - 2.0, PREVIEW);
    out.rect(R::new(band.x, band.y, band.w / 2.0, band.h), 0xB4B4B4);
    let v = ui.images.want(images::ADVANCED_PREVIEW, band.w, band.h, ui.density, e.revision() / 64, ui.density);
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
    let categories = detail::categories(e);
    for (i, (label, indented)) in categories.iter().enumerate() {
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
    let c = usize::from(a.category).min(categories.len().saturating_sub(1));
    let name = categories.get(c).map_or("", |x| x.0);
    out.text(R::new(about.x + 4.0, about.y + 4.0, about.w - 8.0, 18.0), about_of(name), TEXT, th.text, Align::Left);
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
        out.icon(arrow, Icon::ChevronRight, 8.0, th.icon);
        out.hit(arrow, Hit::Choice(ChoiceId::CopyValue(item)));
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
        setting_row(out, ui, &row.row, cell.x, cell.y, cell.w, ROW, th);
        if dyn_w > 0.0 {
            dynamics_button(out, e, item, R::new(cell.right(), top, DYN_BUTTON, ROW_BOX), row.row.enabled, th);
        }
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
        hovered.unwrap_or_else(|| name.to_owned()),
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
/// and the three curves; a press outside it closes it.
pub fn draw_dynamics(out: &mut Out, ui: &mut Ui, e: &Editor, th: &Theme) {
    use crate::detail::{DynNumber, INPUTS};
    use craftstudiopaint_engine::dynamics;
    let Some(item) = ui.dynamics else { return };
    let Some(f) = detail::effector(e.settings(), item).cloned() else { return };
    let label = crate::panels::find_row(e, item).map_or(String::new(), |r| r.label);
    out.hit(ui.area, Hit::Act(Action::DynamicsClose));
    let (w, h) = (644.7f32.min(ui.area.w - 8.0), 354.7f32.min(ui.area.h - 8.0));
    let r = ui.area.centred(w, h);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    out.hit(r, Hit::Block);
    out.text(R::new(r.x, r.y, r.w, 18.0), format!("{label} Dynamics"), TEXT, th.text, Align::Centre);
    let body = R::new(r.x + FRAME, r.y + 18.0, r.w - 2.0 * FRAME, r.h - 18.0 - FRAME);
    out.rect(body, th.bar);
    out.text(
        R::new(r.x + 11.0, r.y + 20.0, 200.0, 16.0),
        format!("Input affecting {label}"),
        TEXT,
        th.text,
        Align::Left,
    );
    out.hline(r.x + 11.0, r.right() - 11.0, r.y + 36.0, th.separator);
    let track_x = r.x + 196.0;
    let track_r = r.right() - 52.0;
    let mut y = r.y + 40.0;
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
        out.text(R::new(r.x + 46.0, y, 70.0, 19.0), name, TEXT, ink, Align::Left);
        if usable {
            out.hit(R::new(r.x + 24.0, y, 90.0, 19.0), Hit::Toggle(ToggleId::DynInput(item, input)));
        }
        let mut numbers = vec![(DynNumber::Min(input), "Minimum value")];
        if input == dynamics::TILT {
            numbers.push((DynNumber::TiltMax, "Maximum value"));
        }
        for (n, what) in numbers {
            let live = on;
            let ink = if live { th.text } else { th.text_disabled };
            out.text(R::new(r.x + 108.0, y, 86.0, 19.0), what, TEXT, ink, Align::Left);
            let track = R::new(track_x, y + 6.0, track_r - track_x, 6.7);
            out.rect(track, th.track);
            out.outline(track, th.segment_rim, 0.7, 0.0);
            let (lo, hi) = n.range();
            let v = n.value(&f);
            if live {
                let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
                out.rect(R::new(track.x + t * track.w - 2.0, track.y - 3.0, 4.0, track.h + 6.0), 0x676767);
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
    let gy = r.y + 145.0;
    let gw = (r.w - 24.0) / 3.0;
    for (k, (title, input, curve, foot)) in graphs.into_iter().enumerate() {
        let x0 = r.x + 12.0 + k as f32 * gw;
        let on = f.uses(input);
        let ink = if on { th.text } else { th.text_disabled };
        out.text(R::new(x0, gy, gw, 16.0), title, TEXT, ink, Align::Left);
        out.hline(x0 + super::build::text_width(title, TEXT) + 4.0, x0 + gw - 6.0, gy + 8.0, th.separator);
        let g =
            R::new(x0 + 38.0, gy + 20.0, (gw - 48.0).max(20.0), (r.bottom() - FRAME - 18.0 - (gy + 20.0)).max(20.0));
        out.rect(g, 0x404040);
        for i in 1..4 {
            let t = i as f32 / 4.0;
            out.hline(g.x, g.right(), g.y + g.h * t, if on { 0x8A8A8A } else { 0x555555 });
            out.vline(g.x + g.w * t, g.y, g.bottom(), if on { 0x8A8A8A } else { 0x555555 });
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
            for i in 1..=40 {
                let p = pt(i as f32 / 40.0);
                out.line(last.0, last.1, p.0, p.1, 0xFFFFFF, 1.0);
                last = p;
            }
            for (px, py) in curve.points() {
                let c = (g.x + g.w * px, g.bottom() - g.h * py);
                out.rect(R::new(c.0 - 2.5, c.1 - 2.5, 5.0, 5.0), 0xA0A0FF);
            }
        }
    }
}

/// The starting and ending targets' popup (measured 675 × 654 px): a line a target, 30 px apart,
/// its check and its minimum; a press outside it closes it.
pub fn draw_targets(out: &mut Out, ui: &mut Ui, e: &Editor, th: &Theme) {
    use crate::detail::TARGETS_LIST;
    if !ui.targets || e.tools().op().is_some() {
        return;
    }
    out.hit(ui.area, Hit::Act(Action::TargetsClose));
    let (w, h) = (450.0f32.min(ui.area.w - 8.0), 436.0f32.min(ui.area.h - 8.0));
    let r = ui.area.centred(w, h);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    out.hit(r, Hit::Block);
    out.text(R::new(r.x, r.y, r.w, 18.0), "Starting and ending effect dynamics", TEXT, th.text, Align::Centre);
    out.rect(R::new(r.x + FRAME, r.y + 18.0, r.w - 2.0 * FRAME, r.h - 18.0 - FRAME), th.bar);
    let s = e.settings();
    for (k, (t, name)) in TARGETS_LIST.iter().enumerate() {
        let y = r.y + 24.0 + k as f32 * 20.0;
        let (on, min) = crate::detail::target_state(s, *t);
        let b = R::new(r.x + 11.0, y + 2.0, 14.0, 14.0);
        out.rect(b, th.field);
        out.outline(b, th.button_rim, 0.7, 0.0);
        if on {
            out.icon(b, Icon::Check, 12.0, th.text);
        }
        out.text(R::new(b.right() + 4.0, y, 150.0, 18.0), *name, TEXT, th.text, Align::Left);
        out.hit(R::new(r.x + 8.0, y, 170.0, 18.0), Hit::Toggle(ToggleId::Target(*t)));
        let ink = if on { th.text } else { th.text_disabled };
        out.text(R::new(r.x + 244.7, y, 80.0, 18.0), "Minimum value", TEXT, ink, Align::Left);
        let track = R::new(r.x + 331.3, y + 5.0, 70.0, 7.3);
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
}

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
