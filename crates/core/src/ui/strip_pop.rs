//! A folded dock's icons opening their palettes alone: "Display palette as pop-up" (Window › Palette dock,
//! a line a booth, or the icon's own menu, by the right button or a finger held on it). As shipped an icon
//! opens its whole dock ("as tab", measured); as a pop-up it opens the one palette beside it, and a press
//! outside closes it (read). GUESSES: its frame (a floating window's, without fold and close), its place
//! (beside the icon, as wide as the dock) and height, and that the press outside does nothing else.

use super::docking::{FRAME, MENU_X, MENU_Y, TITLE, menu_mark};
use super::draw::{Align, Out, R};
use super::hits::{Action, Hit};
use super::layout::{self, Booth, Palette, Side, Workspace};
use super::menus::Item;
use super::simple::{HOLD, held_to_drag};
use super::theme::Theme;
use super::{AUTO_MENU, BAR_MENU, ICON_MENU, LAYER_MENU, SCROLL_SLOP, Ui, layers, palettes};
use crate::editor::Editor;
use crate::touch::Touches;

/// The pop-up's room down for a palette whose booth has no height of its own, units (ours).
pub(crate) const ROOM_H: f32 = 420.0;

impl Workspace {
    /// How wide palette `p`'s dock is and how tall its booth, when that is set.
    pub(super) fn home_size(&self, p: Palette) -> Option<(f32, Option<f32>)> {
        let (side, c, booth) = self.home(p)?;
        Some((self.column(side, c)?.width, booth.height))
    }

    /// The docked booth palette `p` belongs to, shown there or hidden, with its side and column.
    fn home(&self, p: Palette) -> Option<(Side, u8, &Booth)> {
        [(Side::Left, &self.left), (Side::Right, &self.right)].into_iter().find_map(|(side, cols)| {
            cols.iter()
                .enumerate()
                .find_map(|(c, col)| col.booths.iter().find(|b| b.all.contains(&p)).map(|b| (side, c as u8, b)))
        })
    }

    /// Whether `p`'s icon opens it as a pop-up now: set so, and its dock folded.
    fn pops(&self, p: Palette) -> bool {
        self.as_pop_up.contains(&p)
            && self.home(p).is_some_and(|(side, c, _)| self.column(side, c).is_some_and(|c| c.collapsed))
    }
}

/// Window › Palette dock's lines, one a booth that shows a palette: the palette that stands for it, its
/// names (measured: two at most, then "..."), and whether its icons open a pop-up.
pub(super) fn booth_lines(w: &Workspace) -> Vec<(Palette, String, bool)> {
    let booths = w.left.iter().chain(&w.right).flat_map(|c| &c.booths);
    booths
        .filter_map(|b| {
            let first = *b.tabs.first()?;
            let mut names: Vec<&str> = b.tabs.iter().take(2).map(|p| p.name()).collect();
            if b.tabs.len() > 2 {
                names.push("...");
            }
            Some((first, names.join(" / "), w.as_pop_up.contains(&first)))
        })
        .collect()
}

/// The icon's own menu (read: its two lines, one ticked).
pub(super) fn icon_menu(ui: &Ui) -> Vec<Item> {
    let Some(p) = ui.icon_menu else { return Vec::new() };
    let pops = ui.work.as_pop_up.contains(&p);
    [("Display palette as tab", false), ("Display palette as pop-up", true)]
        .into_iter()
        .map(|(label, on)| Item {
            label: label.to_owned(),
            keys: "",
            action: Some(Action::PopUp(p, on)),
            enabled: true,
            checked: pops == on,
            sub: Vec::new(),
            separator: false,
        })
        .collect()
}

/// The room of the palette in the pop-up standing at `win`.
pub(super) fn room(win: R) -> R {
    R::new(win.x + FRAME, win.y + TITLE, win.w - 2.0 * FRAME, win.h - TITLE - FRAME)
}

