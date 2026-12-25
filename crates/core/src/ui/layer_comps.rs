//! The Layer Comps palette: which layers are shown, kept under names in the artwork and gone back to.
//!
//! What it does follows the public manual, and how it looks the manual's pictures: the first row the last
//! document state, a row for each comp with its eye (the one shown), its tick and its name, on the tablet a
//! grip to drag it by; under the list the switch for layers made later, the previous and the next comp, and
//! the comp saved over, added and deleted. `engine::comps` holds them, `editor::comps` makes each change a
//! step to undo.

use super::draw::{Align, Out, R};
use super::hits::{Action, FieldId, Hit, ScrollId};
use super::icons::Icon;
use super::layout::{Palette, TEXT};
use super::menus::Item;
use super::theme::Theme;
use super::{Dialog, Ui, palettes};
use crate::editor::Editor;
use crate::touch::Touches;

/// What the palette's buttons and its menu's lines do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompDo {
    /// Back to how the layers were before a comp was applied.
    Last,
    Previous,
    Next,
    /// The chosen comp asked about and made over with how the layers look now.
    Save,
    Add,
    Rename,
    Duplicate,
    /// The chosen comps asked about and deleted.
    Delete,
    /// Whether layers made from now on show in every comp.
    ShowAdded,
}

/// The palette's own state: the comps chosen, the one being named, the last press on a row, and where the
/// rows dragged are.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Comps {
    chosen: Vec<u128>,
    naming: Option<u128>,
    pressed: Option<(u128, f64)>,
    pub(super) drag: Option<f32>,
}

/// The rows and the bar under them (the manual's pictures at 100 %), and the columns of the eyes and the
/// ticks.
const ROW: f32 = 24.0;
const FOOT: f32 = 25.0;
const COLUMN: f32 = 21.0;

fn row_number(i: usize) -> u16 {
    u16::try_from(i).unwrap_or(u16::MAX)
}

/// The empty box of a row's column `at`.
fn empty(out: &mut Out, at: R, th: &Theme) {
    let k = palettes::TICK_BOX;
    let on_pixels = |v: f32| (v * 3.0).round() / 3.0;
    let b = R::new(on_pixels(at.x + (at.w - k) / 2.0), on_pixels(at.y + (at.h - k) / 2.0), k, k);
    palettes::tick_box(out, b, th.tick_box);
}

/// Draws the palette in `r`.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    let (foot, list) = r.split_bottom(FOOT.min(r.h));
    rows(out, ui, e, list, th);
    out.hline(foot.x, foot.right(), foot.y, th.separator);
    let mut button = |a: CompDo, icon: Icon, x: f32| {
        let at = R::new(x, foot.y, 24.0, foot.h);
        let hit = Hit::Act(Action::Comps(a));
        let on = enabled(ui, e, a);
        if a == CompDo::ShowAdded && e.comps_show_added() {
            out.rect(at, th.chosen);
        } else if on && ui.hover == Some(hit) {
            out.rect(at, th.hover);
        }
        out.icon(at, icon, 16.0, if on { th.icon } else { th.icon_disabled });
        out.hit(at, if on { hit } else { Hit::Block });
    };
    button(CompDo::ShowAdded, Icon::CompAddedLayers, foot.x + 3.0);
    let end = foot.right() - 3.0;
    for (a, icon, from) in [
        (CompDo::Previous, Icon::ChevronUp, 130.0),
        (CompDo::Next, Icon::ChevronDown, 106.0),
        (CompDo::Save, Icon::CompSave, 78.0),
        (CompDo::Add, Icon::CompAdd, 50.0),
        (CompDo::Delete, Icon::FootDelete, 26.0),
    ] {
        button(a, icon, end - from);
    }
    for from in [80.0, 52.0] {
        out.vline(end - from, foot.y + 4.0, foot.bottom() - 4.0, th.separator);
    }
}

