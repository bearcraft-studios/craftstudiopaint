//! Command Bar Settings, Selection Launcher Settings and Quick Access Settings as the phone layout's page.
//! Measured of the first two: the bar's own buttons in a strip, five picture buttons at the top right (add,
//! settings, delete, add a separator, reset), the kinds' list, the commands' tree and a wide Close. Their
//! exact places, the note and Quick Access's page (the set's items in the strip) are OURS, made of the other
//! pages' measured parts. On its side the kinds' list stands beside the picture buttons.

use super::super::bar_settings::{self as settings, Bar, BarSettings, SOURCES};
use super::super::draw::{Align, Out, R};
use super::super::hits::{Action, Hit, ScrollId};
use super::super::icons::Icon;
use super::super::theme::Theme;
use super::super::{Ui, bar_lists, palettes, quick_access};
use super::form::{self, GAP, LINE, RIM, SIDE, TITLE, WORDS};
use super::shortcut_page::source_list;
use super::{BAR_ICON, BAR_STEP, COMMAND_BUTTONS, menu, phone_picture, px};
use crate::editor::Editor;

/// A tree row, and how far its words stand in, a level more (as Shortcut Settings').
const ROW: f32 = menu::ROW;
const IN: f32 = 18.0;
const LEVEL: f32 = 12.0;
/// The five picture buttons: their sides, how far apart, their pictures.
const BUTTON: f32 = px(72.0);
const APART: f32 = px(14.0);
const PICTURE: f32 = px(44.0);
/// A strip's row, and the most rows shown upright and on its side.
const STRIP_ROW: f32 = px(77.0);
const STRIP_ROWS: (usize, usize) = (4, 2);
/// The tree keeps this many rows before the note is left out.
const ROWS_LEFT: f32 = 5.0;

/// One of the bar's buttons in the strip.
struct Shown {
    icon: Icon,
    action: Action,
    /// What a press chooses (none: it stays on the bar).
    hit: Option<Hit>,
    chosen: bool,
    /// A separator stands before it.
    line: bool,
}

fn shown(ui: &Ui, e: &Editor, d: &BarSettings) -> Vec<Shown> {
    let mut out = Vec::new();
    if d.bar == Bar::QuickAccess {
        for (n, icon, action, line) in quick_access::shown_items(ui, e) {
            let hit = Some(Hit::QuickItem(u16::try_from(n).unwrap_or(u16::MAX)));
            out.push(Shown { icon, action, hit, chosen: ui.quick.chosen == Some(n), line });
        }
        return out;
    }
    if d.bar == Bar::Phone
        && let Some((icon, action)) = COMMAND_BUTTONS.first().copied()
    {
        // (the way back to the start screen is the phone's own: it stays)
        out.push(Shown { icon, action, hit: None, chosen: false, line: false });
    }
    for (g, group) in d.bar.groups(ui.desktop, true, e.prefs()).iter().enumerate() {
        for (i, b) in group.iter().enumerate() {
            let (Ok(gn), Ok(n)) = (u8::try_from(g), u8::try_from(i)) else { continue };
            out.push(Shown {
                icon: if d.bar == Bar::Phone { phone_picture(b.icon, b.action) } else { b.icon },
                action: b.action,
                hit: Some(Hit::BarButton(gn, n)),
                chosen: d.button == Some((gn, n)),
                line: g > 0 && i == 0,
            });
        }
    }
    out
}

/// Where the page's parts are: the picture buttons, the strip, the kinds' list, the tree, the note.
struct Places {
    buttons: [R; 5],
    strip: R,
    source: R,
    tree: R,
    note: Option<R>,
}

/// How many of the strip's buttons stand side by side in `w`.
fn across(w: f32) -> usize {
    ((w / BAR_STEP) as usize).max(1)
}

fn places(a: R, n: usize, note: &str) -> Places {
    let (x, w) = (a.x + SIDE, a.w - 2.0 * SIDE);
    let side = a.w > a.h;
    let top = a.y + TITLE + GAP;
    let end = form::body(a).bottom();
    let first = x + w - 5.0 * BUTTON - 4.0 * APART;
    let b = |k: f32| R::new(first + k * (BUTTON + APART), top, BUTTON, BUTTON);
    let buttons = [b(0.0), b(1.0), b(2.0), b(3.0), b(4.0)];
    let most = if side { STRIP_ROWS.1 } else { STRIP_ROWS.0 };
    let lines = n.div_ceil(across(w)).clamp(1, most);
    let gap = GAP * 0.6;
    let strip = R::new(x, top + BUTTON + gap, w, lines as f32 * STRIP_ROW);
    let source = if side {
        R::new(x, top + (BUTTON - form::ROW) / 2.0, (first - GAP - x).max(1.0), form::ROW)
    } else {
        R::new(x, strip.bottom() + gap, w, form::ROW)
    };
    let from = if side { strip.bottom() } else { source.bottom() } + gap;
    let tall = form::wrapped(note, w).len() as f32 * LINE;
    let noted = end - tall - gap - from >= ROWS_LEFT * ROW;
    let foot = if noted { end - tall - gap } else { end };
    Places {
        buttons,
        strip,
        source,
        tree: R::new(x, from, w, (foot - from).max(1.0)),
        note: noted.then(|| R::new(x, end - tall, w, tall)),
    }
}

