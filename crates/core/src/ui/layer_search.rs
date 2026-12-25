//! The Search Layer palette: the layers of the kinds ticked, with the words typed in their names, shown as
//! the Layer palette's rows without their folders.
//!
//! What it does follows the public manual, and how it looks the manual's pictures: over the list the kinds
//! with what must be so (the ticked eye) and what is left out (the crossed one), the words, and a bar with the
//! tools for the kind ticked, its new layers and Delete. A row works as the Layer palette's; the order can't be
//! changed here.
//!
//! GUESSES: the kinds beside the two the manual shows (Layer Mask, Text/Balloon) and Vector layer; that no
//! kind ticked shows all; that each of the things included must be so; that every word typed must be in the
//! name; that where no folder of the sort is round the chosen layer, "outside" it leaves nothing out.

use craftstudiopaint_engine::document::{Document, Layer, LayerId, LayerKind};
use serde_json::{Map, Value, json};

use super::draw::{Align, Out, R};
use super::hits::{Action, FieldId, Hit, ScrollId};
use super::icons::Icon;
use super::layout::{Palette, TEXT};
use super::menus::Item;
use super::theme::Theme;
use super::{Ui, bar_tools, palettes};
use crate::editor::Editor;
use crate::layers::{self, LayerAction, LayerPanel};
use crate::ui::adjust::AdjustKind;

/// What the palette's buttons and lists do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SearchDo {
    /// Every kind shown, or one more or fewer (by its place in [`KINDS`]).
    AllKinds,
    Kind(u8),
    /// One of [`INCLUDED`] or [`EXCLUDED`] ticked or not.
    Include(u8),
    Exclude(u8),
    /// The words taken away, or some typed before taken again.
    NoWords,
    Words(u8),
    /// The bar of tools shown, and under the list.
    Bar,
    BarBelow,
}

/// The palette's own state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Search {
    /// The kinds, what must be so and what is left out: a bit for each of their lists' lines.
    kinds: u32,
    include: u32,
    exclude: u32,
    pub(super) words: String,
    /// The words typed before, the last first.
    history: Vec<String>,
    bar: bool,
    bar_below: bool,
}

impl Default for Search {
    fn default() -> Search {
        Search {
            kinds: 0,
            include: 0,
            exclude: 0,
            words: String::new(),
            history: Vec::new(),
            bar: true,
            bar_below: false,
        }
    }
}

/// How many of the words typed before are kept.
const KEPT: usize = 10;

/// A kind of layer: its name, its picture, which layers are of it, the tools for it and its new layers.
struct Kind {
    name: &'static str,
    icon: Icon,
    is: fn(&Layer) -> bool,
    tools: &'static [&'static str],
    new: &'static [(Icon, Action)],
}

const OBJECT: &str = "subTool:Operation\tOperation\tObject";

const fn new_layer(icon: Icon, a: LayerAction) -> (Icon, Action) {
    (icon, Action::Layer(a))
}

fn plain(l: &Layer) -> bool {
    !l.selection && l.tone.is_none()
}

