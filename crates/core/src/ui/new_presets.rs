//! New's own presets: Add to presets (a name and the items the preset holds), the presets added
//! listed after the ones the app comes with, and the delete button. Kept between launches, with
//! the items ticked when one was last added.
//!
//! Read from the tablet app's interface resource and library (5.2.1): the illustration's Add to
//! presets layout (a 410 x 205 client: the name's label and box, the "Items to be included in
//! preset" group with Canvas setting's four checks, Color profile and Animated illustration
//! settings, OK over Cancel); its first name ("Preset", numbered from 2 while taken); the ticks kept
//! from one OK to the next (Resolution alone at first); what OK checks: an empty name, a name the
//! app's own presets have, a name taken (asked whether to save over it, its Change name going back
//! to the name, Cancel back to the dialog); the delete button's question. GUESS: which of the
//! question's buttons gives which of its three outcomes (read: go on, back to the name, stay), and
//! that the names refused are the app's own (read: those marked in the list). Our own: the lines'
//! words, where the added presets stand in the list (after the app's), what a preset keeps of the
//! items ours doesn't have (no templates, sRGB only).
//!
//! An animation's presets are apart from the illustration's (read: each project kind lists its own,
//! and a name another kind's has is refused): its Add to presets has six items of its own, the output
//! frame and its blank space held whatever is ticked. GUESS: where its checks stand (one under another).

use craftstudiopaint_engine::animation::MAX_FPS;
use serde_json::{Value, json};

use super::dialog::{NEW_UNITS, NewCanvas, SIZES};
use super::draw::{Align, Out, R};
use super::hits::{Action, FieldId, Hit, ToggleId};
use super::layout::TEXT;
use super::theme::Theme;
use crate::editor::animating::{AnimatedIllustration, AnimationWork, MOST_CELS};

/// The items a preset can hold, in the dialog's order of its fields (read): resolution, paper
/// colour, template, basic expression colour, colour profile, the animated illustration's
/// settings. The size always.
pub const ITEMS: usize = 6;
pub const RESOLUTION: usize = 0;
pub const PAPER: usize = 1;
pub const TEMPLATE: usize = 2;
pub const EXPRESSION: usize = 3;
pub const PROFILE: usize = 4;
pub const ANIMATION: usize = 5;
pub const ITEM_NAMES: [&str; ITEMS] = [
    "Resolution",
    "Paper color",
    "Template",
    "Basic expression color",
    "Color profile",
    "Animated illustration settings",
];
/// The animation's items (read, in their order; the stories, the templates and the colour profile are
/// ticked without anything behind them, as the illustration's template is).
pub const WORK_FPS: usize = 2;
pub const WORK_NAMES: [&str; ITEMS] =
    ["Resolution", "Number of stories", "Frame rate", "Shot template", "Cel template", "Color profile"];

/// The items' names of an animation's Add to presets, or the illustration's.
pub fn item_names(animation: bool) -> [&'static str; ITEMS] {
    if animation { WORK_NAMES } else { ITEM_NAMES }
}
/// The ticks the first time (read: the kept setting starts with Resolution on, the rest off).
pub const FIRST_TICKS: [bool; ITEMS] = [true, false, false, false, false, false];

/// The presses (`ToggleId::NewPreset`): the preset row's Add to presets and delete buttons, an
/// item's check on the Add to presets dialog (this plus the item).
pub const ADD: u8 = 0;
pub const DELETE: u8 = 1;
pub const TICK: u8 = 10;

