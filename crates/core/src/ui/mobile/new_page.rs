//! New as a phone page (measured on the illustration's, and on Canvas Properties'): the project kinds,
//! Record timelapse, the unit, the file name, the preset with its buttons, then the canvas's settings
//! on a darker panel in one column, the canvas's picture between them. Its comic and its animation
//! forms the same way (GUESS: not seen on a phone; the lines of the tablet's forms in its order, the
//! left column's before the right one's), and Add to presets.

use super::super::animation::{self, AnimAction};
use super::super::build::text_width;
use super::super::dialog::{self, Dialog, NewCanvas};
use super::super::draw::{Align, R};
use super::super::hits::{Action, ChoiceId, FieldId, Hit, ToggleId};
use super::super::icons::Icon;
use super::super::new_presets::{self, AddPreset};
use super::super::story::{self, NewComic, StoryAction};
use super::super::{Ui, export_presets, folio};
use super::form::{Form, GAP, RIM, ROW, STACKED, TICK, TIGHT, WORDS};
use super::px;
use crate::editor::Editor;
use crate::editor::animating::AnimationWork;
use crate::story::{Binding, Side};

/// The project kinds on a phone (measured: five, the fanzine's not among them): their pictures, their
/// names in the strip's list and their places among [`dialog::NEW_KINDS`].
pub const KINDS: [(Icon, &str, u8); 5] = [
    (Icon::New, "Illustration", 0),
    (Icon::FramePanels, "Webtoon", 1),
    (Icon::FrameDivide, "Comic", COMIC),
    (Icon::LauncherSettings, "Show all comic settings", 4),
    (Icon::KindAnimation, "Animation", ANIMATION),
];
const COMIC: u8 = 2;
const ANIMATION: u8 = 5;
/// The strip (measured: 563 x 128 px, the list's mark in its last 36 px, 19 px before its right) and a
/// kind's picture (ink 92 px tall).
const STRIP: (f32, f32) = (px(563.0), px(128.0));
const STRIP_MARK: (f32, f32) = (px(36.0), px(19.0));
pub const KIND_PICTURE: f32 = px(90.0);
/// Record timelapse's list (463 x 51 px) and the unit's (129 px wide).
const TIMELAPSE: (f32, f32) = (px(463.0), px(51.0));
const UNIT: f32 = px(129.0);
/// The panel (measured): its rows 40 px in, its headings 26 px before them and their lines to 13 px past
/// them; from its top to the first heading's line 27 px, and from a heading's line to the first row.
const PANEL_IN: f32 = px(40.0);
const HEADING_OUT: (f32, f32) = (px(26.0), px(13.0));
const HEADING_DOWN: f32 = px(27.0);
/// The gap before another heading: before one with a check box 52 px, before a plain one's line 66 px.
const CHECKED_SECTION: f32 = px(52.0);
const SECTION: f32 = px(66.0);
/// The gap between the panel's rows (13 px), before the paper's and its sizes' list (16 px), and either
/// side of the canvas's picture (23 px; the picture 366 px tall in a frame of 3 px).
const ROWS: f32 = px(13.0);
const APART: f32 = px(16.0);
const PICTURE_GAP: f32 = px(23.0);
const PICTURE: (f32, f32) = (px(366.0), px(3.0));
/// The panel's boxes from 450 of its rows' 920 px; Width's and Height's end 91 px before the right, their
/// ">" 46.5 px before it.
const COLUMN: f32 = 450.0 / 920.0;
const SIZE: (f32, f32) = (px(91.0), px(46.5));
/// The swap button: 51 x 103 px, 8 px in from the rows' left and 13 px under Width's top.
const SWAP: [f32; 4] = [px(8.0), px(13.0), px(51.0), px(103.0)];
/// A button with a picture beside a box: 64 px square after 9 px.
const BUTTON: f32 = px(64.0);
const BUTTON_PICTURES: [f32; 2] = [px(40.0), px(43.0)];
/// The panel's foot under its last note.
const PANEL_END: f32 = px(106.0);
/// A comic page's blue lines: round the bleed, and round the trim and the inner border.
const TRIM_LINES: [u32; 2] = [0x4040FF, 0x8080FF];