/// The kinds, as their list has them. Their names are kept with the settings.
static KINDS: [Kind; 15] = [
    Kind {
        name: "Raster layer",
        icon: Icon::NewRaster,
        is: |l| l.kind == LayerKind::Raster && plain(l),
        tools: &[],
        new: &[new_layer(Icon::NewRaster, LayerAction::NewLayer)],
    },
    Kind {
        name: "Vector layer",
        icon: Icon::NewVector,
        is: |l| l.kind == LayerKind::Vector,
        tools: &[OBJECT],
        new: &[new_layer(Icon::NewVector, LayerAction::NewVector)],
    },
    Kind { name: "Layer Mask", icon: Icon::Mask, is: |l| l.mask.is_some() && l.frame.is_none(), tools: &[], new: &[] },
    Kind {
        name: "Text/Balloon",
        icon: Icon::ToolText,
        is: |l| matches!(l.kind, LayerKind::Text | LayerKind::Balloon),
        tools: &[OBJECT, "tool:Text", "toolGroup:Comic\tBalloon", "subTool:Comic\tBalloon\tBalloon tail"],
        new: &[],
    },
    Kind {
        name: "Fill layer",
        icon: Icon::NewFillLayer,
        is: |l| l.kind == LayerKind::Fill && plain(l),
        tools: &[],
        new: &[new_layer(Icon::NewFillLayer, LayerAction::NewFill)],
    },
    Kind {
        name: "Gradient layer",
        icon: Icon::NewGradientLayer,
        is: |l| l.kind == LayerKind::Gradient,
        tools: &[OBJECT, "tool:Gradient"],
        new: &[new_layer(Icon::NewGradientLayer, LayerAction::NewGradient)],
    },
    Kind {
        name: "Tone layer",
        icon: Icon::NewToneLayer,
        is: |l| l.tone.is_some(),
        tools: &[OBJECT],
        new: &[new_layer(Icon::NewToneLayer, LayerAction::NewTone)],
    },
    Kind {
        name: "Correction layer",
        icon: Icon::Correction,
        is: |l| l.kind == LayerKind::Correction,
        tools: &[],
        new: &[
            (Icon::NewBrightnessContrast, Action::NewCorrection(AdjustKind::BrightnessContrast)),
            (Icon::NewHueSaturation, Action::NewCorrection(AdjustKind::HueSaturation)),
            (Icon::NewLevelCorrection, Action::NewCorrection(AdjustKind::Levels)),
            (Icon::NewToneCurve, Action::NewCorrection(AdjustKind::ToneCurve)),
        ],
    },
    Kind {
        name: "Focus/Speed lines",
        icon: Icon::FocusLines,
        is: |l| l.kind == LayerKind::Streams,
        tools: &[OBJECT, "toolGroup:Comic\tFocus lines", "toolGroup:Comic\tSpeed lines"],
        new: &[],
    },
    Kind {
        name: "Ruler",
        icon: Icon::ToolRuler,
        is: |l| !l.rulers.is_empty(),
        tools: &[OBJECT, "tool:Ruler"],
        new: &[],
    },
    Kind {
        name: "Image material layer",
        icon: Icon::ImageMaterial,
        is: |l| l.kind == LayerKind::Image,
        tools: &[OBJECT],
        new: &[],
    },
    Kind {
        name: "3D layer",
        icon: Icon::MaterialCube,
        is: |l| l.kind == LayerKind::Model3D,
        tools: &[OBJECT],
        new: &[],
    },
    Kind {
        name: "Selection layer",
        icon: Icon::ToSelectionLayer,
        is: |l| l.selection,
        tools: &[],
        new: &[(Icon::ToSelectionLayer, Action::ToSelectionLayer)],
    },
    Kind {
        name: "Layer folder",
        icon: Icon::Folder,
        is: |l| l.is_folder() && l.frame.is_none(),
        tools: &[],
        new: &[new_layer(Icon::NewFolder, LayerAction::NewFolder)],
    },
    Kind {
        name: "Frame Border folder",
        icon: Icon::FramePanels,
        is: |l| l.frame.is_some(),
        tools: &[OBJECT, "toolGroup:Comic\tFrame border"],
        new: &[(Icon::NewFrameFolder, Action::NewFrameFolder)],
    },
];

/// A condition's name, and whether a layer meets it.
type Condition = (&'static str, fn(&Layer) -> bool);

/// What can be asked of a layer (read).
const INCLUDED: [Condition; 4] = [
    ("Visible layer", |l| l.visible),
    ("Locked layer", |l| l.locked),
    ("Layer with locked transparent pixels", |l| l.lock_alpha),
    ("Reference layer", |l| l.reference),
];

/// What can be left out: those, draft layers and three places (read).
const EXCLUDED: [&str; 8] = [
    "Visible layer",
    "Locked layer",
    "Layer with locked transparent pixels",
    "Reference layer",
    "Draft layer",
    "Outside current folder",
    "Outside current frame folder",
    "Outside current animation folder",
];
const DRAFT: usize = 4;
/// The folders the last three go by.
const PLACES: [fn(&Layer) -> bool; 3] = [|_| true, |l| l.frame.is_some(), |l| l.anim_folder];

fn kind_names() -> Vec<&'static str> {
    KINDS.iter().map(|k| k.name).collect()
}

fn ticked(bits: u32, i: usize) -> bool {
    u32::try_from(i).ok().and_then(|i| bits.checked_shr(i)).is_some_and(|b| b & 1 == 1)
}

