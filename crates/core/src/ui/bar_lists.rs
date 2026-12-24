//! What Command Bar Settings' other lists put on a bar: a palette that opens beside its button (Pop-up
//! palettes), the palettes' own commands (Options), an auto action that plays (Auto actions) and a colour
//! to draw with (Drawing color).
//!
//! Read: a pop-up palette's button shows the palette near the bar; a colour is chosen in the color
//! settings dialog and named by its RGB values. GUESSES: which options there are, the main and the sub
//! colour as lines of their own, how a colour's button looks, and the pop-up's exact place.

use super::Ui;
use super::auto_action::AutoDo;
use super::bar_settings::BarSettings;
use super::bar_tools::lasting;
use super::docking::{FRAME, TITLE};
use super::draw::{Out, R};
use super::hits::{Action, Hit};
use super::icons::Icon;
use super::layout::{self, Palette};
use super::menus::Item;
use super::strip_pop::ROOM_H;
use super::theme::Theme;
use super::{OVERFLOW_MENU, palettes, quick_access};
use crate::editor::Editor;

/// The keys' beginnings (Quick Access's items' own, so a kept one reads the same in both).
const PALETTE: &str = "palette:";
const OPTION: &str = "option:";
const COLOUR: &str = "colour:";
/// The lists' places among Command Bar Settings' sources.
pub(crate) const PALETTES: usize = 1;
pub(crate) const OPTIONS: usize = 2;
pub(crate) const AUTO_ACTIONS: usize = 4;
pub(crate) const COLOURS: usize = 5;
/// How wide a palette with no dock of its own opens, units, and the Timeline (ours).
const POP_W: f32 = 280.0;
const TIMELINE_W: f32 = 560.0;

/// The button `key` names (none: not one of these lists'): its lasting key, its picture and what it does.
pub(crate) fn button(key: &str) -> Option<(&'static str, Icon, Action)> {
    if let Some(name) = key.strip_prefix(PALETTE) {
        let p = Palette::named(name)?;
        return Some((lasting(key)?, palettes::tab_icon(p), Action::PopPalette(p)));
    }
    if let Some(name) = key.strip_prefix(OPTION) {
        let (_, _, icon, action) = quick_access::options().find(|o| o.0 == name)?;
        return Some((lasting(key)?, icon, action));
    }
    if key.starts_with(super::auto_action::KEY) {
        return super::auto_action::button(key);
    }
    let hex = key.strip_prefix(COLOUR).filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let c = u32::from_str_radix(hex, 16).ok()?;
    Some((colour_key(c)?, Icon::ColourMain, Action::TakeColour(c)))
}

/// The key of the button that does `a`, when it is one of these lists'.
pub(crate) fn key(a: Action) -> Option<&'static str> {
    match a {
        Action::PopPalette(p) => lasting(&format!("{PALETTE}{}", p.name())),
        Action::TakeColour(c) => colour_key(c),
        Action::Auto(AutoDo::Named(k)) => Some(k),
        _ => quick_access::options().find(|o| o.3 == a).and_then(|o| lasting(&format!("{OPTION}{}", o.0))),
    }
}

/// The key of colour `c`'s button.
pub(crate) fn colour_key(c: u32) -> Option<&'static str> {
    lasting(&format!("{COLOUR}{:06X}", c & 0xFF_FFFF))
}

