//! The phone layout's full-page dialogs' parts (measured on the phone, 2.57 px a unit): the page's
//! ground, its title bar with the bold title in the middle and the close button at its right, the
//! body scrolling under it with a thin bar at the right, Cancel and OK across the foot; and the rows a
//! page is made of, one under another: a label at the left with its list, number box or colour well at
//! the right, check boxes, radio buttons, group headings with their line, notes, wide buttons. A
//! page's lists hang under their box at its width.

use super::super::Ui;
use super::super::build::text_width;
use super::super::dialog::{self, Dialog};
use super::super::draw::{Align, Out, R, Shape};
use super::super::hits::{Action, ChoiceId, FieldId, Hit, ScrollId, ToggleId};
use super::super::icons::Icon;
use super::super::theme::{Theme, ThemeKind};
use super::{px, slider};

/// The title bar (measured 62 px), its words (capitals 17 px, bold: set twice, a little apart; 2 px over
/// the bar's middle), the close button (ink 31 px, its middle 24 px in from the right, 25 px down).
pub const TITLE: f32 = px(62.0);
const TITLE_TEXT: f32 = px(23.9);
const BOLD: f32 = px(1.2);
const CLOSE: (f32, f32, f32) = (px(24.0), px(39.0), px(25.0));
const TITLE_UP: f32 = px(2.0);
/// The rows' sides (measured: 40 px in from either side, words a pixel further).
pub const SIDE: f32 = px(40.0);
/// The page's words (the labels, the lists' rows, the numbers), and how far over their row's middle
/// labels, headings and numbers stand (measured).
pub const WORDS: f32 = px(21.9);
const UP: (f32, f32, f32) = (px(2.0), px(1.0), px(4.0));
/// A row's box (measured 64 px tall), a check box or radio button (41 px), a caption over its box (26
/// px, the box 9 px under it), a line of a note (27 px).
pub const ROW: f32 = px(64.0);
pub const TICK: f32 = px(41.0);
const CAPTION: f32 = px(26.0);
pub const LINE: f32 = px(27.0);
/// The gaps (measured): between two rows, between a box and what belongs to it, and either side of a
/// heading's line (a pixel less over it); the first row as far under the title bar.
pub const GAP: f32 = px(26.0);
pub const TIGHT: f32 = px(9.0);
/// A button right under a box or another button (measured).
pub const STACKED: f32 = px(8.0);
pub const HEAD: f32 = px(40.0);
const OVER_HEAD: f32 = px(39.0);
/// A number's box (211 px wide, its right 72 px before the row's) and the pop-up slider's ">" after it
/// (ink 14 x 24 px, its middle 33 px before the row's right); a colour well (283 px, the colour 11 px
/// in).
pub const NUMBER: (f32, f32) = (px(211.0), px(72.0));
const MORE: (f32, f32) = (px(33.0), px(44.4));
const WELL: (f32, f32) = (px(283.0), px(11.0));
/// A list box's mark (ink 29 x 16 px, its middle 24 px before the box's right); its words are centred
/// before it. A list lower than a row (New's timelapse, 50 px) has a smaller one (21 px, 20 px before
/// the right).
const MARK: (f32, f32) = (px(24.0), px(53.7));
const SMALL_MARK: (f32, f32) = (px(20.0), px(38.9));
const MARK_ROOM: f32 = px(39.0);
/// A tick's drawing (ink 27 px) and a radio button's dot (21 px across); the words 5 px after either.
const TICK_INK: f32 = px(31.8);
const DOT: f32 = px(10.5);
const AFTER: f32 = px(5.0);
/// The corners of boxes, ticks and buttons, and a rim's thickness.
pub const CORNER: f32 = px(2.5);
pub const RIM: f32 = px(1.0);
/// A note (measured): its sign 72 px square, 5 px in and 5 px down a block 82 px tall (more with more
/// than three lines), its words from 90 px; the block 8 px under the row it explains.
const NOTE: (f32, f32, f32, f32) = (px(72.0), px(5.0), px(82.0), px(90.0));
const NOTE_GAP: f32 = px(8.0);
/// Cancel and OK (measured: 72 px tall with their rims, 39 px in from the sides and the foot, 26 px
/// apart; Cancel white, OK blue with white words); the body ends 27 px over them, its last row 38 px
/// before that.
pub const FOOT: (f32, f32, f32) = (px(72.0), px(39.0), px(26.0));
const OVER_FOOT: f32 = px(27.0);
const END: f32 = px(38.0);
/// The scroll bar (measured: 5 px wide, 9 px in from the screen's right, 3 px in from the body's top and
/// foot, as long a part of that as the body shows).
const BAR: (f32, f32, f32) = (px(5.0), px(9.0), px(3.0));
const BAR_LIGHT: u32 = 0x626262;
/// A list (measured): its rows 50 px from 2 px down, their words 10 px in, the chosen one lit 2 px in
/// from either side; under a heading 35 px in.
const LIST_ROW: f32 = px(50.0);
const LIST_IN: (f32, f32) = (px(2.0), px(10.0));
const LIST_UNDER: f32 = px(35.0);
/// The expression colours' rows (62 px, the words 62 px in after their pictures) and the project kinds'
/// (119.6 px, the words 125 px in).
const PICTURE_ROW: (f32, f32) = (px(62.0), px(62.0));
const KIND_ROW: (f32, f32) = (px(119.6), px(125.0));
/// A list's headings' line (measured `#808080`, 2 px).
const HEADING_LINE: u32 = 0x808080;