fn turn(bits: &mut u32, i: u8, of: usize) {
    if usize::from(i) < of {
        *bits ^= 1_u32.checked_shl(u32::from(i)).unwrap_or(0);
    }
}

/// The folders the chosen layer is in, the outermost first, itself last when it is one (GUESS).
fn round_chosen(layers: &[Layer], id: LayerId) -> Option<Vec<&Layer>> {
    layers.iter().find_map(|l| {
        if l.id == id {
            return Some(if l.is_folder() { vec![l] } else { Vec::new() });
        }
        let mut inside = round_chosen(&l.children, id)?;
        inside.insert(0, l);
        Some(inside)
    })
}

/// Everything in `layers` that `keep` takes, the top first as the Layer palette has them; `within` holds the
/// folders it is in.
fn walk<'a>(
    layers: &'a [Layer],
    within: &mut Vec<LayerId>,
    keep: &dyn Fn(&Layer, &[LayerId]) -> bool,
    out: &mut Vec<&'a Layer>,
) {
    for l in layers.iter().rev() {
        if keep(l, within) {
            out.push(l);
        }
        within.push(l.id);
        walk(&l.children, within, keep, out);
        within.pop();
    }
}

impl Search {
    /// The layers found in `d` with layer `chosen` in hand.
    pub(crate) fn found<'a>(&self, d: &'a Document, chosen: LayerId) -> Vec<&'a Layer> {
        let words: Vec<String> = self.words.split_whitespace().map(str::to_lowercase).collect();
        let round = round_chosen(&d.layers, chosen).unwrap_or_default();
        // (the nearest folder of each sort whose outside is left out)
        let places: Vec<LayerId> = PLACES
            .iter()
            .enumerate()
            .filter(|(i, _)| ticked(self.exclude, DRAFT + 1 + i))
            .filter_map(|(_, is)| round.iter().rev().find(|f| is(f)).map(|f| f.id))
            .collect();
        let keep = |l: &Layer, within: &[LayerId]| {
            let kind = self.kinds == 0 || KINDS.iter().enumerate().any(|(i, k)| ticked(self.kinds, i) && (k.is)(l));
            let all = INCLUDED.iter().enumerate().all(|(i, (_, is))| !ticked(self.include, i) || is(l));
            let none = !INCLUDED.iter().enumerate().any(|(i, (_, is))| ticked(self.exclude, i) && is(l));
            let draft = ticked(self.exclude, DRAFT) && l.draft;
            let inside = places.iter().all(|p| *p == l.id || within.contains(p));
            let name = l.name.to_lowercase();
            kind && all && none && !draft && inside && words.iter().all(|w| name.contains(w.as_str()))
        };
        let mut out = Vec::new();
        walk(&d.layers, &mut Vec::new(), &keep, &mut out);
        out
    }

    /// The one kind ticked.
    fn kind(&self) -> Option<&'static Kind> {
        let mut on = KINDS.iter().enumerate().filter(|(i, _)| ticked(self.kinds, *i)).map(|(_, k)| k);
        on.next().filter(|_| on.next().is_none())
    }

    pub(crate) fn set_words(&mut self, text: &str) {
        self.words = text.chars().filter(|c| !c.is_control()).take(256).collect();
    }

    /// The words typed before get those there now, the last first.
    pub(crate) fn remember(&mut self) {
        let now = self.words.trim().to_owned();
        if now.is_empty() {
            return;
        }
        self.history.retain(|w| *w != now);
        self.history.insert(0, now);
        self.history.truncate(KEPT);
    }

    fn to_json(&self) -> Value {
        let names = |bits: u32, all: &[&str]| -> Vec<String> {
            let on = all.iter().enumerate().filter(|(i, _)| ticked(bits, *i));
            on.map(|(_, n)| (*n).to_owned()).collect()
        };
        json!({
            "kinds": names(self.kinds, &kind_names()),
            "include": names(self.include, &INCLUDED.map(|k| k.0)),
            "exclude": names(self.exclude, &EXCLUDED),
            "history": self.history,
            "bar": self.bar,
            "barBelow": self.bar_below,
        })
    }

    fn read(v: &Value) -> Search {
        let list = |k: &str| {
            let v = v.get(k).and_then(Value::as_array);
            v.into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect::<Vec<_>>()
        };
        let bits = |k: &str, all: &[&str]| {
            let kept = list(k);
            let on = all.iter().enumerate().filter(|(_, n)| kept.iter().any(|k| k == *n));
            on.fold(0, |bits: u32, (i, _)| bits | (1 << i))
        };
        let flag = |k: &str, or: bool| v.get(k).and_then(Value::as_bool).unwrap_or(or);
        Search {
            kinds: bits("kinds", &kind_names()),
            include: bits("include", &INCLUDED.map(|k| k.0)),
            exclude: bits("exclude", &EXCLUDED),
            words: String::new(),
            history: list("history").into_iter().take(KEPT).collect(),
            bar: flag("bar", true),
            bar_below: flag("barBelow", false),
        }
    }
}

