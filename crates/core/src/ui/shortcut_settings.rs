//! Shortcut Settings (File, the tablet's own menu): the commands and tools in lists with their keys, a
//! key changed, added or taken away, and all of it kept with OK. A key is set by pressing it: Edit
//! shortcut or Add shortcut waits for it, Enter or a press on the dialog takes it, Esc calls it off.
//!
//! Measured (the official help's pictures, at 100 %, px from the window's top left): 698 x 547; the title
//! bar 24, the frame 5 at the left and 3 at the right and the foot; a box round it all but the
//! right column at (15, 34), 579 x 509; "Category:" at 71 and its list 200 x 24 at (125, 44); the list 439 x 297 at
//! (21, 80) on `#3F3F3F`, its rows 25 apart, their words from 38, the keys from 356 (294 for the
//! pop-up palettes), a command's further keys on rows of their own; Edit, Add and Delete shortcut 120 x 25 at
//! 470, from 79 down 30 apart; OK, Cancel and Reset 80 wide at 605, at 34, 64 and 104; the note's box
//! 569 x 144 at (20, 389). GUESSES: all the words but the buttons' (our own); a key somebody has already is
//! asked about, and moved on Yes; a button pressed while a key is waited for takes the key first; the
//! lines not built can't be given keys.

use super::adjust::button;
use super::bar_settings::{self, Row, SOURCES};
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, Hit, ScrollId};
use super::icons::Icon;
use super::layout::TEXT;
use super::mobile::form;
use super::theme::Theme;
use super::{Dialog, Ui, bar_lists, keys};
use crate::editor::Editor;
use crate::shortcuts::{KeyMap, Keys};

pub const SIZE: (f32, f32) = (698.0, 547.0);
const TITLE: f32 = 24.0;
/// The category list's lines: Command Bar Settings' but its last (the drawing colours).
pub const CATEGORIES: usize = 5;
pub const ROW: f32 = 25.0;
/// The list, its words' and its keys' columns.
const LIST: [f32; 4] = [21.0, 80.0, 439.0, 297.0];
const WORDS: f32 = 38.0;
const KEYS: [f32; 2] = [356.0, 294.0];
const LINE: u32 = 0x222222;
/// How far each level stands in (ours, as Command Bar Settings' at its size).
const INDENT: f32 = 15.0;
/// What Reset asks (ours).
pub(super) const RESET_ASKED: [&str; 2] =
    ["Give every command and tool its first shortcuts again?", "Nothing is kept before OK is pressed."];
/// The longest name the question shows whole, characters (ours).
const NAME: usize = 40;

/// What the dialog's buttons do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutAction {
    Open,
    Edit,
    Add,
    Delete,
    /// The key waited for is the one pressed last.
    Take,
    Reset,
}

/// A key waited for: whose, which of its keys it replaces (none: one more), and the one pressed so far.
#[derive(Clone, Debug, PartialEq)]
pub struct Waiting {
    pub id: &'static str,
    pub at: Option<usize>,
    pub keys: Option<Keys>,
}

/// A question over the dialog: Yes and No answer it.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The key belongs to others (`names`): taken from them on Yes.
    Taken {
        waiting: Waiting,
        keys: Keys,
        owners: Vec<&'static str>,
        lines: [String; 2],
    },
    Reset,
}

/// The dialog's state: the list shown, its open lines, the row chosen (its line and which of its keys)
/// and the keys as changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShortcutSettings {
    pub source: usize,
    pub open: Vec<Vec<u16>>,
    pub chosen: Option<(Vec<u16>, usize)>,
    pub map: KeyMap,
    pub waiting: Option<Waiting>,
    pub ask: Option<Ask>,
}

/// One row as shown: a line's first key on its own row, its others on rows under it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    pub row: Row,
    /// Its command's name (none: a heading, or a line not built).
    pub id: Option<&'static str>,
    pub nth: usize,
    pub keys: String,
}

