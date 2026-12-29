//! The Auto Action palette: sets of recorded commands, played at a press.
//!
//! What it does follows the public manual, and how it looks the manual's pictures, which stand at 100 %:
//! over the list the set's name with its list and two buttons, under it recording, playing, a new auto
//! action and Delete; a row 22 units tall for each auto action and, under an open one, each of its commands,
//! with two boxes before its name: whether it runs, and whether its settings box shows.
//! `run` records and plays, `files` keeps and reads the sets.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::draw::{Align, Out, R};
use super::hits::{Action, FieldId, Hit, ScrollId};
use super::icons::Icon;
use super::layout::{Palette, TEXT};
use super::menus::Item;
use super::theme::Theme;
use super::{Dialog, Ui, UiRequest, bar_tools, palettes, tips};
use crate::editor::Editor;
use crate::touch::Touches;

pub(crate) mod files;
mod run;

/// The commands with no button of their own: a layer's opacity, its blending mode, a layer chosen by its
/// name, one moved, and its layer colour and border switched.
pub(crate) const OPACITY: &str = "=opacity";
pub(crate) const BLEND: &str = "=blend";
pub(crate) const CHOOSE: &str = "=choose";
pub(crate) const MOVE: &str = "=move";
pub(crate) const LAYER_COLOUR: &str = "=layerColour";
pub(crate) const BORDER: &str = "=border";
/// How a bar's button or a Quick Access item keeps an auto action: this, its set's name and its own.
pub(crate) const KEY: &str = "autoAction:";
const BETWEEN: char = '\t';

/// What the palette's buttons and its menu's lines do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AutoDo {
    /// Another set shown.
    Set(u16),
    NewSet,
    SetSettings,
    DuplicateSet,
    DeleteSet,
    Import,
    Export,
    Add,
    Rename,
    /// The chosen auto actions or commands copied, asked about and deleted, and put in another set.
    Duplicate,
    Delete,
    MoveTo(u16),
    CopyTo(u16),
    /// Recording started or ended.
    Record,
    Play,
    Buttons,
    SettingBar,
    CommandBar,
    /// The auto action a bar's button or a Quick Access item names, played.
    Named(&'static str),
}

/// A recorded command.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Step {
    /// Its button's key, a tool's, or one of our own above.
    pub key: String,
    /// Whether it is run.
    pub on: bool,
    /// Whether its settings box shows as it is run.
    pub ask: bool,
    /// It opened a box or a question when it was recorded.
    pub dialog: bool,
    /// Its settings listed under it.
    pub open: bool,
    /// Its settings.
    pub with: Value,
}

impl Step {
    pub(crate) fn new(key: &str, with: Value) -> Step {
        Step { key: key.to_owned(), on: true, ask: false, dialog: false, open: false, with }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AutoAction {
    pub name: String,
    pub open: bool,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AutoSet {
    pub name: String,
    pub actions: Vec<AutoAction>,
}

/// A row that can be chosen: an auto action, or a command of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Place {
    Action(usize),
    Step(usize, usize),
}

/// A row of the list.
#[derive(Clone, Debug, PartialEq)]
enum Row {
    Of(Place),
    /// A setting of the command over it.
    Words(String, String),
}

/// The palette's sets and what is going on in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Autos {
    /// (never empty)
    pub(crate) sets: Vec<AutoSet>,
    pub(crate) current: usize,
    /// Button mode; the bar over the list and the one under it shown.
    pub(crate) buttons: bool,
    pub(crate) setting_bar: bool,
    pub(crate) command_bar: bool,
    /// The rows chosen, the last pressed last: auto actions, or commands of one auto action.
    pub(crate) chosen: Vec<Place>,
    pub(crate) recording: Option<run::Recording>,
    pub(crate) playing: Option<run::Playing>,
    /// The auto action whose name is being typed.
    naming: Option<usize>,
    /// The chosen rows dragged: the pointer's height.
    pub(crate) drag: Option<f32>,
    /// The row last pressed, and when: a second press soon after plays it.
    pressed: Option<(Place, f64)>,
    /// The commands' names as the menus have them, by their keys (found once: it takes a while).
    names: BTreeMap<String, String>,
}

impl Default for Autos {
    fn default() -> Autos {
        Autos {
            sets: stock_sets(),
            current: 0,
            buttons: false,
            setting_bar: true,
            command_bar: true,
            chosen: Vec::new(),
            recording: None,
            playing: None,
            naming: None,
            drag: None,
            pressed: None,
            names: BTreeMap::new(),
        }
    }
}

/// The set the palette starts with: a few plain ones of our own.
pub(crate) fn stock_sets() -> Vec<AutoSet> {
    let plain = |key: &str| Step::new(key, Value::Null);
    let boxed = |key: &str, with: Value| Step { dialog: true, ..Step::new(key, with) };
    let action = |name: &str, steps: Vec<Step>| AutoAction { name: name.to_owned(), open: false, steps };
    // (blending modes by their stored numbers)
    let blend = |code: i32| Step::new(BLEND, json!({ "blend": code }));
    vec![AutoSet {
        name: "Basics".to_owned(),
        actions: vec![
            action(
                "Soft glow from a copy",
                vec![
                    plain("duplicateLayer"),
                    boxed("gaussianBlur", json!({ "values": [24.0] })),
                    blend(8),
                    Step::new(OPACITY, json!({ "opacity": 60.0 })),
                ],
            ),
            action(
                "Clipped shadow layer",
                vec![
                    plain("newRasterLayer"),
                    Step::new("clipBelow", json!({ "on": true })),
                    blend(2),
                    boxed("layerName", json!({ "name": "Shadow" })),
                ],
            ),
            action(
                "Outline on a new layer",
                vec![
                    plain("selectionFromLayer"),
                    plain("newRasterLayer"),
                    boxed("outlineSelection", json!({ "width": 4.0, "place": 0, "round": true, "smooth": true })),
                    plain("deselect"),
                ],
            ),
            action("Mirrored copy", vec![plain("duplicateLayer"), plain("flipLayerHorizontal")]),
            action("Merged copy on top", vec![plain("mergeVisibleNew"), plain("layerTop")]),
        ],
    }]
}

/// The first of "`stem` 1", "`stem` 2", … that isn't `taken`.
fn fresh(stem: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..).map(|n: u32| format!("{stem} {n}")).find(|n| !taken(n)).unwrap_or_default()
}