/// A page's colours: the light theme's measured on the phone (in the screen's own colours: its
/// captures are Display P3), the dark one's from the theme (not measured on a phone).
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// A box's rim and fill on the page, and on a group's darker panel.
    pub rim: u32,
    pub fill: u32,
    pub group_rim: u32,
    pub group_fill: u32,
    /// A box that can't be used (no rim), its words, its label's, its ">".
    pub greyed: u32,
    pub greyed_words: u32,
    pub greyed_label: u32,
    pub greyed_mark: u32,
    /// The rim of the box whose list or slider is open, or was last; a list box's fill while open.
    pub lit_rim: u32,
    pub open: u32,
    pub ok: u32,
    pub ok_words: u32,
    pub chosen: u32,
    pub link: u32,
    /// The canvas's picture's frame.
    pub frame: u32,
    /// The pop-up slider's panel, its rim, its track and its knob and chevrons.
    pub panel: u32,
    pub panel_rim: u32,
    pub track: u32,
    pub knob: u32,
}

pub fn look(theme: ThemeKind, th: &Theme) -> Look {
    match theme {
        ThemeKind::Light => Look {
            rim: 0x8A8A8A,
            fill: 0xFFFFFF,
            group_rim: 0x808080,
            group_fill: 0xF5F5F5,
            greyed: 0xF5F5F5,
            greyed_words: 0x727272,
            greyed_label: 0xA7A7A7,
            greyed_mark: 0xB2B2B2,
            lit_rim: 0x191919,
            open: 0xCEDCF2,
            ok: th.default_button,
            ok_words: 0xFFFFFF,
            chosen: th.chosen,
            link: 0x139AE5,
            frame: 0xBFBFBF,
            panel: 0xF0F0F0,
            panel_rim: 0xB8B8B8,
            track: 0xB8B8B8,
            knob: 0x4D4D4D,
        },
        ThemeKind::Dark => Look {
            rim: th.tablet_rim,
            fill: th.field,
            group_rim: th.tablet_block_rim,
            group_fill: th.segment,
            greyed: th.tablet_greyed,
            greyed_words: th.text_disabled,
            greyed_label: th.text_disabled,
            greyed_mark: th.icon_disabled,
            lit_rim: 0xFFFFFF,
            open: th.chosen,
            ok: th.default_button,
            ok_words: dialog::ASK_DEFAULT_TEXT,
            chosen: th.chosen,
            link: dialog::NEW_LINK,
            frame: th.button_rim,
            panel: dialog::STEPPER_FILL,
            panel_rim: dialog::STEPPER_RIM,
            track: dialog::STEPPER_RIM,
            knob: dialog::STEPPER_INK,
        },
    }
}

/// What a page shows besides its dialog's values: the field being typed in, its open list (or the one
/// last open: not `true`), the number its pop-up slider sets.
#[derive(Clone, Copy)]
pub(crate) struct State<'a> {
    pub dialog: &'a Dialog,
    pub typing: Option<FieldId>,
    pub list: Option<(ChoiceId, bool)>,
    pub slid: Option<FieldId>,
}

/// A page's rows being laid out, from the body's top down.
pub(crate) struct Form<'a> {
    pub out: &'a mut Out,
    pub th: &'a Theme,
    pub lk: Look,
    pub st: State<'a>,
    /// The rows' left and right edges.
    pub x0: f32,
    pub x1: f32,
    /// The last row's foot, and the gap before the next.
    pub y: f32,
    pub lead: f32,
    /// On a group's darker panel: the panel's shape and top.
    group: Option<(usize, f32)>,
    /// The box being typed in, and its fill.
    typed: Option<(R, u32)>,
}