impl ShortcutSettings {
    /// Category `i` shown from its first line, the pop-up palettes' heading open (measured).
    pub fn choose_source(&mut self, i: usize) {
        if i < CATEGORIES {
            self.source = i;
            self.open = if i == bar_lists::PALETTES { vec![vec![0]] } else { Vec::new() };
            self.chosen = None;
        }
    }

    /// Command `id` has `keys` in place of its key `at`, or as one more.
    fn put(&mut self, e: &Editor, id: &str, at: Option<usize>, keys: Keys) {
        let mut own = keys::keys_of(e, &self.map, id);
        match at.and_then(|i| own.get_mut(i)) {
            Some(k) => *k = keys.clone(),
            None => own.push(keys.clone()),
        }
        self.map.set(id, own, &keys::made_for(e, id));
        if let Some(c) = self.chosen.as_mut() {
            c.1 = keys::keys_of(e, &self.map, id).iter().position(|k| *k == keys).unwrap_or(0);
        }
    }

    /// Command `id` without the keys `gone` says.
    fn without(&mut self, e: &Editor, id: &str, gone: impl Fn(usize, &Keys) -> bool) {
        let own = keys::keys_of(e, &self.map, id).into_iter().enumerate();
        let left = own.filter(|(i, k)| !gone(*i, k)).map(|k| k.1).collect();
        self.map.set(id, left, &keys::made_for(e, id));
    }
}

/// The rows dialog `d` shows.
pub(crate) fn lines(ui: &Ui, e: &Editor, d: &ShortcutSettings) -> Vec<Line> {
    let tree = keys::tree(ui, e, d.source);
    let mut out = Vec::new();
    for row in bar_settings::rows(&tree, &d.open) {
        let id = bar_settings::item(&tree, &row.path).and_then(|it| it.action).and_then(keys::id_of);
        let own = id.map(|id| keys::keys_of(e, &d.map, id)).unwrap_or_default();
        let text = |k: Option<&Keys>| k.map(Keys::text).unwrap_or_default();
        out.push(Line { keys: text(own.first()), row: row.clone(), id, nth: 0 });
        for (nth, k) in own.iter().enumerate().skip(1) {
            let row = Row { label: String::new(), parent: false, open: false, ..row.clone() };
            out.push(Line { row, id, nth, keys: k.text() });
        }
    }
    out
}

/// The chosen row, when it is a command's.
pub(super) fn chosen(lines: &[Line], d: &ShortcutSettings) -> Option<Line> {
    let (path, nth) = d.chosen.as_ref()?;
    lines.iter().find(|l| l.row.path == *path && l.nth == *nth && l.id.is_some()).cloned()
}

/// Whether `line` is the chosen row.
pub(super) fn is_chosen(line: &Line, d: &ShortcutSettings) -> bool {
    d.chosen.as_ref().is_some_and(|(path, nth)| line.row.path == *path && line.nth == *nth)
}

/// What row `i` shows of the key waited for, on the row it is waited for: the row of the key replaced,
/// else the line's last.
pub(super) fn waited(lines: &[Line], i: usize, d: &ShortcutSettings) -> Option<String> {
    let (line, w) = (lines.get(i)?, d.waiting.as_ref()?);
    let last = lines.get(i + 1).is_none_or(|n| n.row.path != line.row.path);
    let here = line.id == Some(w.id) && w.at.map_or(last, |n| n == line.nth);
    here.then(|| w.keys.as_ref().map_or_else(|| "...".to_owned(), Keys::text))
}