/// The Add to presets dialog's client area and its views (read, units, left top right bottom):
/// the name's label and box, the group, "Canvas setting", the items' checks with their words, OK
/// and Cancel.
pub const CLIENT: (f32, f32) = (410.0, 205.0);
pub const NAME_LABEL: [f32; 4] = [10.0, 10.0, 110.0, 35.0];
pub const NAME_BOX: [f32; 4] = [115.0, 10.0, 300.0, 35.0];
pub const GROUP: [f32; 4] = [10.0, 45.0, 310.0, 190.0];
pub const CANVAS_SETTING: [f32; 4] = [25.0, 70.0, 275.0, 86.0];
pub const ITEM_VIEWS: [[f32; 4]; ITEMS] = [
    [40.0, 90.0, 160.0, 106.0],
    [40.0, 110.0, 160.0, 126.0],
    [150.0, 90.0, 290.0, 106.0],
    [150.0, 110.0, 300.0, 126.0],
    [25.0, 140.0, 225.0, 156.0],
    [25.0, 160.0, 275.0, 176.0],
];
/// The animation's client area (read), its group and its checks' views (GUESS).
pub const WORK_CLIENT: (f32, f32) = (410.0, 225.0);
pub const WORK_GROUP: [f32; 4] = [10.0, 45.0, 310.0, 210.0];
pub const WORK_VIEWS: [[f32; 4]; ITEMS] = [
    [25.0, 74.0, 275.0, 90.0],
    [25.0, 96.0, 275.0, 112.0],
    [25.0, 118.0, 275.0, 134.0],
    [25.0, 140.0, 275.0, 156.0],
    [25.0, 162.0, 275.0, 178.0],
    [25.0, 184.0, 275.0, 200.0],
];
pub const OK: [f32; 4] = [320.0, 10.0, 400.0, 35.0];
pub const CANCEL: [f32; 4] = [320.0, 40.0, 400.0, 65.0];
/// Where the client area starts in the window and what the frame adds (units): the desktop's
/// dialogs' 3 across and 24 down, 6 and 27 in all (read on Blur border's); the tablet's its frame
/// across and its title bar down (measured on New's: 13 and 60 px).
const DESK_CLIENT_AT: (f32, f32) = (3.0, 24.0);
/// A group's rim from this far under its view's top, its name from this far in (measured on the
/// desktop's Preferences: 11 and 17 px at 150 %).
const GROUP_RIM_DOWN: f32 = 11.0 / 1.5;
const GROUP_NAME_IN: f32 = 17.0 / 1.5;

/// One preset added: its name, the items it holds and the dialog's values as they were.
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasPreset {
    pub name: String,
    pub items: [bool; ITEMS],
    /// The pixels at its resolution, the unit, the lengths in it (none in px) and the size list's
    /// choice.
    pub width: u32,
    pub height: u32,
    pub unit: usize,
    pub lengths: Option<[f64; 2]>,
    pub size: usize,
    pub dpi: u32,
    pub paper: bool,
    /// The paper's colour, `0xRRGGBB`, held with it.
    pub paper_colour: u32,
    pub expression: usize,
    /// The animated illustration's settings.
    pub illustrated: AnimatedIllustration,
}

impl CanvasPreset {
    /// The preset `name` holding `items` of the dialog's values `n`.
    pub fn of(name: String, items: [bool; ITEMS], n: &NewCanvas) -> CanvasPreset {
        CanvasPreset {
            name,
            items,
            width: n.width,
            height: n.height,
            unit: n.unit,
            lengths: n.lengths,
            size: n.size,
            dpi: n.dpi,
            paper: n.paper,
            paper_colour: n.paper_colour,
            expression: n.expression,
            illustrated: n.illustrated,
        }
    }

    fn held(&self, item: usize) -> bool {
        self.items.get(item).copied().unwrap_or(false)
    }

    /// Put in the dialog: its size in its unit (a named size's or a length's pixels at the
    /// resolution), and the items it holds; the rest left as they are.
    pub fn apply(&self, n: &mut NewCanvas) {
        if self.held(RESOLUTION) {
            n.dpi = self.dpi;
        }
        n.unit = self.unit.min(NEW_UNITS.len() - 1);
        n.size = self.size.min(SIZES.len() - 1);
        n.lengths = self.lengths.filter(|_| n.per_inch().is_some());
        (n.width, n.height) = (self.width, self.height);
        n.set_dpi(n.dpi);
        if self.held(PAPER) {
            n.paper = self.paper;
            n.paper_colour = self.paper_colour;
        }
        if self.held(EXPRESSION) {
            n.expression = self.expression.min(2);
        }
        if self.held(ANIMATION) {
            n.illustrated = self.illustrated;
        }
    }