/// The palette open as a pop-up, over the docks: a press outside it closes it, but on the strips' icons,
/// which go on working.
pub(super) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, t: &Touches, th: &Theme) {
    ui.pop_at = None;
    let Some(p) = ui.work.pop else { return };
    let icons: Vec<(R, Hit)> =
        out.hits.iter().filter(|(r, h)| ui.icon_palette(*h, (r.x, r.y)).is_some()).copied().collect();
    let icon = icons.iter().find(|(r, h)| ui.icon_palette(*h, (r.x, r.y)) == Some(p)).map(|i| i.0);
    let by_icon = icon.and_then(|icon| {
        let (side, c, booth) = ui.work.home(p)?;
        let width = ui.work.column(side, c)?.width + 2.0 * FRAME;
        let frame = ui.layout_frame();
        let mut columns = frame.left.iter().chain(&frame.right).map(|c| c.0);
        let strip = columns.find(|r| r.contains(icon.x + icon.w / 2.0, icon.y + icon.h / 2.0))?;
        let h = (TITLE + booth.height.unwrap_or(ROOM_H) + FRAME).min(strip.h);
        let x = if side == Side::Left { strip.right() } else { strip.x - width };
        Some(R::new(x.min(ui.area.right() - width).max(ui.area.x), icon.y.min(strip.bottom() - h), width, h))
    });
    // (opened from a button on a bar: beside that)
    let place = if ui.pop_bar { super::bar_lists::place(out, ui, p) } else { by_icon };
    let Some(win) = place else {
        ui.work.pop = None;
        return;
    };
    ui.pop_at = Some(win);
    out.hit(ui.area, Hit::Backdrop);
    out.hits.extend(icons);
    out.rect(win, th.header);
    out.outline(win, th.splitter, layout::DEVICE_LINE, 0.0);
    out.hit(win, Hit::Block);
    let title = R::new(win.x, win.y, win.w, TITLE);
    let [_, _, bw, bh, gap] = super::build::DESKTOP_TAB_MARK;
    let (mx, my) = (win.x + MENU_X, win.y + MENU_Y + gap);
    if let Some(m) = super::build::palette_menu(p) {
        for row in [0.0, 1.0, 2.0] {
            out.soft_rect(R::new(mx, my + (row - 1.0) * gap, bw, bh), menu_mark(th), 1.0 / ui.density.max(0.1));
        }
        out.hit(R::new(win.x, win.y, MENU_X * 2.0 + bw, TITLE), Hit::MenuTitle(m));
    }
    let name = super::materials::palette_title(ui, p);
    out.system_words(title, name, layout::tab_text(), th.text_dim, Align::Centre);
    palettes::draw(out, ui, e, t, p, room(win), th);
}

impl Ui {
    /// The palette `hit` at `at` is the icon of on a folded dock or the button of on the right strip.
    fn icon_palette(&self, hit: Hit, at: (f32, f32)) -> Option<Palette> {
        match hit {
            // (a folded dock's tabs show on the desktop's strip alone)
            Hit::StripIcon { side, col, booth, tab } | Hit::Tab { side, col, booth, tab } => {
                let icon = matches!(hit, Hit::StripIcon { .. });
                let col = self.work.column(side, col).filter(|c| icon || c.collapsed)?;
                col.booths.get(usize::from(booth))?.tabs.get(usize::from(tab)).copied()
            }
            Hit::Act(Action::ShowMaterial(k)) => {
                let on_strip = self.layout_frame().right.iter().any(|(r, _)| r.contains(at.0, at.1));
                on_strip.then_some(Palette::Material(k))
            }
            _ => None,
        }
    }

    /// The icons of the booth holding `p` open their palettes alone (`on`) or with the whole dock.
    pub(super) fn set_pop_up(&mut self, p: Palette, on: bool) {
        let all = self.work.home(p).map_or_else(|| vec![p], |(_, _, b)| b.all.clone());
        self.work.as_pop_up.retain(|q| !all.contains(q));
        if on {
            self.work.as_pop_up.extend(all);
        }
        self.work.pop = None;
        self.bump();
    }

    /// A folded dock's icon pressed: true when it opened its palette as a pop-up, or closed it; the
    /// pop-up of another icon closes either way.
    pub(super) fn pop_from_icon(&mut self, icon: Hit) -> bool {
        match self.icon_palette(icon, (0.0, 0.0)) {
            Some(p) => self.pop_from_button(p),
            None => false,
        }
    }

    /// The same for the button of palette `p`.
    pub(super) fn pop_from_button(&mut self, p: Palette) -> bool {
        let was = self.work.pop.take();
        self.pop_bar = false;
        let pops = self.work.pops(p);
        if pops && was != Some(p) {
            self.work.pop = Some(p);
        }
        self.bump();
        pops
    }