/// Takes the elements at `at` (in order) out of `v`.
fn take_out<T>(v: &mut Vec<T>, at: &[usize]) -> Vec<T> {
    let mut out = Vec::new();
    for i in at.iter().rev().copied() {
        if i < v.len() {
            out.push(v.remove(i));
        }
    }
    out.reverse();
    out
}

impl Autos {
    pub(crate) fn set(&self) -> Option<&AutoSet> {
        self.sets.get(self.current)
    }

    #[allow(clippy::indexing_slicing)] // (never empty, and within it)
    fn set_mut(&mut self) -> &mut AutoSet {
        if self.sets.is_empty() {
            self.sets = stock_sets();
        }
        self.current = self.current.min(self.sets.len() - 1);
        &mut self.sets[self.current]
    }

    fn action(&self, a: usize) -> Option<&AutoAction> {
        self.set()?.actions.get(a)
    }

    fn step_mut(&mut self, a: usize, s: usize) -> Option<&mut Step> {
        self.set_mut().actions.get_mut(a)?.steps.get_mut(s)
    }

    /// The list's rows; button mode's are the auto actions alone.
    fn rows(&self) -> Vec<Row> {
        let mut v = Vec::new();
        for (a, action) in self.set().into_iter().flat_map(|s| s.actions.iter().enumerate()) {
            v.push(Row::Of(Place::Action(a)));
            if !action.open || self.buttons {
                continue;
            }
            for (s, step) in action.steps.iter().enumerate() {
                v.push(Row::Of(Place::Step(a, s)));
                if step.open {
                    v.extend(run::words(step).into_iter().map(|(n, w)| Row::Words(n, w)));
                }
            }
        }
        v
    }

    fn place(&self, row: u16) -> Option<Place> {
        match self.rows().get(usize::from(row))? {
            Row::Of(p) => Some(*p),
            Row::Words(..) => None,
        }
    }

    /// The auto actions chosen, in order.
    fn actions_chosen(&self) -> Vec<usize> {
        let mut v: Vec<usize> =
            self.chosen.iter().filter_map(|p| if let Place::Action(a) = p { Some(*a) } else { None }).collect();
        v.sort_unstable();
        v
    }

    /// The commands chosen, in order, and the auto action they are of.
    fn steps_chosen(&self) -> Option<(usize, Vec<usize>)> {
        let Some(Place::Step(of, _)) = self.chosen.last() else { return None };
        let step = |p: &Place| if let Place::Step(a, s) = p { (a == of).then_some(*s) } else { None };
        let mut v: Vec<usize> = self.chosen.iter().filter_map(step).collect();
        v.sort_unstable();
        Some((*of, v))
    }

    /// A press on `p`: chosen alone; with Ctrl added or taken out, with Shift all from the last pressed to
    /// it (read: auto actions together, or commands of one auto action).
    fn choose(&mut self, p: Place, ctrl: bool, shift: bool) {
        let together = |q: &Place| match (*q, p) {
            (Place::Action(_), Place::Action(_)) => true,
            (Place::Step(a, _), Place::Step(b, _)) => a == b,
            _ => false,
        };
        let last = self.chosen.last().copied().filter(together);
        match last {
            Some(q) if shift => {
                let at = |p: Place| match p {
                    Place::Action(n) | Place::Step(_, n) => n,
                };
                let of = |n: usize| if let Place::Step(a, _) = p { Place::Step(a, n) } else { Place::Action(n) };
                let (lo, hi) = (at(p).min(at(q)), at(p).max(at(q)));
                // (the one it goes from stays the last pressed)
                self.chosen = (lo..=hi).map(of).filter(|x| *x != q).collect();
                self.chosen.push(q);
            }
            Some(_) if ctrl => match self.chosen.iter().position(|x| *x == p) {
                Some(i) if self.chosen.len() > 1 => {
                    self.chosen.remove(i);
                }
                Some(_) => {}
                None => self.chosen.push(p),
            },
            _ => self.chosen = vec![p],
        }
    }

    /// Where a recording goes: after the chosen command, or at the chosen auto action's end (GUESS: the
    /// manual says new ones can be recorded into one that has some, not where).
    fn recording_place(&self) -> Option<(usize, usize)> {
        match *self.chosen.last()? {
            Place::Action(a) => Some((a, self.action(a)?.steps.len())),
            Place::Step(a, s) => self.action(a).map(|_| (a, s + 1)),
        }
    }

    /// Whether row `p` runs, and whether it shows its settings box: an auto action's are its commands'
    /// (all of them run; any of them shows it).
    fn ticks(&self, p: Place) -> (bool, bool) {
        match p {
            Place::Action(a) => {
                self.action(a).map_or((true, false), |x| (x.steps.iter().all(|s| s.on), x.steps.iter().any(|s| s.ask)))
            }
            Place::Step(a, s) => self.action(a).and_then(|x| x.steps.get(s)).map_or((true, false), |s| (s.on, s.ask)),
        }
    }

    /// The box before row `p` pressed: with `ask` the settings box's, else whether it runs; an auto
    /// action's sets all its commands (GUESS).
    fn tick(&mut self, p: Place, ask: bool) {
        let to = if ask { !self.ticks(p).1 } else { !self.ticks(p).0 };
        let one = |s: &mut Step| match ask {
            true => s.ask = to && run::has_box(s),
            false => s.on = to,
        };
        match p {
            Place::Action(a) => {
                if let Some(x) = self.set_mut().actions.get_mut(a) {
                    x.steps.iter_mut().for_each(one);
                }
            }
            Place::Step(a, s) => {
                if let Some(s) = self.step_mut(a, s) {
                    one(s);
                }
            }
        }
    }

