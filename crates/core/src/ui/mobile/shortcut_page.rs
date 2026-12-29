//! Shortcut Settings as the phone layout's page. Measured: the phone's App Settings have its line; its page
//! there was never opened, so this layout is OURS, made of the other pages' measured parts: the title bar,
//! the category's list, the commands in rows as tall as the main menu's, Edit, Add and Delete shortcut and
//! Reset as tall as the foot's buttons, a note, Cancel and OK. On its side the buttons stand at the list's
//! right.

use super::super::bar_settings::SOURCES;
use super::super::dialog::Dialog;
use super::super::draw::{Align, Out, R};
use super::super::hits::{Action, ChoiceId, Hit, ScrollId};
use super::super::icons::Icon;
use super::super::shortcut_settings::{self as settings, Ask, Line, ShortcutAction, ShortcutSettings};
use super::super::theme::Theme;
use super::super::{Ui, palettes};
use super::form::{self, CANCEL_OK, FOOT, GAP, LINE, RIM, SIDE, TITLE, WORDS};
use super::menu;
use crate::editor::Editor;

/// A row, and how far its words stand in, a level more, and its keys' column from the list's right.
const ROW: f32 = menu::ROW;
const IN: f32 = 18.0;
const LEVEL: f32 = 12.0;
const KEYS: f32 = 86.0;
/// The buttons' column on a phone on its side, the most and as a share of the page.
const COLUMN: (f32, f32) = (150.0, 0.34);
/// The note, and the one while a key is waited for.
const NOTES: [&str; 2] = [
    "Choose a command or a tool, press [Edit shortcut], then the key on a connected keyboard.",
    "Press the key now, with Ctrl, Shift or Alt if it should have them. A touch on this page takes it.",
];

/// Where the page's parts are: the category's row, the list, the four buttons and the note.
struct Places {
    source: R,
    list: R,
    buttons: [R; 4],
    note: R,
}

fn places(a: R) -> Places {
    let (h, _, gap) = FOOT;
    let (x, w) = (a.x + SIDE, a.w - 2.0 * SIDE);
    let top = a.y + TITLE + GAP;
    // (over the foot's buttons)
    let end = form::body(a).bottom();
    let tall = |room: f32| NOTES.iter().map(|n| form::wrapped(n, room).len()).max().unwrap_or(0) as f32 * LINE;
    if a.w > a.h {
        let column = COLUMN.0.min(a.w * COLUMN.1);
        let (left, bx) = (w - column - GAP, x + w - column);
        let source = R::new(x, top, left, form::ROW);
        let from = source.bottom() + GAP;
        let apart = gap / 2.0;
        let b = |k: f32| R::new(bx, top + k * (h + apart), column, h);
        let under = b(3.0).bottom() + apart;
        return Places {
            source,
            list: R::new(x, from, left, (end - from).max(1.0)),
            buttons: [b(0.0), b(1.0), b(2.0), b(3.0)],
            note: R::new(bx, under, column, (end - under).max(0.0)),
        };
    }
    let source = R::new(x, top, w, form::ROW);
    let words = tall(w);
    let note = R::new(x, end - words, w, words);
    let half = (w - gap) / 2.0;
    let rows = note.y - GAP - 2.0 * h - gap;
    let b = |i: f32, k: f32| R::new(x + i * (half + gap), rows + k * (h + gap), half, h);
    let from = source.bottom() + GAP;
    Places {
        source,
        list: R::new(x, from, w, (rows - GAP - from).max(1.0)),
        buttons: [b(0.0, 0.0), b(1.0, 0.0), b(0.0, 1.0), b(1.0, 1.0)],
        note,
    }
}