/// How many of New's presets stand before the added ones in the dialog shown.
pub(super) fn listed_presets(ui: &Ui) -> usize {
    match &ui.dialog {
        Some(Dialog::NewCanvas(n)) => n.listed_stock(),
        _ => usize::MAX,
    }
}

/// The kind the dialog shows, if it is one of New's forms.
pub fn shown_kind(d: &Dialog) -> Option<u8> {
    match d {
        Dialog::NewCanvas(n) if n.properties => None,
        Dialog::NewCanvas(n) => Some(if n.animation.is_some() { ANIMATION } else { 0 }),
        Dialog::Story(s) => matches!(&**s, story::StoryDialog::New(n) if n.project.is_none()).then_some(COMIC),
        _ => None,
    }
}

/// What choosing kind `to` does while New shows kind `from` (none: shown already, or not built).
fn kind_action(from: u8, to: u8) -> Option<Action> {
    match (from, to) {
        _ if from == to => None,
        (_, COMIC) => Some(Action::Story(StoryAction::Kind(COMIC))),
        (COMIC, 0 | ANIMATION) => Some(Action::Story(StoryAction::Kind(to))),
        (_, 0 | ANIMATION) => Some(Action::Anim(AnimAction::NewKind(to))),
        _ => None,
    }
}

impl Ui {
    /// The strip's list: the kinds' names, the one shown chosen.
    pub(crate) fn new_kinds(&self) -> (Vec<String>, Option<usize>) {
        let shown = self.dialog.as_ref().and_then(shown_kind);
        (KINDS.iter().map(|k| k.1.to_owned()).collect(), KINDS.iter().position(|k| Some(k.2) == shown))
    }

    /// Kind `i` of the strip's list chosen: its form, or the notice that it isn't built.
    pub(crate) fn choose_new_kind(&mut self, e: &mut Editor, i: usize) {
        let Some(from) = self.dialog.as_ref().and_then(shown_kind) else { return };
        let Some(to) = KINDS.get(i).map(|k| k.2) else { return };
        match kind_action(from, to) {
            Some(Action::Story(StoryAction::Kind(k))) => self.comic_kind(k),
            Some(Action::Anim(a)) => self.anim_act(e, a),
            _ if from != to => self.tell_over(super::super::NOT_YET.to_owned()),
            _ => {}
        }
    }
}

// ---- the rows over the panel ----

/// The project kinds' strip, `shown` chosen.
fn kinds_row(f: &mut Form<'_>, shown: u8) {
    let (w, h) = STRIP;
    let w = f.beside("Project:", w);
    let r = f.place(h);
    let mid = r.y + r.h / 2.0;
    let strip = R::new(r.right() - w, r.y, w, r.h);
    f.label(mid, strip.x - TIGHT, "Project:", true);
    let list = f.st.list.filter(|l| l.0 == ChoiceId::NewKinds);
    f.boxed(strip, true, list.is_some());
    // (the mark opens the kinds' list, under the whole strip)
    f.out.hit(strip, Hit::Choice(ChoiceId::NewKinds));
    let (room, right) = STRIP_MARK;
    let cell = (w - room) / KINDS.len() as f32;
    let picture = KIND_PICTURE * (w / STRIP.0).min(1.0);
    for (k, (icon, _, place)) in KINDS.iter().enumerate() {
        let b = R::new(strip.x + cell * k as f32, strip.y, cell, strip.h);
        let chosen = *place == shown;
        if chosen {
            f.out.rect(R::new(b.x + RIM, b.y + RIM, b.w - RIM, b.h - 2.0 * RIM), f.lk.chosen);
        }
        let action = kind_action(shown, *place);
        let ink = if chosen || action.is_some() { f.th.icon } else { f.lk.greyed_mark };
        f.out.icon(b, *icon, picture, ink);
        f.out.hit(b, action.map_or(Hit::Block, Hit::Act));
    }
    if list.is_some_and(|l| l.1) {
        f.out.rect(R::new(strip.right() - room, strip.y + RIM, room - RIM, strip.h - 2.0 * RIM), f.lk.open);
    }
    f.mark(strip.right() - right, mid);
}