    /// An auto action's commands, or a command's settings, listed under it or not.
    fn unfold(&mut self, p: Place) {
        match p {
            Place::Action(a) => {
                if let Some(x) = self.set_mut().actions.get_mut(a) {
                    x.open = !x.open;
                }
            }
            Place::Step(a, s) => {
                if let Some(s) = self.step_mut(a, s) {
                    s.open = !s.open;
                }
            }
        }
    }

    /// A new auto action under the chosen one (else at the end), chosen: its place.
    fn add(&mut self) -> usize {
        let at = self.chosen.iter().map(|p| match p {
            Place::Action(a) | Place::Step(a, _) => a + 1,
        });
        let at = at.max();
        let set = self.set_mut();
        let at = at.unwrap_or(usize::MAX).min(set.actions.len());
        let name = fresh("Auto action", |n| set.actions.iter().any(|a| a.name == n));
        set.actions.insert(at, AutoAction { name, open: true, steps: Vec::new() });
        self.chosen = vec![Place::Action(at)];
        at
    }

    /// The chosen rows' copies, each lot under the last of them, chosen.
    fn duplicate(&mut self) {
        if let Some((a, steps)) = self.steps_chosen() {
            let Some(action) = self.set_mut().actions.get_mut(a) else { return };
            let copies: Vec<Step> = steps.iter().filter_map(|s| action.steps.get(*s)).cloned().collect();
            let at = steps.last().map_or(0, |s| s + 1).min(action.steps.len());
            let n = copies.len();
            action.steps.splice(at..at, copies);
            self.chosen = (at..at + n).map(|s| Place::Step(a, s)).collect();
            return;
        }
        let from = self.actions_chosen();
        let Some(at) = from.last().map(|a| a + 1) else { return };
        let copies = self.copies(&from);
        let n = copies.len();
        let set = self.set_mut();
        let at = at.min(set.actions.len());
        set.actions.splice(at..at, copies);
        self.chosen = (at..at + n).map(Place::Action).collect();
    }

    fn copies(&self, from: &[usize]) -> Vec<AutoAction> {
        let copy = |a: &AutoAction| AutoAction { name: format!("Copy of {}", a.name), ..a.clone() };
        from.iter().filter_map(|a| self.action(*a)).map(copy).collect()
    }

    /// The chosen rows deleted; the one after them chosen.
    fn delete(&mut self) {
        if let Some((a, steps)) = self.steps_chosen() {
            let Some(action) = self.set_mut().actions.get_mut(a) else { return };
            take_out(&mut action.steps, &steps);
            let left = action.steps.len();
            let at = steps.first().copied().unwrap_or(0);
            self.chosen = vec![if left == 0 { Place::Action(a) } else { Place::Step(a, at.min(left - 1)) }];
            return;
        }
        let from = self.actions_chosen();
        let set = self.set_mut();
        take_out(&mut set.actions, &from);
        let left = set.actions.len();
        let at = from.first().copied().unwrap_or(0);
        self.chosen = if left == 0 { Vec::new() } else { vec![Place::Action(at.min(left - 1))] };
    }

    /// The chosen auto actions put at set `to`'s end, their copies (under their own names: GUESS) when they
    /// stay here too.
    fn hand_over(&mut self, to: usize, stay: bool) {
        let from = self.actions_chosen();
        if to == self.current || to >= self.sets.len() || from.is_empty() {
            return;
        }
        let set = self.set_mut();
        let given = if stay {
            from.iter().filter_map(|a| set.actions.get(*a)).cloned().collect()
        } else {
            take_out(&mut set.actions, &from)
        };
        if !stay {
            self.chosen.clear();
        }
        if let Some(s) = self.sets.get_mut(to) {
            s.actions.extend(given);
        }
    }

    /// A new set `name` with one auto action (read), shown.
    fn new_set(&mut self, name: &str) {
        let first = AutoAction { name: "Auto action 1".to_owned(), open: true, steps: Vec::new() };
        self.show_new(AutoSet { name: name.to_owned(), actions: vec![first] });
        self.chosen = vec![Place::Action(0)];
    }

    fn show_new(&mut self, set: AutoSet) {
        self.sets.push(set);
        self.current = self.sets.len() - 1;
        self.chosen.clear();
    }

    /// The chosen rows let go before row `gap` of the list (its end when past it).
    fn drop_at(&mut self, gap: usize) {
        let next = self.rows().into_iter().skip(gap).find_map(|r| if let Row::Of(p) = r { Some(p) } else { None });
        if let Some((from, steps)) = self.steps_chosen() {
            let set = self.set_mut();
            let end = |a: usize, set: &AutoSet| set.actions.get(a).map_or(0, |x| x.steps.len());
            let (to, at) = match next {
                Some(Place::Step(a, s)) => (a, s),
                Some(Place::Action(0)) => (0, 0),
                Some(Place::Action(a)) => (a - 1, end(a - 1, set)),
                None => {
                    let last = set.actions.len().saturating_sub(1);
                    (last, end(last, set))
                }
            };
            let Some(x) = set.actions.get_mut(from) else { return };
            let moved = take_out(&mut x.steps, &steps);
            let gone = if to == from { steps.iter().filter(|s| **s < at).count() } else { 0 };
            let Some(x) = set.actions.get_mut(to) else { return };
            let (at, n) = ((at - gone).min(x.steps.len()), moved.len());
            x.steps.splice(at..at, moved);
            x.open = true;
            self.chosen = (at..at + n).map(|s| Place::Step(to, s)).collect();
            return;
        }
        let from = self.actions_chosen();
        let set = self.set_mut();
        let at = match next {
            Some(Place::Action(a)) => a,
            Some(Place::Step(a, _)) => a + 1,
            None => set.actions.len(),
        };
        let moved = take_out(&mut set.actions, &from);
        let at = (at - from.iter().filter(|a| **a < at).count()).min(set.actions.len());
        let n = moved.len();
        set.actions.splice(at..at, moved);
        self.chosen = (at..at + n).map(Place::Action).collect();
    }

