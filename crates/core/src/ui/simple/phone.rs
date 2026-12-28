//! Simple Mode on a phone (measured on a 525 x 1048 dp phone in portrait, from under the status bar; it
//! is laid out in dp). At the top the way out, undo and redo, the materials and the menu; at the foot a
//! pill with five buttons (pen and eraser changed, the tools, the sub tools, the colour, the layers) and
//! over it the size and the opacity slider, each as wide as the screen. A card grows up from the pill,
//! which is its foot then, a blue line over the button it came from; the top row and the sliders make
//! room for it. The reference was seen in its light colours; these are the ones measured on the tablet in
//! the dark interface Simple Mode turns on, dark enough to stand out over a white canvas.

use super::super::draw::{Align, Out, R};
use super::super::hits::{Action, Hit, ScrollId};
use super::super::icons::Icon;
use super::super::{Editor, Ui, palettes};
use super::{
    BLUE, BUTTON, CARD_FILL, Card, ICON, KNOB, LAYERS_PAD, LAYERS_W, PAPER_H, PILL, PILL_ICONS, RIM, SHEET_FILL,
    SHEET_TILE_FILL, START_TABS, StartTile, THUMB_STEP, THUMBS_TOP, TRACK_TO_BOX, VALUE_BOX, round_button, slot_of,
};
use crate::commands::Command;

/// The top row: its top, the outer buttons' distance from the sides, the room between two.
const HEAD_TOP: f32 = 6.3;
const HEAD_SIDE: f32 = 5.8;
const HEAD_GAP: f32 = 10.0;
/// The pill at the foot: its distance from the sides and from the bottom, its height.
pub(crate) const FOOT_SIDE: f32 = 10.2;
const FOOT_UNDER: f32 = 9.7;
const FOOT_H: f32 = 53.5;
/// Its buttons' pictures (25 units of ink) and the colour's disc in its rim.
const FOOT_ICON: f32 = 28.0;
const FOOT_DISC: (f32, f32) = (25.2, 1.0);
/// The size and opacity sliders' middle lines, up from the bottom; their tracks' left; how tall a
/// press finds them (ours: a thumb's).
const SLIDERS: [f32; 2] = [134.7, 92.5];
const TRACK_LEFT: f32 = 26.3;
const TRACK_REACH: f32 = 40.0;
/// A card's corners (GUESS), the line over its foot (how far it goes past the outer buttons' middles, its
/// height) and the blue one's length.
const CARD_RADIUS: f32 = 24.0;
const FOOT_LINE: (f32, f32) = (19.4, 1.4);
const FOOT_BLUE: f32 = 38.0;
/// The room a card leaves over it on a short screen (ours).
const CARD_OVER: f32 = 8.0;
/// The tools' card: its height over the foot; its columns' middles across it (measured: the last stands
/// a little closer) and how wide a press finds them, of its width; its first row's middle,
/// the rows' step, a name's middle under its picture's and two lines' step.
const TOOLS_H: f32 = 208.2;
const TOOLS_ACROSS: [f32; 4] = [0.138, 0.3815, 0.625, 0.862];
const TOOLS_W: f32 = 0.236;
const TOOLS_FIRST: f32 = 36.9;
const TOOLS_STEP: f32 = 60.1;
const TOOLS_NAME: f32 = 26.0;
const TOOLS_LINE: f32 = 11.6;
const TOOLS_WORDS: f32 = 10.5;
/// The sub tools' card: its top on the measured screen; its first category's top; the plus's middle (in
/// from the right and down); its boxes' room at the left and at the right.
const SUBS_TOP: f32 = 80.2;
const SUBS_FIRST: f32 = 52.0;
const SUBS_PLUS: (f32, f32) = (38.5, 28.7);
const SUBS_LEFT: f32 = 89.0;
const SUBS_SIDE: f32 = 20.8;
/// The colour card: its height over the foot; the grab bar (width, height, middle line); the discs (the
/// main colour's, the sub's and, from the right, the clear one's middles, their middle line and size); the
/// hex's left and middle line; how far down the parts it has in common with the tablet's stand; the
/// room beside the tabs and the colour set, and under it.
const COLOUR_H: f32 = 592.4;
const GRAB: (f32, f32, f32) = (50.0, 5.0, 17.5);
/// The room the bar has to itself: the rest scrolls under it (measured).
const GRAB_ROOM: f32 = 29.0;
const DISCS: (f32, f32, f32, f32, f32) = (44.8, 86.5, 46.3, 55.2, 41.0);
const HEX: (f32, f32) = (22.9, 90.0);
const PARTS_DOWN: f32 = 58.4;
const PARTS_SIDE: f32 = 19.0;
const PARTS_UNDER: f32 = 20.4;
/// The layer strip: its top and the room under its paper.
const STRIP_TOP: f32 = 65.2;
pub(crate) const STRIP_FOOT: f32 = 12.4;
/// The room left between the strip and the size slider for the selection's launcher (ours).
const LAUNCHER_ROOM: f32 = 52.0;
/// What can't be pressed now, over the buttons (ours: lighter than the tablet's, to be made out).
/// The ring round a colour's disc in the light interface.
const LIGHT_RING: u32 = 0xE7E7E7;
pub(super) const GREYED: u32 = 0x8C8C8C;

