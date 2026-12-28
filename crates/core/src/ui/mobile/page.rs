//! The phone layout's full-page dialogs (measured on the phone): which dialogs have one, and which page
//! each shows. New with its forms and Canvas Properties ([`super::new_page`]), Preferences
//! ([`super::prefs_page`]), the export settings ([`super::export_page`]), the colour settings
//! ([`super::colour_page`]), Shortcut Settings ([`super::shortcut_page`]), Modifier Key Settings
//! ([`super::modifier_page`]), the bars' settings ([`super::bar_page`]), Blur border, Expand and Shrink selected area, and messages; every other
//! dialog is the tablet's, fitted to the screen.

use super::super::Ui;
use super::super::dialog::{self, Dialog, SelectionChange};
use super::super::draw::{Out, R};
use super::super::hits::{Action, FieldId, Hit, ScrollId, ToggleId};
use super::super::icons::Icon;
use super::super::story::StoryDialog;
use super::super::theme::Theme;
use super::form::{self, Button, CANCEL_OK, Form};
use super::{export_page, modifier_page, new_page, prefs_page, px};

/// The pages' scrolling (`ScrollId::Page`): the dialog's own, the one open over it and the colour
/// settings' (which come over Preferences and go back to it where it was).
pub const MAIN: u8 = 0;
pub const SUB: u8 = 1;
pub const COLOUR: u8 = 2;

/// The type's two picture buttons (measured: 103 px squares side by side, ending 7 px before the
/// rows' right; the chosen one lit, their pictures' ink about 36 px).
pub const PICTURE_BUTTON: f32 = px(103.0);
const PICTURES_RIGHT: f32 = px(7.0);
const PICTURE: f32 = px(44.0);

/// Whether dialog `d` shows as a phone page (in the phone layout).
pub fn shows(ui: &Ui, d: &Dialog) -> bool {
    ui.on_phone() && built(d)
}

/// The dialogs with a phone page of their own.
pub fn built(d: &Dialog) -> bool {
    match d {
        Dialog::BlurBorder(..)
        | Dialog::Selection(_)
        | Dialog::NewCanvas(_)
        | Dialog::Preferences { .. }
        | Dialog::ExportSettings(_)
        | Dialog::ColourPick(_)
        | Dialog::Shortcuts(_)
        | Dialog::ModifierKeys(_)
        | Dialog::BarSettings(_)
        | Dialog::Message(_) => true,
        Dialog::Story(s) => matches!(&**s, StoryDialog::New(_)),
        _ => false,
    }
}

/// Which page shows for `d`: the dialog's own (the first number; one opened from it keeps it) and the one
/// over it. None for a message, which goes back to the page it was said over.
fn key(d: &Dialog) -> Option<(u8, u8)> {
    Some(match d {
        Dialog::Message(_) => return None,
        Dialog::ColourPick(c) => (c.back.as_deref().and_then(key).map_or(1, |k| k.0), 9),
        Dialog::BlurBorder(..) => (2, 0),
        Dialog::Selection(_) => (3, 0),
        Dialog::NewCanvas(n) => {
            let main = match (n.properties, &n.animation) {
                (true, _) => 4,
                (_, Some(_)) => 5,
                _ => 6,
            };
            (main, u8::from(n.user.add.is_some()))
        }
        Dialog::Story(_) => (7, 0),
        Dialog::Shortcuts(_) => (10, 0),
        Dialog::ModifierKeys(m) => (11, u8::from(m.detail.is_some())),
        Dialog::BarSettings(_) => (12, 0),
        Dialog::ExportSettings(x) => {
            let over = [x.preset_page.is_some(), x.watermark_before.is_some(), x.colour_before.is_some()];
            (8, over.iter().position(|o| *o).map_or(0, |i| i as u8 + 1))
        }
        // each page of Preferences opens at its top
        Dialog::Preferences { page, .. } => (16 + page, 0),
        _ => (0, 0),
    })
}

impl Ui {
    /// The page shown now against the last frame's: another one starts at its top with no pop-up slider.
    pub(crate) fn follow_page(&mut self) {
        let shown = self.dialog.as_ref().filter(|d| shows(self, d));
        let now = match shown {
            Some(Dialog::Message(_)) => return,
            d => d.and_then(key),
        };
        let was = std::mem::replace(&mut self.mobile.page, now);
        if was == now {
            return;
        }
        self.mobile.slider = None;
        self.scroll.remove(&ScrollId::Page(SUB));
        self.scroll.remove(&ScrollId::Page(COLOUR));
        if was.map(|k| k.0) != now.map(|k| k.0) {
            self.scroll.remove(&ScrollId::Page(MAIN));
        }
    }
}