/// Keeps the palette's conditions with the settings (nothing while they are as shipped; the words typed
/// aren't kept: GUESS).
pub(crate) fn keep(ui: &Ui, m: &mut Map<String, Value>) {
    let kept = ui.search.to_json();
    if kept != Search::default().to_json() {
        m.insert("layerSearch".into(), kept);
    }
}

pub(crate) fn put_back(ui: &mut Ui, v: &Value) {
    if let Some(s) = v.get("layerSearch") {
        ui.search = Search::read(s);
    }
}

// ---- the palette ----

/// The kinds' row, the words' and the bar's, units (the manual's picture at 100 %).
const KIND_ROW: f32 = 24.0;
const WORDS_ROW: f32 = 29.0;
const BAR: f32 = 30.0;
/// The two buttons beside the kinds.
const BESIDE: f32 = 36.0;
/// The glass with its chevron before the words, the cross after them.
const GLASS: f32 = 36.0;
const CROSS: f32 = 18.0;

/// Draws the palette in `r`.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    let s = ui.search.clone();
    let (kinds, rest) = r.split_top(KIND_ROW.min(r.h));
    let (words, mut list) = rest.split_top(WORDS_ROW.min(rest.h));
    // the kinds, then what must be so and what is left out: each a list under its button
    let row = R::new(kinds.x + 4.0, kinds.y + 3.0, (kinds.w - 8.0).max(0.0), kinds.h - 4.0);
    let first = R::new(row.x, row.y, (row.w - 2.0 * (BESIDE + 3.0)).max(0.0), row.h);
    let frame = |out: &mut Out, b: R, menu: u8, on: bool| {
        let hit = Hit::MenuTitle(menu);
        let fill = if on {
            th.chosen
        } else if ui.hover == Some(hit) {
            th.hover
        } else {
            th.field
        };
        out.rimmed(b, th.button_rim, fill, 1.0, 0.0, 0.0);
        out.icon(R::new(b.right() - 15.0, b.y, 13.0, b.h), Icon::FieldChevronDown, 12.0, th.icon);
        out.hit(b, hit);
    };
    frame(out, first, super::SEARCH_KIND_MENU, false);
    let several = KINDS.iter().enumerate().filter(|(i, _)| ticked(s.kinds, *i)).count();
    let (icon, name) = match s.kind() {
        Some(k) => (Some(k.icon), k.name.to_owned()),
        None if several == 0 => (None, "All layers".to_owned()),
        None => (None, format!("{several} types")),
    };
    let room = R::new(first.x + 4.0, first.y, (first.w - 21.0).max(0.0), first.h);
    match icon {
        Some(icon) => {
            let w = super::build::text_width(&name, TEXT).min((room.w - 20.0).max(0.0));
            let x = room.x + (room.w - w - 20.0).max(0.0) / 2.0;
            out.icon(R::new(x, room.y, 16.0, room.h), icon, 15.0, th.icon);
            out.text(R::new(x + 20.0, room.y, w + 1.0, room.h), name, TEXT, th.text, Align::Left);
        }
        None => out.text(room, name, TEXT, th.text, Align::Centre),
    }
    for (k, (icon, menu, on)) in [
        (Icon::SearchInclude, super::SEARCH_INCLUDE_MENU, s.include != 0),
        (Icon::SearchExclude, super::SEARCH_EXCLUDE_MENU, s.exclude != 0),
    ]
    .into_iter()
    .enumerate()
    {
        let b = R::new(first.right() + 3.0 + k as f32 * (BESIDE + 3.0), row.y, BESIDE, row.h);
        frame(out, b, menu, on);
        out.icon(R::new(b.x + 2.0, b.y, 18.0, b.h), icon, 16.0, th.icon);
    }
    // the words
    let field = R::new(words.x + 4.0, words.y + 2.0, (words.w - 8.0).max(0.0), words.h - 4.0);
    out.rimmed(field, th.button_rim, th.field, 1.0, 0.0, 0.0);
    let glass = R::new(field.x, field.y, GLASS.min(field.w), field.h);
    out.icon(R::new(glass.x + 2.0, glass.y, 18.0, glass.h), Icon::Magnifier, 16.0, th.icon);
    let past = !s.history.is_empty();
    let ink = if past { th.icon } else { th.icon_disabled };
    out.icon(R::new(glass.x + 21.0, glass.y, 12.0, glass.h), Icon::FieldChevronDown, 11.0, ink);
    out.hit(glass, if past { Hit::MenuTitle(super::SEARCH_WORDS_MENU) } else { Hit::Block });
    let typed = R::new(glass.right(), field.y, (field.w - glass.w - CROSS).max(0.0), field.h);
    let typing = ui.field.as_ref().filter(|f| f.0 == FieldId::LayerSearch).map(|f| f.1.clone());
    match typing.or_else(|| (!s.words.is_empty()).then(|| s.words.clone())) {
        Some(t) => out.text(typed, t, TEXT, th.text, Align::Left),
        None => out.text(typed, "Type search keywords", TEXT, th.text_dim, Align::Left),
    }
    out.hit(typed, Hit::Field(FieldId::LayerSearch));
    let cross = R::new(field.right() - CROSS, field.y, CROSS, field.h);
    let some = !s.words.is_empty();
    out.icon(cross, Icon::Close, 10.0, if some { th.icon } else { th.icon_disabled });
    out.hit(cross, if some { Hit::Act(Action::Search(SearchDo::NoWords)) } else { Hit::Block });
    if s.bar {
        let (bar, rest) =
            if s.bar_below { list.split_bottom(BAR.min(list.h)) } else { list.split_top(BAR.min(list.h)) };
        list = rest;
        tool_bar(out, ui, e, s.kind(), bar, th);
    }
    out.rect(list, th.list);
    let found = s.found(e.document(), e.layer());
    let rows = found.into_iter().map(|l| layers::layer_row(e, 0, l)).collect();
    let panel = LayerPanel {
        rows,
        modes: Vec::new(),
        mode: 0,
        opacity: 0.0,
        buttons: Vec::new(),
        text: None,
        palette: None,
        paper: false,
    };
    palettes::layer_list(out, ui, e, &panel, list, ScrollId::LayerSearch, false, th);
}