    /// Whether the dialog's values are what choosing it would make them.
    pub fn agrees(&self, n: &NewCanvas) -> bool {
        let mut m = n.clone();
        self.apply(&mut m);
        let near = |a: Option<[f64; 2]>, b: Option<[f64; 2]>| match (a, b) {
            (Some(a), Some(b)) => a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.005),
            (a, b) => a.is_none() && b.is_none(),
        };
        (m.width, m.height, m.dpi, m.unit, m.size, m.paper, m.paper_colour, m.expression)
            == (n.width, n.height, n.dpi, n.unit, n.size, n.paper, n.paper_colour, n.expression)
            && near(m.lengths, n.lengths)
            && m.illustrated == n.illustrated
    }
}

/// One preset added for an animation: its name, the items it holds, the output frame with the blank
/// space round it (always held), its resolution and its frame rate.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkPreset {
    pub name: String,
    pub items: [bool; ITEMS],
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub blank: [u32; 4],
    pub fps: u32,
}

impl WorkPreset {
    pub fn of(name: String, items: [bool; ITEMS], w: &AnimationWork) -> WorkPreset {
        WorkPreset { name, items, width: w.width, height: w.height, dpi: w.dpi, blank: w.blank, fps: w.fps }
    }

    pub fn apply(&self, w: &mut AnimationWork) {
        (w.width, w.height, w.blank) = (self.width, self.height, self.blank);
        let held = |k: usize| self.items.get(k).copied().unwrap_or(false);
        if held(RESOLUTION) {
            w.dpi = self.dpi;
        }
        if held(WORK_FPS) {
            w.fps = self.fps;
        }
        // (none of the app's own is the one picked)
        w.preset = None;
    }

    pub fn agrees(&self, w: &AnimationWork) -> bool {
        let mut m = w.clone();
        self.apply(&mut m);
        m.preset = w.preset;
        m == *w
    }
}

/// The presets added and the items ticked when one was last added (kept between launches).
#[derive(Clone, Debug, PartialEq)]
pub struct NewPresets {
    pub list: Vec<CanvasPreset>,
    pub ticks: [bool; ITEMS],
    /// The animation's, and the items ticked with its last.
    pub works: Vec<WorkPreset>,
    pub work_ticks: [bool; ITEMS],
}

impl NewPresets {
    /// The names of the ones added for an animation, or for an illustration.
    fn names(&self, animation: bool) -> Vec<&str> {
        if animation {
            self.works.iter().map(|p| p.name.as_str()).collect()
        } else {
            self.list.iter().map(|p| p.name.as_str()).collect()
        }
    }
}

/// `p` in place `j` of `list`, or after its last; its place.
fn put<T>(list: &mut Vec<T>, j: Option<usize>, p: T) -> usize {
    match j.and_then(|j| list.get_mut(j).map(|old| (j, old))) {
        Some((j, old)) => {
            *old = p;
            j
        }
        None => {
            list.push(p);
            list.len() - 1
        }
    }
}

impl Default for NewPresets {
    fn default() -> Self {
        NewPresets { list: Vec::new(), ticks: FIRST_TICKS, works: Vec::new(), work_ticks: FIRST_TICKS }
    }
}

/// The Add to presets dialog while open: the name typed and the items ticked.
#[derive(Clone, Debug, PartialEq)]
pub struct AddPreset {
    pub name: String,
    pub items: [bool; ITEMS],
}

/// A question open over the New dialog: whether to save over the added preset with the name typed,
/// or to delete one (their places in the list of the ones added).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetAsk {
    Overwrite(usize),
    Delete(usize),
}

/// The New dialog's presets as it shows them: the ones added, the one last chosen or added (named
/// in the box while the values agree with it), the Add to presets dialog and a question.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UserPresets {
    pub kept: NewPresets,
    pub chosen: Option<usize>,
    pub add: Option<AddPreset>,
    pub ask: Option<PresetAsk>,
}

/// A question's buttons: words, what each does, whether it is the default.
pub type Buttons = Vec<(&'static str, Action, bool)>;

/// What a press did, for the app to follow: nothing more, a notice over the dialog, the name's box
/// opened for typing with its name chosen.
#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    Open,
    Tell(String),
    TypeName,
}