/// Record timelapse, showing choice `at` (`live`: its list opens).
fn timelapse_row(f: &mut Form<'_>, at: usize, live: bool) {
    let words = "Record timelapse:";
    let (w, h) = TIMELAPSE;
    let w = f.beside(words, w);
    let r = f.place(h);
    let b = R::new(r.right() - w, r.y, w, r.h);
    f.label(r.y + r.h / 2.0, b.x - TIGHT, words, true);
    let shown = dialog::NEW_TIMELAPSE.get(at).copied().unwrap_or("Off");
    f.list_at(b, shown, live.then_some(ChoiceId::NewTimelapse));
}

/// The file's name, all the row's width under its words.
fn name_rows(f: &mut Form<'_>, name: &str) {
    f.caption("File name:");
    let r = f.place(ROW);
    f.field_at(r, name, Some(FieldId::DialogName));
}

/// The preset's list and its buttons: added to, deleted (none: greyed).
fn preset_rows(f: &mut Form<'_>, shown: &str, list: Option<ChoiceId>, add: Option<Hit>, delete: Option<Hit>) {
    f.caption("Preset:");
    let r = f.place(ROW);
    let step = BUTTON + TIGHT;
    f.list_at(R::new(r.x, r.y, (r.w - 2.0 * step).max(1.0), r.h), shown, list);
    f.picture_button(R::new(r.right() - step - BUTTON, r.y, BUTTON, r.h), Icon::Save, BUTTON_PICTURES[0], add);
    f.picture_button(R::new(r.right() - BUTTON, r.y, BUTTON, r.h), Icon::Delete, BUTTON_PICTURES[1], delete);
}

// ---- the panel's rows ----

/// The panel's boxes' left.
fn column(f: &Form<'_>) -> f32 {
    f.x0 + (f.x1 - f.x0) * COLUMN
}

/// A heading on the panel with its line; `tick`: its check box and what a press on it does.
fn section(f: &mut Form<'_>, text: &str, tick: Option<(bool, Option<Hit>)>) {
    let (left, right) = HEADING_OUT;
    let (x, end) = (f.x0 - left, f.x1 + right);
    let (y, from) = match tick {
        Some((on, hit)) => {
            let r = f.place(TICK);
            f.check_at(R::new(x, r.y, TICK, TICK), end, on, text, hit);
            f.lead = ROWS;
            (r.y + r.h / 2.0, x + TICK + px(5.0))
        }
        None => {
            let y = f.y + f.lead;
            let ink = f.th.text;
            f.words(R::new(x, y - ROW / 2.0, end - x, ROW), text, ink, Align::Left);
            (f.y, f.lead) = (y, HEADING_DOWN);
            (y, x)
        }
    };
    let from = from + text_width(text, WORDS) + px(27.0);
    f.out.rect(R::new(from, y, (end - from).max(0.0), RIM), f.th.separator);
}

/// A label and a number's box in the panel's column, with its ">" where `more`.
fn number(f: &mut Form<'_>, label_in: f32, text: &str, shown: &str, id: Option<FieldId>, more: bool) {
    let r = f.place(ROW);
    let (x, mid) = (column(f), r.y + r.h / 2.0);
    let (end, mark) = SIZE;
    f.x0 += label_in;
    f.label(mid, x - TIGHT, text, id.is_some());
    f.x0 -= label_in;
    f.field_at(R::new(x, r.y, (r.right() - end - x).max(1.0), r.h), shown, id);
    if more {
        f.more_at(r.right() - mark, mid, id);
    }
    f.lead = ROWS;
}

/// A label, a number's box and its list's button.
fn number_listed(f: &mut Form<'_>, text: &str, shown: &str, id: FieldId, list: ChoiceId) {
    let r = f.place(ROW);
    let x = column(f);
    f.label(r.y + r.h / 2.0, x - TIGHT, text, true);
    f.field_at(R::new(x, r.y, (r.right() - BUTTON - px(13.0) - x).max(1.0), r.h), shown, Some(id));
    f.list_at(R::new(r.right() - BUTTON, r.y, BUTTON, r.h), "", Some(list));
    f.lead = ROWS;
}

