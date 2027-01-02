//! Modifier Key Settings as the phone layout's page. The reference's phone page was never opened, so this
//! layout is OURS, made of the other pages' measured parts: the two pages' round buttons, the tool and its
//! processes, Refine's boxes, then a row for each combination of keys with its list and, under it, what it
//! gives and Settings; Reset; Cancel and OK. What the tablet opens over the dialog (a row's settings, the
//! tools' tree, Reset's question) is a page of its own here.

use super::super::Ui;
use super::super::dialog::Dialog;
use super::super::draw::{Align, Out, R};
use super::super::hits::{Action, ChoiceId, Hit, ScrollId};
use super::super::icons::Icon;
use super::super::modifier_keys::{Detail, HELP, INPUT_LIST, ModifierKeysDialog, OUTPUT_LIST, RESET_TEXT, SELECT_TOOL};
use super::super::theme::Theme;
use super::form::{self, Button, CANCEL_OK, Form, RIM, ROW, STACKED, TICK, TIGHT, WORDS};
use super::page::{MAIN, SUB};
use super::{menu, px};
use crate::modkeys::{self, Line, ROWS};

/// The lists' share of a row, a row's Settings button's width, and the tools' tree's level.
const LIST: f32 = 0.54;
const SETTINGS: f32 = px(200.0);
const LEVEL: f32 = 14.0;
/// The opener before a tool's or a group's name: as wide as a finger needs.
const OPENER: f32 = px(77.0);
/// What a round button's or a check box's row has over and under its mark: the whole row is a finger's.
const SPARE: f32 = (ROW - TICK) / 2.0;

/// Draws the page over the whole area.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, dialog: &Dialog, d: &ModifierKeysDialog, th: &Theme) {
    let title = dialog.title();
    if d.asking {
        let answer = |yes: bool| Hit::Act(Action::ModifierKeysResetAnswer(yes));
        form::question(out, ui, title, RESET_TEXT, &[("Cancel", answer(false)), ("OK", answer(true))], th);
        return;
    }
    if let Some(detail) = &d.detail {
        let answer = |ok: bool| Hit::Act(Action::ModifierKeysDetailAnswer(ok));
        let buttons: [Button<'_>; 2] = [("Cancel", answer(false)), ("OK", answer(true))];
        let rows = |f: &mut Form<'_>| {
            if detail.picker() {
                tree(f, d, detail);
            } else {
                lines(f, d, detail);
            }
        };
        form::page(out, ui, dialog, detail.title(), ScrollId::Page(SUB), &buttons, th, &rows);
        if !d.detail_ok() {
            form::greyed_ok(out, ui.area, &buttons, &form::look(ui.theme, th));
        }
        return;
    }
    let rows = |f: &mut Form<'_>| settings(f, d);
    form::page(out, ui, dialog, title, ScrollId::Page(MAIN), &CANCEL_OK, th, &rows);
}

/// The page's rows.
fn settings(f: &mut Form<'_>, d: &ModifierKeysDialog) {
    f.lead = form::GAP - SPARE;
    for (name, tool) in [("General settings", false), ("Tool-specific settings", true)] {
        mark_row(f, true, d.tool_page == tool, name, Hit::Act(Action::ModifierKeysPage(tool)));
    }
    f.lead = form::GAP - SPARE;
    if d.tool_page {
        let shown = if d.tool.is_empty() { "---" } else { d.tool.as_str() };
        let r = f.place(ROW);
        let w = r.w * LIST;
        f.label(r.y + r.h / 2.0, r.right() - w - TIGHT, "Tool", true);
        f.button_at(R::new(r.right() - w, r.y, w, r.h), shown, Some(Hit::Act(Action::ModifierKeysDetail(SELECT_TOOL))));
        for (name, shown, list) in [
            ("Output process", modkeys::output_name(d.kind), OUTPUT_LIST),
            ("Input process", modkeys::input_name(d.kind), INPUT_LIST),
        ] {
            f.lead = STACKED;
            f.list_row(name, w, shown, Some(ChoiceId::AdjustList(list)), true);
        }
    }
    f.plain_heading("Refine");
    refine(f, d);
    f.y += form::GAP - SPARE;
    f.out.rect(R::new(f.x0, f.y, f.x1 - f.x0, RIM), f.th.separator);
    f.lead = STACKED;
    let shown = d.rows();
    for row in &shown {
        key_row(f, d, *row);
    }
    if shown.is_empty() {
        f.lead = form::GAP;
        f.text_row("No key matches Refine.", None);
    }
    f.lead = form::GAP;
    f.button_row(f32::MAX, "Reset", Some(Hit::Act(Action::ModifierKeysReset)));
    let help = HELP.join(" ");
    f.note(&[help.as_str()]);
}

/// A round button's or a check box's row, all of it pressed: the mark alone is too low for a finger. The
/// next comes straight under it.
fn mark_row(f: &mut Form<'_>, round: bool, on: bool, name: &str, hit: Hit) {
    let r = f.place(ROW);
    if round {
        f.radio_at(r.y + r.h / 2.0, r.right(), on, name, Some(hit));
    } else {
        f.check_at(R::new(r.x, r.y + SPARE, TICK, TICK), r.right(), on, name, Some(hit));
    }
    // (a long name's further lines are its row's too)
    f.out.hit(R::new(r.x, r.y, r.w, (f.y - r.y).max(r.h)), hit);
    f.lead = 0.0;
}