/// The name Add to presets starts with (read): "Preset", else "Preset 2", "Preset 3" ... the first
/// that no preset added has (up to 9999).
pub fn first_name(taken: &[&str]) -> String {
    let free = |name: &str| !taken.contains(&name);
    std::iter::once("Preset".to_owned())
        .chain((2..10_000).map(|k| format!("Preset {k}")))
        .find(|n| free(n))
        .unwrap_or_else(|| "Preset".to_owned())
}

/// The notices and questions (our own words).
pub fn empty_name_text() -> String {
    "Type a name for the preset.".to_owned()
}
pub fn stock_name_text() -> String {
    "The app's own presets use that name.".to_owned()
}
pub fn other_kind_text() -> String {
    "A preset of another kind of project uses that name.".to_owned()
}
pub fn overwrite_text(name: &str) -> String {
    format!("A preset called \u{201C}{name}\u{201D} is already there. Save over it?")
}
pub fn delete_text(name: &str) -> String {
    format!("Delete the preset \u{201C}{name}\u{201D}?")
}

impl NewCanvas {
    /// The added preset the Preset box names, if it names one (its place in the ones added).
    pub fn shown_user(&self) -> Option<usize> {
        if let Some(w) = &self.animation {
            return self.user.chosen.filter(|j| self.user.kept.works.get(*j).is_some_and(|p| p.agrees(w)));
        }
        self.preset().and_then(|i| i.checked_sub(self.stock_len()))
    }

    /// The animation's Preset list: the app's own, Custom, then the ones added.
    pub fn work_presets(&self) -> Vec<String> {
        let added = self.user.kept.works.iter().map(|p| p.name.clone());
        super::animation::preset_names().into_iter().chain(added).collect()
    }

    /// Which of them its box names.
    pub fn shown_work(&self) -> usize {
        let custom = crate::editor::animating::ANIMATION_PRESETS.len();
        let own = || self.animation.as_ref().and_then(super::animation::preset_of);
        self.shown_user().map(|j| custom + 1 + j).or_else(own).unwrap_or(custom)
    }

    /// Line `i` of that list chosen.
    pub(super) fn set_work_preset(&mut self, i: usize) {
        let Some(w) = self.animation.as_mut() else { return };
        let custom = crate::editor::animating::ANIMATION_PRESETS.len();
        if let Some(j) = i.checked_sub(custom + 1) {
            if let Some(p) = self.user.kept.works.get(j) {
                p.apply(w);
                self.user.chosen = Some(j);
            }
        } else if i < custom {
            super::animation::set_preset(w, i);
            self.user.chosen = None;
        }
    }

    /// How many lines of the kind's Preset list stand before the ones added.
    pub(super) fn listed_stock(&self) -> usize {
        if self.animation.is_some() { crate::editor::animating::ANIMATION_PRESETS.len() + 1 } else { self.stock_len() }
    }

    /// The dialog's values kept as the preset `name` holding `items`, in the place of the added one `j`
    /// or after the last, and named in the box.
    fn keep_preset(&mut self, j: Option<usize>, name: String, items: [bool; ITEMS]) {
        let at = if let Some(w) = &self.animation {
            self.user.kept.work_ticks = items;
            put(&mut self.user.kept.works, j, WorkPreset::of(name, items, w))
        } else {
            let p = CanvasPreset::of(name, items, self);
            self.user.kept.ticks = items;
            put(&mut self.user.kept.list, j, p)
        };
        self.user.chosen = Some(at);
        self.user.add = None;
    }

    /// The added preset `j` chosen in the list.
    pub(super) fn set_user_preset(&mut self, j: usize) {
        if let Some(p) = self.user.kept.list.get(j).cloned() {
            p.apply(self);
            self.user.chosen = Some(j);
        }
    }

    /// The added preset last chosen or added, while the values agree with it.
    pub(super) fn user_match(&self) -> Option<usize> {
        let list = &self.user.kept.list;
        let agrees = |j: usize| list.get(j).is_some_and(|p| p.agrees(self));
        self.user.chosen.filter(|j| agrees(*j))
    }