/// Draws the page over the whole area.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, d: &BarSettings, th: &Theme) {
    let title = d.bar.title();
    let (no, yes) = (Hit::Act(Action::DialogCancel), Hit::Act(Action::DialogOk));
    if d.restore_ask {
        form::question(out, ui, title, &settings::restore_lines(d.bar).join("\n"), &[("No", no), ("Yes", yes)], th);
        return;
    }
    let a = ui.area;
    let lk = form::look(ui.theme, th);
    let buttons = shown(ui, e, d);
    let note = format!(
        "Choose a command and press + to add it to the {0}. Choose a button of the {0} to delete it or to put a separator after it.",
        d.bar.name()
    );
    let l = places(a, buttons.len(), &note);
    form::ground(out, a, title, no, th);
    // what changes the bar
    let [adds, deletes, splits] = settings::lit(ui, e, d);
    let own = [
        (Some(Icon::AddPlain), adds.then_some(Action::BarAdd)),
        // (a button's own settings: not built)
        (Some(Icon::Wrench), None),
        (Some(Icon::Delete), deletes.then_some(Action::BarDelete)),
        (None, splits.then_some(Action::BarSeparator)),
        (Some(Icon::ResetLayout), Some(Action::BarRestore)),
    ];
    for ((icon, act), r) in own.into_iter().zip(l.buttons) {
        if act.is_some() {
            out.rimmed(r, lk.rim, lk.fill, RIM, form::CORNER, form::CORNER - RIM);
        } else {
            out.round(r, lk.greyed, form::CORNER);
        }
        let ink = if act.is_some() { th.icon } else { lk.greyed_mark };
        match icon {
            Some(icon) => out.icon(r, icon, PICTURE, ink),
            None => separator_mark(out, r, ink),
        }
        out.hit(r, act.map_or(Hit::Block, Hit::Act));
    }
    strip(out, &buttons, l.strip, th);
    let name = SOURCES.get(d.source).copied().unwrap_or_default();
    source_list(out, ui, l.source, name, &lk, th);
    tree(out, ui, e, l.tree, d, th);
    if let Some(r) = l.note {
        for (k, words) in form::wrapped(&note, r.w).into_iter().enumerate() {
            out.text(R::new(r.x, r.y + k as f32 * LINE, r.w, LINE), words, WORDS, th.text, Align::Left);
        }
    }
    form::foot(out, a, &[("Close", no)], &lk, th);
}

/// Add separator's picture: a line between two buttons.
fn separator_mark(out: &mut Out, r: R, ink: u32) {
    let (cx, cy, k) = (r.x + r.w / 2.0, r.y + r.h / 2.0, PICTURE / 24.0);
    out.rect(R::new(cx - 0.75 * k, cy - 9.0 * k, 1.5 * k, 18.0 * k), ink);
    for x in [cx - 7.0 * k, cx + 7.0 * k] {
        out.round(R::new(x - 3.0 * k, cy - 3.0 * k, 6.0 * k, 6.0 * k), ink, k);
    }
}

/// The bar's own buttons in `r`, as many rows as it is tall.
fn strip(out: &mut Out, buttons: &[Shown], r: R, th: &Theme) {
    out.rect(r, th.list);
    out.hit(r, Hit::Block);
    let n = across(r.w);
    for (k, b) in buttons.iter().enumerate() {
        let y = r.y + (k / n) as f32 * STRIP_ROW;
        if y + STRIP_ROW > r.bottom() + 0.5 {
            break;
        }
        let c = R::new(r.x + (k % n) as f32 * BAR_STEP, y, BAR_STEP, STRIP_ROW);
        if b.chosen {
            out.rect(c, th.chosen_row);
        }
        if b.line {
            out.rect(R::new(c.x, c.y + px(12.0), RIM, c.h - px(24.0)), th.separator);
        }
        let ink = if b.hit.is_some() { th.icon } else { th.icon_disabled };
        bar_lists::picture(out, c, b.icon, b.action, BAR_ICON, ink, th);
        if let Some(hit) = b.hit {
            out.hit(c, hit);
        }
    }
}

/// The commands of the kind shown, in `list`.
fn tree(out: &mut Out, ui: &mut Ui, e: &Editor, list: R, d: &BarSettings, th: &Theme) {
    let rows = settings::shown(ui, e, d);
    out.rect(list, th.list);
    let offset = palettes::scroll_list(out, ui, ScrollId::BarSettings, list, rows.len() as f32 * ROW, th);
    out.clip(list);
    for (i, row) in rows.iter().enumerate() {
        let r = R::new(list.x, list.y + i as f32 * ROW - offset, list.w, ROW);
        if r.bottom() < list.y {
            continue;
        }
        if r.y > list.bottom() {
            break;
        }
        if d.chosen.as_ref() == Some(&row.path) {
            out.rect(r, th.chosen_row);
        }
        let x = r.x + IN + LEVEL * f32::from(row.depth);
        if row.parent {
            let mark = if row.open { Icon::ChevronDown } else { Icon::ChevronRight };
            out.icon(R::new(x - 15.0, r.y, 13.0, r.h), mark, 13.0, th.text);
        }
        let words = R::new(x, r.y, (r.right() - x - 8.0).max(1.0), r.h);
        out.text_fitted(words, row.label.as_str(), WORDS, th.text, Align::Left, words.w);
        out.hline(r.x, r.right(), r.bottom() - RIM, th.separator);
        out.hit(r, Hit::BarRow(u16::try_from(i).unwrap_or(u16::MAX)));
    }
    out.unclip();
    super::late_bars(out, ui);
}