/// A label and a list in the panel's column.
fn listed(f: &mut Form<'_>, text: &str, shown: &str, id: Option<ChoiceId>) {
    let r = f.place(ROW);
    let x = column(f);
    f.label(r.y + r.h / 2.0, x - TIGHT, text, id.is_some());
    f.list_at(R::new(x, r.y, r.right() - x, r.h), shown, id);
    f.lead = ROWS;
}

/// The basic expression colour's list: its picture and its words side by side.
fn expression_row(f: &mut Form<'_>, expression: usize, id: ChoiceId) {
    let r = f.place(ROW);
    let x = column(f);
    let mid = r.y + r.h / 2.0;
    f.label(mid, x - TIGHT, "Basic expression color:", true);
    let b = R::new(x, r.y, px(335.0).min(r.right() - x), r.h);
    f.list_box(b, Some(id));
    let name = craftstudiopaint_engine::fills::Expression::NAMES.get(expression).copied().unwrap_or("Color");
    // (measured: the picture's ink 37 px, 12 px before the words, both centred before the mark)
    let (picture, apart) = (px(37.0), px(12.0));
    let wide = picture + apart + text_width(name, WORDS);
    let left = b.x + (b.w - px(36.0) - wide) / 2.0;
    dialog::expression_picture(f.out, left + picture / 2.0, mid, expression, f.th);
    let ink = f.th.text;
    f.words(
        R::new(left + picture + apart, b.y, (b.right() - left - picture - apart).max(1.0), b.h),
        name,
        ink,
        Align::Left,
    );
    f.mark(b.right() - px(24.0), mid);
    f.lead = ROWS;
}

/// The swap button beside Width and Height, Width's row's top at `top`.
fn swap(f: &mut Form<'_>, top: f32, hit: Option<Hit>) {
    let [x, y, w, h] = SWAP;
    let b = R::new(f.x0 + x, top + y, w, h);
    f.picture_button(b, Icon::Swap, px(44.0), hit);
}

/// Where a picture of a `w` x `h` canvas stands, in its frame, and how large a pixel of it is.
fn picture(f: &mut Form<'_>, w: f32, h: f32, fill: u32) -> (R, f32) {
    let (tall, frame) = PICTURE;
    f.lead = PICTURE_GAP;
    let r = f.place(tall);
    f.lead = PICTURE_GAP;
    let room = r.inset(frame);
    let k = (room.w / w.max(1.0)).min(room.h / h.max(1.0));
    let shape = room.centred(w * k, h * k);
    f.out.rect(shape.inset(-frame), f.lk.frame);
    f.out.rect(shape, fill);
    (shape, k)
}

// ---- New for an illustration, and Canvas Properties ----