impl Form<'_> {
    /// The next row's place, `h` tall, its gap before it.
    pub fn place(&mut self, h: f32) -> R {
        let r = R::new(self.x0, self.y + self.lead, (self.x1 - self.x0).max(1.0), h);
        self.y = r.bottom();
        self.lead = GAP;
        r
    }

    fn ink(&self, live: bool) -> u32 {
        if live { self.th.text } else { self.lk.greyed_words }
    }

    /// `text` in `r`, squeezed sideways into it where it is wider.
    pub fn words(&mut self, r: R, text: &str, ink: u32, align: Align) {
        self.out.text_fitted(r, text, WORDS, ink, align, r.w);
    }

    /// A label from the rows' left to `right`, its middle at `mid`.
    pub fn label(&mut self, mid: f32, right: f32, text: &str, live: bool) {
        let x = self.x0 + RIM;
        let ink = if live { self.th.text } else { self.lk.greyed_label };
        let y = mid - ROW / 2.0 - UP.0;
        self.words(R::new(x, y, (right - x).max(1.0), ROW), text, ink, Align::Left);
    }

    /// How much of a row a control `w` wide takes beside label `text`: all it asks for while the label
    /// fits, never less than two fifths of the row.
    pub fn beside(&self, text: &str, w: f32) -> f32 {
        let row = self.x1 - self.x0;
        w.min((row - text_width(text, WORDS) - 2.0 * TIGHT).max(row * 0.4))
    }

    /// A box: rimmed and filled, or flat when it can't be used; `lit`: its list or slider is open, or was
    /// last. Its fill.
    pub fn boxed(&mut self, r: R, live: bool, lit: bool) -> u32 {
        if !live {
            self.out.round(r, self.lk.greyed, CORNER);
            return self.lk.greyed;
        }
        let (rim, fill) = match self.group {
            Some(_) => (self.lk.group_rim, self.lk.group_fill),
            None => (self.lk.rim, self.lk.fill),
        };
        self.out.rimmed(r, if lit { self.lk.lit_rim } else { rim }, fill, RIM, CORNER, CORNER - RIM);
        fill
    }

    /// A list box at `r` showing `text` (no words: its mark alone, in the middle); `id`: the list a press
    /// opens, none where it can't be used.
    pub fn list_at(&mut self, r: R, text: &str, id: Option<ChoiceId>) {
        self.list_box(r, id);
        if !text.is_empty() {
            let pad = px(6.0);
            let ink = self.ink(id.is_some());
            let b = R::new(r.x + pad, r.y - UP.1, (r.w - MARK_ROOM - pad).max(1.0), r.h);
            self.words(b, text, ink, Align::Centre);
        }
        let (before, ink) = if r.h < ROW - RIM { SMALL_MARK } else { MARK };
        let cx = if text.is_empty() { r.x + r.w / 2.0 } else { r.right() - before };
        self.mark_of(cx, r.y + r.h / 2.0, ink);
    }

    /// A list's box without its words and its mark (see [`Form::mark`]).
    pub fn list_box(&mut self, r: R, id: Option<ChoiceId>) {
        let shown = self.st.list.filter(|(c, _)| Some(*c) == id);
        self.boxed(r, id.is_some(), shown.is_some());
        if shown.is_some_and(|s| s.1) {
            self.out.round(r.inset(RIM), self.lk.open, CORNER - RIM);
        }
        self.out.hit(r, id.map_or(Hit::Block, Hit::Choice));
    }

    /// A list box's mark with its middle at (`cx`, `cy`).
    pub fn mark(&mut self, cx: f32, cy: f32) {
        self.mark_of(cx, cy, MARK.1);
    }

    fn mark_of(&mut self, cx: f32, cy: f32, size: f32) {
        let b = R::new(cx - ROW / 2.0, cy - ROW / 2.0, ROW, ROW);
        self.out.icon(b, Icon::ChevronDown, size, self.th.icon);
    }

    /// A number (or a name) in its box at `r`; `id`: the field a press types in, none where it can't be.
    pub fn field_at(&mut self, r: R, text: &str, id: Option<FieldId>) {
        let on = id.is_some() && (self.st.typing == id || self.st.slid == id);
        let fill = self.boxed(r, id.is_some(), on);
        if id.is_some() && self.st.typing == id {
            self.typed = Some((r, fill));
        } else {
            let ink = self.ink(id.is_some());
            self.out.clip(r);
            let w = (r.w - 2.0 * AFTER).max(1.0);
            self.out.text(R::new(r.x + AFTER, r.y - UP.2, w, r.h), text, WORDS, ink, Align::Left);
            self.out.unclip();
        }
        self.out.hit(r, id.map_or(Hit::Block, Hit::Field));
    }

    /// The pop-up slider's ">" with its middle at (`cx`, `cy`): live where field `id` has a range.
    pub fn more_at(&mut self, cx: f32, cy: f32, id: Option<FieldId>) {
        let ranged = id.filter(|id| slider::range(self.st.dialog, *id).is_some());
        let b = R::new(cx - ROW / 2.0, cy - ROW / 2.0, ROW, ROW);
        let ink = if ranged.is_some() { self.th.icon } else { self.lk.greyed_mark };
        self.out.icon(b, Icon::ChevronRight, MORE.1, ink);
        self.out.hit(b, ranged.map_or(Hit::Block, |id| Hit::Toggle(ToggleId::PageSlider(id))));
    }

    /// A check box at `r` (its square).
    pub fn tick_at(&mut self, r: R, on: bool, live: bool) {
        self.boxed(r, live, false);
        if on {
            let ink = self.ink(live);
            self.out.icon(r, Icon::Check, TICK_INK, ink);
        }
    }

    // ---- the rows ----

    /// Words over the box they name.
    pub fn caption(&mut self, text: &str) {
        let r = self.place(CAPTION);
        let right = self.x1;
        self.label(r.y + r.h / 2.0, right, text, true);
        self.lead = TIGHT;
    }

    /// A label and its list, `w` wide at the right (its label greyed with it unless `named`).
    pub fn list_row(&mut self, text: &str, w: f32, shown: &str, id: Option<ChoiceId>, named: bool) {
        let w = self.beside(text, w);
        let r = self.place(ROW);
        let b = R::new(r.right() - w, r.y, w, r.h);
        self.label(r.y + r.h / 2.0, b.x - TIGHT, text, named || id.is_some());
        self.list_at(b, shown, id);
    }

    /// A label, its number's box and (with `more`) the pop-up slider's ">".
    pub fn number_row(&mut self, text: &str, shown: &str, id: Option<FieldId>, more: bool) {
        self.number_row_of(ROW, text, shown, id, more);
    }

    /// [`Form::number_row`] `h` tall.
    pub fn number_row_of(&mut self, h: f32, text: &str, shown: &str, id: Option<FieldId>, more: bool) {
        let r = self.place(h);
        self.label(r.y + r.h / 2.0, self.number_box(r, text).x - TIGHT, text, id.is_some());
        self.number_at(r, text, shown, id, more);
    }

    /// A number's box in row `r` beside label `text`.
    fn number_box(&self, r: R, text: &str) -> R {
        let (w, right) = NUMBER;
        let w = self.beside(text, w + right) - right;
        R::new(r.right() - right - w, r.y, w, r.h)
    }

    /// A number's box at the right of row `r` beside label `text` (drawn by the caller), with its ">".
    pub fn number_at(&mut self, r: R, text: &str, shown: &str, id: Option<FieldId>, more: bool) {
        let b = self.number_box(r, text);
        self.field_at(b, shown, id);
        if more {
            self.more_at(r.right() - MORE.0, r.y + r.h / 2.0, id);
        }
    }

    /// A label and its colour well.
    pub fn well_row(&mut self, text: &str, colour: u32, action: Option<Action>) {
        let (w, inside) = WELL;
        let w = self.beside(text, w);
        let r = self.place(ROW);
        let b = R::new(r.right() - w, r.y, w, r.h);
        self.label(r.y + r.h / 2.0, b.x - TIGHT, text, action.is_some());
        self.well_at(b, inside, colour, action.map(Hit::Act));
    }

    /// A colour well at `b`, its colour `inside` from the edges in a line of the page's colour.
    pub fn well_at(&mut self, b: R, inside: f32, colour: u32, hit: Option<Hit>) {
        self.boxed(b, true, false);
        let line = if self.group.is_some() { self.th.list } else { self.th.bar };
        self.out.rect(b.inset(inside - RIM), line);
        self.out.rect(b.inset(inside), colour);
        self.out.hit(b, hit.unwrap_or(Hit::Block));
    }

    /// The words of a check box or radio button whose mark is at `mark`, wrapped before `right`: the
    /// row's foot moved under them. How far from the mark's left they reach.
    fn mark_words(&mut self, mark: R, right: f32, text: &str, live: bool) -> f32 {
        let x = mark.right() + AFTER;
        let lines = wrapped(text, (right - x).max(px(80.0)));
        let top = mark.y + (mark.h - LINE) / 2.0;
        let ink = self.ink(live);
        let mut wide = 0.0f32;
        for (k, line) in lines.iter().enumerate() {
            let r = R::new(x, top + k as f32 * LINE, (right - x).max(1.0), LINE);
            wide = wide.max(text_width(line, WORDS));
            self.words(r, line, ink, Align::Left);
        }
        self.y = self.y.max(top + lines.len() as f32 * LINE);
        x + wide - mark.x
    }

    /// A check box and its words, `inset` further in; `hit`: what a press does, none where it can't be
    /// used.
    pub fn check_row(&mut self, inset: f32, on: bool, text: &str, hit: Option<Hit>) {
        let r = self.place(TICK);
        let right = self.x1;
        self.check_at(R::new(r.x + inset, r.y, TICK, TICK), right, on, text, hit);
    }

    /// A check box at `b` (its square) and its words up to `right`.
    pub fn check_at(&mut self, b: R, right: f32, on: bool, text: &str, hit: Option<Hit>) {
        self.tick_at(b, on, hit.is_some());
        let w = self.mark_words(b, right, text, hit.is_some());
        let h = (self.y - b.y).max(b.h);
        self.out.hit(R::new(b.x, b.y, w, h), hit.unwrap_or(Hit::Block));
    }

    /// A radio button with its middle at `mid` and its words up to `right`.
    pub fn radio_at(&mut self, mid: f32, right: f32, on: bool, text: &str, hit: Option<Hit>) {
        let b = R::new(self.x0, mid - TICK / 2.0, TICK, TICK);
        let (cx, r) = (b.x + TICK / 2.0, TICK / 2.0);
        let (rim, fill) = match (hit, self.group) {
            (None, _) => (self.lk.greyed, self.lk.greyed),
            (_, Some(_)) => (self.lk.group_rim, self.lk.group_fill),
            _ => (self.lk.rim, self.lk.fill),
        };
        self.out.disc(cx, mid, r, rim);
        self.out.disc(cx, mid, r - RIM, fill);
        if on {
            let ink = self.ink(hit.is_some());
            self.out.disc(cx, mid, DOT, ink);
        }
        let w = self.mark_words(b, right, text, hit.is_some());
        self.out.hit(R::new(b.x, b.y, w, b.h), hit.unwrap_or(Hit::Block));
    }

    pub fn radio_row(&mut self, on: bool, text: &str, hit: Option<Hit>) {
        let r = self.place(TICK);
        self.radio_at(r.y + r.h / 2.0, r.right(), on, text, hit);
    }

    /// A group's heading (measured): a short line, its name 28 px in, a line from 13 px after it to the
    /// right.
    pub fn heading(&mut self, text: &str) {
        let y = self.y + OVER_HEAD;
        let rule = self.th.separator;
        self.out.rect(R::new(self.x0, y, px(18.0), RIM), rule);
        self.heading_at(y, self.x0 + px(28.0), px(13.0), text);
    }

    /// A heading from the rows' left with its line straight after it (measured in the export settings).
    pub fn plain_heading(&mut self, text: &str) {
        let y = self.y + OVER_HEAD;
        self.heading_at(y, self.x0 + RIM, px(3.0), text);
    }

    /// A heading's words from `x`, its line at `y` from `after` behind them to the rows' right.
    pub fn heading_at(&mut self, y: f32, x: f32, after: f32, text: &str) {
        let ink = self.th.text;
        self.words(R::new(x, y - ROW / 2.0 - UP.1, (self.x1 - x).max(1.0), ROW), text, ink, Align::Left);
        let from = x + text_width(text, WORDS) + after;
        self.out.rect(R::new(from, y, (self.x1 - from).max(0.0), RIM), self.th.separator);
        (self.y, self.lead) = (y, HEAD);
    }

    /// A note: its sign and its lines, each wrapped.
    pub fn note(&mut self, lines: &[&str]) {
        let (sign, inside, least, words) = NOTE;
        let room = (self.x1 - self.x0 - words).max(px(80.0));
        let lines: Vec<String> = lines.iter().flat_map(|l| wrapped(l, room)).collect();
        self.lead = self.lead.min(NOTE_GAP);
        let h = least.max(lines.len() as f32 * LINE);
        let r = self.place(h);
        let cut = if self.group.is_some() { self.th.list } else { self.th.bar };
        let s = R::new(r.x + inside, r.y + (h - sign) / 2.0, sign, sign);
        info_mark(self.out, s, self.th.icon, cut);
        let top = r.y + (h - lines.len() as f32 * LINE) / 2.0;
        let ink = self.th.text;
        for (k, line) in lines.iter().enumerate() {
            self.words(R::new(r.x + words, top + k as f32 * LINE, room, LINE), line, ink, Align::Left);
        }
    }

    /// Words of their own, wrapped (blue and underlined with a press: a link).
    pub fn text_row(&mut self, text: &str, link: Option<Hit>) {
        let lines = wrapped(text, self.x1 - self.x0);
        let r = self.place(lines.len() as f32 * LINE);
        let ink = if link.is_some() { self.lk.link } else { self.th.text };
        let mut wide = 0.0f32;
        for (k, line) in lines.iter().enumerate() {
            let b = R::new(r.x + RIM, r.y + k as f32 * LINE, r.w, LINE);
            self.words(b, line, ink, Align::Left);
            let w = text_width(line, WORDS);
            wide = wide.max(w);
            if link.is_some() {
                self.out.rect(R::new(b.x, b.bottom() - px(4.0), w, px(2.0)), ink);
            }
        }
        if let Some(hit) = link {
            self.out.hit(R::new(r.x, r.y - TIGHT, wide, r.h + 2.0 * TIGHT), hit);
        }
    }

    /// Words at the rows' right, beside label `text` where it has one.
    pub fn value_row(&mut self, text: &str, value: &str) {
        let r = self.place(LINE);
        let w = text_width(value, WORDS);
        if !text.is_empty() {
            self.label(r.y + r.h / 2.0, r.right() - w - TIGHT, text, true);
        }
        let ink = self.th.text;
        self.words(r, value, ink, Align::Right);
    }

    /// A button at `r`.
    pub fn button_at(&mut self, r: R, text: &str, hit: Option<Hit>) {
        self.boxed(r, hit.is_some(), false);
        let ink = self.ink(hit.is_some());
        self.words(r.inset(RIM), text, ink, Align::Centre);
        self.out.hit(r, hit.unwrap_or(Hit::Block));
    }

    /// A button `w` wide at the rows' right (all of the row: `f32::MAX`).
    pub fn button_row(&mut self, w: f32, text: &str, hit: Option<Hit>) {
        let r = self.place(ROW);
        let w = w.min(r.w);
        self.button_at(R::new(r.right() - w, r.y, w, r.h), text, hit);
    }

    /// A button with a picture at `r`.
    pub fn picture_button(&mut self, r: R, icon: Icon, size: f32, hit: Option<Hit>) {
        self.boxed(r, hit.is_some(), false);
        let ink = if hit.is_some() { self.th.icon } else { self.lk.greyed_mark };
        self.out.icon(r, icon, size, ink);
        self.out.hit(r, hit.unwrap_or(Hit::Block));
    }

    /// The rows from here on a darker panel as wide as they were, `inset` further in from its sides,
    /// until [`Form::end_group`].
    pub fn begin_group(&mut self, inset: f32) {
        let top = self.y + self.lead;
        self.group = Some((self.out.shapes.len(), top));
        self.out.rect(R::new(self.x0, top, (self.x1 - self.x0).max(1.0), 1.0), self.th.list);
        (self.x0, self.x1) = (self.x0 + inset, self.x1 - inset);
        (self.y, self.lead) = (top, 0.0);
    }

    /// The panel ends `after` under the last row.
    pub fn end_group(&mut self, inset: f32, after: f32) {
        self.y += after;
        (self.x0, self.x1) = (self.x0 - inset, self.x1 + inset);
        if let Some((i, top)) = self.group.take()
            && let Some(Shape::Rect { h, .. }) = self.out.shapes.get_mut(i)
        {
            *h = (self.y - top).max(1.0);
        }
        self.lead = GAP;
    }
}