    /// The first added preset the values agree with.
    pub(super) fn any_user_match(&self) -> Option<usize> {
        self.user.kept.list.iter().position(|p| p.agrees(self))
    }

    /// A press on the preset row's buttons or on an item's check (`ToggleId::NewPreset`).
    pub fn preset_press(&mut self, k: u8) -> Done {
        let animation = self.animation.is_some();
        let u = &mut self.user;
        match k {
            ADD if u.add.is_none() && u.ask.is_none() && !self.properties => {
                let name = first_name(&[u.kept.names(false), u.kept.names(true)].concat());
                let items = if animation { u.kept.work_ticks } else { u.kept.ticks };
                u.add = Some(AddPreset { name, items });
            }
            DELETE if u.add.is_none() && u.ask.is_none() => {
                if let Some(j) = self.shown_user() {
                    self.user.ask = Some(PresetAsk::Delete(j));
                }
            }
            _ if k >= TICK && u.ask.is_none() => {
                if let Some(t) = u.add.as_mut().and_then(|a| a.items.get_mut(usize::from(k - TICK))) {
                    *t = !*t;
                }
            }
            _ => {}
        }
        Done::Open
    }

    /// OK (or the question's default) with the Add to presets dialog or a question open: what it
    /// does; none when neither is open (New's own OK).
    pub fn preset_ok(&mut self) -> Option<Done> {
        if let Some(ask) = self.user.ask.take() {
            match ask {
                // Save: the new values in the old one's place
                PresetAsk::Overwrite(j) => {
                    let Some(add) = self.user.add.take() else { return Some(Done::Open) };
                    self.keep_preset(Some(j), add.name.trim().to_owned(), add.items);
                }
                PresetAsk::Delete(j) => {
                    let animation = self.animation.is_some();
                    let kept = &mut self.user.kept;
                    if j < kept.names(animation).len() {
                        if animation {
                            kept.works.remove(j);
                        } else {
                            kept.list.remove(j);
                        }
                        self.user.chosen = match self.user.chosen {
                            Some(c) if c == j => None,
                            Some(c) if c > j => Some(c - 1),
                            c => c,
                        };
                    }
                }
            }
            return Some(Done::Open);
        }
        let add = self.user.add.as_ref()?;
        let name = add.name.trim().to_owned();
        if name.is_empty() {
            return Some(Done::Tell(empty_name_text()));
        }
        let animation = self.animation.is_some();
        let listed = if animation { self.work_presets() } else { self.preset_names() };
        if listed.iter().take(self.listed_stock()).any(|s| *s == name) {
            return Some(Done::Tell(stock_name_text()));
        }
        if self.user.kept.names(!animation).contains(&name.as_str()) {
            return Some(Done::Tell(other_kind_text()));
        }
        if let Some(j) = self.user.kept.names(animation).iter().position(|p| *p == name) {
            self.user.ask = Some(PresetAsk::Overwrite(j));
            return Some(Done::Open);
        }
        let items = add.items;
        self.keep_preset(None, name, items);
        Some(Done::Open)
    }

    /// Cancel with the dialog or a question open: the question closes (back to the dialog, or to
    /// New), else the dialog. Whether either was open.
    pub fn preset_cancel(&mut self) -> bool {
        if self.user.ask.take().is_some() {
            return true;
        }
        self.user.add.take().is_some()
    }

    /// The save-over question's Change name: back to the dialog, its name ready for typing.
    pub fn preset_rename(&mut self) -> Option<Done> {
        match self.user.ask {
            Some(PresetAsk::Overwrite(_)) => {
                self.user.ask = None;
                Some(Done::TypeName)
            }
            _ => None,
        }
    }

    /// The question's line and its buttons (the default last), if one is open.
    pub(super) fn preset_question(&self) -> Option<(String, Buttons)> {
        let names = self.user.kept.names(self.animation.is_some());
        let name = |j: usize| names.get(j).map_or(String::new(), |n| (*n).to_owned());
        Some(match self.user.ask? {
            PresetAsk::Overwrite(j) => (
                overwrite_text(&name(j)),
                vec![
                    ("Change name", Action::DialogDiscard, false),
                    ("Cancel", Action::DialogCancel, false),
                    ("Save", Action::DialogOk, true),
                ],
            ),
            PresetAsk::Delete(j) => {
                (delete_text(&name(j)), vec![("Cancel", Action::DialogCancel, false), ("OK", Action::DialogOk, true)])
            }
        })
    }
}