/// One of the tools' card's tools: its picture, its name (in one or two lines) and what it does.
type Tool = (Icon, [&'static str; 2], Option<Action>);

/// The tools' card, row by row, four across (the effects aren't built: greyed).
fn tools(ui: &Ui) -> [Tool; 11] {
    const fn take(name: &str) -> Option<Action> {
        Some(Action::SimpleSlot(slot_of(name)))
    }
    const TRANSFORM: Option<Action> = take("Operation");
    const SELECT: Option<Action> = take("Selection area");
    const LIQUIFY: Option<Action> = take("Liquify");
    const FIGURE: Option<Action> = take("Figure");
    const ERASER: Option<Action> = take("Eraser");
    const FILL: Option<Action> = take("Fill");
    const EYEDROPPER: Option<Action> = take("Eyedropper");
    const TEXT: Option<Action> = take("Text");
    [
        (Icon::MoveWays, ["Move /", "Transform"], TRANSFORM),
        (Icon::ToolSelection, ["Selection area", ""], SELECT),
        (Icon::ToolLiquify, ["Liquify", ""], LIQUIFY),
        (Icon::ToolFigure, ["Figure", ""], FIGURE),
        (Icon::ToolBrush, ["Brush", ""], Some(Action::SimpleSlot(ui.simple_brush))),
        (Icon::ToolEraser, ["Eraser", ""], ERASER),
        (Icon::ToolFill, ["Fill", ""], FILL),
        (Icon::ToolEyedropper, ["Eyedropper", ""], EYEDROPPER),
        (Icon::FilterRings, ["Filters", ""], Some(Action::SimpleFilters)),
        (Icon::ToolDecoration, ["Effects", ""], None),
        (Icon::ToolText, ["Text", ""], TEXT),
    ]
}

/// The menu's lines in the measured order and groups; saving, which the reference does by itself on
/// the way out, before them (ours).
pub(crate) fn menu() -> Vec<(&'static str, Option<Action>, bool)> {
    vec![
        ("Save", Some(Action::Save), false),
        ("Save Duplicate", Some(Action::SaveAs), false),
        ("Export image", Some(Action::ExportPng), true),
        ("Export timelapse", Some(Action::LapseExport), false),
        ("Flip Horizontal View", Some(Action::Cmd(Command::FlipHorizontal)), true),
        ("See reference images", None, false),
        // (ours: to Studio Mode's timeline; a strip of frames of its own, as the reference has, isn't built)
        ("Create animation", Some(Action::SimpleAnimation), true),
        ("Canvas setting", None, true),
        ("Preferences", Some(Action::Preferences), false),
        ("Switch to Studio Mode", Some(Action::SimpleSwitch), false),
        ("Help", None, true),
        // (ours: what the testers send)
        ("Share Log...", Some(Action::ShareLog), false),
    ]
}

/// The top row's buttons: the way out at the left, the menu, the materials and the undo / redo pill
/// from the right.
fn back_button(a: R) -> R {
    R::new(a.x + HEAD_SIDE, a.y + HEAD_TOP, BUTTON, BUTTON)
}
pub(crate) fn menu_button(a: R) -> R {
    R::new(a.right() - HEAD_SIDE - BUTTON, a.y + HEAD_TOP, BUTTON, BUTTON)
}
fn materials_button(a: R) -> R {
    let menu = menu_button(a);
    R::new(menu.x - HEAD_GAP - BUTTON, menu.y, BUTTON, BUTTON)
}
fn undo_pill(a: R) -> R {
    let materials = materials_button(a);
    R::new(materials.x - HEAD_GAP - PILL, materials.y, PILL, BUTTON)
}

/// The pill at the foot, and the middle of its button `i`.
pub(crate) fn foot_rect(a: R) -> R {
    R::new(a.x + FOOT_SIDE, a.bottom() - FOOT_UNDER - FOOT_H, a.w - FOOT_SIDE * 2.0, FOOT_H)
}
fn foot_button(a: R, i: usize) -> R {
    let foot = foot_rect(a);
    R::new(foot.x + foot.w / 5.0 * i as f32, foot.y, foot.w / 5.0, foot.h)
}

/// The size (0) or opacity (1) slider's track and its value box.
pub(crate) fn slider(a: R, i: usize) -> (R, R) {
    let cy = a.bottom() - SLIDERS.get(i).copied().unwrap_or(0.0);
    let b = R::new(foot_rect(a).right() - VALUE_BOX.0, cy - VALUE_BOX.1 / 2.0, VALUE_BOX.0, VALUE_BOX.1);
    let x = a.x + TRACK_LEFT;
    (R::new(x, cy - KNOB / 2.0, b.x - TRACK_TO_BOX - x, KNOB), b)
}

/// The layer strip down the right edge, at most down to over the sliders.
pub(crate) fn strip_rect(a: R, rows: usize) -> R {
    let y = a.y + STRIP_TOP;
    let h = THUMBS_TOP + THUMB_STEP * rows as f32 + PAPER_H + STRIP_FOOT;
    let most = slider(a, 0).0.y - LAUNCHER_ROOM - y;
    R::new(a.right() - LAYERS_W, y, LAYERS_W, h.min(most))
}

/// Where the selection's launcher and the other small bars over the canvas, `w` wide and `h` tall,
/// may stand: between the top row and the sliders, beside the layer strip when they fit there, else
/// under it.
pub(crate) fn launcher_room(ui: &Ui, w: f32, h: f32) -> R {
    let a = ui.area;
    let foot = slider(a, 0).0.y - 4.0;
    let top = a.y + HEAD_TOP + BUTTON + 8.0;
    if !ui.simple_layers {
        return R::new(a.x, top, a.w, (foot - top).max(h));
    }
    let beside = a.w - LAYERS_W - LAYERS_PAD;
    if beside >= w { R::new(a.x, top, beside, (foot - top).max(h)) } else { R::new(a.x, foot - h, a.w, h) }
}

/// The question before Studio Mode: a card at the foot (its height the tablet's: GUESS).
pub(crate) fn ask_rect(a: R) -> R {
    let (w, h) = super::ASK;
    let w = w.min(a.w - FOOT_SIDE * 2.0);
    R::new(a.x + (a.w - w) / 2.0, a.bottom() - FOOT_UNDER - h, w, h)
}

/// The card `card` in window `a`, its foot (the pill) with it; none for one that isn't the phone's.
pub(crate) fn card_rect(a: R, card: Card) -> Option<R> {
    let foot = foot_rect(a);
    let top = match card {
        Card::Tools => foot.y - TOOLS_H,
        // (on the phone's side no higher than the sub tools': measured)
        Card::Colour => (foot.y - COLOUR_H).max(a.y + SUBS_TOP),
        Card::Brushes => a.y + SUBS_TOP,
        _ => return None,
    };
    let top = top.max(a.y + CARD_OVER);
    Some(R::new(foot.x, top, foot.w, foot.bottom() - top))
}

/// Draws the phone's Simple Mode.
pub(super) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor) {
    let a = ui.area;
    let foot = foot_rect(a);
    if let Some(card) = card_rect(a, ui.card) {
        // a press on the canvas closes it
        out.hit(a, Hit::Act(Action::SimpleCloseCard));
        out.rect_a(card, CARD_FILL, CARD_RADIUS);
        out.hit(card, Hit::Block);
        let over = R::new(card.x, card.y, card.w, foot.y - card.y);
        let from = match ui.card {
            Card::Tools => {
                tools_card(out, ui, over);
                1
            }
            Card::Brushes => {
                subs_card(out, ui, e, over);
                2
            }
            _ => {
                colour_card(out, ui, e, over);
                3
            }
        };
        // the line over the foot, blue over the button the card came from
        let mid = |i: usize| foot_button(a, i).x + foot.w / 10.0;
        let (past, h) = FOOT_LINE;
        let y = foot.y - h;
        out.rect(R::new(mid(0) - past, y, mid(4) - mid(0) + past * 2.0, h), RIM);
        out.rect(R::new(mid(from) - FOOT_BLUE / 2.0, y - 0.4, FOOT_BLUE, h + 0.4), BLUE);
        foot_buttons(out, ui, e, a);
        return;
    }
    head(out, e, a);
    super::sliders(
        out,
        e,
        [slider(a, 0), slider(a, 1)],
        TRACK_REACH,
        1.0 / ui.density.max(0.1),
        ui.theme() == super::super::theme::ThemeKind::Light,
    );
    if ui.simple_layers {
        super::layer_strip(out, ui, e, a);
    }
    out.rect_a(foot, super::BAR_FILL, FOOT_H / 2.0);
    out.hit(foot, Hit::Block);
    foot_buttons(out, ui, e, a);
    match ui.card {
        Card::Layer => super::layer_card(out, ui, e, a),
        Card::Start => start_page(out, ui, a),
        Card::SwitchAsk => super::switch_ask(out, ui, a),
        _ => {}
    }
}

fn head(out: &mut Out, e: &Editor, a: R) {
    // (the reference's arrow has no button round it; ours has, to be seen over a white canvas)
    let back = back_button(a);
    round_button(out, back, Icon::ChevronLeft, ICON);
    out.hit(back, Hit::Act(Action::SimpleStart));
    let p = undo_pill(a);
    out.rect_a(p, super::BUTTON_FILL, p.h / 2.0);
    for (i, (icon, cmd, can)) in
        [(Icon::Undo, Command::Undo, e.can_undo()), (Icon::Redo, Command::Redo, e.can_redo())].into_iter().enumerate()
    {
        let x = p.x + p.w / 2.0 + PILL_ICONS * (i as f32 - 0.5);
        out.icon(R::new(x - PILL_ICONS / 2.0, p.y, PILL_ICONS, p.h), icon, 22.0, if can { ICON } else { GREYED });
        out.hit(R::new(p.x + p.w / 2.0 * i as f32, p.y, p.w / 2.0, p.h), Hit::Act(Action::Cmd(cmd)));
    }
    round_button(out, materials_button(a), Icon::ImageMaterial, GREYED);
    let menu = menu_button(a);
    round_button(out, menu, Icon::MoreDots, ICON);
    out.hit(menu, Hit::Act(Action::SimpleMenu));
}

fn foot_buttons(out: &mut Out, ui: &Ui, e: &Editor, a: R) {
    for i in 0..5 {
        let r = foot_button(a, i);
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        match i {
            0 => pen_and_eraser(out, cx, cy),
            1 => {
                // (any brush has the brush's picture: measured with the pencil in hand)
                let held = palettes::SLOTS.get(usize::from(ui.slot)).filter(|_| !super::is_brush(ui.slot));
                let icon = held.map_or(Icon::ToolBrush, |s| s.icon);
                out.icon(r, icon, FOOT_ICON, ICON);
            }
            2 => out.icon(r, Icon::BrushKinds, FOOT_ICON, ICON),
            3 => {
                let (d, rim) = FOOT_DISC;
                // (measured: the light interface's without a ring)
                let light = ui.theme() == super::super::theme::ThemeKind::Light;
                out.disc(cx, cy, d / 2.0 + rim, if light { LIGHT_RING } else { ICON });
                if e.clear_colour() {
                    super::round_checker(out, cx, cy, d / 2.0);
                } else {
                    out.disc(cx, cy, d / 2.0, e.colour().rgb_hex());
                }
            }
            _ => out.icon(r, Icon::TabLayer, FOOT_ICON, if ui.simple_layers { BLUE } else { ICON }),
        }
        out.hit(r, Hit::Act(Action::SimpleFoot(i as u8)));
    }
}

/// The first button's picture: a pen and an eraser, an arrow from each to the other (ours).
fn pen_and_eraser(out: &mut Out, cx: f32, cy: f32) {
    let at = |x: f32, y: f32| R::new(cx + x - 9.0, cy + y - 9.0, 18.0, 18.0);
    out.icon(at(-6.0, -6.0), Icon::ToolPen, 16.0, ICON);
    out.icon(at(6.0, 6.5), Icon::ToolEraser, 16.0, ICON);
    // a quarter of a circle at the upper right and one at the lower left, each ending in a point
    for s in [1.0f32, -1.0] {
        let p = |deg: f32| {
            let (y, x) = deg.to_radians().sin_cos();
            (cx + s * (3.0 + 8.0 * x), cy - s * (2.5 + 8.0 * y))
        };
        for k in 0..6 {
            let ((x0, y0), (x1, y1)) = (p(15.0 * k as f32), p(15.0 * (k + 1) as f32));
            out.line(x0, y0, x1, y1, ICON, 1.4);
        }
        let (x, y) = p(90.0);
        out.line(x - s, y, x + s * 2.4, y - s * 2.8, ICON, 1.4);
        out.line(x - s, y, x + s * 2.4, y + s * 2.8, ICON, 1.4);
    }
}

fn tools_card(out: &mut Out, ui: &Ui, card: R) {
    let w = card.w * TOOLS_W;
    for (i, (icon, name, action)) in tools(ui).into_iter().enumerate() {
        let r = R::new(
            card.x + card.w * TOOLS_ACROSS.get(i % 4).copied().unwrap_or(0.0) - w / 2.0,
            card.y + TOOLS_FIRST - TOOLS_STEP / 2.0 + 8.0 + TOOLS_STEP * (i / 4) as f32,
            w,
            TOOLS_STEP,
        );
        let mid = card.y + TOOLS_FIRST + TOOLS_STEP * (i / 4) as f32;
        // (measured: the tool in hand looks like the others)
        let rgb = if action.is_none() { GREYED } else { ICON };
        out.icon(R::new(r.x, mid - 16.0, w, 32.0), icon, FOOT_ICON, rgb);
        let [first, second] = name;
        let up = if second.is_empty() { 0.0 } else { TOOLS_LINE / 2.0 };
        for (k, line) in [first, second].into_iter().enumerate().filter(|(_, l)| !l.is_empty()) {
            let y = mid + TOOLS_NAME - up + TOOLS_LINE * k as f32;
            out.text(R::new(r.x, y - 8.0, w, 16.0), line, TOOLS_WORDS, rgb, Align::Centre);
        }
        if let Some(action) = action {
            out.hit(r, Hit::Act(action));
        }
    }
}

/// How far list `id` of `content` in all is scrolled in `room`.
fn scrolled(ui: &mut Ui, id: ScrollId, content: f32, room: f32) -> f32 {
    ui.extents.insert(id, (content, room));
    let off = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, (content - room).max(0.0));
    ui.scroll.insert(id, off);
    off
}