/// A note's sign (measured 72 px square, rounded: its dot and stem cut out of it).
fn info_mark(out: &mut Out, b: R, ink: u32, cut: u32) {
    let k = b.w / 72.0;
    out.round(b, ink, 12.0 * k);
    out.disc(b.x + b.w / 2.0, b.y + 15.0 * k, 6.0 * k, cut);
    out.round(R::new(b.x + 31.0 * k, b.y + 26.0 * k, 10.0 * k, 36.0 * k), cut, 2.0 * k);
}

/// `text` in lines no wider than `room` at the page's words' size, broken between words.
pub fn wrapped(text: &str, room: f32) -> Vec<String> {
    wrapped_at(text, WORDS, room)
}

/// [`wrapped`] at size `size`.
pub fn wrapped_at(text: &str, size: f32, room: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if text_width(&format!("{line} {word}"), size) <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    if lines.is_empty() { vec![String::new()] } else { lines }
}

/// One of the buttons across a page's foot: its words and what it does.
pub type Button<'a> = (&'a str, Hit);

/// Cancel and OK as most pages end.
pub const CANCEL_OK: [Button<'static>; 2] =
    [("Cancel", Hit::Act(Action::DialogCancel)), ("OK", Hit::Act(Action::DialogOk))];

/// The body of a page in `a`: between its title bar and its foot's buttons.
pub fn body(a: R) -> R {
    let (h, side, _) = FOOT;
    let top = a.y + TITLE;
    R::new(a.x, top, a.w, (a.bottom() - side - h - OVER_FOOT - top).max(1.0))
}

/// The page's ground and title bar, everything under it held; the close button does `close`.
pub(super) fn ground(out: &mut Out, a: R, title: &str, close: Hit, th: &Theme) {
    out.hit(a, Hit::Block);
    out.rect(a, th.bar);
    let (bar, _) = a.split_top(TITLE);
    out.rect(bar, th.header);
    for dx in [-BOLD / 2.0, BOLD / 2.0] {
        let r = R::new(bar.x + dx, bar.y - TITLE_UP, bar.w, bar.h);
        out.text_fitted(r, title, TITLE_TEXT, th.text_dim, Align::Centre, bar.w - 2.0 * bar.h);
    }
    let (right, ink, down) = CLOSE;
    let x = R::new(bar.right() - right - bar.h / 2.0, bar.y, bar.h, bar.h);
    out.icon(R::new(x.x, bar.y + down - bar.h / 2.0, x.w, x.h), Icon::Close, ink, th.icon);
    out.hit(x, close);
}

/// The buttons across the page's foot, the last the default.
pub(super) fn foot(out: &mut Out, a: R, buttons: &[Button<'_>], lk: &Look, th: &Theme) {
    let n = buttons.len().max(1);
    for (k, (words, hit)) in buttons.iter().enumerate() {
        wide_button(out, foot_button(a, n, k), words, *hit, k + 1 == n, lk, th);
    }
}

/// Button `k` of the `n` across the foot of page `a`.
fn foot_button(a: R, n: usize, k: usize) -> R {
    let (h, side, gap) = FOOT;
    let w = ((a.w - 2.0 * side - gap * n.saturating_sub(1) as f32) / n.max(1) as f32).max(1.0);
    R::new(a.x + side + k as f32 * (w + gap), a.bottom() - side - h, w, h)
}

/// The last of the foot's `buttons` greyed over what [`foot`] drew: nothing for it to keep yet.
pub(super) fn greyed_ok(out: &mut Out, a: R, buttons: &[Button<'_>], lk: &Look) {
    let n = buttons.len();
    let Some((words, _)) = buttons.last() else { return };
    let r = foot_button(a, n, n.saturating_sub(1));
    out.round(r, lk.greyed, CORNER);
    out.text_fitted(r, *words, WORDS, lk.greyed_words, Align::Centre, r.w);
    out.hit(r, Hit::Block);
}

/// A page's large button: the default blue with white words.
pub(super) fn wide_button(out: &mut Out, r: R, words: &str, hit: Hit, default: bool, lk: &Look, th: &Theme) {
    let (fill, ink) = if default { (lk.ok, lk.ok_words) } else { (lk.fill, th.text) };
    out.rimmed(r, lk.rim, fill, RIM, CORNER, CORNER - RIM);
    out.text_fitted(r, words, WORDS, ink, Align::Centre, r.w - 2.0 * TIGHT);
    out.hit(r, hit);
}

/// A page: its ground, `rows` in its scrolled body, its foot (the first button also the close
/// button's), the pop-up slider over it. `id`: the body's scrolling.
pub(crate) fn page(
    out: &mut Out,
    ui: &mut Ui,
    d: &Dialog,
    title: &str,
    id: ScrollId,
    buttons: &[Button<'_>],
    th: &Theme,
    rows: &dyn Fn(&mut Form<'_>),
) {
    let a = ui.area;
    let lk = look(ui.theme, th);
    let close = buttons.first().map_or(Hit::Act(Action::DialogCancel), |b| b.1);
    ground(out, a, title, close, th);
    let view = body(a);
    let st = State {
        dialog: d,
        typing: ui.field.as_ref().map(|f| f.0),
        list: ui.popup.as_ref().map(|p| (p.choice, true)).or(ui.list_focus.map(|c| (c, false))),
        slid: ui.mobile.slider.map(|s| s.id),
    };
    // laid out once for its height, then where it is scrolled to
    let lay = |out: &mut Out, top: f32| {
        let (x0, x1) = (view.x + SIDE, view.right() - SIDE);
        let mut f = Form { out, th, lk, st, x0, x1, y: top, lead: HEAD, group: None, typed: None };
        rows(&mut f);
        (f.y - top, f.typed)
    };
    let (tall, typed) = lay(&mut Out::default(), 0.0);
    let content = tall + END;
    ui.extents.insert(id, (content, view.h));
    let max = (content - view.h).max(0.0);
    let offset = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, max);
    ui.scroll.insert(id, offset);
    // a field typed in stands in the page's upper half, over the system's keyboard (ours; the desktop
    // has none)
    let offset = match typed {
        Some((b, _)) if !ui.desktop => offset.max(b.bottom() - view.h * 0.45),
        _ => offset,
    };
    if ui.mobile.slider.is_none() {
        out.hit(view, Hit::Scroll(id));
    }
    out.clip(view);
    let (_, typed) = lay(out, view.y - offset);
    out.unclip();
    ui.mobile.typed_fill = typed.map(|t| t.1);
    if max > 0.0 {
        let (w, right, ends) = BAR;
        let room = view.h - 2.0 * ends;
        let h = room * view.h / content;
        let y = view.y + ends + (room - h) * (offset / max).min(1.0);
        let ink = if ui.theme == ThemeKind::Light { BAR_LIGHT } else { th.scroll_thumb };
        out.round(R::new(a.right() - right, y, w, h), ink, w / 2.0);
    }
    foot(out, a, buttons, &lk, th);
    slider::draw(out, ui, d, &lk);
}

/// A question or a message as a page (measured): the note's sign and the lines a little over the middle,
/// the buttons under them one over another, the default first.
pub(crate) fn question(out: &mut Out, ui: &Ui, title: &str, text: &str, buttons: &[Button<'_>], th: &Theme) {
    let a = ui.area;
    let lk = look(ui.theme, th);
    let close = buttons.iter().find(|b| b.1 == Hit::Act(Action::DialogCancel)).or(buttons.first());
    ground(out, a, title, close.map_or(Hit::Act(Action::DialogCancel), |b| b.1), th);
    let (side, sign, gap) = (px(67.0), px(72.0), px(32.0));
    let lines: Vec<String> = text.lines().flat_map(|l| wrapped(l, a.w - 2.0 * side - sign - gap)).collect();
    let wide = lines.iter().map(|l| text_width(l, WORDS)).fold(0.0, f32::max);
    // (measured: the sign's middle 978 of the page's 2156 px down, the first button 67 px under it)
    let mid = a.y + a.h * 978.0 / 2156.0;
    let x = a.x + (a.w - sign - gap - wide) / 2.0;
    info_mark(out, R::new(x, mid - sign / 2.0, sign, sign), th.icon, th.bar);
    let tall = lines.len() as f32 * LINE;
    for (k, line) in lines.iter().enumerate() {
        let r = R::new(x + sign + gap, mid - tall / 2.0 + k as f32 * LINE, wide + px(4.0), LINE);
        out.text(r, line.as_str(), WORDS, th.text, Align::Left);
    }
    let (h, _, apart) = FOOT;
    let first = (mid + px(67.0)).max(mid + tall / 2.0 + GAP);
    for (k, (words, hit)) in buttons.iter().rev().enumerate() {
        let r = R::new(a.x + side, first + k as f32 * (h + apart), a.w - 2.0 * side, h);
        wide_button(out, r, words, *hit, k == 0, &lk, th);
    }
}

/// A shadow round `panel` (measured: from about a tenth of black beside it to nothing 14 px out, 21 px
/// under it).
pub(crate) fn shadow(out: &mut Out, panel: R) {
    let steps = 7;
    for k in (1..=steps).rev() {
        let t = k as f32 / steps as f32;
        let (beside, under) = (px(14.0) * t, px(21.0) * t);
        let r = R::new(panel.x - beside, panel.y - beside, panel.w + 2.0 * beside, panel.h + beside + under);
        out.rect_a(r, 0x0400_0000, beside + CORNER);
    }
}

/// The list open on a page, under its box (over it where there is more room) at its width, or as wide
/// as its longest line; one taller than that room scrolls.
pub(crate) fn list(out: &mut Out, ui: &mut Ui, p: &super::super::Popup, th: &Theme) {
    let a = ui.area;
    let stock = super::new_page::listed_presets(ui);
    let headings = super::super::build::list_headings(p.choice, p.items.len(), stock);
    let kinds = p.choice == ChoiceId::NewKinds;
    let pictures = p.choice == ChoiceId::NewExpression;
    let (top, plain) = LIST_IN;
    let (pitch, words_in) = match (kinds, pictures, headings.is_empty()) {
        (true, ..) => KIND_ROW,
        (_, true, _) => PICTURE_ROW,
        (.., true) => (LIST_ROW, plain),
        _ => (LIST_ROW, LIST_UNDER),
    };
    let widest = p.items.iter().map(|s| text_width(s, WORDS)).fold(0.0, f32::max) + words_in + plain;
    let w = p.anchor.w.max(widest).min(a.w);
    let content = (p.items.len() + headings.len()) as f32 * pitch + 2.0 * top;
    let (under, over) = (a.bottom() - p.anchor.bottom(), p.anchor.y - a.y);
    let below = content <= under || under >= over;
    let h = content.min(if below { under } else { over }).max(1.0);
    let y = if below { p.anchor.bottom() } else { p.anchor.y - h };
    let panel = R::new(p.anchor.x.min(a.right() - w).max(a.x), y, w, h);
    shadow(out, panel);
    out.rect(panel, th.list);
    out.outline(panel, th.header, RIM, 0.0);
    out.hit(panel, Hit::Block);
    let id = ScrollId::PageList;
    ui.extents.insert(id, (content, h));
    let offset = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, (content - h).max(0.0));
    ui.scroll.insert(id, offset);
    out.hit(panel, Hit::Scroll(id));
    out.clip(panel);
    let mut y = panel.y + top - offset;
    for (i, label) in p.items.iter().enumerate() {
        if let Some((_, heading)) = headings.iter().find(|(before, _)| *before == i) {
            let x = panel.x + plain;
            out.text(R::new(x, y, panel.w, pitch), *heading, WORDS, th.text, Align::Left);
            let from = x + text_width(heading, WORDS) + px(13.0);
            let line = R::new(from, y + pitch / 2.0 - px(1.0), (panel.right() - top - from).max(0.0), px(2.0));
            out.rect(line, HEADING_LINE);
            y += pitch;
        }
        let r = R::new(panel.x, y, panel.w, pitch);
        let hit = Hit::PopupItem(i.min(usize::from(u16::MAX)) as u16);
        if p.selected == Some(i) || ui.hover == Some(hit) {
            out.rect(R::new(r.x + top, r.y + RIM, r.w - 2.0 * top, r.h - 2.0 * RIM), th.chosen_row);
        }
        if pictures {
            dialog::expression_picture(out, r.x + px(32.0), r.y + r.h / 2.0, i, th);
        }
        if let Some((icon, _, _)) = super::new_page::KINDS.get(i).filter(|_| kinds) {
            out.icon(R::new(r.x, r.y, px(122.0), r.h), *icon, super::new_page::KIND_PICTURE, th.icon);
        }
        let words = R::new(r.x + words_in, r.y, (r.w - words_in - top).max(1.0), r.h);
        out.text_fitted(words, label.as_str(), WORDS, th.text, Align::Left, words.w);
        out.hit(r, hit);
        y += pitch;
    }
    out.unclip();
}