    /// Every auto action as the bars keep it: its key and its name with its set's.
    pub(crate) fn keys(&self) -> Vec<(String, String)> {
        let all = self.sets.iter().flat_map(|s| s.actions.iter().map(move |a| (s, a)));
        all.map(|(s, a)| (key(&s.name, &a.name), format!("{}: {}", s.name, a.name))).collect()
    }

    /// The set and the auto action `key` names.
    pub(crate) fn find(&self, key: &str) -> Option<(usize, usize)> {
        let at = |s: &AutoSet| s.actions.iter().position(|a| self::key(&s.name, &a.name) == key);
        self.sets.iter().enumerate().find_map(|(i, s)| at(s).map(|a| (i, a)))
    }
}

/// How the bars keep auto action `action` of set `set`.
fn key(set: &str, action: &str) -> String {
    format!("{KEY}{}{BETWEEN}{action}", set.replace(BETWEEN, " "))
}

/// The name in such a key.
pub(crate) fn key_name(key: &str) -> Option<&str> {
    Some(key.strip_prefix(KEY)?.split_once(BETWEEN)?.1)
}

/// What command `key` is called: its menu line's words, a tool's its name.
pub(crate) fn title(ui: &Ui, e: &Editor, key: &str) -> String {
    let own = match key {
        OPACITY => "Change layer opacity",
        BLEND => "Change blending mode",
        CHOOSE => "Choose layer",
        MOVE => "Move layer",
        LAYER_COLOUR => "Layer color",
        BORDER => "Border effect",
        _ if bar_tools::button(key).is_some() => return format!("Tool: {}", bar_tools::label(key)),
        _ => {
            let words = run::action_of(key).and_then(|a| tips::text(ui, e, Hit::Act(a)));
            // (a line may say what it would switch now: the lock's, the mask's; as it was when first shown)
            return words.map_or_else(|| key.to_owned(), |w| tips::plain(&w));
        }
    };
    own.to_owned()
}

/// The commands a recording takes, and whether one does something (for the tests).
#[cfg(test)]
pub(crate) fn recorded_keys() -> &'static [&'static str] {
    run::RECORDED
}

#[cfg(test)]
pub(crate) fn known(key: &str) -> bool {
    run::action_of(key).is_some()
}

/// Keeps the sets with the settings (nothing while they are as shipped).
pub(crate) fn keep(ui: &Ui, m: &mut Map<String, Value>) {
    let kept = ui.auto.to_json();
    if kept != Autos::default().to_json() {
        m.insert("autoActions".into(), kept);
    }
}

pub(crate) fn put_back(ui: &mut Ui, v: &Value) {
    if let Some(a) = v.get("autoActions") {
        ui.auto.apply_json(a);
    }
}

// ---- the palette ----

/// The rows, the bars over and under the list, button mode's rows, units.
const ROW: f32 = 22.0;
const TOP: f32 = 28.0;
const FOOT: f32 = 21.0;
const BUTTON_ROW: f32 = 24.0;
/// The two boxes before a row's name (from the list's left), their size, where the chevron stands, and how
/// much further in a command does.
const BOXES: [f32; 2] = [4.0, 26.0];
const BOX: f32 = 14.0;
const CHEVRON: f32 = 48.0;
const INDENT: f32 = 15.0;

/// A button of the palette's bars: greyed when `on` is false.
fn bar_button(out: &mut Out, ui: &Ui, r: R, icon: Icon, a: AutoDo, on: bool, th: &Theme) {
    let hit = Hit::Act(Action::Auto(a));
    if on && ui.hover == Some(hit) {
        out.rect(r, th.hover);
    }
    out.icon(r, icon, 16.0, if on { th.icon } else { th.icon_disabled });
    out.hit(r, if on { hit } else { Hit::Block });
}

/// Draws the palette in `r`.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    let mut list = r;
    if ui.auto.setting_bar {
        let (top, rest) = r.split_top(TOP);
        list = rest;
        let field = R::new(top.x + 6.0, top.y + 4.0, (top.w - 6.0 - 54.0).max(0.0), 20.0);
        out.rimmed(field, th.button_rim, th.field, 1.0, 0.0, 0.0);
        let name = ui.auto.set().map_or(String::new(), |s| s.name.clone());
        let free = ui.auto_free(AutoDo::Set(0));
        let ink = if free { th.text } else { th.text_disabled };
        out.text(R::new(field.x + 4.0, field.y, field.w - 22.0, field.h), name, TEXT, ink, Align::Centre);
        out.icon(R::new(field.right() - 17.0, field.y, 15.0, field.h), Icon::FieldChevronDown, 12.0, th.icon);
        out.hit(field, if free { Hit::MenuTitle(super::AUTO_SET_MENU) } else { Hit::Block });
        for (k, (icon, a)) in
            [(Icon::AutoSetNew, AutoDo::NewSet), (Icon::AutoSetGet, AutoDo::Import)].into_iter().enumerate()
        {
            bar_button(
                out,
                ui,
                R::new(top.right() - 48.0 + 23.0 * k as f32, top.y + 3.0, 22.0, 22.0),
                icon,
                a,
                free,
                th,
            );
        }
    }
    if ui.auto.command_bar {
        let (foot, rest) = list.split_bottom(FOOT);
        list = rest;
        // greyed in button mode (read: nothing can be set then)
        let live = !ui.auto.buttons;
        let recording = ui.auto.recording.is_some();
        let chosen = !ui.auto.chosen.is_empty();
        let buttons = [
            (if recording { Icon::TlStop } else { Icon::Record }, AutoDo::Record, recording || (live && chosen)),
            (Icon::TlPlay, AutoDo::Play, live && chosen && !recording),
            (Icon::AutoActionNew, AutoDo::Add, live && !recording),
            (Icon::FootDelete, AutoDo::Delete, live && chosen && !recording),
        ];
        for (k, (icon, a, on)) in buttons.into_iter().enumerate() {
            let at = R::new(foot.right() - 6.0 - 24.0 * (4 - k) as f32, foot.y, 24.0, foot.h);
            if a == AutoDo::Record && !recording && on {
                // (the one coloured mark: a record button's red)
                bar_button(out, ui, at, icon, a, on, &Theme { icon: RED, ..*th });
            } else {
                bar_button(out, ui, at, icon, a, on, th);
            }
        }
        out.hline(foot.x, foot.right(), foot.y, th.separator);
    }
    if ui.auto.buttons {
        button_list(out, ui, list, th);
    } else {
        rows(out, ui, e, list, th);
    }
}