fn rows(out: &mut Out, ui: &mut Ui, e: &Editor, list: R, th: &Theme) {
    out.rect(list, th.list);
    out.clip(list);
    let comps = e.comps();
    let content = (comps.list.len() + 1) as f32 * ROW;
    let offset = palettes::scroll_list(out, ui, ScrollId::LayerComps, list, content, th);
    let width = if content > list.h { (list.w - palettes::track_space(ui)).max(0.0) } else { list.w };
    let shown = e.comp_shown();
    let at = |i: usize| R::new(list.x, list.y + i as f32 * ROW - offset, width, ROW - 1.0);
    let name_from = 2.0 * COLUMN + 4.0;
    // how the layers were before a comp was applied: only its eye, never chosen (read)
    let first = at(0);
    out.rect(R::new(first.x, first.bottom(), first.w, 1.0), th.divider);
    let eye = R::new(first.x, first.y, COLUMN, first.h);
    if shown.is_none() {
        out.icon(eye, Icon::Eye, 15.0, th.icon);
    } else {
        empty(out, eye, th);
    }
    out.hit(eye, Hit::Act(Action::Comps(CompDo::Last)));
    let words = |r: R, right: f32| R::new(r.x + name_from, r.y, (r.w - name_from - right).max(0.0), r.h);
    out.text(words(first, 2.0), "Last document state", TEXT, th.text, Align::Left);
    let grip = if ui.desktop { 0.0 } else { 26.0 };
    for (i, c) in comps.list.iter().enumerate() {
        let r = at(i + 1);
        if r.bottom() < list.y || r.y > list.bottom() {
            continue;
        }
        let n = row_number(i);
        out.rect(R::new(r.x, r.bottom(), r.w, 1.0), th.divider);
        out.hit(r, Hit::CompRow(n));
        let chosen = ui.comps.chosen.contains(&c.id);
        if chosen {
            out.rect(R::new(r.x + 2.0 * COLUMN, r.y, (r.w - 2.0 * COLUMN).max(0.0), r.h), th.chosen_row);
        }
        let eye = R::new(r.x, r.y, COLUMN, r.h);
        if shown == Some(c.id) {
            out.icon(eye, Icon::Eye, 15.0, th.icon);
        } else {
            empty(out, eye, th);
        }
        out.hit(eye, Hit::CompEye(n));
        let tick = R::new(eye.right(), r.y, COLUMN, r.h);
        if chosen {
            out.icon(tick, Icon::Check, 13.0, th.text);
        } else {
            empty(out, tick, th);
        }
        out.hit(tick, Hit::CompTick(n));
        for x in [eye.right(), tick.right()] {
            out.vline(x, r.y, r.bottom(), th.divider);
        }
        if grip > 0.0 {
            palettes::layer_handle(out, r, th);
            out.hit(R::new(r.right() - grip, r.y, grip, r.h), Hit::CompGrip(n));
        }
        let name = words(r, grip + 2.0);
        if ui.comps.naming == Some(c.id) && matches!(ui.field, Some((FieldId::CompName, _))) {
            out.rimmed(name, th.focus, th.field, 1.0, 0.0, 0.0);
            out.hit(name, Hit::Field(FieldId::CompName));
            continue;
        }
        // (ours: greyed once none of its layers is left)
        let ink = if e.document().comp_gone(c.id) { th.text_disabled } else { th.text };
        out.text(name, c.name.clone(), TEXT, ink, Align::Left);
    }
    // the rows dragged: a line where they will land (measured in the manual's pictures: red)
    if let Some(gap) = ui.comps.drag.and_then(|y| ui.comp_gap(e, y)) {
        let y = at(gap + 1).y - 1.0;
        out.rect(R::new(list.x, y - 1.0, width, 2.0), palettes::DROP_LINE);
    }
    out.unclip();
}

/// Whether a button or line for `a` is live.
pub(crate) fn enabled(ui: &Ui, e: &Editor, a: CompDo) -> bool {
    // (a page manager shown: no canvas, so nothing to apply them to)
    if matches!(ui.story.shown, super::story::TabKind::Manager { .. }) {
        return false;
    }
    let chosen = || ui.comps.chosen.iter().filter(|id| e.comps().get(**id).is_some()).count();
    match a {
        CompDo::Last => e.comp_shown().is_some(),
        CompDo::Previous => e.document().comp_beside(false).is_some(),
        CompDo::Next => e.document().comp_beside(true).is_some(),
        CompDo::Save | CompDo::Rename => chosen() == 1,
        CompDo::Duplicate | CompDo::Delete => chosen() > 0,
        CompDo::Add | CompDo::ShowAdded => true,
    }
}

fn line(label: &str, a: CompDo, enabled: bool, checked: bool) -> Item {
    Item {
        label: label.to_owned(),
        keys: "",
        action: Some(Action::Comps(a)),
        enabled,
        checked,
        sub: Vec::new(),
        separator: false,
    }
}