/// The bar: the ticked kind's tools and its new layers (none with several ticked: read), Delete at the right.
fn tool_bar(out: &mut Out, ui: &Ui, e: &Editor, kind: Option<&'static Kind>, bar: R, th: &Theme) {
    let step = 24.0;
    let mut x = bar.x + 4.0;
    let end = bar.right() - 4.0 - step;
    let button = |out: &mut Out, x: f32, icon: Icon, a: Action, lit: bool, on: bool| {
        let at = R::new(x, bar.y + (bar.h - 24.0) / 2.0, step, 24.0);
        let hit = Hit::Act(a);
        if lit {
            out.rect(at, th.chosen);
        } else if on && ui.hover == Some(hit) {
            out.rect(at, th.hover);
        }
        out.icon(at, icon, 18.0, if on { th.icon } else { th.icon_disabled });
        out.hit(at, if on { hit } else { Hit::Block });
    };
    if let Some(kind) = kind {
        let tools: Vec<_> =
            kind.tools.iter().filter(|k| bar_tools::there(e, k)).filter_map(|k| bar_tools::button(k)).collect();
        for (key, icon, a) in &tools {
            if x + step > end {
                break;
            }
            button(out, x, *icon, *a, bar_tools::in_hand(ui, e, key), true);
            x += step;
        }
        if !tools.is_empty() && !kind.new.is_empty() {
            out.vline(x + 3.0, bar.y + 5.0, bar.bottom() - 5.0, th.separator);
            x += 6.0;
        }
        for (icon, a) in kind.new {
            if x + step > end {
                break;
            }
            button(out, x, *icon, *a, false, super::build::command_enabled(ui, e, *a));
            x += step;
        }
    }
    let delete = Action::Layer(LayerAction::Delete);
    button(out, end, Icon::FootDelete, delete, false, super::build::command_enabled(ui, e, delete));
}