const RED: u32 = 0xD6_4A_4A;

/// Button mode: a button across the palette for each auto action.
fn button_list(out: &mut Out, ui: &mut Ui, list: R, th: &Theme) {
    let names: Vec<String> =
        ui.auto.set().map(|s| s.actions.iter().map(|a| a.name.clone()).collect()).unwrap_or_default();
    let content = names.len() as f32 * BUTTON_ROW + 2.0;
    out.clip(list);
    let offset = palettes::scroll_list(out, ui, ScrollId::AutoAction, list, content, th);
    let width = if content > list.h { list.w - 12.0 } else { list.w };
    for (i, name) in names.into_iter().enumerate() {
        let at = R::new(list.x + 2.0, list.y + 2.0 + i as f32 * BUTTON_ROW - offset, width - 4.0, BUTTON_ROW - 2.0);
        if at.bottom() < list.y || at.y > list.bottom() {
            continue;
        }
        let hit = Hit::AutoRow(row_number(i));
        let fill = if ui.hover == Some(hit) { th.hover } else { th.field };
        out.rimmed(at, th.button_rim, fill, 1.0, 0.0, 0.0);
        out.text(R::new(at.x + 6.0, at.y, at.w - 12.0, at.h), name, TEXT, th.text, Align::Centre);
        out.hit(at, hit);
    }
    out.unclip();
}

fn row_number(i: usize) -> u16 {
    u16::try_from(i).unwrap_or(u16::MAX)
}

/// The auto actions' and commands' rows.
fn rows(out: &mut Out, ui: &mut Ui, e: &Editor, list: R, th: &Theme) {
    out.rect(list, th.list);
    out.clip(list);
    let rows = ui.auto.rows();
    let content = rows.len() as f32 * ROW;
    let offset = palettes::scroll_list(out, ui, ScrollId::AutoAction, list, content, th);
    let width = if content > list.h { list.w - 8.0 } else { list.w };
    for (i, row) in rows.iter().enumerate() {
        let at = R::new(list.x, list.y + i as f32 * ROW - offset, width, ROW - 1.0);
        if at.bottom() < list.y || at.y > list.bottom() {
            continue;
        }
        let hit = row_number(i);
        let p = match row {
            Row::Words(name, value) => {
                let x = at.x + CHEVRON + 2.0 * INDENT + 4.0;
                let words = format!("{name} : {value}");
                out.text(R::new(x, at.y, (at.right() - x).max(0.0), at.h), words, TEXT, th.text_dim, Align::Left);
                continue;
            }
            Row::Of(p) => *p,
        };
        if ui.auto.chosen.contains(&p) {
            out.rect(at, th.chosen_row);
        }
        out.rect(R::new(at.x, at.bottom(), at.w, 1.0), th.divider);
        out.hit(at, Hit::AutoRow(hit));
        let (on, ask) = ui.auto.ticks(p);
        let boxes = [(on, Icon::Check, Hit::AutoTick(hit)), (ask, Icon::DialogMark, Hit::AutoAsk(hit))];
        for (x, (on, mark, hit)) in BOXES.into_iter().zip(boxes) {
            let b = R::new(at.x + x, at.y + (at.h - BOX) / 2.0, BOX, BOX);
            out.rimmed(b, th.button_rim, th.field, 1.0, 0.0, 0.0);
            if on {
                out.icon(b, mark, 13.0, th.text);
            }
            // (pressed a little beside it too)
            out.hit(R::new(b.x - 4.0, at.y, BOX + 8.0, at.h), hit);
        }
        let (name, open, more, deep) = match p {
            Place::Action(a) => {
                let x = ui.auto.action(a);
                let name = x.map_or(String::new(), |x| x.name.clone());
                (name, x.is_some_and(|x| x.open), true, 0.0)
            }
            Place::Step(a, s) => {
                let Some(step) = ui.auto.action(a).and_then(|x| x.steps.get(s)).cloned() else { continue };
                let name = match ui.auto.names.get(&step.key) {
                    Some(n) => n.clone(),
                    None => {
                        let n = title(ui, e, &step.key);
                        ui.auto.names.insert(step.key.clone(), n.clone());
                        n
                    }
                };
                (name, step.open, !run::words(&step).is_empty(), INDENT)
            }
        };
        let chevron = R::new(at.x + CHEVRON + deep, at.y, 14.0, at.h);
        if more {
            out.icon(chevron, if open { Icon::ChevronDown } else { Icon::ChevronRight }, 12.0, th.icon);
            out.hit(chevron, Hit::AutoOpen(hit));
        }
        let x = chevron.right() + 3.0;
        let words = R::new(x, at.y, (at.right() - x - 2.0).max(0.0), at.h);
        let typed = matches!(ui.field, Some((FieldId::AutoName, _)));
        if typed && ui.auto.naming.map(Place::Action) == Some(p) {
            out.rimmed(words, th.focus, th.field, 1.0, 0.0, 0.0);
            out.hit(words, Hit::Field(FieldId::AutoName));
            continue;
        }
        out.text(words, name, TEXT, if on { th.text } else { th.text_disabled }, Align::Left);
    }
    // the rows dragged: a line where they will land (as a sub tool's)
    if let Some(gap) = ui.auto.drag.and_then(|y| ui.auto_gap(y)) {
        let y = list.y + gap as f32 * ROW - offset - 1.0;
        out.rect(R::new(list.x, y - 1.0, width, 2.0), palettes::DROP_LINE);
    }
    out.unclip();
}