fn sep() -> Item {
    Item { action: None, separator: true, ..line("", CompDo::Last, false, false) }
}

/// The names of what the palette does, as its tips and the shortcut list have them.
pub(crate) const fn words(a: CompDo) -> &'static str {
    match a {
        CompDo::Last => "Last document state",
        CompDo::Previous => "Apply previous layer comp",
        CompDo::Next => "Apply next layer comp",
        CompDo::Save => "Save layer comp",
        CompDo::Add => "Add layer comp",
        CompDo::Rename => "Rename layer comp",
        CompDo::Duplicate => "Duplicate layer comp",
        CompDo::Delete => "Delete layer comp",
        CompDo::ShowAdded => "Added layers are visible on all layer comps",
    }
}

/// The palette's own menu (GUESS: what its buttons do; the renaming and the copy are ours).
pub(crate) fn menu(ui: &Ui, e: &Editor) -> Vec<Item> {
    let one = |a: CompDo| line(words(a), a, enabled(ui, e, a), a == CompDo::ShowAdded && e.comps_show_added());
    vec![
        one(CompDo::Previous),
        one(CompDo::Next),
        one(CompDo::Last),
        sep(),
        one(CompDo::Add),
        one(CompDo::Save),
        one(CompDo::Rename),
        one(CompDo::Duplicate),
        one(CompDo::Delete),
        sep(),
        one(CompDo::ShowAdded),
        sep(),
        Item {
            action: Some(Action::HidePalette(Palette::LayerComps)),
            ..line("Hide Layer Comps palette(2)", CompDo::Last, true, false)
        },
    ]
}

impl Ui {
    /// The comps chosen, in the list's order.
    fn comps_chosen(&self, e: &Editor) -> Vec<u128> {
        e.comps().list.iter().map(|c| c.id).filter(|id| self.comps.chosen.contains(id)).collect()
    }

    /// The palette's buttons' and its menu's lines' work.
    pub(crate) fn comp_do(&mut self, e: &mut Editor, a: CompDo) {
        if matches!(self.field, Some((FieldId::CompName, _))) {
            self.field_done(e, true);
        }
        if !enabled(self, e, a) {
            return;
        }
        let chosen = self.comps_chosen(e);
        let name = |id: &u128| e.comps().get(*id).map_or(String::new(), |c| c.name.clone());
        match a {
            CompDo::Last => {
                e.leave_comp();
            }
            CompDo::Previous | CompDo::Next => {
                e.step_comp(a == CompDo::Next);
            }
            CompDo::Save => {
                let words = chosen.first().map(name).unwrap_or_default();
                let words = format!("Save how the layers look now over the layer comp '{words}'?");
                self.dialog = Some(Dialog::CompAsk { save: true, words });
            }
            CompDo::Add => {
                let id = e.add_comp();
                self.comps.chosen = vec![id];
                self.comp_name(e, id);
            }
            CompDo::Rename => {
                if let [id] = *chosen.as_slice() {
                    self.comp_name(e, id);
                }
            }
            CompDo::Duplicate => self.comps.chosen = e.duplicate_comps(&chosen),
            CompDo::Delete => {
                let words = match chosen.as_slice() {
                    [one] => format!("Delete the layer comp '{}'?", name(one)),
                    many => format!("Delete the {} chosen layer comps?", many.len()),
                };
                self.dialog = Some(Dialog::CompAsk { save: false, words });
            }
            CompDo::ShowAdded => {
                e.set_comps_show_added(!e.comps_show_added());
                e.mark_settings_changed();
            }
        }
        self.bump();
    }

    /// The question's OK: the chosen comp saved over (`save`), or the chosen ones deleted.
    pub(crate) fn comp_asked(&mut self, e: &mut Editor, save: bool) {
        let chosen = self.comps_chosen(e);
        if !save {
            e.delete_comps(&chosen);
            self.comps.chosen.clear();
        } else if let [id] = *chosen.as_slice() {
            e.save_comp(id);
        }
    }

