//! The colour settings as a phone page (GUESS: not seen on a phone; the tablet dialog's parts in one
//! column at the page's sizes): the colour as it was and as it is with the eyedropper beside it, the
//! ways of picking and the hue circle's list, the way's picture as large as the page has room for, then
//! the numbers in two columns, each with its ">". With the eyedropper on the page makes way for the
//! canvas until a press takes a colour from it.

use super::super::Ui;
use super::super::dialog::{self, ColourPick, Dialog, PICK_HEX, PICK_INKS, PICK_LAB, PickPlaces, PickShown};
use super::super::draw::{Align, Out, R};
use super::super::hits::{Action, ChoiceId, FieldId, Hit, ScrollId};
use super::super::icons::Icon;
use super::super::theme::Theme;
use super::form::{self, CANCEL_OK, Form, GAP, RIM, ROW, TIGHT};
use super::px;

/// The swatch's side: the two rows beside it and the gap between them.
const SWATCH: f32 = px(138.0);
/// The ways' strip: five pictures and the mark of their list.
const WAY: f32 = px(84.0);
const WAY_MARK: f32 = px(60.0);
const HUE_LIST: f32 = px(220.0);
/// The pictures' block in the tablet dialog (its pixels at 150 %): from 21 px in and 147.5 px down, 424
/// across and 385 down.
const BLOCK: [f32; 4] = [21.0, 147.5, 424.0, 385.0];
/// The numbers: a round button and its letters in the first 96 px, the box to 72 px before the column's
/// right, the ">" 33 px before it; the rows 13 px apart.
const LETTERS: f32 = px(96.0);
const NUMBER_RIGHT: f32 = px(72.0);
const MORE: f32 = px(33.0);
const ROWS: f32 = px(13.0);

/// A tablet pixel's size on the page: the pictures' block as wide as the rows, no taller than two fifths
/// of the body.
fn scale(a: R) -> f32 {
    let [_, _, w, h] = BLOCK;
    ((a.w - 2.0 * form::SIDE) / w).min(form::body(a).h * 0.4 / h)
}

/// The pictures' places with their block's top left at (`x`, `y`) on a page in `a`.
fn places_at(a: R, x: f32, y: f32) -> PickPlaces {
    let p = scale(a);
    let [left, top, ..] = BLOCK;
    dialog::pick_places(x - left * p, y - top * p, p)
}

/// The pictures' sizes on a page in `a`, for the pictures asked for (their places are the rows').
pub(in crate::ui) fn sizes(a: R) -> PickPlaces {
    places_at(a, 0.0, 0.0)
}

/// Draws the colour settings' page with the pictures `shown`; with the eyedropper on only its press over
/// the canvas.
pub(in crate::ui) fn draw(out: &mut Out, ui: &mut Ui, d: &Dialog, c: &ColourPick, shown: &PickShown<'_>, th: &Theme) {
    let a = ui.area;
    if c.dropper {
        out.hit(a, Hit::PickScreen);
        return;
    }
    let rows = |f: &mut Form<'_>| {
        head(f, c, shown);
        // the way's picture
        let [_, _, w, h] = BLOCK;
        let p = scale(a);
        f.lead = GAP;
        let r = f.place(h * p);
        let places = places_at(a, r.x + (r.w - w * p) / 2.0, r.y);
        dialog::pick_pictures(f.out, c, shown, &places, f.th);
        numbers(f, c);
    };
    form::page(out, ui, d, "Color settings", ScrollId::Page(super::page::COLOUR), &CANCEL_OK, th, &rows);
}