// ---- the menus ----

fn line(label: impl Into<String>, a: AutoDo, enabled: bool, checked: bool) -> Item {
    Item {
        label: label.into(),
        keys: "",
        action: Some(Action::Auto(a)),
        enabled,
        checked,
        sub: Vec::new(),
        separator: false,
    }
}

fn sep() -> Item {
    Item { enabled: false, action: None, separator: true, ..line("", AutoDo::Play, false, false) }
}

/// A line for what isn't built.
fn grey(label: &str) -> Item {
    Item { action: None, ..line(label, AutoDo::Play, false, false) }
}

/// The sets, the shown one ticked.
pub(crate) fn set_menu(ui: &Ui) -> Vec<Item> {
    let sets = ui.auto.sets.iter().enumerate();
    sets.map(|(i, s)| line(s.name.clone(), AutoDo::Set(row_number(i)), true, i == ui.auto.current)).collect()
}

/// The palette's own menu (its lines read, their order and groups too).
pub(crate) fn menu(ui: &Ui, _e: &Editor) -> Vec<Item> {
    let a = &ui.auto;
    // (nothing is changed in button mode, nor while a recording goes on)
    let free = a.recording.is_none();
    let live = free && !a.buttons;
    let (actions, steps) = (!a.actions_chosen().is_empty() && live, a.steps_chosen().is_some() && live);
    let one = live && a.chosen.len() == 1 && actions;
    let others = |name: &str, to: fn(u16) -> AutoDo| {
        let sets = a.sets.iter().enumerate().filter(|(i, _)| *i != a.current);
        let sub: Vec<Item> = sets.map(|(i, s)| line(s.name.clone(), to(row_number(i)), true, false)).collect();
        let on = actions && !sub.is_empty();
        Item { action: None, sub: if on { sub } else { Vec::new() }, ..line(name, AutoDo::Play, on, false) }
    };
    let sets = Item { action: None, sub: set_menu(ui), ..line("Switch auto action set", AutoDo::Play, free, false) };
    vec![
        line("Add auto action", AutoDo::Add, live, false),
        line("Delete auto action", AutoDo::Delete, actions, false),
        line("Rename auto action", AutoDo::Rename, one, false),
        line("Duplicate auto action", AutoDo::Duplicate, actions, false),
        others("Move auto action to different set", AutoDo::MoveTo),
        others("Copy auto action to different set", AutoDo::CopyTo),
        line("Delete command", AutoDo::Delete, steps, false),
        line("Duplicate command", AutoDo::Duplicate, steps, false),
        sep(),
        line("Create new set...", AutoDo::NewSet, free, false),
        line("Settings of set...", AutoDo::SetSettings, free, false),
        line("Duplicate set", AutoDo::DuplicateSet, free, false),
        line("Delete set", AutoDo::DeleteSet, free && a.sets.len() > 1, false),
        sets,
        sep(),
        line(
            if free { "Start to record auto action" } else { "Stop to record auto action" },
            AutoDo::Record,
            !free || (live && !a.chosen.is_empty()),
            false,
        ),
        line("Play auto action", AutoDo::Play, live && !a.chosen.is_empty(), false),
        grey("Loop play auto action"),
        sep(),
        line("Export set...", AutoDo::Export, true, false),
        line("Import set...", AutoDo::Import, free, false),
        grey("Register set as material..."),
        sep(),
        line("Button mode", AutoDo::Buttons, true, a.buttons),
        line("Show the action setting bar", AutoDo::SettingBar, true, a.setting_bar),
        line("Show command bar", AutoDo::CommandBar, true, a.command_bar),
        sep(),
        Item {
            action: Some(Action::HidePalette(Palette::AutoAction)),
            ..line("Hide Auto Action palette", AutoDo::Play, true, false)
        },
    ]
}

/// Whether a button running `a` is live.
pub(crate) fn enabled(ui: &Ui, a: AutoDo) -> bool {
    match a {
        AutoDo::Named(k) => ui.auto.recording.is_none() && ui.auto.find(k).is_some(),
        _ => true,
    }
}

