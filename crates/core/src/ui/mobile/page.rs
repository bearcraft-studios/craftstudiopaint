//! The phone layout's full-page dialogs (measured on the phone, 2.57 px a unit): the whole screen on
//! the phone's ground, a title bar with the title in the middle and a close button at its right, the
//! rows one under another (a label at the left, a white box and its pop-up slider's button at the
//! right), Cancel and OK across the foot. The pop-up slider twice the tablet's, placed by its button.
//! Built so far: Blur border, Expand selected area and Shrink selected area; every other dialog is the
//! tablet's, fitted to the screen.

use super::super::Ui;
use super::super::dialog::{self, Dialog, SliderPopup};
use super::super::draw::{Align, Out, R};
use super::super::hits::{Action, FieldId, Hit, SliderId, ToggleId};
use super::super::icons::Icon;
use super::super::theme::{Theme, ThemeKind};
use super::px;

/// The title bar (measured 62 px), its words (capitals 20 px), the close button (ink 31 px, its
/// middle 24 px in from the right).
pub const TITLE: f32 = px(62.0);
const TITLE_TEXT: f32 = px(23.0);
const CLOSE: (f32, f32) = (px(24.0), px(39.0));
/// A row: its box 40 px under the title bar for the first, 211 x 64 px, its right 112 px in from the
/// screen's right; its label from 41 px, centred on the box (capitals 19 px); the box's number
/// (capitals 16 px) 10 px in; the pop-up slider's ">" (ink 14 x 24 px) 72 px in from the right.
pub const FIRST_ROW: f32 = px(40.0);
pub const BOX: (f32, f32, f32) = (px(211.0), px(64.0), px(112.0));
const LABEL_X: f32 = px(41.0);
const WORDS: f32 = px(21.9);
const NUMBER: (f32, f32) = (px(10.0), px(19.0));
const CHEVRON: (f32, f32) = (px(72.0), px(43.0));
/// The type's two picture buttons (measured: 103 px squares side by side, ending 47 px in from the
/// right, 26 px under the box above; the chosen one `#BDCFE3`, their pictures' ink about 36 px).
pub const PICTURE_BUTTON: f32 = px(103.0);
const PICTURES_RIGHT: f32 = px(47.0);
pub const ROW_GAP: f32 = px(26.0);
const PICTURE: f32 = px(44.0);
/// Cancel and OK (measured: 72 px tall with their rims, 39 px in from the sides and the foot, 26 px
/// apart; Cancel white, OK blue with white words; rims `#8A8A8A`).
pub const FOOT: (f32, f32, f32) = (px(72.0), px(39.0), px(26.0));
/// The pop-up slider: twice the tablet's (measured: 76 x 152 units the tap kind, 36 x 152 the hold
/// kind), its left 120 px (the tap kind) or 12 px (the hold kind) before its button's middle.
pub const POPUP_SCALE: f32 = 2.0;
const POPUP_LEFT: (f32, f32) = (px(120.0), px(12.0));

/// The light theme's colours as measured on the phone (the dark one takes the theme's).
const RIM_LIGHT: u32 = 0x8A8A8A;
const OK_LIGHT: u32 = 0x7FAEE4;
const CHOSEN_LIGHT: u32 = 0xBDCFE3;

/// Whether dialog `d` shows as a phone page (in the phone layout).
pub fn shows(ui: &Ui, d: &Dialog) -> bool {
    ui.mobile_shown() && built(d)
}

/// The dialogs with a phone page of their own.
pub fn built(d: &Dialog) -> bool {
    matches!(d, Dialog::BlurBorder(..) | Dialog::Selection(_))
}

/// The first row's box on the page in `area`.
fn first_box(area: R) -> R {
    let (w, h, right) = BOX;
    R::new(area.right() - right - w, area.y + TITLE + FIRST_ROW, w, h)
}

/// The pop-up slider's ">" beside the first row's box.
pub fn popup_button(area: R) -> R {
    let b = first_box(area);
    let (right, side) = CHEVRON;
    R::new(area.right() - right - side / 2.0, b.y, side, b.h)
}

/// The tap kind's and the hold kind's left edges, by the button in `area` (measured).
pub fn popup_lefts(area: R) -> (f32, f32) {
    let b = popup_button(area);
    let mid = b.x + b.w / 2.0;
    (mid - POPUP_LEFT.0, mid - POPUP_LEFT.1)
}

struct Look {
    rim: u32,
    ok: u32,
    chosen: u32,
}

fn look(ui: &Ui, th: &Theme) -> Look {
    match ui.theme {
        ThemeKind::Light => Look { rim: RIM_LIGHT, ok: OK_LIGHT, chosen: CHOSEN_LIGHT },
        ThemeKind::Dark => Look { rim: th.tablet_rim, ok: th.default_button, chosen: th.chosen },
    }
}