fn line(label: impl Into<String>, a: SearchDo, checked: bool) -> Item {
    Item {
        label: label.into(),
        keys: "",
        action: Some(Action::Search(a)),
        enabled: true,
        checked,
        sub: Vec::new(),
        separator: false,
    }
}

fn sep() -> Item {
    Item { action: None, enabled: false, separator: true, ..line("", SearchDo::NoWords, false) }
}

/// The lists under the palette's buttons: the kinds, what must be so, what is left out, the words typed before.
pub(crate) fn list_menu(ui: &Ui, menu: u8) -> Vec<Item> {
    let s = &ui.search;
    let lines = |names: Vec<&str>, bits: u32, a: fn(u8) -> SearchDo| -> Vec<Item> {
        names.into_iter().enumerate().map(|(i, n)| line(n, a(i as u8), ticked(bits, i))).collect()
    };
    match menu {
        super::SEARCH_KIND_MENU => {
            let mut v = vec![line("All layers", SearchDo::AllKinds, s.kinds == 0), sep()];
            v.extend(lines(kind_names(), s.kinds, SearchDo::Kind));
            v
        }
        super::SEARCH_INCLUDE_MENU => lines(INCLUDED.iter().map(|k| k.0).collect(), s.include, SearchDo::Include),
        super::SEARCH_EXCLUDE_MENU => lines(EXCLUDED.to_vec(), s.exclude, SearchDo::Exclude),
        _ => lines(s.history.iter().map(String::as_str).collect(), 0, SearchDo::Words),
    }
}

/// The palette's own menu: the layers' lines, then the bar's and its hiding (GUESS: how they are ordered).
pub(crate) fn menu(ui: &Ui, layer_lines: Vec<Item>) -> Vec<Item> {
    let mut v = layer_lines;
    v.extend([
        sep(),
        line("Show command bar", SearchDo::Bar, ui.search.bar),
        line("Set command bar below list(Q)", SearchDo::BarBelow, ui.search.bar_below),
        sep(),
        Item {
            action: Some(Action::HidePalette(Palette::LayerSearch)),
            ..line("Hide Search Layer palette(F)", SearchDo::NoWords, false)
        },
    ]);
    v
}