fn subs_card(out: &mut Out, ui: &mut Ui, e: &Editor, card: R) {
    // (a screen on its side has room for a few: they scroll, measured)
    let list = R::new(card.x, card.y, SUBS_LEFT, card.h);
    let content = SUBS_FIRST + super::CATEGORY_STEP * super::CATEGORIES.len() as f32;
    let off = scrolled(ui, ScrollId::SimpleCategories, content, card.h);
    out.hit(list, Hit::Scroll(ScrollId::SimpleCategories));
    out.clip(list);
    super::categories(out, ui, R::new(card.x, card.y - off, card.w, card.h.max(content)), SUBS_FIRST);
    out.unclip();
    super::sub_list(out, ui, e, card, SUBS_LEFT, SUBS_SIDE);
    // sub tools brought in from files (GUESS what the reference's plus offers first), over the list
    let (right, down) = SUBS_PLUS;
    let plus = R::new(card.right() - right - 20.0, card.y + down - 20.0, 40.0, 40.0);
    out.rect_a(plus.inset(4.0), super::BUTTON_FILL, 16.0);
    out.icon(plus, Icon::AddPlain, 22.0, ICON);
    out.hit(plus, Hit::Act(Action::ImportSubTool));
}

/// The parts of the colour card (or its slider tab) it has in common with the tablet's: where a tablet's
/// card with its ring at the same place would stand, the tabs' left and width.
pub(crate) fn colour_parts(card: R) -> (R, (f32, f32)) {
    let mid = card.x + card.w / 2.0;
    let y = card.y + PARTS_DOWN;
    let h = card.bottom() - PARTS_UNDER + super::TILES_TO_FOOT - y;
    let parts = R::new(mid - super::RING_MID.0, y, super::CARD.1 - super::CARD.0, h);
    (parts, (card.x + PARTS_SIDE, card.w - PARTS_SIDE * 2.0))
}