    /// Whether `hit` has a menu of its own that a finger held on it, or the right button, opens.
    fn has_own_menu(&self, hit: Hit, at: (f32, f32)) -> bool {
        let paper = matches!(hit, Hit::PaperRow | Hit::PaperThumb);
        let row = (paper || matches!(hit, Hit::LayerRow(_) | Hit::LayerThumb(..))) && !self.simple;
        let auto = matches!(hit, Hit::AutoRow(_)) && !self.auto.buttons;
        let own = matches!(hit, Hit::CompRow(_) | Hit::FoundRow(_));
        row || auto || own || self.icon_palette(hit, at).is_some() || self.on_command_bar(at)
    }

    /// Opens what `hit` has for a menu of its own at `at`: a layer's row the layer palette's menu, the
    /// layer chosen (read: a long press on a palette opens its menu), an auto action's the same (read), a folded dock's icon its two lines,
    /// the command bar's button its Delete (read).
    pub(super) fn own_menu(&mut self, e: &mut Editor, hit: Hit, at: (f32, f32)) -> bool {
        if !self.has_own_menu(hit, at) {
            return false;
        }
        let menu = match hit {
            Hit::LayerRow(id) | Hit::LayerThumb(id, _) => {
                if !e.is_selected(id) {
                    layers::select(e, id);
                }
                LAYER_MENU
            }
            Hit::PaperRow | Hit::PaperThumb => {
                e.select_paper();
                LAYER_MENU
            }
            Hit::AutoRow(i) => {
                self.auto_own_menu(i);
                AUTO_MENU
            }
            Hit::CompRow(i) => {
                self.comp_own_menu(e, i);
                super::COMPS_MENU
            }
            Hit::FoundRow(id) => {
                if !e.is_selected(id) {
                    layers::select(e, id);
                }
                super::SEARCH_MENU
            }
            _ if self.on_command_bar(at) => {
                let of = super::build::bar_button_at(self, e, super::bar_settings::Bar::Command, at.0, at.1);
                self.bar_menu_of = of.map(|(g, i, _)| (g as u8, i as u8));
                BAR_MENU
            }
            _ => {
                self.icon_menu = self.icon_palette(hit, at);
                ICON_MENU
            }
        };
        self.menu = None;
        self.toggle_menu(menu, R::new(at.0, at.1, 0.0, 0.0));
        self.bump();
        true
    }

    /// Whether a finger is down on something with a menu of its own, not moved: since when.
    fn holding(&self) -> Option<f64> {
        let p = self.press.filter(|p| p.finger && p.scrolling.is_none())?;
        let still = held_to_drag(HOLD, p.start, p.last, SCROLL_SLOP);
        let dragging = self.dock_drag.is_some() || self.layer_drag.is_some();
        let under = self.menu.is_none() && self.popup.is_none();
        // (the command bar's opens at the lift: a button held is dragged too)
        let own = self.has_own_menu(p.hit, p.start) && !self.on_command_bar(p.start);
        (still && !dragging && under && own).then_some(p.at)
    }

    /// A finger held still long enough by `now` opens the menu of what it is on; its lift then goes
    /// nowhere. True when it did.
    pub(crate) fn held_menu(&mut self, e: &mut Editor, now: f64) -> bool {
        if self.holding().is_none_or(|since| now - since < HOLD) {
            return false;
        }
        let Some(p) = self.press.take() else { return false };
        self.tip = None;
        self.refresh_tip();
        self.row_held = matches!(p.hit, Hit::LayerRow(_) | Hit::LayerThumb(..)).then_some(p);
        self.own_menu(e, p.hit, p.start)
    }

    /// Pointer `id` goes on to (`x`, `y`) after its hold opened a layer's row's menu: moved on without
    /// lifting it drags the row instead, the menu away again (ours: as a system's lists do).
    pub(super) fn held_row_dragged(&mut self, id: u64, x: f32, y: f32) {
        let far =
            |p: &super::Press| (y - p.start.1).abs() > SCROLL_SLOP && (x - p.start.0).abs() < (y - p.start.1).abs();
        if self.press.is_none() && self.row_held.is_some_and(|p| p.id == id && far(&p)) {
            self.press = self.row_held.take();
            self.menu = None;
        }
    }

    /// Seconds until that menu opens.
    pub(super) fn held_menu_in(&self, now: f64) -> Option<f64> {
        self.holding().map(|since| (since + HOLD - now).max(0.01))
    }
}