/// The Add to presets dialog's window over the New dialog at `over` (centred on it: GUESS), and
/// where its client area starts in it.
pub fn page_rect(over: R, tablet: bool) -> (R, (f32, f32)) {
    window_of(CLIENT, over, tablet)
}

/// The window round a `client` area, over the dialog at `over`, and where the area starts in it.
fn window_of(client: (f32, f32), over: R, tablet: bool) -> (R, (f32, f32)) {
    let (cx, cy) = if tablet { (super::dialog::TABLET_FRAME, super::dialog::TABLET_TITLE) } else { DESK_CLIENT_AT };
    let (w, h) = (client.0 + 2.0 * cx, client.1 + cy + cx);
    let l = super::layout::DEVICE_LINE;
    let snap = |v: f32| if tablet { (v / l).round() * l } else { v };
    let r = over.centred(w, h);
    (R::new(snap(r.x), snap(r.y), w, h), (cx, cy))
}

/// Draws the Add to presets dialog of New's `n` over it at `over`, if it is open, presses kept from what
/// is under it.
pub(super) fn draw_page(
    out: &mut Out,
    area: R,
    over: R,
    n: &NewCanvas,
    th: &Theme,
    typing: Option<FieldId>,
    tablet: bool,
) {
    let Some(add) = &n.user.add else { return };
    let animation = n.animation.is_some();
    let (client, group, views) =
        if animation { (WORK_CLIENT, WORK_GROUP, WORK_VIEWS) } else { (CLIENT, GROUP, ITEM_VIEWS) };
    out.hit(area, Hit::Block);
    let (r, (cx, cy)) = window_of(client, over, tablet);
    let at = |v: [f32; 4]| R::new(r.x + cx + v[0], r.y + cy + v[1], v[2] - v[0], v[3] - v[1]);
    let ts = if tablet { super::dialog::TABLET_TEXT } else { TEXT };
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    let title = if tablet {
        out.outline(r, th.menu_rim, super::dialog::TABLET_FRAME, 0.0);
        R::new(r.x, r.y, r.w, super::dialog::TABLET_TITLE)
    } else {
        out.outline(r, th.menu_rim, 1.0, 0.0);
        R::new(r.x, r.y, r.w, 24.0)
    };
    out.rect(title, th.header);
    let title_size = if tablet { super::dialog::TABLET_TITLE_TEXT } else { TEXT };
    out.system_words(title, "Add to presets", title_size, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, title.h);
    out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    // a rimmed box: the tablet's rounded, the desktop's square
    let boxed = |out: &mut Out, b: R| {
        if tablet {
            super::dialog::tablet_rimmed(out, b, th.tablet_rim, th.field);
        } else {
            out.rect(b, th.field);
            out.outline(b, th.button_rim, 1.0 / 1.5, 0.0);
        }
    };
    // the name: its words ending at the label's right, its box
    let label = at(NAME_LABEL);
    out.text(label, "Preset name:", ts, th.text, Align::Right);
    let b = at(NAME_BOX);
    boxed(out, b);
    if typing != Some(FieldId::DialogName) {
        out.clip(b);
        out.text(R::new(b.x + 4.0, b.y, b.w - 6.0, b.h), add.name.clone(), ts, th.text, Align::Left);
        out.unclip();
    }
    out.hit(b, Hit::Field(FieldId::DialogName));
    // the group: its rim under its view's top, its name on the rim
    let g = at(group);
    let rim = R::new(g.x, g.y + GROUP_RIM_DOWN, g.w, g.h - GROUP_RIM_DOWN);
    let line = if tablet { super::layout::DEVICE_LINE } else { 1.0 / 1.5 };
    out.outline(rim, th.button_rim, line, 0.0);
    let heading = "Items to be included in preset";
    let w = super::build::text_width(heading, ts) + 10.0;
    let t = R::new(rim.x + GROUP_NAME_IN - 5.0, rim.y - 9.0, w, 18.0);
    out.rect(t, th.bar);
    out.text(t, heading, ts, th.text, Align::Centre);
    if !animation {
        out.text(at(CANVAS_SETTING), "Canvas setting", ts, th.text, Align::Left);
    }
    // the items: a box the view's height at its left, the words after it
    for (k, (view, name)) in views.iter().zip(item_names(animation)).enumerate() {
        let v = at(*view);
        let b = R::new(v.x, v.y, v.h, v.h);
        let on = add.items.get(k).copied().unwrap_or(false);
        if tablet {
            super::dialog::tablet_rimmed(out, b, th.tablet_rim, th.field);
            if on {
                super::palettes::sub_tick(out, b, super::palettes::SUB_TICK, th.text);
            }
        } else {
            super::dialog::pref_check(out, b, th);
            if on {
                out.icon(b, super::icons::Icon::Check, 12.0, th.text);
            }
        }
        let words = R::new(b.right() + 4.0, v.y - 2.0, super::build::text_width(name, ts) + 6.0, v.h + 4.0);
        out.text(words, name, ts, th.text, Align::Left);
        out.hit(R::new(v.x, v.y, words.right() - v.x, v.h), Hit::Toggle(ToggleId::NewPreset(TICK + k as u8)));
    }
    // OK (the default) over Cancel
    for (v, label, action, default) in
        [(OK, "OK", Action::DialogOk, true), (CANCEL, "Cancel", Action::DialogCancel, false)]
    {
        let b = at(v);
        if tablet {
            let fill = if default { th.default_button } else { th.field };
            super::dialog::tablet_rimmed(out, b, th.tablet_rim, fill);
            let ink = if default { super::dialog::ask_look(th).default_text } else { th.text };
            out.text(b, label, ts, ink, Align::Centre);
            out.hit(b, Hit::Act(action));
        } else {
            super::adjust::button(out, b, label, Some(action), default, th);
        }
    }
}