pub(super) fn illustration(f: &mut Form<'_>, n: &NewCanvas) {
    let props = n.properties;
    if !props {
        kinds_row(f, 0);
    }
    timelapse_row(f, n.timelapse, true);
    let unit = dialog::NEW_UNITS.get(n.unit).map_or("px", |u| u.0);
    f.list_row("Unit:", UNIT, unit, Some(ChoiceId::NewUnit), true);
    if props {
        f.lead = STACKED;
    } else {
        name_rows(f, &n.name);
        let preset = n.preset().and_then(|i| n.preset_names().into_iter().nth(i));
        let delete = n.shown_user().map(|_| Hit::Toggle(ToggleId::NewPreset(new_presets::DELETE)));
        let add = Some(Hit::Toggle(ToggleId::NewPreset(new_presets::ADD)));
        preset_rows(f, preset.as_deref().unwrap_or("Custom"), Some(ChoiceId::NewPreset), add, delete);
    }
    f.begin_group(PANEL_IN);
    f.lead = HEADING_DOWN;
    section(f, "Canvas", None);
    let top = f.y + f.lead;
    number(f, px(64.0), "Width:", &n.shown(0), Some(FieldId::DialogWidth), true);
    number(f, px(64.0), "Height:", &n.shown(1), Some(FieldId::DialogHeight), true);
    swap(f, top, Some(Hit::Act(Action::DialogSwap)));
    f.lead = APART;
    let r = f.place(ROW);
    f.list_at(r, dialog::SIZES.get(n.size).map_or("Custom", |s| s.0), Some(ChoiceId::DialogSize));
    let fill = if n.paper { n.paper_colour } else { f.th.surround };
    picture(f, n.width as f32, n.height as f32, fill);
    number_listed(f, "Resolution:", &n.dpi.to_string(), FieldId::DialogDpi, ChoiceId::DialogDpi);
    expression_row(f, n.expression, ChoiceId::NewExpression);
    f.lead = APART;
    let r = f.place(ROW);
    let x = column(f);
    let tick = R::new(r.x, r.y + (r.h - TICK) / 2.0, TICK, TICK);
    f.check_at(tick, x - TIGHT, n.paper, "Paper color", Some(Hit::Toggle(ToggleId::DialogPaper)));
    f.well_at(R::new(x, r.y, r.right() - x, r.h), px(11.0), n.paper_colour, Some(Hit::Act(Action::NewPaperColour)));
    let not_yet = Some(Hit::Act(Action::NotYet));
    f.y = tick.bottom();
    if !props {
        f.lead = GAP;
        f.check_row(0.0, false, "Template", not_yet);
    }
    f.lead = CHECKED_SECTION;
    section(f, "Color profile", Some((true, not_yet)));
    let profile = dialog::WORKING_PROFILES.first().copied().unwrap_or_default();
    listed(f, "Working profile:", profile, Some(ChoiceId::WorkingProfile));
    let r = f.place(ROW);
    let x = column(f);
    f.label(r.y + r.h / 2.0, x - TIGHT, "Embedded profile:", true);
    let ink = f.th.text;
    f.words(R::new(x, r.y, px(381.0).min(r.right() - x), r.h), "sRGB IEC61966-2.1", ink, Align::Centre);
    f.lead = px(51.0);
    f.text_row("About color profiles", not_yet);
    if props {
        f.end_group(PANEL_IN, PANEL_END);
        return;
    }
    f.lead = px(50.0);
    let a = n.illustrated;
    let tick = Some(Hit::Toggle(ToggleId::Anim(animation::T_ILLUSTRATED)));
    section(f, "Create animated illustration", Some((a.on, tick)));
    if a.on {
        let list = |k: u8| ChoiceId::Anim(k);
        let cels = FieldId::Anim(animation::F_CELS);
        number_listed(f, "Number of cels:", &a.cels.to_string(), cels, list(animation::NEW_CELS));
        let r = f.place(ROW);
        let (x, mid) = (column(f), r.y + r.h / 2.0);
        f.label(mid, x - TIGHT, "Playback time:", true);
        let ink = f.th.text;
        f.words(R::new(x, r.y, r.right() - x, r.h), &format!("{:.1} seconds", a.seconds()), ink, Align::Left);
        f.lead = ROWS;
        listed(f, "Frame rate:", &format!("{} fps", a.fps), Some(list(animation::NEW_FPS)));
    } else {
        f.x0 -= HEADING_OUT.0;
        f.lead = TIGHT;
        f.note(&dialog::NEW_ANIMATION_NOTE);
        f.x0 += HEADING_OUT.0;
    }
    f.end_group(PANEL_IN, PANEL_END);
}

/// Add to presets (measured): the name over its box, the canvas's settings' checks 51 px in under their
/// words, the other two; an `animation`'s are all of one kind.
pub(super) fn add_preset(f: &mut Form<'_>, add: &AddPreset, animation: bool) {
    f.caption("Preset name:");
    let r = f.place(ROW);
    f.field_at(r, &add.name, Some(FieldId::DialogName));
    f.heading("Items to be included in preset");
    f.lead = px(23.0);
    if !animation {
        f.text_row("Canvas setting", None);
    }
    for (k, name) in new_presets::item_names(animation).iter().enumerate() {
        let inset = if k < new_presets::PROFILE && !animation { px(51.0) } else { 0.0 };
        let on = add.items.get(k).copied().unwrap_or(false);
        f.check_row(inset, on, name, Some(Hit::Toggle(ToggleId::NewPreset(new_presets::TICK + k as u8))));
    }
}