/// Draws the dialog in `r`.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, d: &ShortcutSettings, th: &Theme) {
    let at = |q: [f32; 4]| R::new(r.x + q[0], r.y + q[1], q[2], q[3]);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    out.hit(r, Hit::Block);
    out.rect(at([5.0, TITLE, SIZE.0 - 8.0, SIZE.1 - TITLE - 3.0]), th.bar);
    out.system_words(at([0.0, 0.0, SIZE.0, TITLE]), "Shortcut Settings", TEXT, th.text_dim, Align::Centre);
    let close = at([SIZE.0 - TITLE, 0.0, TITLE, TITLE]);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.outline(at([15.0, 34.0, 579.0, 509.0]), th.separator, 1.0, 0.0);
    out.text(at([21.0, 44.0, 98.0, 24.0]), "Category:", TEXT, th.text, Align::Right);
    let source = at([125.0, 44.0, 200.0, 24.0]);
    out.rect(source, th.button_rim);
    out.rect(source.inset(1.0 / 1.5), th.field);
    let name = SOURCES.get(d.source).copied().unwrap_or_default();
    out.text(at([133.0, 44.0, 168.0, 24.0]), name, TEXT, th.text, Align::Left);
    out.icon(at([303.0, 44.0, 18.0, 24.0]), Icon::ChevronDown, 12.0, th.icon);
    out.hit(source, Hit::Choice(ChoiceId::BarSource));
    let lines = lines(ui, e, d);
    draw_rows(out, ui, at(LIST), r.x, &lines, d, th);
    draw_note(out, at([20.0, 389.0, 569.0, 144.0]), d, th);
    // (while a key is waited for a press anywhere but a button takes it)
    if d.waiting.is_some() {
        out.hit(r, act(ShortcutAction::Take));
    }
    out.hit(close, Hit::Act(Action::DialogCancel));
    let line = chosen(&lines, d);
    let lit = |on: bool, a: ShortcutAction| on.then_some(Action::Shortcuts(a));
    let any = line.is_some();
    let has = line.is_some_and(|l| !l.keys.is_empty());
    let own = [
        ("Edit shortcut", any, ShortcutAction::Edit),
        ("Add shortcut", any, ShortcutAction::Add),
        ("Delete shortcut", has, ShortcutAction::Delete),
    ];
    for (k, (label, on, a)) in own.into_iter().enumerate() {
        button(out, at([470.0, 79.0 + 30.0 * k as f32, 120.0, 25.0]), label, lit(on, a), false, th);
    }
    button(out, at([605.0, 34.0, 80.0, 25.0]), "OK", Some(Action::DialogOk), true, th);
    button(out, at([605.0, 64.0, 80.0, 25.0]), "Cancel", Some(Action::DialogCancel), false, th);
    button(out, at([605.0, 104.0, 80.0, 25.0]), "Reset", lit(true, ShortcutAction::Reset), false, th);
    match &d.ask {
        Some(Ask::Taken { lines, .. }) => bar_settings::draw_question(out, r, lines, th),
        Some(Ask::Reset) => {
            bar_settings::draw_question(out, r, &RESET_ASKED.map(str::to_owned), th);
        }
        None => {}
    }
}

fn act(a: ShortcutAction) -> Hit {
    Hit::Act(Action::Shortcuts(a))
}

/// The list's rows in `list`, the window's left at `left`.
fn draw_rows(out: &mut Out, ui: &mut Ui, list: R, left: f32, lines: &[Line], d: &ShortcutSettings, th: &Theme) {
    out.rect(list, th.list);
    let content = lines.len() as f32 * ROW;
    let offset = super::palettes::scroll_list(out, ui, ScrollId::BarSettings, list, content, th);
    let width = list.w - 13.0;
    let keys_x = left + if d.source == bar_lists::PALETTES { KEYS[1] } else { KEYS[0] };
    out.clip(R::new(list.x, list.y, width, list.h));
    for (i, line) in lines.iter().enumerate() {
        let y = list.y + i as f32 * ROW - offset;
        if y + ROW < list.y {
            continue;
        }
        if y > list.bottom() {
            break;
        }
        let box_ = R::new(list.x, y, width, ROW - 1.0);
        if is_chosen(line, d) {
            out.rect(box_, th.chosen_row);
        }
        let x = left + WORDS + INDENT * f32::from(line.row.depth);
        if line.row.parent {
            let mark = if line.row.open { Icon::ChevronDown } else { Icon::ChevronRight };
            out.icon(R::new(x - 15.0, y, 13.0, box_.h), mark, 10.0, th.text);
        }
        let ink = if line.row.parent || line.id.is_some() { th.text } else { th.text_disabled };
        out.text(R::new(x, y, keys_x - x - 6.0, box_.h), line.row.label.clone(), TEXT, ink, Align::Left);
        let cell = R::new(keys_x - 4.0, y, box_.right() - keys_x + 4.0, box_.h);
        let words = match waited(lines, i, d) {
            Some(words) => {
                out.rect(cell, th.field);
                out.outline(cell, th.focus, 1.0, 0.0);
                words
            }
            None => line.keys.clone(),
        };
        out.text(R::new(keys_x, y, cell.w - 6.0, box_.h), words, TEXT, th.text, Align::Left);
        let next = lines.get(i + 1).map_or(0, |n| n.row.depth);
        let line_in = INDENT * f32::from(next);
        out.rect(R::new(list.x + line_in, y + ROW - 1.0, width - line_in, 1.0), th.pick(LINE, th.divider));
        out.hit(box_, Hit::BarRow(u16::try_from(i).unwrap_or(u16::MAX)));
    }
    out.unclip();
}