/// A preset added as kept.
fn preset_json(p: &CanvasPreset) -> Value {
    let unit = NEW_UNITS.get(p.unit).map_or("px", |u| u.0);
    let mut v = json!({
        "name": p.name, "items": p.items.to_vec(), "width": p.width, "height": p.height, "unit": unit,
        "size": p.size, "dpi": p.dpi, "paper": p.paper, "paperColour": p.paper_colour,
        "expression": p.expression,
        "animated": { "on": p.illustrated.on, "cels": p.illustrated.cels, "fps": p.illustrated.fps },
    });
    if let (Some(l), Some(o)) = (p.lengths, v.as_object_mut()) {
        o.insert("lengths".into(), json!(l));
    }
    v
}

/// A kept preset's name and the items it holds (none without a name).
fn name_and_items(v: &Value) -> Option<(String, [bool; ITEMS])> {
    let name = v.get("name")?.as_str()?.trim().to_owned();
    if name.is_empty() {
        return None;
    }
    let mut items = [false; ITEMS];
    for (t, b) in items.iter_mut().zip(v.get("items").and_then(Value::as_array).into_iter().flatten()) {
        *t = b.as_bool().unwrap_or(false);
    }
    Some((name, items))
}

/// The animated illustration's settings as kept.
fn illustrated_of(v: Option<&Value>) -> AnimatedIllustration {
    let first = AnimatedIllustration::default();
    let number = |k: &str, or: u32, most: u32| {
        let n = v.and_then(|v| v.get(k)).and_then(Value::as_u64);
        n.map_or(or, |n| n.clamp(1, u64::from(most)) as u32)
    };
    AnimatedIllustration {
        on: v.and_then(|v| v.get("on")).and_then(Value::as_bool).unwrap_or(false),
        cels: number("cels", first.cels, MOST_CELS),
        fps: number("fps", first.fps, MAX_FPS),
    }
}

/// An animation's preset added as kept, and read back (none when it isn't one).
fn work_json(p: &WorkPreset) -> Value {
    json!({
        "name": p.name, "items": p.items.to_vec(), "width": p.width, "height": p.height, "dpi": p.dpi,
        "blank": p.blank.to_vec(), "fps": p.fps,
    })
}

