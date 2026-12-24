//! The Align/Distribute palette and its lines in the Edit menu: what to go by, the ways to line the chosen
//! layers up, to share them out and to make the gaps between them the same (`crate::editor::aligning` does
//! the work). Laid out after the public manual's picture of the palette, which stands at 100 %.

use super::Ui;
use super::draw::{Align, Out, R};
use super::hits::{Action, Hit, ScrollId};
use super::icons::Icon;
use super::layout::TEXT;
use super::menus::Item;
use super::theme::Theme;
use crate::editor::Editor;
use crate::editor::aligning::{AlignBase, AlignSettings, Arrange, Edge};

/// What the palette's buttons and the menu's lines do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlignAction {
    Do(Arrange),
    Base(AlignBase),
    /// Align to text pixels, Align to vector paths: their ticks.
    TextPixels,
    Paths,
}

/// The palette's rows, units from its top: the middle of a line of words, or a row of buttons' top.
const BASE: f32 = 9.0;
const BASE_NAME: f32 = 43.0;
const ALIGN_WORDS: f32 = 70.0;
const ALIGN_ROW: f32 = 78.0;
const SHARE_WORDS: f32 = 119.0;
const SHARE_ROW: f32 = 128.0;
const EVEN_WORDS: f32 = 170.0;
const EVEN_ROW: f32 = 180.0;
const TICKS: [f32; 2] = [213.0, 237.0];
const FOOT: f32 = 263.0;
/// The buttons' height, the gap between two, and the room either side of a row's middle line; a row's
/// inset from the palette's sides.
const BUTTON: f32 = 26.0;
const GAP: f32 = 3.0;
const MIDDLE: f32 = 5.0;
const INSET: f32 = 10.0;
/// The bases' strip, as wide as it stands in the picture, its list's chevron's part of it.
const STRIP: (f32, f32) = (131.0, 22.0);
const CHEVRON: f32 = 15.0;
const TICK: f32 = 14.0;

/// The palette's rows of six: three ways across, three down (its Distribute row the other way round).
const ALIGNS: [Edge; 6] =
    [Edge::Left, Edge::HorizontalCentre, Edge::Right, Edge::Top, Edge::VerticalCentre, Edge::Bottom];
const SHARES: [Edge; 6] =
    [Edge::Top, Edge::VerticalCentre, Edge::Bottom, Edge::Left, Edge::HorizontalCentre, Edge::Right];

fn icon(how: Arrange) -> Icon {
    match how {
        Arrange::Align(Edge::Top) => Icon::EdgesTop,
        Arrange::Align(Edge::Bottom) => Icon::EdgesBottom,
        Arrange::Align(Edge::Left) => Icon::EdgesLeft,
        Arrange::Align(Edge::Right) => Icon::EdgesRight,
        Arrange::Align(Edge::VerticalCentre) => Icon::EdgesVerticalCentres,
        Arrange::Align(Edge::HorizontalCentre) => Icon::EdgesHorizontalCentres,
        Arrange::Distribute(Edge::Top) => Icon::DistributeTop,
        Arrange::Distribute(Edge::Bottom) => Icon::DistributeBottom,
        Arrange::Distribute(Edge::Left) => Icon::DistributeLeft,
        Arrange::Distribute(Edge::Right) => Icon::DistributeRight,
        Arrange::Distribute(Edge::VerticalCentre) => Icon::DistributeVerticalCentres,
        Arrange::Distribute(Edge::HorizontalCentre) => Icon::DistributeHorizontalCentres,
        Arrange::Space(true) => Icon::SpaceDown,
        Arrange::Space(false) => Icon::SpaceAcross,
    }
}

fn base_icon(b: AlignBase) -> Icon {
    match b {
        AlignBase::Objects => Icon::BaseObjects,
        AlignBase::Canvas => Icon::BaseCanvas,
        AlignBase::Selection => Icon::BaseSelection,
        AlignBase::Guide => Icon::BaseGuide,
        AlignBase::Auto => Icon::BaseAuto,
    }
}