impl Ui {
    /// The palette's buttons' and its menu's lines' work.
    pub(crate) fn auto_do(&mut self, e: &mut Editor, t: &mut Touches, a: AutoDo) {
        if !self.auto_free(a) {
            return;
        }
        if matches!(self.field, Some((FieldId::AutoName, _))) {
            self.field_done(e, true);
        }
        let sets = self.auto.sets.len();
        match a {
            AutoDo::Set(n) if usize::from(n) < sets => {
                self.auto.current = usize::from(n);
                self.auto.chosen.clear();
                self.scroll.insert(ScrollId::AutoAction, 0.0);
            }
            AutoDo::Set(_) => {}
            AutoDo::NewSet => {
                let name = fresh("New auto action set", |n| self.auto.sets.iter().any(|s| s.name == n));
                self.auto_set_box(e, true, name);
            }
            AutoDo::SetSettings => {
                let name = self.auto.set().map(|s| s.name.clone()).unwrap_or_default();
                self.auto_set_box(e, false, name);
            }
            AutoDo::DuplicateSet => {
                if let Some(s) = self.auto.set().cloned() {
                    self.auto.show_new(AutoSet { name: format!("Copy of {}", s.name), ..s });
                }
            }
            AutoDo::DeleteSet => {
                if let Some(s) = self.auto.set().filter(|_| sets > 1) {
                    let words = format!("Delete the set '{}' with all its auto actions?", s.name);
                    self.dialog = Some(Dialog::AutoDelete { set: true, words });
                }
            }
            AutoDo::Import => self.requests.push(UiRequest::ImportAutoActions),
            AutoDo::Export => {
                if let Some(s) = self.auto.set() {
                    let name = format!("{}.{}", s.name, files::EXTENSION);
                    self.requests.push(UiRequest::ExportAutoActions { name });
                }
            }
            AutoDo::Add => {
                let at = self.auto.add();
                self.auto_rename(at);
            }
            AutoDo::Rename => {
                if let [Place::Action(at)] = *self.auto.chosen.as_slice() {
                    self.auto_rename(at);
                }
            }
            AutoDo::Duplicate => self.auto.duplicate(),
            AutoDo::Delete => {
                let words = match (self.auto.steps_chosen(), self.auto.actions_chosen().as_slice()) {
                    (Some((_, s)), _) if s.len() > 1 => format!("Delete the {} chosen commands?", s.len()),
                    (Some(_), _) => "Delete the chosen command?".to_owned(),
                    (None, [a]) => {
                        let name = self.auto.action(*a).map(|a| a.name.clone()).unwrap_or_default();
                        format!("Delete the auto action '{name}'?")
                    }
                    (None, []) => return,
                    (None, many) => format!("Delete the {} chosen auto actions?", many.len()),
                };
                self.dialog = Some(Dialog::AutoDelete { set: false, words });
            }
            AutoDo::MoveTo(n) => self.auto.hand_over(usize::from(n), false),
            AutoDo::CopyTo(n) => self.auto.hand_over(usize::from(n), true),
            AutoDo::Record => self.auto_record(e),
            AutoDo::Play => {
                if let Some(p) = self.auto.chosen.last().copied() {
                    self.auto_play_place(e, t, p);
                }
            }
            AutoDo::Buttons => self.auto.buttons = !self.auto.buttons,
            AutoDo::SettingBar => self.auto.setting_bar = !self.auto.setting_bar,
            AutoDo::CommandBar => self.auto.command_bar = !self.auto.command_bar,
            AutoDo::Named(k) => {
                if let Some((s, a)) = self.auto.find(k) {
                    self.auto_play(e, t, s, a, 0);
                }
            }
        }
        if !matches!(a, AutoDo::Play | AutoDo::Named(_) | AutoDo::Export) {
            e.mark_settings_changed();
        }
        self.bump();
    }

    /// Plays from row `p`: an auto action's whole, or from a command on (read).
    fn auto_play_place(&mut self, e: &mut Editor, t: &mut Touches, p: Place) {
        let (a, from) = match p {
            Place::Action(a) => (a, 0),
            Place::Step(a, s) => (a, s),
        };
        self.auto_play(e, t, self.auto.current, a, from);
    }

    fn auto_set_box(&mut self, e: &Editor, new: bool, name: String) {
        self.dialog = Some(Dialog::AutoSet { new, name });
        self.field = Some((FieldId::DialogName, self.field_text(e, FieldId::DialogName)));
        self.field_selected.clone_from(&self.field);
    }

    /// The set box's OK: a new set of that name, or the shown one renamed.
    pub(crate) fn auto_set_done(&mut self, e: &mut Editor, new: bool, name: &str) {
        let name = files::tidy(name);
        if name.is_empty() {
            return;
        }
        if new {
            self.auto.new_set(&name);
        } else {
            let before = self.auto.keys();
            self.auto.set_mut().name = name;
            self.auto_follow_names(e, &before);
        }
        e.mark_settings_changed();
    }

    /// The deleting question's OK.
    pub(crate) fn auto_delete_done(&mut self, e: &mut Editor, set: bool) {
        if !set {
            self.auto.delete();
        } else if self.auto.sets.len() > 1 && self.auto.current < self.auto.sets.len() {
            self.auto.sets.remove(self.auto.current);
            self.auto.current = self.auto.current.min(self.auto.sets.len() - 1);
            self.auto.chosen.clear();
        }
        e.mark_settings_changed();
    }

    /// Auto action `at`'s name typed on its row, all of it chosen.
    fn auto_rename(&mut self, at: usize) {
        let Some(name) = self.auto.action(at).map(|a| a.name.clone()) else { return };
        self.auto.naming = Some(at);
        self.field = Some((FieldId::AutoName, name));
        self.field_selected.clone_from(&self.field);
        // its row in sight
        let row = self.auto.rows().iter().position(|r| *r == Row::Of(Place::Action(at))).unwrap_or(0) as f32 * ROW;
        let view = self.extents.get(&ScrollId::AutoAction).map_or(0.0, |x| x.1);
        let top = self.scroll.get(&ScrollId::AutoAction).copied().unwrap_or(0.0);
        let to = top.min(row).max(row + ROW - view);
        self.extents.insert(ScrollId::AutoAction, (self.auto.rows().len() as f32 * ROW, view));
        self.scroll.insert(ScrollId::AutoAction, to.max(0.0));
    }

    fn auto_rename_to(&mut self, a: usize, text: &str) {
        let name = files::tidy(text);
        if let Some(a) = self.auto.set_mut().actions.get_mut(a).filter(|_| !name.is_empty()) {
            a.name = name;
        }
    }

    /// The typed name taken (its field's Enter).
    pub(crate) fn auto_name_done(&mut self, e: &mut Editor, text: &str) {
        let Some(a) = self.auto.naming.take() else { return };
        let before = self.auto.keys();
        self.auto_rename_to(a, text);
        self.auto_follow_names(e, &before);
        e.mark_settings_changed();
    }