fn work_of(v: &Value) -> Option<WorkPreset> {
    let (name, items) = name_and_items(v)?;
    // (kept within what the form's fields take)
    let mut w = AnimationWork::default();
    let mut take = |k: &str, id: u8| -> Option<()> {
        super::animation::set_work_field(&mut w, id, &v.get(k)?.as_u64()?.to_string());
        Some(())
    };
    take("width", super::animation::F_OUT_W)?;
    take("height", super::animation::F_OUT_H)?;
    take("dpi", super::animation::F_DPI);
    take("fps", super::animation::F_FPS);
    w.blank = [0; 4];
    let sides = v.get("blank").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64);
    for (k, side) in sides.take(4).enumerate() {
        super::animation::set_work_field(&mut w, super::animation::F_BLANK + k as u8, &side.to_string());
    }
    Some(WorkPreset::of(name, items, &w))
}

/// A kept preset read back (none when it isn't one).
fn preset_of(v: &Value) -> Option<CanvasPreset> {
    use craftstudiopaint_engine::document::{MAX_SIDE, MIN_SIDE};
    let (name, items) = name_and_items(v)?;
    let side = |k: &str| v.get(k).and_then(Value::as_u64).map(|s| (s as u32).clamp(MIN_SIDE, MAX_SIDE));
    let unit = v.get("unit").and_then(Value::as_str).and_then(|u| NEW_UNITS.iter().position(|(n, _)| *n == u))?;
    let lengths = v.get("lengths").and_then(Value::as_array).and_then(|a| {
        let l: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite() && *x > 0.0).collect();
        match l.as_slice() {
            [w, h] if NEW_UNITS.get(unit).is_some_and(|u| u.1.is_some()) => Some([*w, *h]),
            _ => None,
        }
    });
    Some(CanvasPreset {
        name,
        items,
        width: side("width")?,
        height: side("height")?,
        unit,
        lengths,
        size: v.get("size").and_then(Value::as_u64).map_or(SIZES.len() - 1, |s| (s as usize).min(SIZES.len() - 1)),
        dpi: v.get("dpi").and_then(Value::as_u64).map_or(72, |d| d.clamp(1, 9_999) as u32),
        paper: v.get("paper").and_then(Value::as_bool).unwrap_or(true),
        paper_colour: super::dialog::kept_colour(v.get("paperColour")),
        expression: v.get("expression").and_then(Value::as_u64).map_or(0, |x| x.min(2) as usize),
        illustrated: illustrated_of(v.get("animated")),
    })
}

/// The presets added and the ticks, as kept; none while nothing differs from the first state.
pub fn presets_json(p: &NewPresets) -> Option<Value> {
    (*p != NewPresets::default()).then(|| {
        json!({
            "ticks": p.ticks.to_vec(), "list": p.list.iter().map(preset_json).collect::<Vec<_>>(),
            "workTicks": p.work_ticks.to_vec(), "works": p.works.iter().map(work_json).collect::<Vec<_>>(),
        })
    })
}

/// The presets added and the ticks read back (what can't be read left out; ticks as at first).
pub fn presets_of(v: &Value) -> NewPresets {
    let ticks = |key: &str| {
        let mut ticks = FIRST_TICKS;
        for (t, b) in ticks.iter_mut().zip(v.get(key).and_then(Value::as_array).into_iter().flatten()) {
            *t = b.as_bool().unwrap_or(*t);
        }
        ticks
    };
    let mut list: Vec<CanvasPreset> = Vec::new();
    for p in v.get("list").and_then(Value::as_array).into_iter().flatten().filter_map(preset_of) {
        // one preset to a name
        if !list.iter().any(|q| q.name == p.name) {
            list.push(p);
        }
    }
    let mut works: Vec<WorkPreset> = Vec::new();
    for p in v.get("works").and_then(Value::as_array).into_iter().flatten().filter_map(work_of) {
        if !works.iter().any(|q| q.name == p.name) {
            works.push(p);
        }
    }
    NewPresets { list, ticks: ticks("ticks"), works, work_ticks: ticks("workTicks") }
}