/// The note at the foot: how a key is set, in our words.
fn draw_note(out: &mut Out, b: R, d: &ShortcutSettings, th: &Theme) {
    out.outline(b, th.separator, 1.0, 0.0);
    bar_settings::info_mark(out, R::new(b.x + 12.0, b.y + 12.0, 28.0, 28.0), th.bar, th);
    let parts: &[&str] = if d.waiting.is_some() {
        &[
            "Press the key now, with Ctrl, Shift or Alt held if it should have them.",
            "Enter, or a press on this window, takes it. Esc leaves the shortcut as it was.",
        ]
    } else {
        &[
            "Choose a command or a tool in the list, press [Edit shortcut], then the key it should have.",
            "[Add shortcut] gives it one more key, [Delete shortcut] takes the chosen one away.",
            "Tools may share a key: each press goes on to the next one.",
        ]
    };
    let room = b.w - 62.0;
    let mut y = b.y + 12.0;
    for part in parts {
        for line in form::wrapped_at(part, TEXT, room) {
            out.text(R::new(b.x + 50.0, y, room, 16.0), line, TEXT, th.text, Align::Left);
            y += 16.0;
        }
        y += 4.0;
    }
}

/// `name` no longer than the question has room for.
fn short(name: String) -> String {
    if name.chars().count() <= NAME {
        return name;
    }
    name.chars().take(NAME - 1).chain(['…']).collect()
}

impl Ui {
    /// A press on the dialog's button `a`, or its menu line.
    pub(crate) fn shortcut_act(&mut self, e: &mut Editor, a: ShortcutAction) {
        if a == ShortcutAction::Open {
            let map = e.prefs().shortcuts.clone();
            self.dialog = Some(Dialog::Shortcuts(Box::new(ShortcutSettings { map, ..Default::default() })));
            self.scroll.insert(ScrollId::BarSettings, 0.0);
            return;
        }
        // (a key pressed for the row before is that row's)
        if !self.shortcut_take(e) || a == ShortcutAction::Take {
            return;
        }
        let Some(Dialog::Shortcuts(d)) = self.dialog.as_ref() else { return };
        let line = chosen(&lines(self, e, d), d);
        let Some(Dialog::Shortcuts(d)) = self.dialog.as_mut() else { return };
        if a == ShortcutAction::Reset {
            d.ask = Some(Ask::Reset);
            return;
        }
        let Some((line, id)) = line.and_then(|l| l.id.map(|id| (l, id))) else { return };
        match a {
            ShortcutAction::Edit => d.waiting = Some(Waiting { id, at: Some(line.nth), keys: None }),
            ShortcutAction::Add => d.waiting = Some(Waiting { id, at: None, keys: None }),
            ShortcutAction::Delete => {
                d.without(e, id, |i, _| i == line.nth);
                if let Some(c) = d.chosen.as_mut() {
                    c.1 = line.nth.saturating_sub(1);
                }
            }
            ShortcutAction::Open | ShortcutAction::Take | ShortcutAction::Reset => {}
        }
    }