impl Ui {
    pub(crate) fn search_do(&mut self, e: &mut Editor, a: SearchDo) {
        if matches!(self.field, Some((FieldId::LayerSearch, _))) {
            self.field_done(e, a != SearchDo::NoWords);
        }
        let s = &mut self.search;
        match a {
            SearchDo::AllKinds => s.kinds = 0,
            SearchDo::Kind(i) => turn(&mut s.kinds, i, KINDS.len()),
            SearchDo::Include(i) => turn(&mut s.include, i, INCLUDED.len()),
            SearchDo::Exclude(i) => turn(&mut s.exclude, i, EXCLUDED.len()),
            SearchDo::NoWords => s.words.clear(),
            SearchDo::Words(i) => {
                if let Some(w) = s.history.get(usize::from(i)).cloned() {
                    s.words = w;
                    s.remember();
                }
            }
            SearchDo::Bar => s.bar = !s.bar,
            SearchDo::BarBelow => s.bar_below = !s.bar_below,
        }
        self.scroll.insert(ScrollId::LayerSearch, 0.0);
        e.mark_settings_changed();
        self.bump();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(id: LayerId, name: &str, kind: LayerKind, children: Vec<Layer>) -> Layer {
        Layer { id, name: name.into(), kind, children, ..Document::new(4, 4, 72).layers.remove(0) }
    }

    /// From the top: a folder (5) of a draft vector layer (4) and a frame folder (3) of a locked text (2), then
    /// a raster layer (1).
    fn document() -> Document {
        let mut d = Document::new(4, 4, 72);
        let text = Layer { locked: true, ..layer(2, "Hello World", LayerKind::Text, Vec::new()) };
        let frame = Layer {
            frame: Some(craftstudiopaint_engine::frames::FrameBorder::new(Vec::new(), 1.0)),
            ..layer(3, "Frame", LayerKind::Folder, vec![text])
        };
        let ink = Layer { draft: true, visible: false, ..layer(4, "Ink", LayerKind::Vector, Vec::new()) };
        d.layers = vec![
            layer(1, "Paint", LayerKind::Raster, Vec::new()),
            layer(5, "World of ink", LayerKind::Folder, vec![frame, ink]),
        ];
        d
    }

    fn found(s: &Search, chosen: LayerId) -> Vec<LayerId> {
        s.found(&document(), chosen).iter().map(|l| l.id).collect()
    }

    fn kinds(names: &[&str]) -> Search {
        Search::read(&json!({ "kinds": names }))
    }

    #[test]
    fn all_layers_in_shut_folders_too_show_from_the_top_till_a_kind_is_ticked() {
        assert_eq!(found(&Search::default(), 1), [5, 4, 3, 2, 1]);
        assert_eq!(found(&kinds(&["Vector layer"]), 1), [4]);
        assert_eq!(found(&kinds(&["Text/Balloon", "Raster layer"]), 1), [2, 1]);
        assert_eq!(found(&kinds(&["Layer folder"]), 1), [5]);
        assert_eq!(found(&kinds(&["Frame Border folder"]), 1), [3]);
        assert!(found(&kinds(&["Layer Mask"]), 1).is_empty());
    }

    #[test]
    fn every_word_typed_is_in_the_name_in_any_letters() {
        let mut s = Search::default();
        s.set_words(" world ");
        assert_eq!(found(&s, 1), [5, 2]);
        s.set_words("INK wor");
        assert_eq!(found(&s, 1), [5]);
        s.set_words("nothing");
        assert!(found(&s, 1).is_empty());
    }

    #[test]
    fn what_is_included_must_be_so_and_what_is_excluded_not() {
        let with = |k: &str, names: &[&str]| Search::read(&json!({ k: names }));
        assert_eq!(found(&with("include", &["Locked layer"]), 1), [2]);
        assert_eq!(found(&with("include", &["Locked layer", "Reference layer"]), 1), [0; 0]);
        assert_eq!(found(&with("exclude", &["Visible layer"]), 1), [4]);
        assert_eq!(found(&with("exclude", &["Draft layer", "Locked layer"]), 1), [5, 3, 1]);
        // the places go by the layer chosen
        let folder = with("exclude", &["Outside current folder"]);
        assert_eq!(found(&folder, 2), [3, 2]);
        assert_eq!(found(&folder, 4), [5, 4, 3, 2]);
        assert_eq!(found(&folder, 1), [5, 4, 3, 2, 1], "in no folder: nothing is outside it");
        assert_eq!(found(&with("exclude", &["Outside current frame folder"]), 2), [3, 2]);
        assert_eq!(found(&with("exclude", &["Outside current animation folder"]), 2).len(), 5);
    }

    #[test]
    fn the_conditions_and_the_last_words_are_kept_and_unknown_ones_left_out() {
        let mut s = kinds(&["Vector layer", "No such kind"]);
        for w in ["one", "two", " ", "one"] {
            s.set_words(w);
            s.remember();
        }
        assert_eq!(s.history, ["one", "two"]);
        turn(&mut s.exclude, 7, EXCLUDED.len());
        turn(&mut s.exclude, 8, EXCLUDED.len());
        let back = Search::read(&s.to_json());
        assert_eq!(back, Search { words: String::new(), ..s });
        assert_eq!(Search::read(&json!({ "kinds": 3, "history": [1, "a"], "bar": "no" })).history, ["a"]);
    }

    #[test]
    fn every_kinds_tools_are_there_under_the_names_it_has_them_by() {
        let e = Editor::new(Document::new(8, 8, 72));
        for key in KINDS.iter().flat_map(|k| k.tools) {
            assert!(bar_tools::there(&e, key) && bar_tools::button(key).is_some(), "{key}");
        }
    }
}