    /// The names changed from those `before`: the bars' buttons, the shortcuts and Quick Access's items follow.
    fn auto_follow_names(&mut self, e: &mut Editor, before: &[(String, String)]) {
        let after = self.auto.keys();
        let now = |k: &String| before.iter().position(|b| b.0 == *k).and_then(|i| after.get(i)).map(|a| a.0.clone());
        for k in self.quick.sets.iter_mut().flat_map(|s| s.groups.iter_mut().flatten()) {
            if let Some(n) = now(k) {
                *k = n;
            }
        }
        let bar = |kept: &Option<Vec<Vec<String>>>| -> Option<Vec<Vec<String>>> {
            let key = |k: &String| now(k).unwrap_or_else(|| k.clone());
            kept.as_ref().map(|k| k.iter().map(|g| g.iter().map(key).collect()).collect())
        };
        let p = e.prefs();
        let next = crate::prefs::Prefs {
            command_bar: bar(&p.command_bar),
            phone_bar: bar(&p.phone_bar),
            selection_launcher: bar(&p.selection_launcher),
            shortcuts: p.shortcuts.renamed(|k| now(k).unwrap_or_else(|| k.clone())),
            ..p.clone()
        };
        if next != *p {
            e.set_prefs(next);
        }
    }

    /// Row `row` pressed: chosen, played by a second press soon after or, in button mode, at once.
    pub(crate) fn auto_press(&mut self, e: &mut Editor, t: &mut Touches, row: u16) {
        let Some(p) = self.auto.place(row).filter(|_| self.auto.recording.is_none()) else { return };
        if self.auto.buttons {
            self.auto_play_place(e, t, p);
            return;
        }
        let again = self.auto.pressed.is_some_and(|(q, at)| q == p && self.now - at < super::DOUBLE_PRESS);
        self.auto.pressed = if again { None } else { Some((p, self.now)) };
        if again && !t.keys.ctrl && !t.keys.shift {
            self.auto_play_place(e, t, p);
        } else {
            self.auto.choose(p, t.keys.ctrl, t.keys.shift);
        }
        self.bump();
    }

    /// A row's box or its chevron pressed.
    pub(crate) fn auto_box(&mut self, e: &mut Editor, hit: Hit) {
        let (Hit::AutoTick(row) | Hit::AutoAsk(row) | Hit::AutoOpen(row)) = hit else { return };
        let Some(p) = self.auto.place(row) else { return };
        match hit {
            Hit::AutoOpen(_) => self.auto.unfold(p),
            _ if self.auto.recording.is_some() => return,
            _ => self.auto.tick(p, matches!(hit, Hit::AutoAsk(_))),
        }
        e.mark_settings_changed();
        self.bump();
    }

    /// The row under a press that opens the menu is chosen, unless it is among those chosen.
    pub(crate) fn auto_own_menu(&mut self, row: u16) {
        if let Some(p) = self.auto.place(row).filter(|p| !self.auto.chosen.contains(p)) {
            self.auto.chosen = vec![p];
        }
    }

    /// The gap between two rows nearest height `y`, by the rows on the screen: how many are over it.
    fn auto_gap(&self, y: f32) -> Option<usize> {
        let seen = |(r, h): &(R, Hit)| if let Hit::AutoRow(i) = h { Some((r.y, f32::from(*i))) } else { None };
        let (top, i) = self.hits.iter().find_map(seen)?;
        let gap = ((y - top) / ROW + i).round().max(0.0) as usize;
        Some(gap.min(self.auto.rows().len()))
    }

    /// The press on `hit` moved to height `y`: the chosen rows follow it.
    pub(crate) fn auto_follow(&mut self, hit: Hit, start: (f32, f32), y: f32) -> bool {
        if let Some(d) = self.auto.drag.as_mut() {
            *d = y;
            return true;
        }
        let Hit::AutoRow(row) = hit else { return false };
        if self.auto.buttons || self.auto.recording.is_some() || (y - start.1).abs() <= super::SCROLL_SLOP {
            return false;
        }
        self.auto_own_menu(row);
        self.auto.drag = Some(y);
        true
    }

    /// The rows dragged let go.
    pub(crate) fn auto_drop(&mut self, e: &mut Editor, y: f32) {
        if let Some(gap) = self.auto_gap(y) {
            self.auto.drop_at(gap);
            e.mark_settings_changed();
        }
    }

    /// Set file `name` brought in: a set more, shown. False (the user told why) when it can't be read.
    pub(crate) fn import_auto_actions(&mut self, e: &mut Editor, name: &str, bytes: &[u8]) -> bool {
        // (what is recorded goes into the set shown)
        if self.auto.recording.is_some() {
            self.tell("Stop the recording first, then import the set.".to_owned());
            return false;
        }
        match files::read(name, bytes) {
            Ok((set, left)) => {
                let told = match left {
                    0 => None,
                    1 => Some(format!("“{}” is in the list, without 1 command this app doesn't have.", set.name)),
                    n => Some(format!("“{}” is in the list, without {n} commands this app doesn't have.", set.name)),
                };
                self.auto.show_new(set);
                self.scroll.insert(ScrollId::AutoAction, 0.0);
                e.mark_settings_changed();
                if let Some(m) = told {
                    self.tell(m);
                }
                self.bump();
                true
            }
            Err(why) => {
                self.tell(why);
                false
            }
        }
    }

    /// The shown set as our own file, named as `file` is.
    pub(crate) fn auto_action_file(&self, file: &str) -> Vec<u8> {
        let name = files::tidy(file.rsplit_once('.').map_or(file, |(stem, _)| stem));
        let Some(set) = self.auto.set() else { return Vec::new() };
        let name = if name.is_empty() { set.name.clone() } else { name };
        AutoSet { name, ..set.clone() }.to_file()
    }
}

/// An auto action's button, by its key (for the bars and Quick Access): its lasting key, picture and work.
pub(crate) fn button(key: &str) -> Option<(&'static str, Icon, Action)> {
    key_name(key)?;
    let key = bar_tools::lasting(key)?;
    Some((key, Icon::TabAutoAction, Action::Auto(AutoDo::Named(key))))
}

/// The auto actions as lines for the bars' settings.
pub(crate) fn lines(ui: &Ui) -> Vec<Item> {
    let of = |(k, name): (String, String)| {
        button(&k).map(|b| Item { action: Some(b.2), ..line(name, AutoDo::Play, true, false) })
    };
    ui.auto.keys().into_iter().filter_map(of).collect()
}