/// The base's name under its strip: Auto's with what it goes by now.
fn base_words(e: &Editor) -> String {
    match e.align_settings().base {
        AlignBase::Auto => format!("Auto: {}", e.align_base_now().name()),
        b => b.name().to_owned(),
    }
}

/// `n` buttons side by side in `r`.
fn split(r: R, n: usize) -> impl Iterator<Item = R> {
    let w = (r.w - GAP * n.saturating_sub(1) as f32) / n.max(1) as f32;
    (0..n).map(move |k| R::new(r.x + k as f32 * (w + GAP), r.y, w, r.h))
}

fn button(out: &mut Out, ui: &Ui, r: R, how: Arrange, th: &Theme) {
    let hit = Hit::Act(Action::Align(AlignAction::Do(how)));
    let fill = if ui.hover == Some(hit) { th.hover } else { th.field };
    out.rimmed(r, th.button_rim, fill, 1.0, 0.0, 0.0);
    out.icon(r, icon(how), 18.0, th.icon);
    out.hit(r, hit);
}

/// Draws the palette in `r`.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    let top = r.y - super::palettes::scroll_list(out, ui, ScrollId::Align, r, FOOT, th);
    let room = if FOOT > r.h { 12.0 } else { INSET };
    let (left, width) = (r.x + INSET, (r.w - INSET - room).max(0.0));
    let words = |out: &mut Out, y: f32, s: &str, align: Align| {
        out.text(R::new(left, top + y - 9.0, width, 18.0), s, TEXT, th.text, align);
    };
    let s = e.align_settings();
    // what to go by: its words, five joined buttons and their list's chevron, its name under them
    let label = "Alignment base";
    let strip_w = STRIP.0.min(width - super::build::text_width(label, TEXT) - 6.0).max(STRIP.0 * 0.6);
    let strip = R::new(left + width - strip_w, top + BASE, strip_w, STRIP.1);
    out.text(R::new(left, strip.y, (strip.x - left - 2.0).max(0.0), strip.h), label, TEXT, th.text, Align::Left);
    out.rimmed(strip, th.button_rim, th.field, 1.0, 0.0, 0.0);
    let cell = (strip.w - CHEVRON) / AlignBase::ALL.len() as f32;
    for (k, b) in AlignBase::ALL.into_iter().enumerate() {
        let at = R::new(strip.x + k as f32 * cell, strip.y, cell, strip.h);
        let hit = Hit::Act(Action::Align(AlignAction::Base(b)));
        if b == s.base {
            out.rect(at.inset(1.0), th.chosen);
        } else if ui.hover == Some(hit) {
            out.rect(at.inset(1.0), th.hover);
        }
        out.icon(at, base_icon(b), 16.0_f32.min(cell - 2.0), th.icon);
        out.vline(at.right(), strip.y, strip.bottom(), th.button_rim);
        out.hit(at, hit);
    }
    let chevron = R::new(strip.right() - CHEVRON, strip.y, CHEVRON, strip.h);
    out.icon(chevron, Icon::FieldChevronDown, 12.0, th.icon);
    out.hit(chevron, Hit::MenuTitle(super::ALIGN_BASE_MENU));
    words(out, BASE_NAME, &base_words(e), Align::Right);
    // the ways to line up and to share out: three across and three down either side of a line
    let halves = |y: f32| {
        let half = (width - 2.0 * MIDDLE) / 2.0;
        let row = |x: f32| split(R::new(x, top + y, half, BUTTON), 3);
        row(left).chain(row(left + half + 2.0 * MIDDLE))
    };
    for (name, at, y, edges, how) in [
        ("Align", ALIGN_WORDS, ALIGN_ROW, ALIGNS, Arrange::Align as fn(Edge) -> Arrange),
        ("Distribute", SHARE_WORDS, SHARE_ROW, SHARES, Arrange::Distribute as fn(Edge) -> Arrange),
    ] {
        words(out, at, name, Align::Left);
        for (b, edge) in halves(y).zip(edges) {
            button(out, ui, b, how(edge), th);
        }
        out.vline(left + width / 2.0, top + y, top + y + BUTTON, th.separator);
    }
    words(out, EVEN_WORDS, "Distribute evenly", Align::Left);
    for (b, down) in split(R::new(left, top + EVEN_ROW, width, BUTTON), 2).zip([true, false]) {
        button(out, ui, b, Arrange::Space(down), th);
    }
    // the two ticks
    let ticks = [
        ("Align to text pixels", s.text_pixels, AlignAction::TextPixels),
        ("Align to vector paths", s.paths, AlignAction::Paths),
    ];
    for ((name, on, act), y) in ticks.into_iter().zip(TICKS) {
        let row = R::new(left, top + y, width, 18.0);
        let b = R::new(row.x, row.y + (row.h - TICK) / 2.0, TICK, TICK);
        out.rimmed(b, th.button_rim, th.field, 1.0, 0.0, 0.0);
        if on {
            out.icon(b, Icon::Check, 13.0, th.text);
        }
        out.text(
            R::new(b.right() + 6.0, row.y, (row.w - TICK - 6.0).max(0.0), row.h),
            name,
            TEXT,
            th.text,
            Align::Left,
        );
        out.hit(row, Hit::Act(Action::Align(act)));
    }
}