fn colour_card(out: &mut Out, ui: &mut Ui, e: &Editor, card: R) {
    // the grab bar puts the card away (GUESS)
    let (gw, gh, gy) = GRAB;
    let mid = card.x + card.w / 2.0;
    out.round(R::new(mid - gw / 2.0, card.y + gy - gh / 2.0, gw, gh), GREYED, gh / 2.0);
    // what is under it scrolls where it doesn't fit (measured on the phone's side)
    let over = card;
    let view = R::new(card.x, card.y + GRAB_ROOM, card.w, (card.h - GRAB_ROOM).max(1.0));
    let tall = COLOUR_H.max(card.h);
    let off = scrolled(ui, ScrollId::SimpleColours, tall - GRAB_ROOM, view.h);
    let card = R::new(card.x, card.y - off, card.w, tall);
    out.hit(view, Hit::Scroll(ScrollId::SimpleColours));
    out.clip(view);
    // the main and the sub colour, the clear one at the right, blue round the one drawn with
    let (main, sub, clear, down, d) = DISCS;
    let cy = card.y + down;
    let lit = if e.clear_colour() {
        2
    } else if ui.sub_active {
        1
    } else {
        0
    };
    let r = d / 2.0 - 1.0;
    let (main_rgb, sub_rgb) = ui.shown_colours(e);
    for (i, x, hit) in [
        (1, card.x + sub, Hit::SubColour),
        (0, card.x + main, Hit::MainColour),
        (2, card.right() - clear, Hit::ClearColour),
    ] {
        let light = ui.theme() == super::super::theme::ThemeKind::Light;
        let rim = if light { LIGHT_RING } else { RIM };
        out.disc(x, cy, r + 2.6, if lit == i { BLUE } else { rim });
        if i == 2 {
            super::round_checker(out, x, cy, r);
        } else {
            out.disc(x, cy, r, if i == 0 { main_rgb } else { sub_rgb }.rgb_hex());
        }
        out.hit(R::new(x - d / 2.0, cy - d / 2.0, d, d), hit);
    }
    let hex = R::new(card.x + HEX.0, card.y + HEX.1 - 10.0, 64.0, 20.0);
    out.text(hex, format!("#{:06X}", e.colour().rgb_hex()), 13.0, ICON, Align::Left);
    out.icon(R::new(hex.x + 56.0, hex.y, 20.0, 20.0), Icon::PenEdit, 14.0, ICON);
    let (parts, wide) = colour_parts(card);
    super::colour_parts(out, ui, e, parts, wide);
    out.unclip();
    // (the ring and the square count from their whole places, not from what shows of them)
    let ring = super::ring_rect(parts);
    for (r, hit) in &mut out.hits {
        match hit {
            Hit::ColourRing => *r = ring,
            Hit::ColourSquare => *r = super::square_rect(parts),
            _ => {}
        }
    }
    let a = ui.area;
    out.hit(R::new(a.x, a.y, a.w, over.y - a.y), Hit::Act(Action::SimpleCloseCard));
    out.hit(R::new(over.x, over.y, over.w, GRAB_ROOM), Hit::Block);
    out.hit(R::new(mid - 40.0, over.y, 80.0, 34.0), Hit::Act(Action::SimpleCloseCard));
}