/// Refine's six boxes, three across, each with its share of the row to press.
fn refine(f: &mut Form<'_>, d: &ModifierKeysDialog) {
    let boxes = modkeys::REFINE_BOXES;
    f.lead = form::HEAD - SPARE;
    for line in boxes.chunks(3) {
        let r = f.place(ROW);
        let w = r.w / 3.0;
        for (k, bits) in line.iter().copied().enumerate() {
            let name = match bits {
                modkeys::MOUSE => "Mouse",
                modkeys::PEN_GESTURE => "Pen/Gesture",
                k => modkeys::key_name(k, modkeys::MAC),
            };
            let on = d.refine & bits == bits;
            let hit =
                (on || modkeys::refine_enabled(d.refine, bits)).then_some(Hit::Act(Action::ModifierKeysRefine(bits)));
            let x = r.x + k as f32 * w;
            f.check_at(R::new(x, r.y + SPARE, TICK, TICK), x + w - TIGHT, on, name, hit);
            f.out.hit(R::new(x, r.y, w, r.h), hit.unwrap_or(Hit::Block));
        }
        f.lead = 0.0;
    }
}

/// The keys of [`ROWS`]`[row]` with the list of what they can do; under them what they give, by name, and
/// Settings where that is chosen on a page of its own.
fn key_row(f: &mut Form<'_>, d: &ModifierKeysDialog, row: usize) {
    let (Some(keys), Ok(list)) = (ROWS.get(row).copied(), u8::try_from(row)) else { return };
    let (set, own) = d.shown(keys);
    let r = f.place(ROW);
    let w = r.w * LIST;
    let b = R::new(r.right() - w, r.y, w, r.h);
    f.label(r.y + r.h / 2.0, b.x - TIGHT, &modkeys::label(keys, modkeys::MAC), true);
    f.list_at(b, d.kind_text(keys), Some(ChoiceId::AdjustList(list)));
    let names: Vec<String> =
        set.iter().filter(|p| p.line().is_some_and(Line::detailed)).map(|p| d.keys.name_of(*p)).collect();
    let detailed = own && d.line(keys).detailed();
    if detailed || !names.is_empty() {
        f.lead = STACKED;
        let r = f.place(ROW);
        let button = if detailed { SETTINGS.min(r.w * 0.4) } else { 0.0 };
        // (a tool's row showing the general settings: dimmed, as on the tablet)
        let ink = if own { f.th.text } else { f.lk.greyed_words };
        let words = R::new(r.x + RIM, r.y, (r.w - button - TIGHT).max(1.0), r.h);
        f.words(words, &names.join(", "), ink, Align::Left);
        if detailed {
            let b = R::new(r.right() - button, r.y, button, r.h);
            f.button_at(b, "Settings", Some(Hit::Act(Action::ModifierKeysDetail(list))));
        }
    }
    f.y += STACKED;
    f.out.rect(R::new(f.x0, f.y, f.x1 - f.x0, RIM), f.th.separator);
    f.lead = STACKED;
}

/// A detail's line `i` pressed.
fn item(i: usize) -> Hit {
    Hit::Act(Action::ModifierKeysDetailItem(u16::try_from(i).unwrap_or(u16::MAX)))
}

/// A row's extras as check boxes, or its view actions as round buttons.
fn lines(f: &mut Form<'_>, d: &ModifierKeysDialog, detail: &Detail) {
    f.lead = form::GAP - SPARE;
    for (i, name) in d.detail_lines().iter().enumerate() {
        let on = detail.ticked.get(i).copied().unwrap_or(false);
        mark_row(f, !detail.line.several(), on, name, item(i));
    }
}

/// The tools with their groups and sub tools.
fn tree(f: &mut Form<'_>, d: &ModifierKeysDialog, detail: &Detail) {
    f.lead = form::GAP;
    for i in d.tree_shown() {
        let Some(t) = d.tree.get(i) else { continue };
        let r = f.place(menu::ROW);
        f.lead = 0.0;
        if detail.ticked.get(i).copied().unwrap_or(false) {
            f.out.rect(r, f.th.chosen_row);
        }
        let x = r.x + LEVEL * f32::from(t.depth);
        let opener = R::new(x, r.y, OPENER.min(r.right() - x), r.h);
        if t.opens {
            let open = detail.open.get(i).copied().unwrap_or(false);
            let mark = if open { Icon::ChevronDown } else { Icon::ChevronRight };
            f.out.icon(R::new(x, r.y, 22.0, r.h), mark, 15.0, f.th.icon);
        }
        let choosable = d.choosable(i);
        let ink = if choosable || t.opens { f.th.text } else { f.th.text_disabled };
        let words = R::new(x + 24.0, r.y, (r.right() - x - 28.0).max(1.0), r.h);
        f.out.text_fitted(words, t.name.as_str(), WORDS, ink, Align::Left, words.w);
        f.out.hline(r.x, r.right(), r.bottom() - RIM, f.th.separator);
        let opens = Hit::Act(Action::ModifierKeysDetailOpen(u16::try_from(i).unwrap_or(u16::MAX)));
        // (one that can't be chosen opens all along its row; ours)
        match (choosable, t.opens) {
            (true, true) => {
                f.out.hit(r, item(i));
                f.out.hit(opener, opens);
            }
            (true, false) => f.out.hit(r, item(i)),
            (false, true) => f.out.hit(r, opens),
            (false, false) => f.out.hit(r, Hit::Block),
        }
    }
}