/// Draws dialog `d` as its phone page over the whole area.
pub(crate) fn draw(out: &mut Out, ui: &Ui, d: &Dialog, th: &Theme) {
    let a = ui.area;
    let lk = look(ui, th);
    out.hit(a, Hit::Block);
    out.rect(a, th.bar);
    let (bar, _) = a.split_top(TITLE);
    out.rect(bar, th.header);
    out.text(bar, d.title(), TITLE_TEXT, th.text, Align::Centre);
    let (right, ink) = CLOSE;
    let x = R::new(bar.right() - right - bar.h / 2.0, bar.y, bar.h, bar.h);
    out.icon(x, Icon::Close, ink, th.icon);
    out.hit(x, Hit::Act(Action::DialogCancel));
    // the first row: the width
    let (label, value) = match d {
        Dialog::BlurBorder(w, unit, _) => (format!("Strength({}):", unit.name()), dialog::width_text(*w, true, *unit)),
        Dialog::Selection(c) => {
            let name = if c.shrink { "Shrinking width" } else { "Expansion width" };
            (format!("{name}({}):", c.unit.name()), dialog::width_text(c.width, false, c.unit))
        }
        _ => return,
    };
    let b = first_box(a);
    out.text(R::new(a.x + LABEL_X, b.y, b.x - a.x - LABEL_X, b.h), label, WORDS, th.text, Align::Left);
    out.rect(b, lk.rim);
    out.rect(b.inset(px(1.0)), 0xFFFFFF);
    let (pad, size) = NUMBER;
    out.text(R::new(b.x + pad, b.y, b.w - 2.0 * pad, b.h), value, size, 0x333333, Align::Left);
    out.hit(b, Hit::Field(FieldId::DialogAmount));
    let pop = popup_button(a);
    out.icon(pop, Icon::ChevronRight, CHEVRON.1, th.icon);
    out.hit(pop, Hit::Toggle(ToggleId::WidthPopup));
    // the type's two picture buttons, and Shrink's edge (GUESS: a row of its own under them)
    if let Dialog::Selection(c) = d {
        let y = b.bottom() + ROW_GAP;
        let kind = if c.shrink { "Shrinking type:" } else { "Expansion type:" };
        out.text(R::new(a.x + LABEL_X, y, a.w / 2.0, PICTURE_BUTTON), kind, WORDS, th.text, Align::Left);
        let x0 = a.right() - PICTURES_RIGHT - 2.0 * PICTURE_BUTTON;
        for (k, (icon, round)) in [(Icon::CornerSquare, false), (Icon::CornerRound, true)].into_iter().enumerate() {
            let r = R::new(x0 + k as f32 * PICTURE_BUTTON, y, PICTURE_BUTTON, PICTURE_BUTTON);
            if c.round == round {
                out.rect(r, lk.chosen);
            }
            out.icon(r, icon, PICTURE, th.icon);
            out.hit(r, Hit::Toggle(ToggleId::DialogRound(round)));
        }
        if c.shrink {
            let y = y + PICTURE_BUTTON + ROW_GAP;
            let tick = R::new(a.x + LABEL_X, y, px(48.0), px(48.0));
            out.rect(tick, lk.rim);
            out.rect(tick.inset(px(1.0)), 0xFFFFFF);
            if c.at_edge {
                out.icon(tick, Icon::Check, px(40.0), 0x333333);
            }
            let words = R::new(tick.right() + px(16.0), y, a.w / 2.0, tick.h);
            out.text(words, "Shrink at edge of canvas", WORDS, th.text, Align::Left);
            out.hit(R::new(tick.x, y, a.w / 2.0, tick.h), Hit::Toggle(ToggleId::DialogEdge));
        }
    }
    // Cancel and OK across the foot
    let (h, side, gap) = FOOT;
    let w = ((a.w - 2.0 * side - gap) / 2.0).max(1.0);
    let y = a.bottom() - side - h;
    for (k, (words, action, ok)) in
        [("Cancel", Action::DialogCancel, false), ("OK", Action::DialogOk, true)].into_iter().enumerate()
    {
        let r = R::new(a.x + side + k as f32 * (w + gap), y, w, h);
        out.rect(r, lk.rim);
        out.rect(r.inset(px(1.0)), if ok { lk.ok } else { 0xFFFFFF });
        out.text(r, words, WORDS, if ok { 0xFFFFFF } else { 0x333333 }, Align::Centre);
        out.hit(r, Hit::Act(action));
    }
    // the pop-up slider over the page
    let (popup, place) = match d {
        Dialog::BlurBorder(_, _, p) => (*p, d.width_place()),
        Dialog::Selection(c) => (c.popup, d.width_place()),
        _ => (None, None),
    };
    let steps = [0u8, 1, 2, 3].map(|k| Hit::Toggle(ToggleId::WidthStep(k)));
    let hits = (Hit::Toggle(ToggleId::WidthPopup), Hit::Slider(SliderId::WidthPopup), steps);
    dialog::slider_popup(out, a, popup, place.unwrap_or(0.0), hits);
}

/// The tap kind's pop-up as the phone page opens it for a release at `y` (units), with its knob at
/// `place` (for the tests).
pub fn tap_popup(area: R, y: f32, place: f32) -> SliderPopup {
    SliderPopup::placed(popup_lefts(area).0 - area.x, y - area.y, place, false, POPUP_SCALE)
}
