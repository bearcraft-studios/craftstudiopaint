//! The Preferences dialog's pages as measured: each page a table of its boxed groups, checks, radio
//! buttons, labels, fields, dropdowns, colour wells, buttons and sliders, at their places in
//! the dialog's own pixels (at 150 %, y as if the page were one unscrolled sheet). The settings the
//! app doesn't have yet are drawn greyed with the values shown as measured (group names and notes,
//! which nothing works, in the page's own colours). The live ones are listed by [`live`] at their
//! places, with what each shows and does: a setting made live leaves its table and goes there. The
//! dialog draws both lists; only the interface page's choices and the canvas page's scale list are
//! its own.

use super::dialog::{self, PrefsEdit};
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;

/// One thing on a page (dialog pixels at 150 %).
#[derive(Clone, Copy, Debug)]
pub(super) enum P {
    /// A boxed group: its rim's left, top, right and bottom, its name on the top edge.
    Group(f32, f32, f32, f32, &'static str),
    /// A check box: the box's left, its middle's height, ticked, its words.
    Check(f32, f32, bool, &'static str),
    /// A radio button: the circle's middle, chosen, its words.
    Radio(f32, f32, bool, &'static str),
    /// Words ending at x, their middle's height.
    Label(f32, f32, &'static str),
    /// Words starting at x, their middle's height.
    Text(f32, f32, &'static str),
    /// A field and the value it shows.
    Field(f32, f32, f32, f32, &'static str),
    /// A dropdown and the value it shows.
    Drop(f32, f32, f32, f32, &'static str),
    /// A colour well and its colour.
    Well(f32, f32, f32, f32, u32),
    /// A push button.
    Button(f32, f32, f32, f32, &'static str),
    /// A slider: the track's left, middle and length, the knob's place along it (0..1).
    Slider(f32, f32, f32, f32),
    /// A note's sign (its box's top left; measured 42 px square, rounded, an "i" in it).
    Note(f32, f32),
}

/// A live control on a page: its place (dialog pixels at 150 %, as [`P`]'s of its kind), what it
/// shows and what a press on it does.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum L {
    /// A check box: the box's left, its middle's height, ticked, its words (no press: greyed).
    Check(f32, f32, bool, &'static str, Option<ToggleId>),
    /// Words ending at x, their middle's height (a live control's, not greyed).
    Label(f32, f32, &'static str),
    /// A number's field and what it shows.
    Field(f32, f32, f32, f32, String, FieldId),
    /// A dropdown and what it shows.
    Drop(f32, f32, f32, f32, String, ChoiceId),
    /// A colour well, its colour and what a press on it opens.
    Well(f32, f32, f32, f32, u32, Action),
    /// Where a ">" of the table takes a press (a pop-up slider's button).
    Popup(f32, f32, f32, f32, Hit),
}

/// The page area in the dialog (measured: x 218-958, y 51-741, the scroll bar after it).
pub(super) const VIEW: (f32, f32, f32, f32) = (218.0, 51.0, 753.0, 690.0);

/// The measured sizes (dialog pixels): a check box, a radio button's circle and its chosen dot, the
/// gap before their words, a note's sign.
const CHECK: f32 = 24.0;
const RADIO: f32 = 24.0;
const DOT: f32 = 12.0;
const GAP: f32 = 5.0;
const NOTE: f32 = 42.0;
/// The lines' right end: longer words are squeezed to end there (measured: some long notes drawn
/// about 80 % wide, inside their group's rim at 947).
const RIGHT: f32 = 935.0;

/// A page's table and the height of its sheet (dialog pixels); none for the pages drawn by hand.
pub(super) fn page(n: u8) -> Option<(&'static [P], f32)> {
    Some(match n {
        0 => (TOOLS, TOOLS_HEIGHT),
        1 => (TABLET, TABLET_HEIGHT),
        2 => (TOUCH, TOUCH_HEIGHT),
        3 => (COMMAND, COMMAND_HEIGHT),
        4 => (INTERFACE, INTERFACE_HEIGHT),
        5 => (PERFORMANCE, PERFORMANCE_HEIGHT),
        6 => (CURSOR, CURSOR_HEIGHT),
        7 => (LAYER, LAYER_HEIGHT),
        8 => (ANIMATION, ANIMATION_HEIGHT),
        9 => (RULER, RULER_HEIGHT),
        10 => (CANVAS, CANVAS_HEIGHT),
        11 => (FILE, FILE_HEIGHT),
        12 => (COLOUR_CONVERSION, COLOUR_CONVERSION_HEIGHT),
        13 => (STORY, STORY_HEIGHT),
        14 => (THREE_D, THREE_D_HEIGHT),
        15 => (PHONE, PHONE_HEIGHT),
        _ => return None,
    })
}

/// The tablet app's page `n`: its own Performance page, the others the desktop's.
pub(super) fn app_page(n: u8) -> Option<(&'static [P], f32)> {
    if n == 5 { Some((PERFORMANCE_APP, PERFORMANCE_APP_HEIGHT)) } else { page(n) }
}

/// Where `item` stands (left, top, right, bottom; words from where they start).
#[cfg(test)]
pub(super) fn extent(item: &P) -> (f32, f32, f32, f32) {
    match *item {
        P::Group(x0, y0, x1, y1, _) => (x0, y0, x1, y1),
        P::Check(x, cy, ..) => (x, cy - CHECK / 2.0, x + CHECK, cy + CHECK / 2.0),
        P::Radio(cx, cy, ..) => (cx - RADIO / 2.0, cy - RADIO / 2.0, cx + RADIO / 2.0, cy + RADIO / 2.0),
        P::Label(x, cy, _) | P::Text(x, cy, _) => (x, cy - 9.0, x, cy + 9.0),
        P::Field(x, y, w, h, _) | P::Drop(x, y, w, h, _) | P::Well(x, y, w, h, _) | P::Button(x, y, w, h, _) => {
            (x, y, x + w, y + h)
        }
        P::Slider(x, cy, w, _) => (x, cy - 15.0, x + w, cy + 15.0),
        P::Note(x, y) => (x, y, x + NOTE, y + NOTE),
    }
}

/// The words `item` shows, if any.
#[cfg(test)]
pub(super) fn words(item: &P) -> Option<&'static str> {
    match *item {
        P::Group(.., w) | P::Check(.., w) | P::Radio(.., w) | P::Label(.., w) | P::Text(.., w) => Some(w),
        P::Field(.., w) | P::Drop(.., w) | P::Button(.., w) => Some(w),
        _ => None,
    }
}

/// Draws `items` in the dialog at `r` (their controls greyed), the page scrolled `offset` dialog
/// pixels down.
pub(super) fn draw(out: &mut Out, r: R, items: &[P], offset: f32, th: &Theme) {
    let px = |v: f32| v / 1.5;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + px(x), r.y + px(y - offset), px(w), px(h));
    let ink = th.text_disabled;
    let words = |out: &mut Out, x: f32, cy: f32, text: &str, align: Align, colour: u32| {
        let wide = super::build::text_width(text, TEXT);
        // a line running past the group's rim squeezed sideways to end inside it, its letters keeping
        // their height (measured: x-height 9 px and capitals 13 as on the lines that fit)
        let room = if align == Align::Left { px(RIGHT - x).max(wide * 0.5) } else { wide };
        let w = wide.min(room) + 6.0;
        let left = if align == Align::Right { r.x + px(x) - w } else { r.x + px(x) };
        out.text_fitted(R::new(left, r.y + px(cy - offset) - 9.0, w, 18.0), text, TEXT, colour, align, room);
    };
    // fields, dropdowns, buttons and boxes (measured: #585858 inside a #7B7B7B rim)
    let boxed = |out: &mut Out, b: R| {
        out.rect(b, th.pref_box);
        out.outline(b, th.pref_box_rim, 1.0 / 1.5, 0.0);
    };
    for item in items {
        match *item {
            P::Group(x0, y0, x1, y1, name) => {
                let b = at(x0, y0, x1 - x0, y1 - y0);
                out.outline(b, th.button_rim, 1.0 / 1.5, 0.0);
                if !name.is_empty() {
                    let w = super::build::text_width(name, TEXT) + 10.0;
                    let t = R::new(b.x + px(17.0) - 5.0, b.y - 9.0, w, 18.0);
                    out.rect(t, th.list);
                    out.text(t, name, TEXT, th.text, Align::Centre);
                }
            }
            P::Check(x, cy, on, text) => {
                let b = at(x, cy - CHECK / 2.0, CHECK, CHECK);
                super::dialog::pref_check(out, b, th);
                if on {
                    out.icon(b, Icon::Check, 12.0, ink);
                }
                words(out, x + CHECK + GAP, cy, text, Align::Left, ink);
            }
            P::Radio(cx, cy, on, text) => {
                let (x, y) = (r.x + px(cx), r.y + px(cy - offset));
                out.disc(x, y, px(RADIO / 2.0), th.pref_box);
                out.ring(x, y, px(RADIO / 2.0), th.button_rim, 1.0 / 1.5);
                if on {
                    out.disc(x, y, px(DOT / 2.0), ink);
                }
                words(out, cx + RADIO / 2.0 + GAP, cy, text, Align::Left, ink);
            }
            P::Label(right, cy, text) => words(out, right, cy, text, Align::Right, ink),
            // notes and units: nothing to work
            P::Text(x, cy, text) => words(out, x, cy, text, Align::Left, th.text),
            P::Field(x, y, w, h, value) => {
                let b = at(x, y, w, h);
                boxed(out, b);
                out.text(R::new(b.x + 4.0, b.y, b.w - 6.0, b.h), value, TEXT, ink, Align::Left);
            }
            P::Drop(x, y, w, h, value) => {
                let b = at(x, y, w, h);
                boxed(out, b);
                // a value wider than the box squeezed sideways into it, its letters keeping their
                // height (measured: 236 px of ink in a 270 px box, capitals 13 px)
                let room = (b.w - 24.0).max(super::build::text_width(value, TEXT) * 0.5);
                out.text_fitted(R::new(b.x + 2.0, b.y, b.w - 20.0, b.h), value, TEXT, ink, Align::Centre, room);
                out.icon(R::new(b.right() - 18.0, b.y, 16.0, b.h), Icon::ChevronDown, 12.0, th.icon_disabled);
            }
            // the colour 7 px in, a line of the page's colour round it (measured)
            P::Well(x, y, w, h, rgb) => {
                boxed(out, at(x, y, w, h));
                out.rect(at(x + 6.0, y + 6.0, w - 12.0, h - 12.0), th.list);
                out.rect(at(x + 7.0, y + 7.0, w - 14.0, h - 14.0), rgb);
            }
            P::Button(x, y, w, h, text) => {
                let b = at(x, y, w, h);
                out.round(b, th.pref_box, 2.0);
                out.outline(b, th.pref_box_rim, 1.0 / 1.5, 2.0);
                out.text(b, text, TEXT, ink, Align::Centre);
            }
            // a boxed track 14 px tall, the knob 6 x 30 px over it (measured)
            P::Slider(x, cy, w, t) => {
                boxed(out, at(x, cy - 6.5, w, 14.0));
                let knob = at(x + w * t.clamp(0.0, 1.0) - 3.0, cy - 14.5, 6.0, 30.0);
                out.round(knob, th.pref_box, px(1.0));
                out.outline(knob, th.pref_box_rim, 1.0 / 1.5, px(1.0));
            }
            // a rounded square with an "i" of the page's colour: its dot 8 px round, its stem 6 x 21 px
            // (measured)
            P::Note(x, y) => {
                out.round(at(x, y, NOTE, NOTE), th.icon, px(7.0));
                out.disc(r.x + px(x + 21.0), r.y + px(y + 9.0 - offset), px(4.0), th.list);
                out.round(at(x + 18.0, y + 15.0, 6.0, 21.0), th.list, px(1.0));
            }
        }
    }
}

/// Page `n`'s live controls as `edit` holds them (`app`: the tablet app's pages). The interface page's
/// follow the dialog's own choices and are listed by it; the canvas page's scale list, with its buttons,
/// is drawn by hand. A number's ">" works on the phone layout's page once `mobile::slider::range` has its
/// range.
pub(super) fn live(n: u8, edit: &PrefsEdit, app: bool) -> Vec<L> {
    use crate::prefs_more::*;
    use dialog::*;
    let p = &edit.prefs;
    let more = &p.more;
    let number = |id: u8| more.number(id).unwrap_or_default();
    let toggle = |id: u8| Some(ToggleId::Pref(id));
    let field = |x: f32, y: f32, w: f32, h: f32, text: String, id: u8| L::Field(x, y, w, h, text, FieldId::Pref(id));
    let list =
        |x: f32, y: f32, w: f32, h: f32, text: &str, id: u8| L::Drop(x, y, w, h, text.to_owned(), ChoiceId::Pref(id));
    let handles = HANDLE_SIZES.get(usize::from(more.handle_size)).map_or("", |s| s.0);
    match n {
        // whether a finger draws: the command bar's switch on tablets, the only one in Simple Mode and on phones
        TOUCH_PAGE => vec![L::Check(
            251.0,
            110.0,
            edit.fingers.unwrap_or(true),
            "Let fingers use tools",
            Some(ToggleId::FingerTools),
        )],
        TOOLS_PAGE => vec![
            L::Check(
                243.0,
                110.0,
                p.tool_hold,
                "Hold a shortcut key down to switch tools for a moment",
                toggle(PREF_TOOL_HOLD),
            ),
            field(723.0, 143.0, 98.0, 37.0, p.tool_hold_ms.to_string(), PREF_TOOL_HOLD_MS),
            // Minimum drag distance (measured place; read: its box 65 units across and its slider's
            // button 5 after it, 25 across, the selection dialogs' kind)
            L::Label(617.0, 266.5, "Minimum drag length:"),
            field(633.0, 248.0, 98.0, 37.0, p.min_drag.to_string(), PREF_MIN_DRAG),
            L::Popup(738.5, 248.0, 37.5, 37.0, Hit::Toggle(ToggleId::WidthPopup)),
            L::Check(
                243.0,
                495.0,
                more.size_from_now,
                "Keep the current size as the start when dragging to resize the brush",
                toggle(SIZE_FROM_NOW),
            ),
            L::Check(243.0, 534.0, more.size_ring, "Show the brush size change on the canvas", toggle(SIZE_RING)),
            L::Label(617.0, 356.5, "Handle size:"),
            list(633.0, 338.0, 120.0, 37.0, handles, HANDLE_SIZE),
            L::Check(
                243.0,
                573.0,
                more.taper_ends,
                "Taper the pressure at both ends of strokes drawn with a finger or mouse",
                toggle(TAPER_ENDS),
            ),
            L::Check(
                243.0,
                612.0,
                more.line_preview,
                "Hold a modifier key (Shift) to preview lines",
                toggle(LINE_PREVIEW),
            ),
            L::Check(243.0, 1068.0, more.hold_shape, "Hold still to make shapes", toggle(HOLD_SHAPE)),
            L::Label(692.0, 1113.5, "Long-press time:"),
            field(723.0, 1095.0, 98.0, 37.0, number(SHAPE_TIME), SHAPE_TIME),
            L::Check(
                243.0,
                883.0,
                p.double_press_shape,
                "Finish a shape with a double click or double tap",
                toggle(PREF_DOUBLE_PRESS_SHAPE),
            ),
            L::Check(
                243.0,
                975.0,
                p.transparent_white,
                "Don't paint transparent color on layers with locked transparency",
                toggle(PREF_TRANSPARENT_WHITE),
            ),
        ],
        COMMAND_PAGE => vec![L::Check(
            258.0,
            200.0,
            p.double_press_finish,
            "Finish a transform with a double click or double tap",
            toggle(PREF_DOUBLE_PRESS_FINISH),
        )],
        PERFORMANCE_PAGE => {
            let (x, y) = if app { PERFORMANCE_APP_UNDO } else { (783.0, 420.0) };
            let mut v = vec![
                field(x, y, 60.0, 38.0, p.undo_levels.to_string(), PREF_UNDO_LEVELS),
                // (the row under it, as measured)
                L::Label(767.0, y + 64.0, "Time between undo steps:"),
                field(x, y + 45.0, 60.0, 38.0, number(UNDO_GAP), UNDO_GAP),
            ];
            if !app {
                v.push(L::Label(543.0, 229.0, "Memory for this app:"));
                v.push(field(573.0, 210.0, 98.0, 38.0, number(MEMORY_SHARE), MEMORY_SHARE));
            }
            if app {
                let (x, cy) = PERFORMANCE_APP_CLIPBOARD;
                let words = "Also put copied images on the system clipboard";
                v.push(L::Check(x, cy, p.copy_picture, words, toggle(PREF_COPY_PICTURE)));
            }
            v
        }
        LAYER_PAGE => vec![
            // copy naming's list (measured place; its rows the three forms)
            L::Label(467.0, 116.5, "Copy naming:"),
            list(483.0, 98.0, 150.0, 37.0, crate::prefs::copy_naming_name(p.copy_naming), PREF_COPY_NAMING),
            L::Check(
                258.0,
                162.0,
                p.folders_through,
                "New layer folders use the [Through] blend mode",
                toggle(PREF_FOLDERS_THROUGH),
            ),
            // the selection layers' first opacity (measured place; read 1 to 100)
            field(633.0, 188.0, 60.0, 37.0, p.selection_opacity.to_string(), PREF_SELECTION_OPACITY),
            // the mask's area colour (a tile, the colour 7 px in: measured), its opacity and check
            L::Label(437.0, 409.0, "Area color:"),
            L::Well(468.0, 390.0, 80.0, 38.0, p.mask_colour, Action::PrefMaskColour),
            L::Label(782.0, 409.0, "Mask opacity:"),
            field(798.0, 390.0, 60.0, 38.0, p.mask_opacity.to_string(), PREF_MASK_OPACITY),
            L::Check(
                258.0,
                455.0,
                p.mask_shown_on_make,
                "Show the masked area while making a mask",
                toggle(PREF_MASK_SHOWN),
            ),
            // the frame border's gutters (measured places, two decimals)
            L::Label(497.0, 566.5, "Vertical gutter:"),
            field(528.0, 548.0, 98.0, 37.0, format!("{:.2}", p.vertical_gutter), PREF_VERTICAL_GUTTER),
            L::Label(497.0, 619.0, "Horizontal gutter:"),
            field(528.0, 600.0, 98.0, 38.0, format!("{:.2}", p.horizontal_gutter), PREF_HORIZONTAL_GUTTER),
        ],
        RULER_PAGE => {
            // the six colours: wells as the mask's area colour's (the same kind of button, read), each
            // opening the colour settings dialog; the opacity they are drawn at (measured places)
            let mut v = Vec::new();
            for (k, (x, y, h, right, cy, words)) in RULER_WELLS.into_iter().enumerate() {
                let colour = p.ruler_colours.get(k).copied().unwrap_or(0);
                v.push(L::Label(right, cy, words));
                v.push(L::Well(x, y, 80.0, h, colour, Action::PrefRulerColour(k as u8)));
            }
            v.extend([
                L::Label(586.0, 281.0, "Ruler, grid and crop mark opacity:"),
                field(618.0, 263.0, 60.0, 37.0, p.ruler_opacity.to_string(), PREF_RULER_OPACITY),
                // the length unit's list (measured place; read: px and mm), the text unit's beside it
                // (measured place; read: pt and Q)
                L::Label(436.0, 454.0, "Length unit:"),
                list(468.0, 435.0, 98.0, 38.0, p.length_unit.name(), PREF_LENGTH_UNIT),
                L::Label(744.0, 454.0, "Text unit:"),
                list(776.0, 435.0, 97.0, 38.0, p.text_unit.name(), PREF_TEXT_UNIT),
            ]);
            v
        }
        CANVAS_PAGE => {
            // Transparency's two colours, the scale typed, the rotate commands' step
            let colour = |k: usize| p.checker.get(k).copied().unwrap_or(0xFF_FFFF);
            vec![
                L::Well(482.0, 188.0, 80.0, 38.0, colour(0), Action::PrefChecker(0)),
                L::Well(797.0, 188.0, 80.0, 38.0, colour(1), Action::PrefChecker(1)),
                field(422.0, 300.0, 98.0, 38.0, edit.scale_text.clone(), PREF_SCALE),
                field(767.0, 300.0, 60.0, 38.0, format!("{}", p.rotation_step), PREF_ROTATION_STEP),
                L::Check(
                    250.0,
                    619.5,
                    more.zoom_limit,
                    "Keep tool and gesture zoom within this list",
                    toggle(ZOOM_LIMIT),
                ),
            ]
        }
        // the recovery data's, the page management's and the PNG group's
        FILE_PAGE => vec![
            L::Check(258.0, 122.5, more.recovery, "Keep recovery data every", toggle(RECOVERY)),
            field(498.0, 105.0, 98.0, 38.0, number(RECOVERY_MINUTES), RECOVERY_MINUTES),
            L::Check(288.0, 169.5, more.recovery_each, "Store recovery data after each action", toggle(RECOVERY_EACH)),
            L::Check(258.0, 715.5, more.save_page_left, "Save when moving to another page", toggle(SAVE_PAGE_LEFT)),
            L::Check(
                258.0,
                754.5,
                more.page_tabs,
                "Open pages in a new tab every time they are double-clicked or tapped",
                toggle(PAGE_TABS),
            ),
            L::Label(579.0, 877.0, "PNG compression level:"),
            list(588.0, 859.0, 300.0, 38.0, p.png_level.name(), PREF_PNG_LEVEL),
        ],
        _ => Vec::new(),
    }
}

/// Draws the live controls `items` in the dialog at `r`, the page scrolled `offset` dialog pixels
/// down; the field being typed in (`typing`) without its words.
pub(super) fn draw_live(out: &mut Out, r: R, items: &[L], offset: f32, th: &Theme, typing: Option<FieldId>) {
    let px = |v: f32| v / 1.5;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + px(x), r.y + px(y - offset), px(w), px(h));
    for item in items {
        match item {
            // (measured: 24 px, rounded, its words 5 px after it)
            L::Check(x, cy, on, text, id) => {
                let b = at(*x, cy - CHECK / 2.0, CHECK, CHECK);
                dialog::pref_check(out, b, th);
                let ink = if id.is_some() { th.text } else { th.text_disabled };
                if *on {
                    out.icon(b, Icon::Check, 12.0, ink);
                }
                // (squeezed to end inside the group's rim where it is too long, as the table's are)
                let wide = super::build::text_width(text, TEXT);
                let room = px(RIGHT - x - CHECK - GAP).max(wide * 0.5);
                let t = R::new(b.right() + px(GAP), b.y - 2.0, wide.min(room) + 6.0, b.h + 4.0);
                out.text_fitted(t, *text, TEXT, ink, Align::Left, room);
                if let Some(id) = id {
                    out.hit(R::new(b.x, b.y, t.right() - b.x, b.h), Hit::Toggle(*id));
                }
            }
            L::Label(right, cy, text) => {
                let w = super::build::text_width(text, TEXT) + 4.0;
                let b = R::new(r.x + px(*right) - w, r.y + px(cy - offset) - 9.0, w, 18.0);
                out.text(b, *text, TEXT, th.text, Align::Right);
            }
            L::Field(x, y, w, h, text, id) => {
                dialog::pref_box(out, at(*x, *y, *w, *h), text.clone(), *id, typing, th);
            }
            L::Drop(x, y, w, h, text, id) => {
                let b = at(*x, *y, *w, *h);
                out.rect(b, th.pref_box);
                out.outline(b, th.pref_box_rim, 1.0 / 1.5, 0.0);
                out.text(R::new(b.x, b.y, b.w - 18.0, b.h), text.clone(), TEXT, th.text, Align::Centre);
                out.icon(R::new(b.right() - 18.0, b.y, 16.0, b.h), Icon::ChevronDown, 12.0, th.icon);
                out.hit(b, Hit::Choice(*id));
            }
            L::Well(x, y, w, h, rgb, action) => {
                let b = at(*x, *y, *w, *h);
                out.rect(b, th.pref_box);
                out.outline(b, th.pref_box_rim, 1.0 / 1.5, 0.0);
                out.rect(at(x + 6.0, y + 6.0, w - 12.0, h - 12.0), th.list);
                out.rect(at(x + 7.0, y + 7.0, w - 14.0, h - 14.0), *rgb);
                out.hit(b, Hit::Act(*action));
            }
            L::Popup(x, y, w, h, hit) => out.hit(at(*x, *y, *w, *h), *hit),
        }
    }
}

// The pages, as measured (dialog pixels at 150 %, y down the unscrolled sheet).

/// Tools (scrolls 458 px).
pub(super) const TOOLS: &[P] = &[
    P::Group(228.0, 71.0, 948.0, 203.0, "Temporary tool switch"),
    // its check and hold time are drawn live by the dialog
    P::Label(692.0, 161.5, "Hold time before the tool switches:"),
    P::Text(842.0, 161.5, ">"),
    P::Text(873.0, 161.5, "ms"),
    P::Group(228.0, 229.0, 948.0, 422.0, "Options"),
    // its minimum drag distance's label and box are drawn live by the dialog
    P::Text(752.0, 266.5, ">"),
    P::Label(617.0, 311.5, "Scroll at the canvas edge:"),
    P::Drop(633.0, 293.0, 285.0, 37.0, "Drag"),
    P::Check(243.0, 395.0, false, "Faster display while moving the canvas"),
    P::Group(228.0, 456.0, 948.0, 639.0, "Brush/line"),
    // its checks are drawn live by the dialog
    P::Group(228.0, 665.0, 948.0, 774.0, "Stroke preview"),
    P::Check(243.0, 696.0, true, "Preview strokes to hide brush delay"),
    P::Label(617.0, 742.0, "Display settings:"),
    P::Drop(633.0, 723.0, 285.0, 38.0, "Automatic"),
    P::Group(228.0, 801.0, 948.0, 910.0, "Figure"),
    P::Label(617.0, 839.0, "Shape tool guides:"),
    P::Drop(633.0, 820.0, 285.0, 38.0, "Preview line & control points"),
    // its check for finishing a shape with a double press is drawn live by the dialog
    P::Group(228.0, 936.0, 948.0, 1003.0, "Color"),
    // its check for the clear colour on locked layers is drawn live by the dialog
    P::Group(228.0, 1029.0, 948.0, 1186.0, "Shape assist"),
    P::Text(842.0, 1113.5, ">"),
    P::Text(873.0, 1113.5, "seconds"),
    P::Check(243.0, 1159.0, true, "Show the shape assist button"),
];
pub(super) const TOOLS_HEIGHT: f32 = 1199.0;

/// Tablet (scrolls 5 px).
pub(super) const TABLET: &[P] = &[
    P::Group(228.0, 71.0, 948.0, 144.0, "Tablet input service"),
    P::Radio(270.0, 110.0, false, "Wintab"),
    P::Radio(435.0, 110.0, true, "Tablet PC"),
    P::Group(228.0, 170.0, 948.0, 243.0, "Position detection"),
    P::Check(258.0, 209.0, true, "Detect the pen position more precisely"),
    P::Group(228.0, 269.0, 948.0, 633.0, "Tablet working area"),
    P::Check(258.0, 308.0, false, "Set the tablet's working area in this app"),
    P::Group(258.0, 353.0, 918.0, 465.0, "Area on the screen"),
    P::Radio(300.0, 392.0, true, "Use all screens"),
    P::Radio(300.0, 431.0, false, "Use one chosen screen"),
    P::Group(258.0, 491.0, 918.0, 603.0, "Area on the tablet"),
    P::Radio(300.0, 530.0, true, "Keep the screen's aspect ratio"),
    P::Radio(300.0, 569.0, false, "Use the whole tablet"),
    P::Group(228.0, 659.0, 948.0, 738.0, "Tablet settings"),
    P::Label(482.0, 697.0, "Input frequency:"),
    P::Drop(506.0, 678.0, 210.0, 38.0, "Prefer quality"),
];
pub(super) const TABLET_HEIGHT: f32 = 746.0;

/// Touch gestures (scrolls 237 px).
pub(super) const TOUCH: &[P] = &[
    P::Group(228.0, 71.0, 948.0, 468.0, "Canvas operation"),
    P::Label(505.0, 147.0, "One-finger swipe:"),
    P::Drop(513.0, 128.0, 345.0, 38.0, "Separate tools for finger and pen"),
    P::Note(261.0, 176.0),
    P::Text(318.0, 199.5, "Pick which tools touch gestures use in the modifier key settings."),
    P::Label(505.0, 259.0, "Two-finger swipe:"),
    P::Drop(513.0, 240.0, 345.0, 38.0, "Move canvas"),
    P::Label(505.0, 304.0, "Two-finger pinch:"),
    P::Drop(513.0, 285.0, 345.0, 38.0, "Zoom canvas in/out"),
    P::Label(505.0, 349.0, "Two-finger rotation:"),
    P::Drop(513.0, 330.0, 345.0, 38.0, "Rotate canvas"),
    P::Label(505.0, 394.0, "Two-finger tap:"),
    P::Drop(513.0, 375.0, 345.0, 38.0, "Undo"),
    P::Label(505.0, 439.0, "Three-finger tap:"),
    P::Drop(513.0, 420.0, 345.0, 38.0, "Redo"),
    P::Group(228.0, 494.0, 948.0, 614.0, "Palette"),
    P::Label(505.0, 540.0, "Two-finger tap:"),
    P::Drop(513.0, 521.0, 345.0, 38.0, "Disable"),
    P::Label(505.0, 585.0, "Three-finger tap on the navigator:"),
    P::Drop(513.0, 566.0, 345.0, 38.0, "Reset the canvas view"),
    P::Group(228.0, 641.0, 948.0, 707.0, "Touch limits"),
    P::Check(251.0, 680.0, false, "Don't let a finger or mouse work the palettes"),
    P::Group(228.0, 741.0, 948.0, 970.0, "Touch gesture options"),
    P::Radio(270.0, 783.0, false, "System gestures"),
    P::Radio(474.0, 783.0, true, "App gestures"),
    P::Note(284.0, 828.0),
    P::Text(341.0, 831.5, "With app gestures, the modifier key settings can use [Three-finger tap]"),
    P::Text(341.0, 853.5, "and [Long press] in place of [Press and tap]."),
    P::Text(341.0, 875.5, "Pinch, rotate and swipe gestures also work at the same time."),
    P::Text(341.0, 914.5, "Help if touch gestures can't be used at the same time"),
    P::Text(341.0, 936.5, "or if a three-finger tap doesn't work"),
];
pub(super) const TOUCH_HEIGHT: f32 = 978.0;

/// Command.
pub(super) const COMMAND: &[P] = &[
    P::Group(228.0, 71.0, 948.0, 225.0, "Transform"),
    P::Check(258.0, 102.0, false, "Act only on raster, vector and selection layers and on layer masks"),
    P::Note(284.0, 123.0),
    P::Text(342.0, 137.5, "Even with this off, when there is a selection,"),
    P::Text(341.0, 159.5, "only the kinds of layers named above are changed."),
    // its check for finishing a transform with a double press is drawn live by the dialog
    P::Group(228.0, 251.0, 948.0, 330.0, "Paste"),
    P::Label(662.0, 289.0, "When the clipboard holds SVG code:"),
    P::Drop(678.0, 270.0, 240.0, 38.0, "Turn into vector lines"),
];
pub(super) const COMMAND_HEIGHT: f32 = 343.0;

/// Performance (the sizes and the processing unit stand-ins).
pub(super) const PERFORMANCE: &[P] = &[
    P::Group(228.0, 71.0, 948.0, 360.0, "Memory"),
    P::Label(542.0, 124.0, "Virtual memory folder:"),
    P::Drop(573.0, 105.0, 360.0, 38.0, "C:\\[Boot disk]"),
    P::Label(542.0, 169.5, "Free space:"),
    P::Text(578.0, 169.5, "586.5 GB"),
    // this app's share of the memory drawn live by the dialog
    P::Text(692.0, 229.0, ">"),
    P::Text(723.0, 229.0, "%"),
    P::Label(482.0, 274.5, "Memory to use:"),
    P::Text(492.0, 274.5, "18072 MB"),
    P::Label(827.0, 274.5, "Memory available:"),
    P::Text(836.0, 274.5, "25818 MB"),
    P::Note(284.0, 296.0),
    P::Text(341.0, 319.5, "Changes take effect once the app has been restarted"),
    P::Group(228.0, 386.0, 948.0, 530.0, "Undo"),
    P::Label(767.0, 439.0, "Undo levels:"),
    // the undo levels drawn live by the dialog
    P::Text(865.0, 439.0, ">"),
    // the time between steps drawn live by the dialog
    P::Text(865.0, 484.0, ">"),
    P::Text(888.0, 484.0, "ms"),
    P::Group(228.0, 556.0, 948.0, 703.0, "AI engine"),
    P::Label(475.0, 609.0, "Processing unit:"),
    P::Drop(483.0, 590.0, 450.0, 38.0, "GPU compute - laptop graphics card 2"),
    P::Note(284.0, 638.0),
    P::Text(342.0, 661.5, "Used by AI features such as line cleanup and sketch scanning"),
];
pub(super) const PERFORMANCE_HEIGHT: f32 = 716.0;

/// The tablet app's Performance page (read from its library and interface resource, 5.2.1): the
/// page's set-up stacks its blocks one under the other: Memory holding only the memory warning (the
/// virtual memory, size and restart rows hidden), Undo with its note, On-screen rendering,
/// Clipboard, the AI engine. Places as the desktop's measured page maps the same resource (x: 228
/// px and 1.5 a unit, y: 60 px and 1.5 a unit; a group's rim from 11 px under its block's top to 10 units
/// over the next block; a note's sign 3 px under its box's top, its lines 22 px apart about 2.5 px
/// under the box's middle). The warning check ticked at first (read: it stands for two kept
/// settings, the used memory's and the multiple canvases' notices, each taken as on when absent
/// where the app uses them). GUESS: the flicker check ticked (read: off only when a system value is
/// 1; its value on a device not known), the processing unit's name; the notes' lines our own words.
pub(super) const PERFORMANCE_APP: &[P] = &[
    // Memory: the block 0-130 units, its rim to 120; the check (20, 20), the note (75, 46-94), the
    // link (75, 94-114)
    P::Group(228.0, 71.0, 948.0, 240.0, "Memory"),
    P::Check(258.0, 102.0, true, "Warn about memory use"),
    P::Note(284.0, 132.0),
    P::Text(341.0, 156.5, "Warns as the app's memory use grows, or before a step"),
    P::Text(341.0, 178.5, "that could need so much that the system closes the app"),
    P::Text(341.0, 218.5, "How to use less memory"),
    // Undo: 130-275 (rim to 265); the fields (370, 30) and (370, 60), the note (75, 90-122)
    P::Group(228.0, 266.0, 948.0, 457.5, "Undo"),
    P::Label(767.0, 319.0, "Undo levels:"),
    // the undo levels drawn live by the dialog
    P::Text(865.0, 319.0, ">"),
    // the time between steps drawn live by the dialog
    P::Text(865.0, 364.0, ">"),
    P::Text(888.0, 364.0, "ms"),
    P::Note(284.0, 393.0),
    P::Text(341.0, 416.5, "More undo levels take more memory and can slow the app"),
    // On-screen rendering: 275-381 (rim to 371); the check (18, 18)
    P::Group(228.0, 483.5, 948.0, 616.5, "On-screen rendering"),
    P::Check(255.0, 511.5, true, "Reduce screen flicker"),
    // Clipboard: 381-487 (rim to 477); the check (18, 18) drawn live by the dialog, the note (75, 48-80)
    P::Group(228.0, 642.5, 948.0, 775.5, "Clipboard"),
    P::Note(284.0, 706.5),
    P::Text(341.0, 730.0, "With this on, images copied here can be pasted in other apps"),
    // the AI engine: 487-602 (rim to 592); its list (170, 30), the note (75, 60-92)
    P::Group(228.0, 801.5, 948.0, 948.0, "AI engine"),
    P::Label(475.0, 854.5, "Processing unit:"),
    P::Drop(483.0, 835.5, 450.0, 38.0, "GPU compute"),
    P::Note(284.0, 883.5),
    P::Text(342.0, 907.0, "Used by AI features such as line cleanup and sketch scanning"),
];
pub(super) const PERFORMANCE_APP_HEIGHT: f32 = 961.0;
/// The tablet app's live parts of its Performance page: the undo levels' field's top left and the
/// Clipboard check's box's left and middle.
pub(super) const PERFORMANCE_APP_UNDO: (f32, f32) = (783.0, 300.0);
pub(super) const PERFORMANCE_APP_CLIPBOARD: (f32, f32) = (255.0, 670.5);

/// Cursor (scrolls 136 px).
pub(super) const CURSOR: &[P] = &[
    P::Group(228.0, 71.0, 948.0, 488.0, "Cursor shape"),
    P::Label(475.0, 124.0, "Brush-type cursor:"),
    P::Drop(483.0, 105.0, 300.0, 38.0, "Brush shape"),
    P::Label(475.0, 176.5, "Pen-type cursor:"),
    P::Drop(483.0, 158.0, 300.0, 37.0, "Brush shape"),
    P::Label(475.0, 229.0, "Eraser-type cursor:"),
    P::Drop(483.0, 210.0, 300.0, 38.0, "Brush shape"),
    P::Label(475.0, 281.5, "Figure-type cursor:"),
    P::Drop(483.0, 263.0, 300.0, 37.0, "Tool specific"),
    P::Label(475.0, 334.0, "Fill-type cursor:"),
    P::Drop(483.0, 315.0, 300.0, 38.0, "Tool specific"),
    P::Label(475.0, 386.5, "View-type cursor:"),
    P::Drop(483.0, 368.0, 300.0, 37.0, "Tool specific"),
    P::Label(475.0, 439.0, "Line-correction-type cursor:"),
    P::Drop(483.0, 420.0, 300.0, 38.0, "Brush Size"),
    P::Group(228.0, 514.0, 948.0, 593.0, "Extra mark when the brush cursor is small"),
    P::Radio(270.0, 555.0, false, "None"),
    P::Radio(447.0, 555.0, false, "Dot"),
    P::Radio(624.0, 555.0, true, "Line"),
    P::Group(228.0, 623.0, 948.0, 702.0, "Where the inverted cursor shows (brush size / crosshair / single dot)"),
    P::Radio(270.0, 665.0, true, "No delay"),
    P::Radio(447.0, 665.0, false, "Delay with stabilization"),
    P::Group(228.0, 736.0, 948.0, 869.0, "Cursor options"),
    P::Label(475.0, 789.0, "Brush cursor change:"),
    P::Drop(483.0, 770.0, 450.0, 38.0, "Only change direction"),
];
pub(super) const CURSOR_HEIGHT: f32 = 877.0;

/// Layer/Frame.
pub(super) const LAYER: &[P] = &[
    P::Group(228.0, 71.0, 948.0, 338.0, "Layer"),
    // its copy naming list and its check for new folders in Through are drawn live by the dialog
    P::Label(617.0, 206.5, "Selection layer opacity:"),
    // its number drawn live by the dialog
    P::Text(715.0, 206.5, ">"),
    P::Label(617.0, 251.5, "Vector path opacity:"),
    P::Field(633.0, 233.0, 60.0, 37.0, "70"),
    P::Text(715.0, 251.5, ">"),
    P::Label(617.0, 296.5, "When screentones shrink:"),
    P::Drop(633.0, 278.0, 150.0, 37.0, "Show tone"),
    P::Group(228.0, 364.0, 948.0, 495.0, "Mask"),
    // its area colour, opacity and check drawn live by the dialog
    P::Text(887.0, 409.0, ">"),
    P::Group(228.0, 521.0, 948.0, 705.0, "Frame border"),
    // its two gutters' labels and fields drawn live by the dialog
    P::Text(647.0, 566.5, ">"),
    P::Text(678.0, 566.5, "px"),
    P::Text(647.0, 619.0, ">"),
    P::Text(678.0, 619.0, "px"),
    P::Check(258.0, 665.0, true, "Show the masked area while making a frame"),
];
pub(super) const LAYER_HEIGHT: f32 = 718.0;

/// Interface: its greyed parts (the dialog draws the live settings over them).
pub(super) const INTERFACE: &[P] = &[
    P::Group(228.0, 71.0, 947.0, 158.0, "IME control"),
    P::Check(255.0, 98.5, true, "Turn the IME on by itself while editing a text layer"),
    P::Check(255.0, 131.5, true, "Switch the IME by itself when typing into a panel"),
    P::Group(228.0, 191.0, 947.0, 278.0, "Color"),
    P::Label(774.0, 235.0, "Adjust density:"),
    P::Slider(792.0, 230.5, 132.0, 0.5),
];
pub(super) const INTERFACE_HEIGHT: f32 = 749.0;

/// Interface: the touch operations' group (offered on the desktop), its settings drawn by the dialog.
pub(super) const INTERFACE_TOUCH: &[P] = &[
    P::Group(228.0, 311.0, 947.0, 569.0, "Touch Operations"),
    P::Note(284.0, 465.0),
    P::Text(341.0, 473.0, "Changing this puts the places and sizes of the"),
    P::Text(342.0, 495.0, "palette dialogs and the command bar's setup back to their defaults."),
    P::Text(342.0, 517.0, "The new setting takes effect once the app has been restarted."),
];

/// Interface Scaling's Small button (ours: 3/4 of Default's, as far before it as Large after it).
pub(super) const SMALL_SCALING: [f32; 4] = [444.0, 394.75, 45.0, 22.5];

/// Interface: the tablet app's touch operations (ours: the scaling as on the desktop, the check for
/// its desktop layout), and where its layout's group then starts.
pub(super) const INTERFACE_TOUCH_APP: &[P] = &[
    P::Group(228.0, 311.0, 947.0, 521.0, "Touch Operations"),
    P::Note(284.0, 449.0),
    P::Text(341.0, 459.0, "Only the desktop layout can do without touch sizes. Changing that puts"),
    P::Text(341.0, 481.0, "its palettes back to how they were at first."),
];
pub(super) const INTERFACE_LAYOUT_APP_TOP: f32 = 557.0;

/// Interface: the layout's group, its setting drawn by the dialog.
pub(super) const INTERFACE_LAYOUT: &[P] = &[
    P::Group(228.0, 605.0, 947.0, 737.0, "Layout"),
    P::Note(284.0, 669.0),
    P::Text(341.0, 690.0, "Changing this puts the palette layout back to how it was at first."),
    // ours, of the list beside the check
    P::Text(341.0, 712.0, "A layout picked from the list keeps its palettes as you left them."),
];

/// Interface: the tablet app's layout group (ours: a list of the layouts, drawn by the dialog).
pub(super) const INTERFACE_LAYOUT_APP: &[P] = &[
    P::Group(228.0, 605.0, 947.0, 737.0, "Layout"),
    P::Note(284.0, 669.0),
    P::Text(341.0, 690.0, "Each layout keeps its own palettes. No restart is needed."),
];

/// Animation (scrolls 656 px; the last row's words and foot inferred from the 2D camera's row).
pub(super) const ANIMATION: &[P] = &[
    P::Group(228.0, 71.0, 947.0, 277.0, "Animation folder"),
    P::Label(511.0, 109.0, "Pasting into cels:"),
    P::Drop(528.0, 90.0, 390.0, 38.0, "Paste to selected layer"),
    P::Note(261.0, 138.0),
    P::Text(319.0, 149.0, "This is skipped when you paste an object picked with the object tool,"),
    P::Text(319.0, 171.0, "or when you paste into another layer type."),
    P::Check(258.0, 214.5, true, "Put a cel in the frame for a new layer"),
    P::Check(258.0, 244.5, true, "Take out the cel of a deleted/moved layer"),
    P::Group(228.0, 304.0, 947.0, 524.0, "Timeline"),
    P::Check(258.0, 334.5, true, "Lengthen the clip by itself"),
    P::Note(261.0, 356.0),
    P::Text(320.0, 367.0, "The clip's length follows changes made to its first and last frames."),
    P::Text(318.0, 389.0, "Clips inside a folder clip get longer too whenever the folder clip itself is extended."),
    P::Check(258.0, 431.5, true, "Apply clip edits to track labels as well"),
    P::Note(261.0, 453.0),
    P::Text(318.0, 464.0, "Whenever a clip is moved, deleted, copied, cut or pasted,"),
    P::Text(318.0, 486.0, "the track labels inside the clip's range are changed the same way."),
    P::Group(228.0, 551.0, 947.0, 719.0, "Adding to the light table"),
    P::Label(406.0, 589.0, "Opacity:"),
    P::Field(423.0, 570.0, 98.0, 38.0, "100"),
    P::Text(543.0, 588.0, ">"),
    P::Text(574.0, 588.5, "%"),
    P::Label(406.0, 634.0, "Color mode:"),
    P::Drop(423.0, 615.0, 165.0, 38.0, "Color"),
    P::Label(406.0, 679.0, "Layer color:"),
    P::Well(423.0, 660.0, 80.0, 38.0, 0x3E8CEC),
    P::Label(661.0, 679.0, "Sub color:"),
    P::Well(678.0, 660.0, 80.0, 38.0, 0xFFFFFF),
    P::Group(228.0, 746.0, 947.0, 824.0, "Opacity of all light tables"),
    P::Label(406.0, 784.0, "Default opacity:"),
    P::Field(423.0, 765.0, 98.0, 38.0, "50"),
    P::Text(543.0, 783.0, ">"),
    P::Text(574.0, 783.5, "%"),
    P::Group(228.0, 859.0, 947.0, 1177.0, "Camera path"),
    P::Label(436.0, 897.0, "Show for these layers:"),
    P::Drop(453.0, 878.0, 225.0, 38.0, "2D camera"),
    P::Label(436.0, 942.0, "Color:"),
    P::Well(453.0, 923.0, 80.0, 38.0, 0x000000),
    P::Label(736.0, 942.0, "Opacity:"),
    P::Field(753.0, 923.0, 60.0, 38.0, "20"),
    P::Text(836.0, 941.0, ">"),
    P::Check(258.0, 1000.5, true, "Show field guides"),
    P::Drop(453.0, 983.0, 225.0, 38.0, "Keyframe"),
    P::Check(288.0, 1039.5, false, "Use separate colors"),
    P::Label(466.0, 1077.0, "First color:"),
    P::Well(483.0, 1058.0, 80.0, 38.0, 0x00FF00),
    P::Label(766.0, 1077.0, "Last color:"),
    P::Well(783.0, 1058.0, 80.0, 38.0, 0xFF0000),
    P::Check(258.0, 1135.5, true, "Show lines"),
    P::Drop(453.0, 1118.0, 225.0, 38.0, "Corners"),
    P::Group(228.0, 1204.0, 947.0, 1282.0, "2D camera"),
    P::Label(436.0, 1242.0, "Color:"),
    P::Well(453.0, 1223.0, 80.0, 38.0, 0x0000FF),
    P::Label(736.0, 1242.0, "Opacity:"),
    P::Field(753.0, 1223.0, 60.0, 38.0, "80"),
    P::Text(836.0, 1241.0, ">"),
    P::Group(228.0, 1309.0, 947.0, 1387.0, "All field guides"),
    P::Label(436.0, 1347.0, "Color:"),
    P::Well(453.0, 1328.0, 80.0, 38.0, 0x008000),
    P::Label(736.0, 1347.0, "Opacity:"),
    P::Field(753.0, 1328.0, 60.0, 38.0, "30"),
    P::Text(836.0, 1346.0, ">"),
];
pub(super) const ANIMATION_HEIGHT: f32 = 1397.0;

/// Ruler/Unit.
pub(super) const RULER: &[P] = &[
    P::Group(228.0, 71.0, 947.0, 374.0, "Rulers, grid and crop marks"),
    // its six colours' labels and wells and its opacity's label and box drawn live by the dialog
    P::Text(701.0, 281.0, ">"),
    P::Check(
        233.0,
        341.5,
        true,
        "With a perspective ruler, going back to the start point resets the drawing direction",
    ),
    P::Group(228.0, 401.0, 947.0, 494.0, "Unit"),
    // its length unit's and text unit's lists drawn live by the dialog
];
pub(super) const RULER_HEIGHT: f32 = 506.0;

/// Canvas.
pub(super) const CANVAS: &[P] = &[
    P::Group(227.0, 71.0, 946.0, 262.0, "View"),
    P::Label(495.0, 124.0, "Display quality:"),
    P::Drop(527.0, 105.0, 135.0, 38.0, "Default"),
    P::Group(257.0, 169.0, 916.0, 240.0, "Transparency"),
    // its two colours' wells drawn live by the dialog
    P::Label(465.0, 207.0, "Color 1:"),
    P::Label(780.0, 207.0, "Color 2:"),
    P::Group(227.0, 281.0, 631.0, 659.0, "Scale"),
    // the scale list, its field and buttons and the angle's step are drawn live by the dialog
    P::Text(542.0, 318.0, ">"),
    P::Text(573.0, 318.5, "%"),
    // its check for the gestures' limit is drawn live by the dialog
    P::Group(662.0, 281.0, 946.0, 352.0, "Angle"),
    P::Label(765.0, 318.0, "Step:"),
    P::Text(850.0, 318.0, ">"),
    P::Text(881.0, 318.5, "degrees"),
    P::Group(662.0, 386.0, 946.0, 457.0, "Screen resolution"),
    P::Text(707.0, 424.0, "(Not set)"),
    P::Button(812.0, 405.0, 120.0, 38.0, "Settings"),
];
pub(super) const CANVAS_HEIGHT: f32 = 671.0;

/// File (scrolls 527 px).
pub(super) const FILE: &[P] = &[
    P::Group(228.0, 71.0, 947.0, 269.0, "Auto recovery"),
    P::Text(618.0, 123.0, ">"),
    P::Text(649.0, 123.5, "minutes"),
    P::Note(261.0, 200.0),
    P::Text(319.0, 211.0, "You can then pick whether to write the recovery data over the project or"),
    P::Text(319.0, 233.0, "drop it."),
    P::Group(228.0, 296.0, 947.0, 457.0, "Save"),
    P::Check(258.0, 347.5, true, "Save files while you keep working"),
    P::Check(258.0, 386.5, false, "Pop up the saving progress"),
    P::Check(258.0, 425.5, true, "Use the layer cache for exports"),
    P::Group(228.0, 487.0, 557.0, 643.0, "Import older .xpg files"),
    P::Check(258.0, 532.5, false, "Merge all layers"),
    P::Check(258.0, 571.5, true, "Anti-alias vectors"),
    P::Check(258.0, 610.5, false, "Rasterize vectors"),
    P::Group(573.0, 487.0, 947.0, 643.0, "Import older .cpg pages"),
    P::Check(603.0, 532.5, false, "Merge all layers"),
    P::Check(603.0, 571.5, false, "Anti-alias vectors"),
    P::Check(603.0, 610.5, false, "Rasterize vectors"),
    P::Group(228.0, 670.0, 947.0, 787.0, "Page management"),
    P::Group(228.0, 825.0, 947.0, 993.0, "PNG"),
    // its compression level's list is drawn live by the dialog
    P::Note(246.0, 915.0),
    P::Text(304.0, 927.0, "The level sets how big the file gets and how long it takes to export a PNG file."),
    P::Text(304.0, 949.0, "The picture itself stays exactly the same."),
    P::Group(228.0, 1028.0, 947.0, 1259.0, "Compatibility mode"),
    P::Label(580.0, 1080.5, "Save for older versions:"),
    P::Drop(588.0, 1062.0, 300.0, 38.0, "Do not save"),
    P::Note(246.0, 1118.0),
    P::Text(303.0, 1130.0, "When a project is saved as a new file, it can be written in a way that keeps"),
    P::Text(303.0, 1152.0, "it working well across older and newer versions of the app."),
    P::Text(304.0, 1174.0, "Saving this way stops the canvas from opening read-only in newer versions,"),
    P::Text(303.0, 1196.0, "but the file gets bigger and takes longer to save."),
];
pub(super) const FILE_HEIGHT: f32 = 1268.0;

/// Color conversion.
pub(super) const COLOUR_CONVERSION: &[P] = &[
    P::Group(228.0, 71.0, 947.0, 344.0, "Color conversion"),
    P::Label(466.0, 123.0, "RGB profile:"),
    P::Drop(483.0, 105.0, 300.0, 38.0, "sRGB IEC61966-2.1"),
    P::Label(466.0, 168.0, "CMYK profile:"),
    P::Drop(483.0, 150.0, 300.0, 38.0, "Coated print profile"),
    P::Label(466.0, 213.0, "Rendering intent:"),
    P::Drop(483.0, 195.0, 300.0, 38.0, "Perceptual"),
    P::Label(466.0, 258.0, "Library:"),
    P::Drop(483.0, 240.0, 300.0, 38.0, "ICC library"),
    P::Label(466.0, 303.0, "Profile kept when saving:"),
    P::Drop(483.0, 285.0, 300.0, 38.0, "RGB profile above"),
];
pub(super) const COLOUR_CONVERSION_HEIGHT: f32 = 356.0;

/// Story editor.
pub(super) const STORY: &[P] = &[
    P::Group(228.0, 71.0, 947.0, 262.0, "New text"),
    P::Label(504.0, 110.0, "Where new text goes:"),
    P::Drop(521.0, 90.0, 375.0, 38.0, "Add to the current layer"),
    P::Label(504.0, 155.0, "New text style:"),
    P::Drop(521.0, 135.0, 375.0, 38.0, "Copy the current text"),
    P::Note(246.0, 191.0),
    P::Text(303.0, 203.0, "Also used for new text on the canvas typed in the story editor."),
    P::Group(228.0, 289.0, 947.0, 412.0, "Line breaks and spacing"),
    P::Label(504.0, 327.0, "Line break marks:"),
    P::Drop(521.0, 308.0, 375.0, 37.0, "Show marks"),
    P::Label(504.0, 372.0, "Paragraph breaks:"),
    P::Drop(521.0, 353.0, 375.0, 37.0, "Double line spacing"),
    P::Group(228.0, 439.0, 947.0, 592.0, "View"),
    P::Label(466.0, 470.0, "Direction:"),
    P::Radio(494.5, 469.5, true, "Horizontal"),
    P::Radio(644.5, 469.5, false, "Vertical"),
    P::Label(466.0, 515.0, "Body font:"),
    P::Drop(483.0, 495.0, 270.0, 38.0, "Sans Regular"),
    P::Field(768.0, 495.0, 68.0, 38.0, "12.00"),
    P::Text(851.0, 513.0, ">"),
    P::Text(874.0, 513.5, "pt"),
    P::Label(466.0, 560.0, "Ruby font:"),
    P::Drop(483.0, 540.0, 270.0, 38.0, "Sans Regular"),
    P::Field(768.0, 540.0, 68.0, 38.0, "8.00"),
    P::Text(851.0, 558.0, ">"),
    P::Text(874.0, 558.5, "pt"),
];
pub(super) const STORY_HEIGHT: f32 = 604.0;

/// 3D (scrolls 212 px).
pub(super) const THREE_D: &[P] = &[
    P::Group(228.0, 71.0, 947.0, 187.0, "Model settings"),
    P::Label(556.0, 109.0, "Default 3D figure:"),
    P::Drop(573.0, 90.0, 270.0, 38.0, "3D figure v2 (male)"),
    P::Label(556.0, 154.0, "Hand model for poses:"),
    P::Drop(573.0, 135.0, 270.0, 38.0, "Left hand"),
    P::Group(228.0, 214.0, 947.0, 382.0, "Rendering"),
    P::Text(258.0, 266.5, "Semi-transparency threshold:"),
    P::Field(633.0, 248.0, 60.0, 38.0, "90"),
    P::Text(716.0, 266.0, ">"),
    P::Check(258.0, 304.5, true, "Use multisampling"),
    P::Note(284.0, 326.0),
    P::Text(342.0, 349.0, "These changes take effect the next time the app is started"),
    P::Group(228.0, 409.0, 947.0, 525.0, "New 3D layer"),
    P::Label(556.0, 447.0, "Shadow style:"),
    P::Drop(573.0, 428.0, 270.0, 38.0, "Only on the ground"),
    P::Label(556.0, 492.0, "Directional light:"),
    P::Drop(573.0, 473.0, 270.0, 38.0, "Directional light follows the camera"),
    P::Group(228.0, 559.0, 947.0, 637.0, "3D file import"),
    P::Label(557.0, 596.5, "Texture import:"),
    P::Drop(573.0, 578.0, 270.0, 38.0, "Ask about settings each time"),
    P::Group(228.0, 671.0, 947.0, 817.0, "OBJ file import"),
    P::Label(556.0, 724.0, "Up axis:"),
    P::Drop(573.0, 705.0, 270.0, 38.0, "Y-axis"),
    P::Label(556.0, 769.0, "Origin:"),
    P::Drop(573.0, 750.0, 270.0, 38.0, "Keep as is"),
    P::Group(228.0, 851.0, 947.0, 929.0, "FBX file import"),
    P::Label(556.0, 889.0, "Import settings:"),
    P::Drop(573.0, 870.0, 270.0, 38.0, "Standard"),
];
pub(super) const THREE_D_HEIGHT: f32 = 953.0;

/// Smartphone connection.
pub(super) const PHONE: &[P] = &[
    P::Group(228.0, 71.0, 947.0, 232.0, "This device"),
    P::Label(391.0, 124.0, "Port:"),
    P::Field(423.0, 105.0, 98.0, 38.0, "32035"),
    P::Text(543.0, 123.0, ">"),
    P::Note(246.0, 161.0),
    P::Text(303.0, 179.0, "After changing the port, choose the menu's connect-to-phone item again."),
];
pub(super) const PHONE_HEIGHT: f32 = 244.0;