/// The export settings' Add to presets, the same way: its name, whether it is taken, the parts it holds.
pub(super) fn add_export_preset(
    f: &mut Form<'_>,
    name: &str,
    groups: &[bool],
    asked: bool,
    items: &[(usize, &'static str, bool)],
) {
    f.caption("Preset name:");
    let r = f.place(ROW);
    f.field_at(r, name, Some(FieldId::DialogName));
    if asked {
        f.lead = TIGHT;
        f.text_row("That name is taken: OK again to replace it.", None);
    }
    f.heading("Items to be included in preset");
    for (g, words, live) in items {
        let on = *live && groups.get(*g).copied().unwrap_or(false);
        let hit = live.then_some(Hit::Toggle(ToggleId::Export(export_presets::TICK + *g as u8)));
        f.check_row(0.0, on, words, hit);
    }
}

// ---- New for a comic, and Change project settings ----

fn list(id: u8) -> Option<ChoiceId> {
    Some(ChoiceId::AdjustList(id))
}

pub(super) fn comic(f: &mut Form<'_>, n: &NewComic) {
    let project = n.project.is_some();
    if !project {
        kinds_row(f, COMIC);
    }
    timelapse_row(f, 0, false);
    f.value_row("Unit:", "mm");
    if !project {
        name_rows(f, &n.name);
        f.caption("Save to:");
        let r = f.place(ROW);
        f.field_at(R::new(r.x, r.y, (r.w - BUTTON - TIGHT).max(1.0), r.h), &n.save_to(), None);
        let pick = Some(Hit::Act(Action::Story(StoryAction::SaveTo)));
        f.picture_button(R::new(r.right() - BUTTON, r.y, BUTTON, r.h), Icon::Open, BUTTON_PICTURES[1], pick);
        preset_rows(f, "Custom", None, None, None);
    }
    let story = |a: StoryAction| Some(Hit::Act(Action::Story(a)));
    f.begin_group(PANEL_IN);
    f.lead = HEADING_DOWN;
    section(f, "Comic Settings", None);
    f.lead = px(13.0);
    f.text_row("Trim size", None);
    f.lead = ROWS;
    let top = f.y + f.lead;
    number(f, px(64.0), "Width:", &format!("{:.2}", n.trim.0), Some(FieldId::DialogWidth), false);
    number(f, px(64.0), "Height:", &format!("{:.2}", n.trim.1), Some(FieldId::DialogHeight), false);
    swap(f, top, None);
    f.lead = APART;
    let r = f.place(ROW);
    f.list_at(r, n.size_name(), list(story::SIZE_LIST));
    // the page: its canvas, the bleed, the trim and the inner border
    let s = n.setup();
    let (pic, k) = picture(f, s.canvas.0 as f32, s.canvas.1 as f32, 0xFFFFFF);
    let inside = |w: f64, h: f64| pic.centred(w as f32 * k, h as f32 * k);
    let [outer, inner] = TRIM_LINES;
    for (r, line) in [
        (inside(s.trim.0 + 2.0 * s.bleed, s.trim.1 + 2.0 * s.bleed), outer),
        (inside(s.trim.0, s.trim.1), inner),
        (inside(s.inner.0, s.inner.1), inner),
    ] {
        f.out.outline(r, line, RIM, 0.0);
    }
    let bleed = story::BLEEDS.get(n.bleed).copied().unwrap_or(5.0);
    listed(f, "Bleed width:", &format!("{bleed} mm"), list(story::BLEED_LIST));
    listed(f, "Resolution:", &format!("{} dpi", n.dpi), list(story::DPI_LIST));
    expression_row(f, n.expression, ChoiceId::AdjustList(story::EXPRESSION_LIST));
    number(f, 0.0, "Default frequency:", "60.0", None, false);
    f.lead = GAP;
    f.check_row(0.0, false, "Template", None);
    f.check_row(0.0, false, "Align crop marks", None);
    f.lead = CHECKED_SECTION;
    section(f, "Color profile", Some((true, None)));
    listed(f, "Working profile:", dialog::WORKING_PROFILES.first().copied().unwrap_or_default(), None);
    f.lead = SECTION;
    section(f, "Setting for fanzine", None);
    f.check_row(0.0, false, "Check whether to export fanzine printing data", None);
    if project {
        f.lead = SECTION;
        section(f, "Multiple pages", None);
    } else {
        f.lead = CHECKED_SECTION;
        section(f, "Multiple pages", Some((true, None)));
    }
    number_listed(f, "Number of pages:", &n.pages.to_string(), FieldId::DialogAmount, pages_list());
    f.lead = GAP;
    let spreads = if project { None } else { story(StoryAction::Spreads) };
    f.check_row(0.0, n.spreads, "Combine into two-page spreads", spreads);
    f.text_row("Binding point:", None);
    f.lead = TIGHT;
    f.radio_row(n.binding == Binding::Left, "Left binding", story(StoryAction::Bind(false)));
    f.radio_row(n.binding == Binding::Right, "Right binding", story(StoryAction::Bind(true)));
    f.text_row("Start page:", None);
    f.lead = TIGHT;
    // (not available with a cover: it stands alone on its own side)
    let start = |right: bool| if n.cover { None } else { story(StoryAction::StartRight(right)) };
    f.radio_row(n.start == Side::Left, "From left", start(false));
    f.radio_row(n.start == Side::Right, "From right", start(true));
    // the tablet's right column (below the cover not built: greyed)
    f.lead = CHECKED_SECTION;
    section(f, "Cover page", Some((n.cover, story(StoryAction::CoverPage))));
    f.lead = SECTION;
    section(f, "Story Information", None);
    number(f, 0.0, "Story name:", "", None, false);
    listed(f, "Place:", "Bottom left", None);
    f.lead = GAP;
    f.check_row(0.0, false, "Number of stories", None);
    f.lead = ROWS;
    number(f, 0.0, "Subtitle:", "", None, false);
    number(f, 0.0, "Author:", "", None, false);
    listed(f, "Place:", "Bottom", None);
    number_rows(f, n, folio::phone::number_rows(n));
    f.lead = SECTION;
    section(f, "Folio", None);
    number_rows(f, n, folio::phone::folio_rows(n));
    f.end_group(PANEL_IN, px(40.0));
}

/// The page numbers' rows.
fn number_rows(f: &mut Form<'_>, n: &NewComic, rows: Vec<folio::phone::Row>) {
    use folio::phone::Row;
    for row in rows {
        match row {
            Row::Number(words, k, live) => {
                let shown = folio::field_text(n, k).unwrap_or_default();
                number(f, 0.0, words, &shown, Row::field(k, live), false);
            }
            Row::List(words, shown, k, live) => listed(f, words, &shown, Row::list(k, live)),
            Row::Tick(words, on, k) => {
                f.lead = GAP;
                f.check_row(0.0, on, words, Some(Row::tick(k)));
                f.lead = ROWS;
            }
        }
    }
}

fn pages_list() -> ChoiceId {
    ChoiceId::AdjustList(story::PAGES_LIST)
}

// ---- New for an animation work ----

pub(super) fn animation(f: &mut Form<'_>, n: &NewCanvas, w: &AnimationWork) {
    let shown = |k: u8| animation::work_field(w, k).unwrap_or_default();
    let field = |k: u8| Some(FieldId::Anim(k));
    kinds_row(f, ANIMATION);
    timelapse_row(f, n.timelapse, true);
    f.value_row("Unit:", "px");
    if w.auto_file {
        f.caption("File name:");
        let r = f.place(ROW);
        f.field_at(r, &n.file_name(), None);
    } else {
        name_rows(f, &n.name);
    }
    let preset = n.work_presets().into_iter().nth(n.shown_work()).unwrap_or_default();
    let add = Some(Hit::Toggle(ToggleId::NewPreset(new_presets::ADD)));
    let delete = n.shown_user().map(|_| Hit::Toggle(ToggleId::NewPreset(new_presets::DELETE)));
    preset_rows(f, &preset, Some(ChoiceId::NewPreset), add, delete);
    f.begin_group(PANEL_IN);
    f.lead = HEADING_DOWN;
    section(f, "Size of output frame", None);
    number(f, 0.0, "Width:", &shown(animation::F_OUT_W), field(animation::F_OUT_W), true);
    number(f, 0.0, "Height:", &shown(animation::F_OUT_H), field(animation::F_OUT_H), true);
    number(f, 0.0, "Resolution:", &shown(animation::F_DPI), field(animation::F_DPI), false);
    // the canvas white, the output frame's line in it blue
    let (cw, ch) = w.canvas();
    let (pic, k) = picture(f, cw as f32, ch as f32, 0xFFFFFF);
    let [top, _, left, _] = w.blank;
    let frame = R::new(pic.x + left as f32 * k, pic.y + top as f32 * k, w.width as f32 * k, w.height as f32 * k);
    f.out.outline(frame, 0x0000FF, RIM, 0.0);
    f.lead = px(40.0);
    section(f, "Animation frame settings", Some((true, None)));
    f.lead = GAP;
    f.check_row(0.0, false, "Title-safe area", None);
    f.check_row(0.0, false, "Overflow frame", None);
    f.lead = SECTION;
    section(f, "Blank space", None);
    for (k, name) in ["Top:", "Bottom:", "Left:", "Right:"].into_iter().enumerate() {
        let id = animation::F_BLANK + k as u8;
        number(f, 0.0, name, &shown(id), field(id), true);
    }
    f.lead = SECTION;
    section(f, "Story Information", None);
    number(f, 0.0, "Story name:", "", None, false);
    listed(f, "Place:", "Bottom left", None);
    f.lead = GAP;
    f.check_row(0.0, true, "Number of stories", None);
    f.lead = ROWS;
    number(f, 0.0, "Number:", "1", None, false);
    f.lead = GAP;
    let check = |k: u8| Some(Hit::Toggle(ToggleId::Anim(k)));
    f.check_row(0.0, w.auto_file, "Set file name automatically", check(animation::T_AUTO_FILE));
    f.lead = ROWS;
    listed(f, "File name:", "C- + Scenes + Shots", None);
    f.lead = GAP;
    f.check_row(0.0, false, "Manage files using folders", None);
    f.lead = SECTION;
    section(f, "Timeline", None);
    f.lead = ROWS;
    f.caption("Timeline name:");
    let r = f.place(ROW);
    f.field_at(r, &shown(animation::F_NAME), field(animation::F_NAME).filter(|_| !w.auto_name));
    f.lead = ROWS;
    let rates = ChoiceId::Anim(animation::NEW_FPS);
    number_listed(f, "Frame rate:", &shown(animation::F_FPS), FieldId::Anim(animation::F_FPS), rates);
    number(f, 0.0, "Playback time:", &shown(animation::F_FRAMES), field(animation::F_FRAMES), true);
    // (measured in New timeline: its list under it at the right, 9 px down)
    f.lead = TIGHT;
    listed(f, "", "Frame number (from 1)", None);
    number(f, 0.0, "Scene number:", &shown(animation::F_SCENE), field(animation::F_SCENE), true);
    number(f, 0.0, "Shot number:", &shown(animation::F_SHOT), field(animation::F_SHOT), true);
    number(f, 0.0, "Division line:", &shown(animation::F_DIVISION), field(animation::F_DIVISION), true);
    f.lead = GAP;
    f.check_row(0.0, w.auto_name, "Set timeline name automatically", check(animation::T_AUTO_NAME));
    f.lead = ROWS;
    listed(f, "Timeline name:", "C- + Scenes + Shots", None);
    listed(f, "Image interpolation:", "Smooth edges (bilinear)", None);
    f.lead = SECTION;
    section(f, "Template", None);
    f.check_row(0.0, false, "Shot template", None);
    f.check_row(0.0, false, "Cel template", None);
    f.end_group(PANEL_IN, px(40.0));
}