/// Draws the page over the whole area.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, dialog: &Dialog, d: &ShortcutSettings, th: &Theme) {
    let title = dialog.title();
    let (no, yes) = (Hit::Act(Action::DialogCancel), Hit::Act(Action::DialogOk));
    if let Some(ask) = &d.ask {
        let text = match ask {
            Ask::Taken { lines, .. } => lines.join("\n"),
            Ask::Reset => settings::RESET_ASKED.join("\n"),
        };
        form::question(out, ui, title, &text, &[("No", no), ("Yes", yes)], th);
        return;
    }
    let a = ui.area;
    let lk = form::look(ui.theme, th);
    let l = places(a);
    form::ground(out, a, title, no, th);
    // the category
    let name = "Category:";
    let label = super::super::build::text_width(name, WORDS) + GAP;
    out.text(R::new(l.source.x + RIM, l.source.y, label, l.source.h), name, WORDS, th.text, Align::Left);
    let list = R::new(l.source.x + label, l.source.y, l.source.w - label, l.source.h);
    source_list(out, ui, list, SOURCES.get(d.source).copied().unwrap_or_default(), &lk, th);
    let lines = settings::lines(ui, e, d);
    rows(out, ui, l.list, &lines, d, th);
    // (while a key is waited for a press anywhere but a button takes it)
    if d.waiting.is_some() {
        let under = R::new(a.x, a.y + TITLE, a.w, a.h - TITLE);
        out.hit(under, Hit::Act(Action::Shortcuts(ShortcutAction::Take)));
    }
    // what the chosen row's buttons can do
    let line = settings::chosen(&lines, d);
    let (any, has) = (line.is_some(), line.is_some_and(|l| !l.keys.is_empty()));
    let own = [
        ("Edit shortcut", any, ShortcutAction::Edit),
        ("Add shortcut", any, ShortcutAction::Add),
        ("Delete shortcut", has, ShortcutAction::Delete),
        ("Reset", true, ShortcutAction::Reset),
    ];
    for ((words, on, act), r) in own.into_iter().zip(l.buttons) {
        if on {
            form::wide_button(out, r, words, Hit::Act(Action::Shortcuts(act)), false, &lk, th);
        } else {
            out.round(r, lk.greyed, form::CORNER);
            out.text_fitted(r, words, WORDS, lk.greyed_words, Align::Centre, r.w);
            out.hit(r, Hit::Block);
        }
    }
    let [told, waiting] = NOTES;
    let note = if d.waiting.is_some() { waiting } else { told };
    for (k, words) in form::wrapped(note, l.note.w).into_iter().enumerate() {
        let r = R::new(l.note.x, l.note.y + k as f32 * LINE, l.note.w, LINE);
        if r.bottom() <= l.note.bottom() + 0.5 {
            out.text(r, words, WORDS, th.text, Align::Left);
        }
    }
    form::foot(out, a, &CANCEL_OK, &lk, th);
}

/// The list of the commands' kinds in `list`, `shown` the one chosen.
pub(super) fn source_list(out: &mut Out, ui: &Ui, list: R, shown: &str, lk: &form::Look, th: &Theme) {
    let open = ui.popup.as_ref().is_some_and(|p| p.choice == ChoiceId::BarSource);
    let rim = if open { lk.lit_rim } else { lk.rim };
    out.rimmed(list, rim, if open { lk.open } else { lk.fill }, RIM, form::CORNER, form::CORNER - RIM);
    let words = R::new(list.x + 6.0, list.y, (list.w - 28.0).max(1.0), list.h);
    out.text_fitted(words, shown, WORDS, th.text, Align::Left, words.w);
    out.icon(R::new(list.right() - 22.0, list.y, 20.0, list.h), Icon::ChevronDown, 20.0, th.icon);
    out.hit(list, Hit::Choice(ChoiceId::BarSource));
}

/// The commands' rows in `list`.
fn rows(out: &mut Out, ui: &mut Ui, list: R, lines: &[Line], d: &ShortcutSettings, th: &Theme) {
    out.rect(list, th.list);
    let offset = palettes::scroll_list(out, ui, ScrollId::BarSettings, list, lines.len() as f32 * ROW, th);
    out.clip(list);
    let keys_x = list.right() - KEYS;
    for (i, line) in lines.iter().enumerate() {
        let r = R::new(list.x, list.y + i as f32 * ROW - offset, list.w, ROW);
        if r.bottom() < list.y {
            continue;
        }
        if r.y > list.bottom() {
            break;
        }
        if settings::is_chosen(line, d) {
            out.rect(r, th.chosen_row);
        }
        let x = r.x + IN + LEVEL * f32::from(line.row.depth);
        if line.row.parent {
            let mark = if line.row.open { Icon::ChevronDown } else { Icon::ChevronRight };
            out.icon(R::new(x - 15.0, r.y, 13.0, r.h), mark, 13.0, th.text);
        }
        let ink = if line.row.parent || line.id.is_some() { th.text } else { th.text_disabled };
        let label = R::new(x, r.y, (keys_x - x - 8.0).max(1.0), r.h);
        out.text_fitted(label, line.row.label.as_str(), WORDS, ink, Align::Left, label.w);
        let cell = R::new(keys_x - 4.0, r.y + 2.0, KEYS - 2.0, r.h - 4.0);
        let words = match settings::waited(lines, i, d) {
            Some(words) => {
                out.rect(cell, th.field);
                out.outline(cell, th.focus, 1.0, 0.0);
                words
            }
            None => line.keys.clone(),
        };
        let keys = R::new(keys_x, r.y, KEYS - 8.0, r.h);
        out.text_fitted(keys, words, WORDS, th.text, Align::Left, keys.w);
        out.hline(r.x, r.right(), r.bottom() - RIM, th.separator);
        out.hit(r, Hit::BarRow(u16::try_from(i).unwrap_or(u16::MAX)));
    }
    out.unclip();
    super::late_bars(out, ui);
}