/// The words of one of these buttons (its tip's; none: another's).
pub(crate) fn words(a: Action) -> Option<String> {
    match a {
        Action::PopPalette(p) => Some(p.name().to_owned()),
        Action::Auto(AutoDo::Named(k)) => super::auto_action::key_name(k).map(str::to_owned),
        Action::TakeColour(c) => Some(format!("R{} G{} B{}", (c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF)),
        _ => quick_access::options().find(|o| o.3 == a).map(|o| o.1.to_owned()),
    }
}

/// Command Bar Settings' list `source`: one line for each button.
pub(crate) fn lines(ui: &Ui, e: &Editor, source: usize) -> Vec<Item> {
    let line = |label: &str, action: Action| Item {
        label: label.to_owned(),
        keys: "",
        action: Some(action),
        enabled: true,
        checked: false,
        sub: Vec::new(),
        separator: false,
    };
    match source {
        PALETTES => Palette::all().into_iter().map(|p| line(p.name(), Action::PopPalette(p))).collect(),
        OPTIONS => quick_access::options().map(|o| line(o.1, o.3)).collect(),
        COLOURS => vec![
            line("Main color", Action::TakeColour(e.colour().rgb_hex() & 0xFF_FFFF)),
            line("Sub color", Action::TakeColour(e.sub_colour().rgb_hex() & 0xFF_FFFF)),
            line("Choose a color...", Action::BarColour),
        ],
        AUTO_ACTIONS => super::auto_action::lines(ui),
        _ => Vec::new(),
    }
}

/// Whether Add opens the color settings dialog: Drawing color's own line for it is chosen.
pub(crate) fn chooses(d: &BarSettings) -> bool {
    d.bar != super::bar_settings::Bar::QuickAccess
        && d.source == COLOURS
        && d.chosen.as_deref().is_some_and(|p| p == [2])
}

/// The picture of a button that does `a` in `r`, `size` across: a colour's a tile of it with a line round
/// it, any other's its icon in `ink`.
pub(super) fn picture(out: &mut Out, r: R, icon: Icon, a: Action, size: f32, ink: u32, th: &Theme) {
    let Action::TakeColour(c) = a else { return out.icon(r, icon, size, ink) };
    let side = (size * 0.8).min(r.w - 4.0).min(r.h - 4.0).max(0.0);
    let tile = r.centred(side, side);
    out.rect(tile, c);
    out.outline(tile, th.icon, layout::DEVICE_LINE, 0.0);
}

/// Where palette `p` opens from its button on a bar: under it, over it where there is more room there,
/// as wide and tall as in its dock.
pub(super) fn place(out: &Out, ui: &Ui, p: Palette) -> Option<R> {
    let of = |hit: Hit| out.hits.iter().rev().find(|(_, h)| *h == hit).map(|h| h.0);
    // (a button among those that didn't fit: from their chevron)
    // (opened by its shortcut: from the pointer when it has none)
    let button = of(Hit::Act(Action::PopPalette(p)));
    let from = button.or_else(|| ui.popped_from()).or_else(|| of(Hit::MenuTitle(OVERFLOW_MENU)))?;
    let (width, height) =
        ui.work.home_size(p).unwrap_or((if p == Palette::Timeline { TIMELINE_W } else { POP_W }, None));
    let a = ui.area;
    let w = (width + 2.0 * FRAME).min(a.w);
    let h = TITLE + height.unwrap_or(ROOM_H) + FRAME;
    let (under, over) = (a.bottom() - from.bottom(), from.y - a.y);
    let (y, h) = if under >= h.min(over) {
        (from.bottom(), h.min(under))
    } else {
        let h = h.min(over);
        (from.y - h, h)
    };
    Some(R::new(from.x.min(a.right() - w).max(a.x), y, w, h))
}

impl Ui {
    /// A pop-up palette's button on a bar pressed: its palette opens there, or closes.
    pub(super) fn pop_from_bar(&mut self, p: Palette) {
        let open = self.work.pop == Some(p) && self.pop_bar;
        self.work.pop = (!open).then_some(p);
        self.pop_bar = !open;
        self.pop_from = None;
        self.bump();
    }

    /// `key` put on the bar Command Bar Settings is about, after its chosen button (once: not when it is
    /// there already).
    pub(super) fn bar_add(&mut self, e: &mut Editor, key: &str) {
        let Some(super::Dialog::BarSettings(b)) = self.dialog.as_ref() else { return };
        let at = b.button.map(|(g, i)| (usize::from(g), usize::from(i)));
        let bar = b.bar;
        let mut layout = bar.layout(self.desktop, self.mobile_shown(), e.prefs());
        if layout.iter().flatten().any(|k| k == key) {
            return;
        }
        super::bar_settings::add_button(&mut layout, key, at);
        e.set_prefs(bar.keep(e.prefs(), Some(layout)));
        e.mark_settings_changed();
    }
}