/// The New canvas page (measured, but its tiles wrap here where the reference's row slides sideways, and
/// its tabs' words are as large as six of them allow): the way back, the heading, the tabs, the tiles, then
/// another drawing from a file or the recent ones, all but the head scrolling.
fn start_page(out: &mut Out, ui: &mut Ui, a: R) {
    const SIDE: f32 = 18.0;
    const GAP: f32 = 12.0;
    const TILE: f32 = 102.0;
    const LABELS: f32 = 44.0;
    const TABS: (f32, f32) = (92.0, 44.0);
    out.rect(a, SHEET_FILL);
    out.hit(a, Hit::Block);
    let back = R::new(a.x + HEAD_SIDE, a.y + HEAD_TOP, 44.0, 44.0);
    out.icon(back, Icon::ChevronLeft, 24.0, ICON);
    out.hit(back, Hit::Act(Action::SimpleCloseCard));
    out.text(R::new(a.x + SIDE, a.y + 54.0, a.w - SIDE * 2.0, 28.0), "New canvas", 20.0, 0xFFFFFF, Align::Left);
    let (top, h) = TABS;
    let w = (a.w - HEAD_SIDE * 2.0) / START_TABS.len() as f32;
    let size = if w < 66.0 { 10.0 } else { 12.0 };
    let line = a.y + top + h;
    out.hline(a.x, a.right(), line, RIM);
    for (i, name) in START_TABS.iter().enumerate() {
        let r = R::new(a.x + HEAD_SIDE + w * i as f32, a.y + top, w, h);
        let on = usize::from(ui.simple_start_tab) == i;
        out.text(r, *name, size, if on { BLUE } else { 0xFFFFFF }, Align::Centre);
        if on {
            out.rect(R::new(r.x + 2.0, line - 1.0, w - 4.0, 2.0), BLUE);
        }
        out.hit(r, Hit::Act(Action::SimpleStartTab(i as u8)));
    }
    let tiles = super::start_tiles(ui.simple_start_tab, ui.window, ui.last_new.as_ref().map(|n| (n.width, n.height)));
    // as many across as fit at the measured size, three at least
    let room = a.w - SIDE * 2.0;
    let across = ((room + GAP) / (TILE + GAP)).floor().max(3.0) as usize;
    let side = ((room + GAP) / across as f32 - GAP).min(TILE);
    let rows = tiles.len().div_ceil(across);
    let (step_x, step_y) = ((room + GAP) / across as f32, side + LABELS);
    let view = R::new(a.x, line + 1.0, a.w, (a.bottom() - line - 1.0).max(0.0));
    let under = 12.0 + step_y * rows as f32;
    const RECENT: f32 = 44.0;
    let content = under + 88.0 + RECENT * ui.recent.len() as f32 + 12.0;
    let id = ScrollId::SimpleStart;
    ui.extents.insert(id, (content, view.h));
    let off = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, (content - view.h).max(0.0));
    ui.scroll.insert(id, off);
    out.hit(view, Hit::Scroll(id));
    out.clip(view);
    let y0 = view.y - off;
    let press = |out: &mut Out, r: R, action: Action| {
        let r = r.intersect(&view);
        if r.w > 0.0 && r.h > 0.0 {
            out.hit(r, Hit::Act(action));
        }
    };
    for (i, tile) in tiles.iter().enumerate() {
        let (col, row) = ((i % across) as f32, (i / across) as f32);
        let r = R::new(a.x + SIDE + step_x * col, y0 + 12.0 + step_y * row, side, side);
        out.round(r, SHEET_TILE_FILL, 6.0);
        let (label, size) = match tile {
            StartTile::FromImage => {
                out.icon(r, Icon::Open, 40.0, ICON);
                ("Create from image".to_owned(), None)
            }
            StartTile::Custom => {
                out.icon(r, Icon::New, 40.0, ICON);
                ("Custom size".to_owned(), None)
            }
            StartTile::Size { name, width, height } => {
                let (pw, ph) = super::preview_size(*width, *height);
                out.rect(r.centred(pw, ph), 0xFFFFFF);
                (name.clone(), Some(format!("{width} x {height}px")))
            }
        };
        let words = |y: f32, h: f32| R::new(r.x - GAP / 2.0, r.bottom() + y, side + GAP, h);
        out.text(words(4.0, 16.0), label, 11.0, 0xFFFFFF, Align::Centre);
        if let Some(size) = size {
            out.text(words(20.0, 14.0), size, 10.0, 0xFFFFFF, Align::Centre);
        }
        press(out, r, Action::SimpleTile(i as u8));
    }
    // another drawing: a file, or one of the recent ones
    let y = y0 + under;
    out.text(R::new(a.x + SIDE, y + 4.0, room, 28.0), "Continue drawing", 17.0, 0xFFFFFF, Align::Left);
    let b = R::new(a.x + SIDE, y + 40.0, 132.0, 40.0);
    out.outline(b, ICON, 1.2, 20.0);
    out.icon(R::new(b.x + 16.0, b.y, 18.0, b.h), Icon::Open, 16.0, ICON);
    out.text(R::new(b.x + 36.0, b.y, b.w - 48.0, b.h), "Import", 14.0, 0xFFFFFF, Align::Centre);
    press(out, b, Action::Open);
    for (i, recent) in ui.recent.iter().enumerate() {
        let r = R::new(a.x + SIDE, y + 88.0 + RECENT * i as f32, room, RECENT);
        out.text(r, recent.stem().to_owned(), 14.0, ICON, Align::Left);
        press(out, r, Action::OpenRecent(i as u8));
    }
    out.unclip();
}