    /// Row `i` of the list pressed: chosen, a line holding others opened or shut too.
    pub(crate) fn shortcut_row(&mut self, e: &Editor, i: usize) {
        let Some(Dialog::Shortcuts(d)) = self.dialog.as_ref() else { return };
        let Some(line) = lines(self, e, d).into_iter().nth(i) else { return };
        let Some(Dialog::Shortcuts(d)) = self.dialog.as_mut() else { return };
        if line.row.parent {
            match d.open.iter().position(|p| *p == line.row.path) {
                Some(k) => {
                    d.open.remove(k);
                }
                None => d.open.push(line.row.path.clone()),
            }
        }
        d.chosen = Some((line.row.path, line.nth));
    }

    /// A key pressed while one is waited for: that one, Enter taking it and Esc calling it off. False
    /// when none is waited for.
    pub(crate) fn shortcut_key(&mut self, e: &mut Editor, k: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
        let Some(Dialog::Shortcuts(d)) = self.dialog.as_mut() else { return false };
        let Some(w) = d.waiting.as_mut() else { return false };
        match k {
            "ESCAPE" => d.waiting = None,
            "ENTER" => {
                self.shortcut_take(e);
            }
            // (a key that can't be one changes nothing)
            _ => w.keys = Keys::new(k, ctrl, shift, alt).or(w.keys.take()),
        }
        self.bump();
        true
    }

    /// The key waited for, when one was pressed, becomes its command's; asked first when it is
    /// another's. False while that is asked.
    fn shortcut_take(&mut self, e: &Editor) -> bool {
        let Some(Dialog::Shortcuts(d)) = self.dialog.as_mut() else { return true };
        let Some(waiting) = d.waiting.take() else { return true };
        let Some(keys) = waiting.keys.clone() else { return true };
        let owners = keys::owners(e, &d.map, &keys, waiting.id);
        if owners.is_empty() {
            d.put(e, waiting.id, waiting.at, keys);
            return true;
        }
        let names: Vec<String> = owners.iter().map(|id| keys::label(self, e, id)).collect();
        let to = short(keys::label(self, e, waiting.id));
        let lines =
            [format!("{} is already used by {}.", keys.text(), short(names.join(", "))), format!("Give it to {to}?")];
        if let Some(Dialog::Shortcuts(d)) = self.dialog.as_mut() {
            d.ask = Some(Ask::Taken { waiting, keys, owners, lines });
        }
        false
    }

    /// The dialog's OK, or the question's Yes: true when the dialog is done and its keys are kept.
    pub(crate) fn shortcut_ok(&mut self, e: &mut Editor) -> bool {
        let Some(Dialog::Shortcuts(d)) = self.dialog.as_mut() else { return true };
        match d.ask.take() {
            Some(Ask::Taken { waiting, keys, owners, .. }) => {
                for id in owners {
                    d.without(e, id, |_, k| *k == keys);
                }
                d.put(e, waiting.id, waiting.at, keys);
                return false;
            }
            Some(Ask::Reset) => {
                d.map = KeyMap::default();
                return false;
            }
            None => {}
        }
        if !self.shortcut_take(e) {
            return false;
        }
        let Some(Dialog::Shortcuts(d)) = self.dialog.take() else { return true };
        if d.map != e.prefs().shortcuts {
            e.set_prefs(crate::prefs::Prefs { shortcuts: d.map, ..e.prefs().clone() });
            e.mark_settings_changed();
        }
        true
    }

    /// The question's No: the keys as they were. False when nothing is asked.
    pub(crate) fn shortcut_no(&mut self) -> bool {
        match self.dialog.as_mut() {
            Some(Dialog::Shortcuts(d)) => d.ask.take().is_some(),
            _ => false,
        }
    }
}