/// Draws dialog `d` as its phone page over the whole area (the colour settings', Shortcut Settings' and the
/// bars' settings' apart, drawn where the frame is built: their pictures are asked for there, their rows read
/// the menus).
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, d: &Dialog, th: &Theme) {
    let id = ScrollId::Page(MAIN);
    match d {
        Dialog::Message(text) => {
            form::question(out, ui, d.title(), text, &[("OK", Hit::Act(Action::DialogOk))], th);
        }
        Dialog::BlurBorder(w, unit, _) => {
            let (label, value) = (format!("Strength({}):", unit.name()), dialog::width_text(*w, true, *unit));
            let rows = |f: &mut Form<'_>| f.number_row(&label, &value, Some(FieldId::DialogAmount), true);
            form::page(out, ui, d, d.title(), id, &CANCEL_OK, th, &rows);
        }
        Dialog::Selection(c) => {
            let rows = |f: &mut Form<'_>| selection(f, c);
            form::page(out, ui, d, d.title(), id, &CANCEL_OK, th, &rows);
        }
        Dialog::NewCanvas(n) => {
            if let Some((line, buttons)) = n.preset_question() {
                let buttons: Vec<Button<'_>> = buttons.iter().map(|(words, a, _)| (*words, Hit::Act(*a))).collect();
                form::question(out, ui, crate::APP_NAME, &line, &buttons, th);
            } else if let Some(add) = &n.user.add {
                let rows = |f: &mut Form<'_>| new_page::add_preset(f, add, n.animation.is_some());
                form::page(out, ui, d, "Add to presets", ScrollId::Page(SUB), &CANCEL_OK, th, &rows);
            } else if let Some(w) = &n.animation {
                let rows = |f: &mut Form<'_>| new_page::animation(f, n, w);
                form::page(out, ui, d, "New", id, &CANCEL_OK, th, &rows);
            } else {
                let title = if n.properties { "Canvas Properties" } else { "New" };
                let rows = |f: &mut Form<'_>| new_page::illustration(f, n);
                form::page(out, ui, d, title, id, &CANCEL_OK, th, &rows);
            }
        }
        Dialog::Story(s) => {
            if let StoryDialog::New(n) = &**s {
                let rows = |f: &mut Form<'_>| new_page::comic(f, n);
                form::page(out, ui, d, s.title(), id, &CANCEL_OK, th, &rows);
            }
        }
        Dialog::Preferences { theme, kind, size, scaling, page, live } => {
            let s = prefs_page::Shown {
                theme: *theme,
                kind: *kind,
                size: *size,
                scaling: *scaling,
                page: *page,
                app: ui.work.app,
            };
            let rows = |f: &mut Form<'_>| prefs_page::preferences(f, s, live);
            form::page(out, ui, d, "Preferences", id, &CANCEL_OK, th, &rows);
        }
        Dialog::ExportSettings(x) => export_page::draw(out, ui, d, x, th),
        Dialog::ModifierKeys(m) => modifier_page::draw(out, ui, d, m, th),
        _ => {}
    }
}

/// Expand's and Shrink's rows: the width, the type's two picture buttons, and Shrink's edge (GUESS: a row
/// of its own under them).
fn selection(f: &mut Form<'_>, c: &SelectionChange) {
    let name = if c.shrink { "Shrinking width" } else { "Expansion width" };
    let label = format!("{name}({}):", c.unit.name());
    f.number_row(&label, &dialog::width_text(c.width, false, c.unit), Some(FieldId::DialogAmount), true);
    let r = f.place(PICTURE_BUTTON);
    let x0 = r.right() - PICTURES_RIGHT - 2.0 * PICTURE_BUTTON;
    f.label(r.y + r.h / 2.0, x0, if c.shrink { "Shrinking type:" } else { "Expansion type:" }, true);
    for (k, (icon, round)) in [(Icon::CornerSquare, false), (Icon::CornerRound, true)].into_iter().enumerate() {
        let b = R::new(x0 + k as f32 * PICTURE_BUTTON, r.y, PICTURE_BUTTON, PICTURE_BUTTON);
        if c.round == round {
            f.out.rect(b, f.lk.chosen);
        }
        f.out.icon(b, icon, PICTURE, f.th.icon);
        f.out.hit(b, Hit::Toggle(ToggleId::DialogRound(round)));
    }
    if c.shrink {
        f.check_row(0.0, c.at_edge, "Shrink at edge of canvas", Some(Hit::Toggle(ToggleId::DialogEdge)));
    }
}