/// The swatch, the eyedropper, the ways and their list.
fn head(f: &mut Form<'_>, c: &ColourPick, shown: &PickShown<'_>) {
    let r = f.place(SWATCH);
    let s = R::new(r.x, r.y, SWATCH, SWATCH);
    f.out.rect(s, f.lk.rim);
    let (was, now) = s.inset(RIM).split_top((s.h - 2.0 * RIM) / 2.0);
    f.out.rect(was, c.start);
    f.out.rect(now, c.colour);
    let dropper = R::new(s.right() + TIGHT, r.bottom() - ROW, ROW, ROW);
    f.picture_button(dropper, Icon::ToolEyedropper, px(46.0), Some(Hit::Act(Action::PickDropper)));
    // the ways of picking (the ring's picture round a triangle under HLS)
    let ring = if c.hls { Icon::PickWheelHls } else { Icon::PickWheel };
    let ways = [Icon::PickSquare, ring, Icon::PickDisc, Icon::PickGrid, Icon::PickStrip];
    let room = r.right() - dropper.right() - TIGHT;
    let cell = WAY.min((room - WAY_MARK) / ways.len() as f32);
    let w = cell * ways.len() as f32 + WAY_MARK;
    let strip = R::new(r.right() - w, r.y, w, ROW);
    f.list_box(strip, Some(ChoiceId::PickWays));
    for (k, icon) in ways.into_iter().enumerate() {
        let b = R::new(strip.x + k as f32 * cell, strip.y, cell, strip.h);
        let chosen = usize::from(c.way.min(4)) == k;
        if chosen {
            f.out.rect(R::new(b.x + RIM, b.y + RIM, b.w - RIM, b.h - 2.0 * RIM), f.lk.chosen);
        }
        f.out.icon(b, icon, px(46.0), f.th.icon);
        f.out.hit(b, Hit::Act(Action::PickWay(k as u8)));
    }
    f.mark(strip.right() - WAY_MARK / 2.0, strip.y + strip.h / 2.0);
    let line = R::new(strip.x, r.bottom() - ROW, w, ROW);
    if c.way < 3 {
        let b = R::new(line.right() - HUE_LIST, line.y, HUE_LIST, ROW);
        let ink = f.th.text;
        f.words(R::new(line.x, line.y, b.x - TIGHT - line.x, ROW), "Hue Circle:", ink, Align::Right);
        f.list_at(b, if c.hls { "HLS" } else { "HSV" }, Some(ChoiceId::PickHueCircle));
    } else {
        // the colour set shown (its list isn't built), greyed with the history
        f.list_at(line, shown.set_name, None);
    }
}

/// H, S, V (H, L, S), R, G, B and the hex code at the left, L, a, b and C, M, Y, K at the right.
fn numbers(f: &mut Form<'_>, c: &ColourPick) {
    let (n, hex) = c.numbers();
    let inks = c.inks();
    let text = |i: usize| n.get(i).map(|v| v.to_string()).unwrap_or_default();
    let ink = |i: usize| inks.get(i).map(|v| v.to_string()).unwrap_or_default();
    let (second, third) = if c.hls { ("L:", "S:") } else { ("S:", "V:") };
    // (its letters, its round button's number, its field and what it shows)
    let left = [
        ("H:", Some(0u8), 0, text(0)),
        (second, Some(1), 1, text(1)),
        (third, Some(2), 2, text(2)),
        ("R:", Some(3), 3, text(3)),
        ("G:", Some(4), 4, text(4)),
        ("B:", Some(5), 5, text(5)),
        ("HEX:", None, PICK_HEX, hex),
    ];
    let right = [
        ("L:", Some(6u8), PICK_LAB, text(6)),
        ("a:", Some(7), PICK_LAB + 1, text(7)),
        ("b:", Some(8), PICK_LAB + 2, text(8)),
        ("C:", None, PICK_INKS, ink(0)),
        ("M:", None, PICK_INKS + 1, ink(1)),
        ("Y:", None, PICK_INKS + 2, ink(2)),
        ("K:", None, PICK_INKS + 3, ink(3)),
    ];
    let (x0, x1) = (f.x0, f.x1);
    let wide = (x1 - x0 - GAP) / 2.0;
    f.lead = GAP;
    for (a, b) in left.iter().zip(right.iter()) {
        let r = f.place(ROW);
        let mid = r.y + r.h / 2.0;
        for (x, (letters, axis, field, shown)) in [(x0, a), (x0 + wide + GAP, b)] {
            f.x0 = x;
            let end = x + wide;
            match axis {
                Some(k) => {
                    let hit = Some(Hit::Act(Action::PickAxis(*k)));
                    f.radio_at(mid, x + LETTERS, c.axis == *k, letters, hit);
                }
                None => f.label(mid, x + LETTERS, letters, true),
            }
            let id = Some(FieldId::Adjust(*field as u8));
            let steps = ColourPick::steps(*field);
            f.field_at(R::new(x + LETTERS, r.y, wide - LETTERS - NUMBER_RIGHT, r.h), shown, id);
            if steps {
                f.more_at(end - MORE, mid, id);
            }
        }
        f.x0 = x0;
        f.y = r.bottom();
        f.lead = ROWS;
    }
}