    /// Comp `id`'s name typed on its row, all of it chosen, the row in sight.
    fn comp_name(&mut self, e: &Editor, id: u128) {
        let Some((i, c)) = e.comps().index(id).zip(e.comps().get(id)) else { return };
        self.comps.naming = Some(id);
        self.field = Some((FieldId::CompName, c.name.clone()));
        self.field_selected.clone_from(&self.field);
        let row = (i + 1) as f32 * ROW;
        let view = self.extents.get(&ScrollId::LayerComps).map_or(0.0, |x| x.1);
        let top = self.scroll.get(&ScrollId::LayerComps).copied().unwrap_or(0.0);
        self.extents.insert(ScrollId::LayerComps, ((e.comps().list.len() + 1) as f32 * ROW, view));
        self.scroll.insert(ScrollId::LayerComps, top.min(row).max(row + ROW - view).max(0.0));
    }

    /// The typed name taken (its field's Enter).
    pub(crate) fn comp_name_done(&mut self, e: &mut Editor, text: &str) {
        if let Some(id) = self.comps.naming.take() {
            let name: String = text.chars().filter(|c| !c.is_control()).collect();
            e.rename_comp(id, &name);
        }
    }

    /// A row pressed: its eye applies it, its tick chooses it with the others or no more, its name chooses it
    /// alone (with Ctrl and Shift others too); a second press soon after names it (read).
    pub(crate) fn comp_press(&mut self, e: &mut Editor, t: &Touches, hit: Hit) {
        let (Hit::CompEye(n) | Hit::CompTick(n) | Hit::CompRow(n) | Hit::CompGrip(n)) = hit else { return };
        let Some(id) = e.comps().list.get(usize::from(n)).map(|c| c.id) else { return };
        let toggle = |chosen: &mut Vec<u128>| match chosen.iter().position(|c| *c == id) {
            Some(i) => {
                chosen.remove(i);
            }
            None => chosen.push(id),
        };
        match hit {
            Hit::CompEye(_) => {
                e.apply_comp(id);
            }
            Hit::CompTick(_) => toggle(&mut self.comps.chosen),
            _ if t.keys.ctrl => toggle(&mut self.comps.chosen),
            _ if t.keys.shift => {
                // (from the one chosen last)
                let from = self.comps.chosen.last().and_then(|c| e.comps().index(*c)).unwrap_or(0);
                let (a, b) = (from.min(usize::from(n)), from.max(usize::from(n)));
                let last = self.comps.chosen.last().copied();
                let run = e.comps().list.iter().skip(a).take(b - a + 1).map(|c| c.id);
                self.comps.chosen = run.filter(|c| Some(*c) != last).chain(last).collect();
            }
            _ => {
                let again = self.comps.pressed.is_some_and(|(q, at)| q == id && self.now - at < super::DOUBLE_PRESS);
                self.comps.pressed = if again { None } else { Some((id, self.now)) };
                self.comps.chosen = vec![id];
                if again {
                    self.comp_name(e, id);
                }
            }
        }
        self.bump();
    }

    /// The row under a press that opens the menu, or drags, is chosen unless it is among those chosen.
    pub(crate) fn comp_own_menu(&mut self, e: &Editor, row: u16) {
        if let Some(c) = e.comps().list.get(usize::from(row)).filter(|c| !self.comps.chosen.contains(&c.id)) {
            self.comps.chosen = vec![c.id];
        }
    }

    /// The gap between two comps nearest height `y`, by the rows on the screen: how many are over it.
    fn comp_gap(&self, e: &Editor, y: f32) -> Option<usize> {
        let seen = |(r, h): &(R, Hit)| if let Hit::CompRow(i) = h { Some((r.y, f32::from(*i))) } else { None };
        let (top, i) = self.hits.iter().find_map(seen)?;
        let gap = ((y - top) / ROW + i).round().max(0.0) as usize;
        Some(gap.min(e.comps().list.len()))
    }

    /// The press on `hit` moved to height `y`: the chosen comps follow it.
    pub(crate) fn comp_follow(&mut self, e: &Editor, hit: Hit, start: (f32, f32), y: f32) -> bool {
        if let Some(d) = self.comps.drag.as_mut() {
            *d = y;
            return true;
        }
        let (Hit::CompRow(row) | Hit::CompGrip(row)) = hit else { return false };
        if (y - start.1).abs() <= super::SCROLL_SLOP {
            return false;
        }
        self.comp_own_menu(e, row);
        self.comps.drag = Some(y);
        true
    }

    /// The comps dragged let go at height `y`.
    pub(crate) fn comp_drop(&mut self, e: &mut Editor, y: f32) {
        if let Some(gap) = self.comp_gap(e, y) {
            let chosen = self.comps_chosen(e);
            e.move_comps(&chosen, gap);
        }
    }
}