fn line(label: &str, a: AlignAction, checked: bool) -> Item {
    Item {
        label: label.to_owned(),
        keys: "",
        action: Some(Action::Align(a)),
        enabled: true,
        checked,
        sub: Vec::new(),
        separator: false,
    }
}

fn sep() -> Item {
    Item {
        label: String::new(),
        keys: "",
        action: None,
        enabled: false,
        checked: false,
        sub: Vec::new(),
        separator: true,
    }
}

/// Whether a button running `a` shows lit: the base gone by, a tick that is on.
pub(crate) fn on(e: &Editor, a: AlignAction) -> bool {
    let s = e.align_settings();
    match a {
        AlignAction::Do(_) => false,
        AlignAction::Base(b) => s.base == b,
        AlignAction::TextPixels => s.text_pixels,
        AlignAction::Paths => s.paths,
    }
}

/// The bases' lines, the chosen one ticked (the palette's list too).
pub(crate) fn base_menu(e: &Editor) -> Vec<Item> {
    let now = e.align_settings().base;
    AlignBase::ALL.into_iter().map(|b| line(b.line(), AlignAction::Base(b), b == now)).collect()
}

/// Edit > Align/Distribute's lines (read; where its separators stand: GUESS, between the kinds).
pub(crate) fn items(e: &Editor) -> Vec<Item> {
    let s = e.align_settings();
    let mut v = Vec::new();
    for how in Arrange::ALL {
        if matches!(how, Arrange::Distribute(Edge::Top) | Arrange::Space(true)) {
            v.push(sep());
        }
        v.push(line(how.name(), AlignAction::Do(how), false));
    }
    v.push(sep());
    v.extend(base_menu(e));
    v.push(sep());
    v.push(line("Align to text pixels", AlignAction::TextPixels, s.text_pixels));
    v.push(line("Align to vector paths", AlignAction::Paths, s.paths));
    v
}

/// The palette's own menu (GUESS: the same lines, and its hiding as the others').
pub(crate) fn menu(e: &Editor) -> Vec<Item> {
    let mut v = items(e);
    v.push(sep());
    v.push(Item {
        label: "Hide Align/Distribute palette(1)".to_owned(),
        action: Some(Action::HidePalette(super::layout::Palette::AlignDistribute)),
        ..sep()
    });
    if let Some(l) = v.last_mut() {
        (l.enabled, l.separator) = (true, false);
    }
    v
}

impl Ui {
    pub(crate) fn align_action(&mut self, e: &mut Editor, a: AlignAction) {
        let s = e.align_settings();
        match a {
            AlignAction::Do(how) => {
                if let Err(why) = e.arrange(how) {
                    self.tell(why.words());
                }
            }
            AlignAction::Base(base) => e.set_align_settings(AlignSettings { base, ..s }),
            AlignAction::TextPixels => e.set_align_settings(AlignSettings { text_pixels: !s.text_pixels, ..s }),
            AlignAction::Paths => e.set_align_settings(AlignSettings { paths: !s.paths, ..s }),
        }
        self.bump();
    }
}
