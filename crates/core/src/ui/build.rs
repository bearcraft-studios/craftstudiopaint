//! Lays a frame out: the menu bar, the command bar, the docks' columns with their headers, booths
//! and tabs (each palette's inside is `palettes.rs`), the canvas window's bars, then whatever is
//! open over them (a menu, a list, a dialog).

use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::scene3d::Primitive;

use super::adjust::AdjustKind;
use super::align::AlignAction;
use super::animation::AnimAction;
use super::draw::{Align, Out, R, Shape};
use super::hits::{Action, FieldId, Hit, ScrollId, SliderId};
use super::icons::Icon;
use super::importing::ImportFrom;
use super::layout::{self, Column, LayoutKind, Palette, Side};
use super::menus::{self, Item};
use super::story::StoryAction;
use super::theme::{Theme, ThemeKind};
use super::{
    APP_MENU, APPROX_MENU, BLEND_MENU, COLOUR_SET_MENU, DOC_MENU, FileKind, GROUP_MENU, HISTORY_MENU, INFO_MENU,
    LAYER_MENU, LOGO_MENU, OVERFLOW_MENU, OpenMenu, SAVE_MENU, SUB_MENU, Ui, bar_menu, palettes,
};
use crate::commands::Command;
use crate::editor::Editor;
use crate::editor::acting::Act;
use crate::editor::aligning::{AlignBase, Arrange, Edge};
use crate::layers::LayerAction;
use crate::touch::Touches;

/// How wide `text` is at `size` in the palettes' and dialogs' words' face, units.
pub fn text_width(text: &str, size: f32) -> f32 {
    craftstudiopaint_engine::text::words_advance(text, size)
}

/// `text` as it is where it fits `room` units at `size`, else as much of its start as does with "…" after it.
pub(super) fn words_within(text: &str, size: f32, room: f32) -> String {
    if text_width(text, size) <= room {
        return text.to_owned();
    }
    let room = room - text_width("…", size);
    let ends = text.char_indices().map(|(i, _)| i).take_while(|i| text_width(&text[..*i], size) <= room);
    format!("{}…", text[..ends.last().unwrap_or(0)].trim_end())
}

/// How wide `text` is at `size` in the system's interface face (the menus, the tabs, the titles and
/// the tips), units, each letter's own advance without pair kerning (as they are measured).
pub fn text_width_unkerned(text: &str, size: f32) -> f32 {
    craftstudiopaint_engine::text::interface_advance_unkerned(text, size)
}

/// The menu bar's titles' boxes, edge to edge, and where each title's words start in its box
/// (measured at 150 %: the boxes from 5, 63, 125, 219, 334, 408, 487, 557, 628 and 726 px to 795
/// px, the words 16 to 18 px in).
const TITLE_EDGES: [f32; 11] = [5.0, 63.0, 125.0, 219.0, 334.0, 408.0, 487.0, 557.0, 628.0, 726.0, 795.0];
const TITLE_WORDS: f32 = 17.3 / 1.5;
/// The tablet app's menu bar (measured, its units): the logo's box from 2 to 46 and the titles' boxes
/// edge to edge after it to 544.8 (lit: the logo 5 to 114 px, File 115 to 204, Edit 205 to 301,
/// Layer 615 to 734; the others' edges 22 px before their words), each title's words 8.8 in from its
/// box's left, as big as the menus' lines (capitals 24 px), the logo's picture's ink 43 x 41 px (ours
/// the app's mark, as wide: 17.2 units).
const TABLET_TITLE_EDGES: [f32; 12] = [2.0, 46.0, 82.0, 120.8, 168.0, 246.0, 294.0, 345.6, 391.6, 436.8, 502.4, 544.8];
const TABLET_TITLE_WORDS: f32 = 8.8;
const TABLET_LOGO: f32 = 17.2;
/// The tablet app's palette menu mark on a tab row: its middle bar's centre (in from the row's left,
/// down from its top), each bar's width and height and the bars' pitch (measured: x 18-35 px, bars
/// from 228, 235.5 and 243 px with the row from 209, in a column from 1 px).
const TAB_MENU_MARK: [f32; 5] = [10.4, 11.1, 7.2, 1.0, 3.0];
/// The desktop's, the same way (px at 150 %).
pub(crate) const DESKTOP_TAB_MARK: [f32; 5] = [16.5 / 1.5, 16.25 / 1.5, 10.4 / 1.5, 1.0, 3.0];
/// How much lower than the middle of the room over the tab's band the desktop's tabs' icons and names
/// stand (measured at 150 %: "Tool Group", "Navigator" and "Layer" 2 px lower than there, their icons
/// 3 px).
pub(crate) const DESKTOP_TAB_DOWN: [f32; 2] = [3.0 / 1.5, 2.0 / 1.5];
/// Where the tablet app's palette menus hang from their tab row, in px: the panel's left rim 2 px in
/// from the booth's first pixel and its top 51 px under the row's top (measured upright and in
/// landscape: the tool group palette's menu 105-766 from 260 px, the booth from 103 and its tab row
/// from 209).
pub(crate) const TABLET_PALETTE_MENU: [f32; 2] = [2.0, 51.0];
/// The logo menu's panel (measured: 846 px across, rim to rim).
const LOGO_MENU_WIDTH: f32 = 338.4;

/// Select area by dragging's rectangle (measured).
const AREA_RECT: u32 = 0x555555;

/// The titles' text size: the interface's size in the system's face (measured: the titles' words
/// as wide as that face sets them); the built-in face, wider, a tenth smaller to take their room.
fn title_text() -> f32 {
    if craftstudiopaint_engine::text::interface_face_is_built_in() { 11.2 } else { layout::TEXT }
}
/// The open title's box from 2 units under the bar's top, 20 tall (measured: 3 to 33 px at 150 %),
/// its menu hanging from 22 units down, the box's left edge its own (measured: 33 px).
const TITLE_LIT: (f32, f32) = (2.0, 20.0);
const MENU_TOP: f32 = 22.0;
/// A line a pixel thick at 150 % (the menus' rims, as measured).
const HAIR: f32 = 2.0 / 3.0;
/// The menus' text as the measured face sets it against the interface's (measured: its menus' words
/// 0.93 of the built-in face's across, the same height; the system's face as wide as measured), for
/// the panels' widths.
pub(crate) fn menu_text_width() -> f32 {
    if craftstudiopaint_engine::text::interface_face_is_built_in() { 0.93 } else { 1.0 }
}
/// The desktop menus' widths (measured at 150 %: the menu bar's ten menus, the Sharpen, Snap and
/// Transform submenus and the Color History palette's menu, all fourteen to the pixel against the
/// system's face, its letters' own advances without pair kerning): the widest line's words measured
/// 3 % wider than they're drawn (as 18.58 px sets them where they're drawn at 18), with 111.8 px of
/// room beside them; a line with keys measured as its name without its key letter's "(X)" and its
/// "...", 46.2 px and its keys, the others as shown.
pub(crate) const MENU_MEASURE: f32 = 18.58 / 18.0;
pub(crate) const MENU_WIDTH_ROOM: f32 = 111.8 / 1.5;
pub(crate) const MENU_KEYS_ROOM: f32 = 46.2 / 1.5;
/// A menu's lines: their height, a separator's, where the label and keys sit (measured at 150 %, the
/// menu bar's ten menus: a separator 8 px, so that every line stands on whole pixels).
const SEPARATOR: f32 = 8.0 / 1.5;
const LABEL_X: f32 = 39.0;
const KEYS_RIGHT: f32 = 40.0;
/// The room inside the lists' and pop-ups' rims.
const MENU_PAD: f32 = 2.0;
/// The room over a menu's first line and under its last, each rim's pixel counted (measured at
/// 150 %: 4 px in all ten of the menu bar's menus and the Filter menu's Sharpen submenu).
pub(crate) const MENU_ROOM: f32 = 4.0 / 1.5;
/// A menu's separator line, a pixel thick: how far in from the panel's left it starts, how far short
/// of its right it ends and how far down the separator's room it runs (measured at 150 %: from 54 px
/// in to 3 px short, 3 px down the 8).
pub(crate) const MENU_SEPARATOR_LINE: [f32; 3] = [54.0 / 1.5, 3.0 / 1.5, 3.0 / 1.5];
/// How far in from the panel's sides a lit line's box stands (measured at 150 %: Sharpen lit 4 px in
/// from both rims' outer pixels, the line's full height).
pub(crate) const MENU_LIT_IN: f32 = 4.0 / 1.5;
/// The submenu's chevron's and the tick's pictures: their square's side, how far its left stands in
/// from the panel's right edge (the chevron) or its left (the tick), and how far down the line (one
/// grid unit of the pictures a pixel at 150 %, as measured: see `Icon::MenuArrow`, `Icon::MenuTick`).
pub(crate) const MENU_MARK_SIDE: f32 = 24.0 / 1.5;
pub(crate) const MENU_ARROW_IN: f32 = 28.0 / 1.5;
pub(crate) const MENU_TICK_IN: f32 = 12.0 / 1.5;
pub(crate) const MENU_MARK_DOWN: f32 = 4.0 / 1.5;
/// How far a submenu's panel reaches over its parent's edge (measured at 150 %: the Sharpen
/// submenu's left rim 3 px inside the Filter menu's right one, 771 for 774).
pub(crate) const SUBMENU_OVER: f32 = 4.0 / 1.5;
/// The menus' shadow (measured at 150 % under and beside the Filter menu's Sharpen submenu, over
/// #2D2D2D and #4E4E4E alike): the panel's rectangle 5 px down and right, its edges fading in over
/// 5 px, each pixel as dark as its nearer edge makes it, the ground kept to 0.98, 0.95, 0.83, 0.67
/// and 0.55 from outside in: the black's alpha in each of those rings.
pub(crate) const MENU_SHADOW: [u8; 5] = [4, 12, 43, 85, 114];

/// Where the desktop menus' words stand against their line's box, units across for the labels and
/// the keys and down for both (measured at 150 % against the reference's ink in the system's face:
/// the labels 2 px left of where the box sets them, the keys 2 px right, both 2 px higher). The
/// built-in face sets its words 2 px higher and 1 px further left than the system's in the same box
/// (the menu bar's titles, measured), so moves its labels that much less.
fn menu_words_shift() -> (f32, f32, f32) {
    let px = 1.0 / 1.5;
    if craftstudiopaint_engine::text::interface_face_is_built_in() {
        (-px, 2.0 * px, 0.0)
    } else {
        (-2.0 * px, 2.0 * px, -2.0 * px)
    }
}

/// A menu's measures in this app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MenuLook {
    /// A line's height and a separator's.
    pub item: f32,
    pub separator: f32,
    /// Where the words start, and how far short of the panel's right edge the keys end (the
    /// tablet's: the room after the widest line's words).
    pub label_x: f32,
    pub right: f32,
    /// The room above the first line, and below the last.
    pub pad: f32,
    pub foot: f32,
    /// The words' size.
    pub text: f32,
    /// The panel's top under the menu bar's, and the open title's box (from, tall).
    pub top: f32,
    pub title_lit: (f32, f32),
    /// The lines show their keys.
    pub keys: bool,
}

/// The tablet app's menus (measured: lines 18.8 units apart, a separator 3.2 more with its line at
/// its middle from just before the words to the rim, the words 32.8 units in with their capitals
/// 9.6 tall, 31.6 units after the widest, no keys, 1 unit over the first line and 2.2 under the last,
/// the panel's top at the menu bar's foot 22.8 units under its top, the open title's box from 1.2
/// units down 21.6 tall).
const TABLET_MENU: MenuLook = MenuLook {
    item: 18.8,
    separator: 3.2,
    label_x: 32.8,
    right: 31.6,
    pad: 1.0,
    foot: 2.2,
    // the interface's faces set capitals about 0.72 of their size
    text: 9.6 / 0.72,
    top: 22.8,
    title_lit: (1.2, 21.6),
    keys: false,
};

/// The same menus over the phone's Simple Mode, laid out in dp: lines a finger finds, as tall as those of
/// its own menu (ours).
const PHONE_MENU: MenuLook = MenuLook { item: 36.0, separator: 5.0, pad: 4.0, foot: 4.0, text: 14.0, ..TABLET_MENU };

pub(crate) fn menu_look(ui: &Ui) -> MenuLook {
    if ui.desktop {
        MenuLook {
            item: ui.work.metrics().menu_item,
            separator: SEPARATOR,
            label_x: LABEL_X,
            right: KEYS_RIGHT,
            pad: MENU_ROOM,
            foot: MENU_ROOM,
            text: layout::TEXT,
            top: MENU_TOP,
            title_lit: TITLE_LIT,
            keys: true,
        }
    } else if ui.simple_phone() {
        PHONE_MENU
    } else {
        TABLET_MENU
    }
}

/// The frame.
pub fn build(ui: &mut Ui, e: &Editor, t: &Touches) -> Out {
    ui.note_tool_in_hand(e);
    ui.follow_page();
    // the tablet app's greyed icons in its own grey
    let th = &ui.theme.colours().for_app(ui.work.app);
    let mut out = Out::default();
    let f = ui.layout_frame();
    // the window under everything: the canvas shows through the canvas window
    let a = ui.area;
    if ui.simple {
        if let Some(bar) = ui.simple_title() {
            title_bar(&mut out, ui, e, bar, th);
        }
        // what the tools show over the canvas, under the floating controls: a selection being dragged
        // out and its launcher, a ruler or figure being made, the object tool's and transform's boxes
        // (its canvas is the whole window, not what Studio Mode's palettes leave of it)
        canvas_overlay(&mut out, ui, e, ui.canvas_rect(), th);
        let from = out.shapes.len();
        super::simple::draw(&mut out, ui, e);
        if ui.theme() == ThemeKind::Light {
            super::simple::light::turn(&mut out.shapes, from);
        }
    } else if ui.mobile_shown() {
        super::mobile::draw(&mut out, ui, e, t, th);
        super::pen_pressure::draw(&mut out, ui, th);
    } else {
        out.rect(R::new(a.x, a.y, a.w, f.canvas.y - a.y), th.bar);
        if f.title_bar.h > 0.0 {
            title_bar(&mut out, ui, e, f.title_bar, th);
        }
        if f.menu_bar.h > 0.0 {
            menu_bar(&mut out, ui, f.menu_bar, th);
        }
        if f.command_bar.h > 0.0 {
            command_bar(&mut out, ui, e, t, f.command_bar, th);
        }
        let line = ui.work.metrics().command_line;
        out.rect(R::new(f.command_bar.x, f.command_bar.bottom(), f.command_bar.w, line), th.splitter);
        if f.bottom_bar.h > 0.0 {
            canvas_bars(&mut out, ui, e, &f, th);
        }
        if f.tab_bar.h > 0.0 {
            tab_bar(&mut out, ui, e, f.tab_bar, th);
        }
        if f.timeline.h > 0.0 {
            super::timeline::draw(&mut out, ui, e, f.timeline, th);
        }
        canvas_overlay(&mut out, ui, e, f.canvas, th);
        // a work's page: its crop marks; its page manager: its own tab over the canvas window, or
        // its strip beside a page
        ui.make_page_numbers(e, f.canvas);
        ui.draw_page_marks(&mut out, e, f.canvas);
        ui.draw_story(&mut out, &f, th);
        ruler_bars(&mut out, ui, e, f.canvas, th);
        // the desktop window's foot: a line in the splitters' colour, then black (measured)
        if f.foot.h > 0.0 {
            let (line, under) = f.foot.split_top(f.foot.h / 2.0);
            out.rect(line, th.splitter);
            out.rect(under, th.foot);
            // under the right strip the line keeps the strip's colour, its rail's light pixels running
            // down to it (measured at 150 %: 2495-2496 the palettes' grey, from 2498 #383838)
            for (k, (r, _)) in f.right.iter().enumerate() {
                if ui.work.right.get(k).is_some_and(|c| c.booths.is_empty()) && r.w > 0.0 {
                    let p = 1.0 / 1.5;
                    out.rect(R::new(r.x + p, line.y, 2.0 * p, line.h), th.bar);
                    out.rect(R::new(r.x + 4.0 * p, line.y, (r.w - 4.0 * p).max(0.0), line.h), th.header);
                }
            }
        }
        if ui.work.app {
            // the line along the screen's foot under the canvas window too, as under the palettes
            let l = layout::DEVICE_LINE;
            out.rect(R::new(f.canvas.x, a.bottom() - l, f.canvas.w + f.vscroll.w, l), th.splitter);
        }
        // the docks' columns' headers one band across their lines and the left edge, only a line
        // beside the canvas window showing there (measured: the tablet app's left dock #383838 from 0
        // to 690 px between 158 and 207, a line at 691; the desktop's two docks, a pixel of line at
        // 445 and at 2131 px at 150 %, the left edge's line from under the headers)
        let band = layout::HEADER;
        let beside_canvas = if ui.work.app { layout::DEVICE_LINE } else { layout::EDGE_LINE };
        if f.edge.w > 0.0 {
            let (head, rest) = f.edge.split_top(band);
            out.rect(head, th.header);
            out.rect(rest, th.splitter);
        }
        for (side, list) in [(Side::Left, &f.left), (Side::Right, &f.right)] {
            for (i, (rect, split)) in list.iter().enumerate() {
                let cols = if side == Side::Left { &ui.work.left } else { &ui.work.right };
                let Some(col) = cols.get(i).cloned() else { continue };
                if rect.w <= 0.0 {
                    // hidden with the strip beside it
                    continue;
                }
                column(&mut out, ui, e, t, side, i as u8, &col, *rect, th);
                if (side == Side::Left || !ui.work.app) && split.w > 0.0 {
                    let (head, rest) = split.split_top(band);
                    let keep = if i + 1 == list.len() { beside_canvas } else { 0.0 };
                    let (line, head) = if side == Side::Left { head.split_right(keep) } else { head.split_left(keep) };
                    out.rect(head, th.header);
                    out.rect(line, th.splitter);
                    out.rect(rest, th.splitter);
                } else {
                    out.rect(*split, th.splitter);
                }
                // the tablet app's open dock beside the right strip: a second device pixel of line
                // down its left under its header, its tab rows too (measured: 770-771 px from 209)
                let lined = dock_line(ui, side, &col);
                if lined > 0.0 {
                    let top = rect.y + layout::HEADER + ui.work.metrics().header_line;
                    out.rect(R::new(rect.x, top, lined, (rect.bottom() - top).max(0.0)), th.splitter);
                }
                if !col.collapsed {
                    // the splitter, a little wider to take the pointer
                    out.hit(
                        R::new(split.x - 2.0, split.y, split.w + 4.0, split.h),
                        Hit::ColumnSplit { side, col: i as u8 },
                    );
                }
            }
        }
        // the floating palettes over the docks (`docking`)
        super::docking::draw_floats(&mut out, ui, e, t, th);
        super::strip_pop::draw(&mut out, ui, e, t, th);
        // the Sub View's image list hangs over the palettes under it
        if ui.sub_view.list_open
            && let Some(anchor) = ui.sub_list_at
        {
            super::palettes::sub_view_list(&mut out, ui, anchor, th);
        }
        // the advanced tool settings float over the palettes, under any dialog or menu
        super::advanced::draw(&mut out, ui, e, th);
        super::advanced::draw_dynamics(&mut out, ui, e, th);
        super::advanced::draw_targets(&mut out, ui, e, th);
        super::pen_pressure::draw(&mut out, ui, th);
        // a palette dragged: its ghost and where it would land; a material dragged towards the canvas
        super::docking::draw_drag(&mut out, ui, e, t, th);
        super::materials::draw_drag(&mut out, ui);
        if ui.dialog.is_none() {
            super::bar_tools::draw_drag(&mut out, ui, e, th);
        }
    }
    // the brush's size while it is dragged
    super::size_ring::draw(&mut out, ui, e, t);
    // the tablet app's sign while a stroke is refused, on the pointer
    if ui.work.app
        && let Some(at) = t.refused_at()
    {
        refused_sign(&mut out, at.x / ui.density, at.y / ui.density);
    }
    // over everything: the dialog, then the open menu or list over it (a press elsewhere closes it)
    if let Some(mut d) = ui.dialog.clone() {
        // the phone layout's dialogs fill the screen (measured): its ground under the tablet's dialog,
        // fitted (the corrections and filters stay over the canvas, and the colour settings' eyedropper
        // shows it)
        let page = super::mobile::page::shows(ui, &d);
        let picking = matches!(&d, super::Dialog::ColourPick(c) if c.dropper);
        if ui.on_phone() && !matches!(d, super::Dialog::Adjust(_) | super::Dialog::Working(_)) && !picking {
            out.rect(ui.area, th.bar);
        }
        let field = ui.field.as_ref().map(|f| f.0);
        // the watermark page's preview shows the output with the watermark, made by the core
        let dr = d.rect_in(ui.area, ui.dialog_lift());
        // the export settings on a screen lower than they are: their body scrolls under the title
        let full = d.size_on(ui.work.app).1 - 21.0;
        if let super::Dialog::ExportSettings(x) = &mut d {
            let view = dr.h - 21.0;
            x.scroll = (full > view + 0.5).then(|| {
                let id = super::hits::ScrollId::Dialog;
                ui.extents.insert(id, (full, view));
                let off = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, full - view);
                ui.scroll.insert(id, off);
                (off, full)
            });
        }
        let marked = match &mut d {
            super::Dialog::ExportSettings(x) if x.watermark_before.is_some() => Some(x),
            _ => None,
        };
        if let Some(x) = marked {
            let pic = super::export_watermark::picture_rect(ui.watermark_view(dr), x.out_size());
            let id = super::images::WATERMARK_PREVIEW;
            let mut h = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&serde_json::to_string(&x.options.watermark.json()).unwrap_or_default(), &mut h);
            std::hash::Hash::hash(
                &format!("{:?}", crate::files::ExportOptions { watermark: Default::default(), ..x.options.clone() }),
                &mut h,
            );
            let version = std::hash::Hasher::finish(&h) ^ e.revision();
            let v = ui.images.want(id, pic.w, pic.h, ui.density, version, 0.0);
            ui.images.set_watermark(Some(x.options.clone()));
            x.watermark_image = Some((id, v));
        } else {
            ui.images.set_watermark(None);
        }
        match &d {
            // Shortcut Settings' phone page reads the menus and the tools, as its window does
            super::Dialog::Shortcuts(s) if page => super::mobile::shortcut_page::draw(&mut out, ui, e, &d, s, th),
            // and the bars' settings'
            super::Dialog::BarSettings(b) if page => super::mobile::bar_page::draw(&mut out, ui, e, b, th),
            // the phone layout's full pages (the colour settings' with its pictures, under)
            _ if page && !matches!(d, super::Dialog::ColourPick(_)) => {
                super::mobile::page::draw(&mut out, ui, &d, th);
            }
            // the corrections and filters open over the canvas (measured)
            super::Dialog::Adjust(a) => {
                a.draw(&mut out, ui.area, ui.dialog_lift(), th, field);
                // the centre mark on the canvas (until set the canvas's middle, a distortion's the
                // selection box's)
                if a.kind.takes_centre() {
                    let doc = e.document();
                    let middle = (doc.width as f32 / 2.0, doc.height as f32 / 2.0);
                    let boxed = e
                        .selection()
                        .map(|s| s.selection.bounds())
                        .filter(|b| b.x1 > b.x0 && b.y1 > b.y0 && a.kind != super::adjust::AdjustKind::Radial)
                        .map(|b| ((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0));
                    let (cx, cy) = a.centre.unwrap_or(boxed.unwrap_or(middle));
                    let p = e.to_screen().apply(Vec2::new(cx, cy));
                    centre_mark(&mut out, p.x / ui.density, p.y / ui.density);
                }
            }
            // nothing shows of a change done in a moment
            super::Dialog::Working(w) if !w.shows(ui.clock) => out.hit(ui.area, Hit::Block),
            // the export preview shows the export's picture, made by the core
            super::Dialog::ExportPreview(p) => {
                out.hit(ui.area, Hit::Block);
                let r = d.rect_in(ui.area, ui.dialog_lift());
                let doc = e.document();
                let picture = p.settings.options.out_size(doc.width, doc.height, doc.dpi);
                let view = super::batch::preview_view(r);
                let zoom = super::batch::preview_zoom(p, view, picture, ui.density);
                let (w, h) = (picture.0 as f32 * zoom / ui.density, picture.1 as f32 * zoom / ui.density);
                let id = super::images::EXPORT_PREVIEW;
                let v = ui.images.want(
                    id,
                    w.min(view.w * 4.0),
                    h.min(view.h * 4.0),
                    ui.density,
                    ui.export_look.written,
                    0.0,
                );
                ui.export_look.follow(e, p.settings.kind, &p.settings.options, p.quality_popup);
                let written = ui.export_look.picture().cloned();
                let image = written.is_some().then_some((id, v));
                ui.images.set_export(written);
                let typing = ui.field.as_ref().map(|f| f.0);
                super::batch::preview(&mut out, r, p, picture, ui.density, image, th, typing);
            }
            // the foil window's picture tilts, made by the core
            super::Dialog::Foil(_) => {
                let r = d.rect_in(ui.area, ui.dialog_lift());
                if let super::Dialog::Foil(f) = &mut d {
                    ui.foil_picture(e, f, super::foil::places(super::foil::body(r)).view);
                }
                d.draw(&mut out, ui.area, ui.dialog_lift(), th, field, !ui.desktop);
                ui.foil_edges(&mut out, r);
            }
            // the colour settings dialog shows its pictures (the way of picking's), made by the core
            super::Dialog::ColourPick(c) => {
                use super::images::{PICK_DISC, PICK_HUE, PICK_RING, PICK_SQUARE, PICK_VALUE};
                let dr = d.rect_in(ui.area, ui.dialog_lift());
                let w = if page {
                    super::mobile::colour_page::sizes(ui.area)
                } else {
                    super::dialog::pick_places(dr.x, dr.y, 1.0 / 1.5)
                };
                let (square, bar) = (w.square, w.bar);
                let (hue, s, v) = c.hsv;
                let sq = if c.way == 1 { w.inner } else { square };
                let mut pictures = [0u64; 5];
                if c.way == 1 && c.hls {
                    let tri = super::dialog::pick_triangle(w.inner);
                    pictures[0] =
                        ui.images.want(super::images::TRIANGLE, tri.w, tri.h, ui.density, (hue * 10.0) as u64, hue);
                } else if c.way == 0 && (c.axis > 0 || c.hls) {
                    // the other round buttons' square and bar (and HLS's), made from the dialog's colour
                    use super::images::{PICK_AXIS_BAR, PICK_AXIS_SQUARE};
                    let key = u64::from(c.hls) << 40 | u64::from(c.axis) << 32 | u64::from(c.colour) << 4 | 1;
                    ui.images.set_pick(Some(super::dialog::ColourPick { back: None, ..(**c).clone() }));
                    pictures[0] = ui.images.want(PICK_AXIS_SQUARE, sq.w, sq.h, ui.density, key, 0.0);
                    pictures[1] = ui.images.want(PICK_AXIS_BAR, bar.w, bar.h, ui.density, key ^ 2, 0.0);
                } else {
                    if c.way <= 1 {
                        pictures[0] = ui.images.want(PICK_SQUARE, sq.w, sq.h, ui.density, (hue * 10.0) as u64, hue);
                    }
                    if c.way == 0 {
                        pictures[1] = ui.images.want(PICK_HUE, bar.w, bar.h, ui.density, 1, 0.0);
                    }
                }
                if c.way == 1 {
                    let band = super::dialog::PICK_RING_BAND;
                    pictures[2] = ui.images.want(PICK_RING, w.ring.w, w.ring.h, ui.density, 1, band);
                }
                if c.way == 2 {
                    pictures[3] = ui.images.want(PICK_DISC, w.disc.w, w.disc.h, ui.density, (v * 1000.0) as u64, v);
                    let hs = hue.round() * 1000.0 + (s * 999.0).round();
                    pictures[4] = ui.images.want(PICK_VALUE, w.value.w, w.value.h, ui.density, hs as u64, hs);
                }
                let colours = e.colours();
                let set = colours.sets.get(colours.current);
                let shown = super::dialog::PickShown {
                    pictures,
                    set: set.map_or(&[][..], |s| &s.colours[..]),
                    set_name: set.map_or("", |s| s.name.as_str()),
                    history: &colours.history,
                };
                if page {
                    super::mobile::colour_page::draw(&mut out, ui, &d, c, &shown, th);
                } else {
                    super::dialog::colour_pick(&mut out, ui.area, ui.dialog_lift(), c, th, field, &shown);
                }
            }
            // the Preferences' page scrolls
            super::Dialog::Preferences { theme, kind, size, scaling, page, live } => {
                out.hit(ui.area, Hit::Block);
                // the tablet app's narrower layout where the window is narrower than the dialog
                let r = d.rect_on(ui.area, ui.dialog_lift(), ui.work.app);
                let (shown, live) = ((*theme, *kind, *size, *scaling, *page), live.clone());
                super::dialog::preferences(&mut out, r, shown, &live, th, Some(ui), field);
            }
            // Command Bar Settings' tree reads the menus and scrolls
            super::Dialog::BarSettings(b) => {
                out.hit(ui.area, Hit::Block);
                let r = d.rect_on(ui.area, ui.dialog_lift(), ui.work.app);
                super::bar_settings::draw(&mut out, ui, e, r, b, th);
                bar_picks(&mut out, ui, e, b, r, th);
                super::bar_tools::draw_drag(&mut out, ui, e, th);
            }
            // About › Licenses' page scrolls
            super::Dialog::Licences => {
                out.hit(ui.area, Hit::Block);
                let r = d.rect_in(ui.area, ui.dialog_lift());
                super::licences_dialog::draw(&mut out, r, th, Some(ui));
            }
            // Modifier Key Settings' rows scroll
            super::Dialog::ModifierKeys(m) => {
                out.hit(ui.area, Hit::Block);
                let r = d.rect_in(ui.area, ui.dialog_lift());
                super::modifier_keys::draw(&mut out, r, m, th, Some(ui));
            }
            // Shortcut Settings' rows read the menus and the tools, and scroll
            super::Dialog::Shortcuts(s) => {
                out.hit(ui.area, Hit::Block);
                let r = d.rect_in(ui.area, ui.dialog_lift());
                super::shortcut_settings::draw(&mut out, ui, e, r, s, th);
            }
            super::Dialog::Story(s) => {
                // New's comic page's body scrolled as the wheel or a drag left it
                let mut s = (**s).clone();
                if let super::story::StoryDialog::New(n) = &mut s {
                    let h = d.rect_on(ui.area, ui.dialog_lift(), !ui.desktop).h;
                    let (all, view) = super::story::new_body(n.project.is_some(), h);
                    ui.extents.insert(super::ScrollId::StoryDialog, (all, view));
                    let at = ui.scroll.entry(super::ScrollId::StoryDialog).or_insert(0.0);
                    // (a screen turned may show more of it)
                    *at = at.clamp(0.0, (all - view).max(0.0));
                    n.scroll = *at;
                }
                super::Dialog::Story(Box::new(s)).draw(&mut out, ui.area, ui.dialog_lift(), th, field, !ui.desktop);
            }
            // New's animation form, on a screen lower than the dialog, the same way
            super::Dialog::NewCanvas(n) if n.animation.is_some() => {
                let h = d.rect_on(ui.area, ui.dialog_lift(), !ui.desktop).h;
                let (all, view) = super::animation::new_work_scroll(h);
                ui.extents.insert(super::ScrollId::StoryDialog, (all, view));
                let at = ui.scroll.entry(super::ScrollId::StoryDialog).or_insert(0.0);
                *at = at.clamp(0.0, (all - view).max(0.0));
                let n = super::NewCanvas { scroll: *at, ..n.clone() };
                super::Dialog::NewCanvas(n).draw(&mut out, ui.area, ui.dialog_lift(), th, field, !ui.desktop);
            }
            _ => d.draw(&mut out, ui.area, ui.dialog_lift(), th, field, !ui.desktop),
        }
        // the tablet's list box lit while its list shows, white-rimmed after (measured; a phone page's
        // lights its own)
        if ui.work.app && !page {
            let open = ui.popup.as_ref().map(|p| p.choice);
            if let Some(id) = open.or(ui.list_focus) {
                light_list_box(&mut out, Hit::Choice(id), open.is_some(), th);
            }
        }
    }
    // a window drawing its own frame resizes from its edges (4 px, the corners 8 px) unless maximised
    if ui.own_title_bar && !ui.window_maximised {
        use super::hits::WindowEdge as E;
        let (t, c) = (4.0 / 1.5, 8.0 / 1.5);
        let a = ui.edge_area();
        for (r, edge) in [
            (R::new(a.x, a.y, a.w, t), E::North),
            (R::new(a.x, a.bottom() - t, a.w, t), E::South),
            (R::new(a.x, a.y, t, a.h), E::West),
            (R::new(a.right() - t, a.y, t, a.h), E::East),
            (R::new(a.x, a.y, c, c), E::NorthWest),
            (R::new(a.right() - c, a.y, c, c), E::NorthEast),
            (R::new(a.x, a.bottom() - c, c, c), E::SouthWest),
            (R::new(a.right() - c, a.bottom() - c, c, c), E::SouthEast),
        ] {
            out.hit(r, Hit::WindowEdge(edge));
        }
    }
    if ui.menu.is_some() || ui.popup.is_some() {
        out.hit(ui.area, Hit::Backdrop);
        if ui.menu.is_some_and(|m| bar_menu(m.menu)) {
            titles_hits(&mut out, ui, f.menu_bar);
        }
    }
    if let Some(m) = ui.menu
        && m.menu == OVERFLOW_MENU
    {
        command_overflow(&mut out, ui, e, t, m.anchor, th);
    } else if let Some(m) = ui.menu
        && (m.menu == super::SIMPLE_MENU || m.menu == super::SIMPLE_LAYER_MENU)
    {
        // Simple Mode's: the menu button's under it, its right edge at the button's; the layer
        // list button's from its anchor's left and top
        let items = menu_items(ui, e, m.menu);
        let (right, top) = if m.menu == super::SIMPLE_MENU {
            (m.anchor.right(), m.anchor.bottom() + super::simple::MENU_GAP)
        } else {
            (m.anchor.x, m.anchor.y)
        };
        let from = out.shapes.len();
        super::simple::menu_panel(&mut out, ui.area, &items, right, top);
        if ui.theme() == ThemeKind::Light {
            super::simple::light::turn(&mut out.shapes, from);
        }
    } else if let Some(m) = ui.menu {
        let items = menu_items(ui, e, m.menu);
        let look = menu_look(ui);
        // measured: the logo menu as wide as its widest row, which isn't ours (the maker's plans)
        let least = if m.menu == LOGO_MENU { LOGO_MENU_WIDTH } else { 0.0 };
        let width = tablet_menu_width(ui, m.menu).unwrap_or_else(|| menu_width(ui, &items, least));
        let place = menu_place(ui, &m, &items);
        let scroll = place.scrolls.then(|| m.scroll.min(menu_scroll_most(ui, e, &m)));
        let (panel, shift) = menu_panel(&mut out, ui, &items, place.x, place.y, None, width, scroll, th);
        if let Some(s) = m.sub
            && let Some(item) = items.get(s as usize)
            && !item.sub.is_empty()
        {
            let row = item_top(&items, s as usize, &look) + panel.y + shift;
            let width = submenu_width(ui, m.menu, item);
            let (x, y) = submenu_place(ui, panel, row, width);
            let (panel, shift) = menu_panel(&mut out, ui, &item.sub, x, y, Some((s, None)), width, None, th);
            // a submenu's own submenu, the same way beside it
            if let Some(k) = m.deep
                && let Some(deep) = item.sub.get(k as usize)
                && !deep.sub.is_empty()
            {
                let row = item_top(&item.sub, k as usize, &look) + panel.y + shift;
                let width = submenu_width(ui, m.menu, deep);
                let (x, y) = submenu_place(ui, panel, row, width);
                menu_panel(&mut out, ui, &deep.sub, x, y, Some((s, Some(k))), width, None, th);
            }
        }
    }
    if let Some((anchor, _)) = ui.text_list
        && e.editing_text_box().is_some()
    {
        text_list(&mut out, ui, e, anchor, th);
    }
    if let Some(p) = ui.popup.clone() {
        if p.fonts {
            font_list(&mut out, ui, &p, th);
        } else if ui.dialog.as_ref().is_some_and(|d| super::mobile::page::shows(ui, d)) {
            super::mobile::form::list(&mut out, ui, &p, th);
        } else if p.choice == super::hits::ChoiceId::LayerPalette {
            palette_list(&mut out, ui, &p, th);
        } else if ui.work.app && ui.dialog.is_some() && TABLET_DIALOG_LISTS.contains(&p.choice) {
            tablet_list(&mut out, ui, &p, th);
        } else {
            popup(&mut out, ui, &p, th);
        }
    }
    // the tablet app's mode switch button floats over everything in Studio Mode too (measured: at
    // Simple Mode's place, over the palettes, menus and dialogs), here switching to Simple Mode
    // (the phone layout has none: measured, its Preferences' mode switch button off)
    if ui.work.app && !ui.simple && ui.work.kind != layout::LayoutKind::Mobile {
        // (in the desktop layout at the canvas window's corner: it would lie on the tool palette's
        // colours, ours)
        let corner = if ui.work.kind == layout::LayoutKind::Desktop { f.canvas } else { ui.area };
        super::simple::switch_button(&mut out, super::simple::switch_rect(corner), Action::SimpleMode(true));
    }
    if let Some(words) = ui.filing_words() {
        super::filing::draw(&mut out, f.canvas, words, th);
    }
    super::log_offer::draw(&mut out, ui, th);
    // the tooltip over everything
    if ui.tip_shown
        && let Some(t) = ui.tip
        && let Some(text) = super::tips::text(ui, e, t.hit)
    {
        super::tips::draw(&mut out, ui.area, t.x, t.y, &text, t.alpha_at(ui.clock));
    }
    if let Some(sp) = ui.screen_pick.as_mut() {
        let (x, y) = sp.at;
        sp.colour = super::draw::colour_at(&out.shapes, x, y, sp.canvas.unwrap_or(th.surround));
        screen_pick_box(&mut out, ui.area, *sp);
        // the window takes every press while picking
        out.hit(ui.area, Hit::Block);
    }
    // the tablet app's edge keyboard lies over everything
    if ui.edge_shown() {
        // (laid out in its own units, the phone layout's larger)
        let k = ui.edge_scale();
        let mut keys = Out::default();
        ui.edge_laid();
        let lk = if ui.theme == super::theme::ThemeKind::Light { &super::edge::LIGHT } else { &super::edge::DARK };
        ui.edge.draw(&mut keys, ui.edge_area().scaled(1.0 / k), lk, 1.0 / (ui.density * k).max(0.01));
        for mut s in keys.shapes {
            s.scale(k);
            out.shapes.push(s);
        }
    }
    out
}

/// Pick screen color's box (measured at 150 %: 225 x 105 px, no rim, its corner 20 px right of
/// and below the pointer): a black 30 px band with the command's name, the colour under the
/// pointer 45 px, a black 30 px band with its numbers, both in white.
pub(crate) const PICK_BOX_W: f32 = 150.0;
const PICK_BOX_BAND: f32 = 20.0;
const PICK_BOX_SWATCH: f32 = 30.0;
pub(crate) const PICK_BOX_GAP: f32 = 20.0 / 1.5;

/// A centre mark at (`x`, `y`): a cross of black lines, each arm from 2 to 8.5 px out, edged in
/// white.
/// The tablet app's sign while a stroke is refused (measured, 2.5 px a unit: a red ring and a bar
/// from its top left to its bottom right, 40 px across and 4.5 px thick, centred on the finger,
/// #D46666 above its middle and #C00000 below; gone when the finger lifts).
pub(crate) const REFUSED_SIGN: f32 = 40.0 / 2.5;
pub(crate) const REFUSED_STROKE: f32 = 4.5 / 2.5;
pub(crate) const REFUSED_HIGH: u32 = 0xD46666;
pub(crate) const REFUSED_LOW: u32 = 0xC00000;

fn refused_sign(out: &mut Out, x: f32, y: f32) {
    let r = REFUSED_SIGN / 2.0;
    let mid = r - REFUSED_STROKE / 2.0;
    let d = mid / std::f32::consts::SQRT_2;
    for (half, colour) in
        [(R::new(x - r, y - r, 2.0 * r, r), REFUSED_HIGH), (R::new(x - r, y, 2.0 * r, r), REFUSED_LOW)]
    {
        out.clip(half);
        out.ring(x, y, mid, colour, REFUSED_STROKE);
        out.line(x - d, y - d, x + d, y + d, colour, REFUSED_STROKE);
        out.unclip();
    }
}

fn centre_mark(out: &mut Out, x: f32, y: f32) {
    for (w, colour) in [(3.0, 0xFFFFFF), (1.0, 0x000000)] {
        let edge = (w - 1.0) / 2.0;
        for (a, b) in [(-8.5f32, -2.0f32), (2.0, 8.5)] {
            out.rect(R::new(x + a - edge, y - w / 2.0, b - a + 2.0 * edge, w), colour);
            out.rect(R::new(x - w / 2.0, y + a - edge, w, b - a + 2.0 * edge), colour);
        }
    }
}

fn screen_pick_box(out: &mut Out, area: R, sp: super::ScreenPick) {
    let h = 2.0 * PICK_BOX_BAND + PICK_BOX_SWATCH;
    let (px, py) = sp.at;
    // past the window's right or bottom edge it shows on the pointer's other side (ours)
    let mut x = px + PICK_BOX_GAP;
    if x + PICK_BOX_W > area.right() {
        x = px - PICK_BOX_GAP - PICK_BOX_W;
    }
    let mut y = py + PICK_BOX_GAP;
    if y + h > area.bottom() {
        y = py - PICK_BOX_GAP - h;
    }
    let (top, rest) = R::new(x, y, PICK_BOX_W, h).split_top(PICK_BOX_BAND);
    let (swatch, foot) = rest.split_top(PICK_BOX_SWATCH);
    let c = sp.colour;
    out.rect(top, 0x000000);
    out.rect(swatch, c);
    out.rect(foot, 0x000000);
    let text = |r: R| R::new(r.x + 5.0, r.y, r.w - 10.0, r.h);
    out.system_words(text(top), "Pick screen color", layout::TEXT, 0xFFFFFF, Align::Left);
    let numbers = format!("R={:3} G={:3} B={:3}", (c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
    out.system_words(text(foot), numbers, layout::TEXT, 0xFFFFFF, Align::Left);
}

/// The lines of menu `m` (a menu bar menu, the save button's list, the menu button's list).
pub fn menu_items(ui: &Ui, e: &Editor, m: u8) -> Vec<Item> {
    let mut items = menu_lines(ui, e, m);
    super::keys::show_keys(e, &mut items);
    items
}

fn menu_lines(ui: &Ui, e: &Editor, m: u8) -> Vec<Item> {
    match m {
        SAVE_MENU => vec![
            Item {
                label: "Save as...".into(),
                keys: "",
                action: Some(Action::SaveAs),
                enabled: true,
                checked: false,
                sub: Vec::new(),
                separator: false,
            },
            Item {
                label: ".png (PNG)".into(),
                keys: "",
                action: Some(Action::ExportPng),
                enabled: true,
                checked: false,
                sub: Vec::new(),
                separator: false,
            },
            Item {
                label: ".psd (Photoshop Document)".into(),
                keys: "",
                action: Some(Action::ExportPsd),
                enabled: true,
                checked: false,
                sub: Vec::new(),
                separator: false,
            },
        ],
        GROUP_MENU => group_menu(ui, e),
        super::SETTINGS_MENU => settings_menu(ui, e),
        super::CANVAS_MENU if ui.desktop => super::canvas_menu::items(e, ui.sub_mode(ui.mode_sub), ui.canvas_at),
        super::CANVAS_MENU => menus::tablet_lines(super::canvas_menu::items(e, ui.sub_mode(ui.mode_sub), ui.canvas_at)),
        LAYER_MENU => layer_menu(ui, e),
        LOGO_MENU => menus::logo_items(),
        SUB_MENU => sub_view_menu(ui),
        HISTORY_MENU => history_menu(e),
        COLOUR_SET_MENU => colour_set_menu(e),
        BLEND_MENU => blend_menu(e),
        APPROX_MENU => approx_menu(e),
        INFO_MENU => info_menu(ui),
        super::QUICK_MENU => super::quick_access::menu(ui),
        super::ALIGN_MENU => super::align::menu(e),
        super::ALIGN_BASE_MENU => super::align::base_menu(e),
        super::AUTO_MENU => super::auto_action::menu(ui, e),
        super::AUTO_SET_MENU => super::auto_action::set_menu(ui),
        super::COMPS_MENU => super::layer_comps::menu(ui, e),
        super::SEARCH_MENU => super::layer_search::menu(ui, layer_lines(ui, e)),
        super::SEARCH_KIND_MENU..=super::SEARCH_WORDS_MENU => super::layer_search::list_menu(ui, m),
        super::ICON_MENU => super::strip_pop::icon_menu(ui),
        super::BAR_MENU => super::bar_tools::bar_menu(ui),
        m if (super::MATERIAL_MENU..super::MATERIAL_MENU + layout::MATERIAL_PALETTES.len() as u8).contains(&m) => {
            super::materials::menu(ui, m - super::MATERIAL_MENU)
        }
        DOC_MENU => {
            let (names, shown) = ui.doc_names();
            names
                .into_iter()
                .enumerate()
                .map(|(i, name)| Item {
                    label: name,
                    keys: "",
                    action: Some(Action::SwitchDoc(i as u8)),
                    enabled: true,
                    checked: i == shown,
                    sub: Vec::new(),
                    separator: false,
                })
                .collect()
        }
        APP_MENU => menus::TITLES
            .iter()
            .enumerate()
            .map(|(i, title)| {
                let sub = menus::items(i, e, ui.work.kind, ui.desktop, &file_info_with(ui, e));
                Item {
                    label: if ui.desktop { (*title).to_owned() } else { menus::tablet_words(title) },
                    keys: "",
                    action: None,
                    enabled: sub.iter().any(|s| s.enabled),
                    checked: false,
                    sub,
                    separator: false,
                }
            })
            .chain(simple_items(vec![("Switch to Simple Mode", Some(Action::SimpleMode(true)), true)]))
            .collect(),
        super::SIMPLE_MENU if ui.simple_phone() => simple_items(super::simple::phone::menu()),
        super::SIMPLE_MENU => simple_items(super::simple::menu()),
        super::SIMPLE_LAYER_MENU => simple_items(super::simple::layer_menu()),
        i => menus::items(i as usize, e, ui.work.kind, ui.desktop, &file_info_with(ui, e)),
    }
}

/// A list's lines from their labels and actions (none: not built yet, greyed), a separator
/// before those that start a group.
fn simple_items(lines: Vec<(&str, Option<Action>, bool)>) -> Vec<Item> {
    let mut items = Vec::new();
    for (label, action, group) in lines {
        if group {
            items.push(Item {
                label: String::new(),
                keys: "",
                action: None,
                enabled: false,
                checked: false,
                sub: Vec::new(),
                separator: true,
            });
        }
        items.push(Item {
            label: label.to_owned(),
            keys: "",
            enabled: action.is_some(),
            action,
            checked: false,
            sub: Vec::new(),
            separator: false,
        });
    }
    items
}

/// The tool group palette's menu, its lines as measured (the desktop's and the tablet's alike, the
/// tablet's without the key letters): renaming and deleting the group, the sub tool's lines (a
/// drawing sub tool's own greyed for the other tools), adding from the defaults, Lock and the
/// defaults, the modifier keys, exporting and importing, the materials' switches, View (the rows'
/// look: "Stroke" ticked, measured upright and in landscape), the group names and the command bar
/// (ticked, as measured), Change Order ("Drag" ticked), Select with checkbox (ticked while on), and
/// the palettes. What isn't built is greyed. The group's lines and Lock work on the tools the palette
/// lists (not the view tools' fixed lists); Lock is ticked while the ticked sub tools are all locked.
fn group_menu(ui: &Ui, e: &Editor) -> Vec<Item> {
    let item = |label: &str, action: Option<Action>, enabled: bool, checked: bool| Item {
        label: label.to_owned(),
        keys: "",
        enabled: enabled && action.is_some(),
        action,
        checked,
        sub: Vec::new(),
        separator: false,
    };
    let line = |label: &str, action: Action, enabled: bool| item(label, Some(action), enabled, false);
    let off = |label: &str, checked: bool| item(label, None, false, checked);
    // a line ticked as it is, the others of its list not built (pressing it changes nothing)
    let shown = |label: &str| Item { enabled: true, ..off(label, true) };
    let sep = || Item { separator: true, ..off("", false) };
    let drawing = e.tools().op().is_none();
    let can_delete = ui.can_delete_sub_tools(e);
    let listed = palettes::slot_mode(ui.slot) == crate::touch::ToolMode::Draw;
    let locked = listed && ui.all_ticked_locked(e);
    let views = vec![shown("Stroke"), off("Tile", false), off("Tile small", false), off("Text", false)];
    let orders = vec![shown("Drag"), off("Ctrl + Drag", false)];
    let v = vec![
        line("Rename tool group...", Action::RenameGroup, listed),
        line("Delete tool group...", Action::AskDeleteGroup, listed && e.tools().can_delete_group()),
        sep(),
        line("Duplicate tool...", Action::DuplicateSubTool, drawing),
        line("Tool Properties...", Action::ToolProperties, drawing),
        line("Delete tool", Action::AskDelete, can_delete),
        line("Create custom tool(N)...", Action::CreateCustomTool, listed && drawing),
        sep(),
        line("Add from default...", Action::AddFromDefault, listed),
        sep(),
        Item { checked: locked, ..line("Lock", Action::LockSubTools, listed) },
        line("Reset to default", Action::AskReset, true),
        line("Save as default(I)", Action::SaveSubToolDefault, true),
        sep(),
        line("Modifier Key Settings...", Action::ModifierKeys(true), true),
        sep(),
        line("Export tool group(W)...", Action::ExportToolGroup, drawing),
        sep(),
        line("Import tool...", Action::ImportSubTool, true),
        line("Export tool(s)...", Action::ExportSubTool, drawing),
        line("Register tool as material...", Action::RegisterToolMaterial, listed && drawing),
        line("Add tool(U)...", Action::AddTool, listed),
        sep(),
        off("Auto-install downloaded materials", true),
        sep(),
        off("Alert to add materials to palette", true),
        Item { enabled: true, sub: views, ..off("View", false) },
        off("Show tool group name", true),
        off("Show command bar", true),
        Item { enabled: true, sub: orders, ..off("Change Order(T)", false) },
        Item { checked: e.prefs().sub_tool_checks, ..line("Select with checkbox", Action::SubToolChecks, true) },
        sep(),
        line("Hide Tool Group palette(S)", Action::HidePalette(Palette::ToolGroup), true),
        line("Show Tool Settings palette", Action::ShowPalette(Palette::ToolSettings), true),
        line("Show Brush Size palette", Action::ShowPalette(Palette::BrushSize), true),
    ];
    if ui.desktop { v } else { menus::tablet_lines(v) }
}

/// The tool settings palette's menu: Lock (ticked while the sub tool in hand is locked), Reset to
/// default and Save as default for the sub tool in hand, the palette's switches (not built:
/// greyed, as it shows), then the palettes. Its lines are the reference's, in its
/// order; GUESS: the groups and the palettes' lines, as the tool group palette's.
fn settings_menu(ui: &Ui, e: &Editor) -> Vec<Item> {
    let item = |label: &str, action: Option<Action>, enabled: bool, checked: bool| Item {
        label: label.to_owned(),
        keys: "",
        enabled: enabled && action.is_some(),
        action,
        checked,
        sub: Vec::new(),
        separator: false,
    };
    let sep = || Item { separator: true, ..item("", None, false, false) };
    let listed = palettes::slot_mode(ui.slot) == crate::touch::ToolMode::Draw;
    let v = vec![
        item("Lock", Some(Action::LockSubTool), listed, listed && e.tools().sub_tool().is_locked()),
        item("Reset to default", Some(Action::AskReset), listed, false),
        item("Save as default", Some(Action::SaveSubToolDefault), listed, false),
        sep(),
        item("Show category", None, false, false),
        item("Show stroke preview", None, false, true),
        item("Show command bar", None, false, true),
        sep(),
        item("Hide Tool Settings palette", Some(Action::HidePalette(Palette::ToolSettings)), true, false),
        item("Show Tool Group palette", Some(Action::ShowPalette(Palette::ToolGroup)), true, false),
        item("Show Brush Size palette", Some(Action::ShowPalette(Palette::BrushSize)), true, false),
    ];
    if ui.desktop { v } else { menus::tablet_lines(v) }
}

/// The layer palette's menu (measured, `l_pal_menu`): the Layer menu's lines down to Flatten image
/// without their keys (their letters kept; no Layer Order or Change Selected Layer), then the
/// thumbnails' size and display, the bars, and the palettes to show or hide, some lines with
/// letters of their own (the tablet's without letters, as its Layer menu).
/// The Layer menu's lines in the layer palettes' own menus, without their keys, down to Flatten image.
fn layer_lines(ui: &Ui, e: &Editor) -> Vec<Item> {
    fn keyless(items: Vec<Item>) -> Vec<Item> {
        items.into_iter().map(|i| Item { keys: "", sub: keyless(i.sub), ..i }).collect()
    }
    let layer = menus::TITLES.iter().position(|t| *t == "Layer").unwrap_or(4);
    let mut v = keyless(menus::items(layer, e, ui.work.kind, ui.desktop, &file_info(ui)));
    if let Some(flatten) = v.iter().position(|i| i.action == Some(Action::Layer(LayerAction::Flatten))) {
        v.truncate(flatten + 1);
    }
    v
}

fn layer_menu(ui: &Ui, e: &Editor) -> Vec<Item> {
    let mut v = layer_lines(ui, e);
    let words = |label: &str| if ui.desktop { label.to_owned() } else { menus::tablet_words(label) };
    let line = |label: &str, action: Option<Action>, enabled: bool, checked: bool| Item {
        label: words(label),
        keys: "",
        action,
        enabled,
        checked,
        sub: Vec::new(),
        separator: false,
    };
    let sep = || Item {
        label: String::new(),
        keys: "",
        action: None,
        enabled: false,
        checked: false,
        sub: Vec::new(),
        separator: true,
    };
    // the thumbnails' sizes, the one in use ticked (Small at first, measured)
    let sizes = layout::ThumbSize::ALL
        .iter()
        .map(|s| line(s.name(), Some(Action::ThumbSize(*s)), true, *s == ui.thumbs))
        .collect();
    v.push(sep());
    v.push(Item { sub: sizes, ..line("Thumbnail size", None, true, false) });
    // read: its submenu's lines (the first two one choice), Display transparent area on at first;
    // the bars' three lines, both bars on and the command bar over the list at first
    use layout::LayerViewLine as L;
    let view = |label: &str, l: L| line(label, Some(Action::LayerView(l)), true, ui.layer_view.ticked(l));
    let display = vec![
        view("Show whole canvas", L::WholeCanvas),
        view("Show only layer area", L::LayerArea),
        sep(),
        view("Display transparent area", L::Transparent),
    ];
    v.push(Item { sub: display, ..line("Thumbnail display settings", None, true, false) });
    v.push(view("Show properties bar(K)", L::PropertyBar));
    v.push(view("Show command bar", L::CommandBar));
    v.push(view("Set command bar below list(Q)", L::CommandBelow));
    v.push(sep());
    v.push(line("Hide Layer palette", Some(Action::HidePalette(Palette::Layer)), true, false));
    v.push(line("Show Layer Properties palette", Some(Action::ShowPalette(Palette::LayerProperty)), true, false));
    v.push(line("Show History palette", Some(Action::ShowPalette(Palette::History)), true, false));
    for (name, palette) in [
        ("Show Search Layer palette(F)", Some(Palette::LayerSearch)),
        ("Show Animation cels palette", None),
        ("Show Align/Distribute palette(1)", Some(Palette::AlignDistribute)),
        ("Show Layer Comps palette(2)", Some(Palette::LayerComps)),
        ("Show Auto Action palette", Some(Palette::AutoAction)),
    ] {
        v.push(line(name, palette.map(Action::ShowPalette), palette.is_some(), false));
    }
    v
}

/// The Sub View's menu, as measured: Rotate/Flip's list, the zoom, Fit to Navigator, the eyedropper
/// switch and the picker circle, the pictures' lines, Open image on canvas, the bars' switches and
/// the dock's other palette (what isn't built shown greyed).
/// The colour history's menu, its lines as measured (Clear greyed while the history is empty,
/// Register not); the views, hiding the palette and the palettes not built are greyed.
fn history_menu(e: &Editor) -> Vec<Item> {
    let line = |label: &str, action: Option<Action>, enabled: bool| {
        let enabled = enabled && action.is_some();
        Item { label: label.to_owned(), keys: "", action, enabled, checked: false, sub: Vec::new(), separator: false }
    };
    let sep = || Item {
        label: String::new(),
        keys: "",
        action: None,
        enabled: false,
        checked: false,
        sub: Vec::new(),
        separator: true,
    };
    vec![
        line("Register to color set palette...", Some(Action::HistoryToSet), true),
        line("Clear color history...", Some(Action::ClearHistory), !e.colours().history.is_empty()),
        sep(),
        line("View(S)", None, false),
        sep(),
        line("Show Color Set palette", Some(Action::ShowPalette(layout::Palette::ColourSet)), true),
        line("Hide Color History palette", Some(Action::HidePalette(layout::Palette::ColourHistory)), true),
        line("Show Color Mixing palette", None, false),
        line("Show Approximate Color palette(F)", Some(Action::ShowPalette(layout::Palette::ApproximateColour)), true),
        line("Show Intermediate Color palette", Some(Action::ShowPalette(layout::Palette::IntermediateColour)), true),
    ]
}

/// The Intermediate Color palette's menu, its lines as measured: the grid divided 10, 20 or 30 each way
/// (10 ticked at first) or tiles of 7, 10 or 15 pt, Show grid (ticked), the booth's other palettes to
/// show and Hide Intermediate Color palette; Color Mixing (not built) greyed.
fn blend_menu(e: &Editor) -> Vec<Item> {
    let b = &e.colours().blend;
    let line = |label: &str, action: Option<Action>, checked: bool| Item {
        label: label.to_owned(),
        keys: "",
        enabled: action.is_some(),
        action,
        checked,
        sub: Vec::new(),
        separator: false,
    };
    let sep = || Item { separator: true, ..line("", None, false) };
    let grid = |label: &str, g: crate::colours::BlendGrid| line(label, Some(Action::BlendGrid(g)), b.grid == g);
    use crate::colours::BlendGrid;
    vec![
        grid("10-by-10 grid(L)", BlendGrid::Divided(10)),
        grid("20-by-20 grid(M)", BlendGrid::Divided(20)),
        grid("30-by-30 grid(S)", BlendGrid::Divided(30)),
        sep(),
        grid("Small tiles (7 pt)(Q)", BlendGrid::Tiles(7)),
        grid("Medium tiles (10 pt)(W)", BlendGrid::Tiles(10)),
        grid("Large tiles (15 pt)", BlendGrid::Tiles(15)),
        sep(),
        line("Show grid", Some(Action::BlendLines), b.lines),
        sep(),
        line("Show Color Set palette", Some(Action::ShowPalette(layout::Palette::ColourSet)), false),
        line("Show Color History palette", Some(Action::ShowPalette(layout::Palette::ColourHistory)), false),
        line("Show Color Mixing palette", None, false),
        line("Show Approximate Color palette(F)", Some(Action::ShowPalette(layout::Palette::ApproximateColour)), false),
        line("Hide Intermediate Color palette", Some(Action::HidePalette(layout::Palette::IntermediateColour)), false),
    ]
}

/// The Approximate Color palette's menu, its lines as measured: the Intermediate menu's grids and Show
/// grid (10-by-10 and Show grid ticked at first), the booth's other palettes to show, Hide Approximate
/// Color palette and Show Intermediate Color palette; Color Mixing (not built) greyed.
fn approx_menu(e: &Editor) -> Vec<Item> {
    let a = &e.colours().approx;
    let line = |label: &str, action: Option<Action>, checked: bool| Item {
        label: label.to_owned(),
        keys: "",
        enabled: action.is_some(),
        action,
        checked,
        sub: Vec::new(),
        separator: false,
    };
    let sep = || Item { separator: true, ..line("", None, false) };
    let grid = |label: &str, g: crate::colours::BlendGrid| line(label, Some(Action::ApproxGrid(g)), a.grid == g);
    use crate::colours::BlendGrid;
    vec![
        grid("10-by-10 grid(L)", BlendGrid::Divided(10)),
        grid("20-by-20 grid(M)", BlendGrid::Divided(20)),
        grid("30-by-30 grid(S)", BlendGrid::Divided(30)),
        sep(),
        grid("Small tiles (7 pt)(Q)", BlendGrid::Tiles(7)),
        grid("Medium tiles (10 pt)(W)", BlendGrid::Tiles(10)),
        grid("Large tiles (15 pt)", BlendGrid::Tiles(15)),
        sep(),
        line("Show grid", Some(Action::ApproxLines), a.lines),
        sep(),
        line("Show Color Set palette", Some(Action::ShowPalette(layout::Palette::ColourSet)), false),
        line("Show Color History palette", Some(Action::ShowPalette(layout::Palette::ColourHistory)), false),
        line("Show Color Mixing palette", None, false),
        sep(),
        line("Hide Approximate Color palette(F)", Some(Action::HidePalette(layout::Palette::ApproximateColour)), false),
        line("Show Intermediate Color palette", Some(Action::ShowPalette(layout::Palette::IntermediateColour)), false),
    ]
}

/// The Information palette's menu, its lines as measured: what it shows (all ticked at first), Unit of
/// Coordinate/Length › (not built), the booth's other palettes and Item bank (not built) to show, and
/// Hide Information palette.
fn info_menu(ui: &Ui) -> Vec<Item> {
    let line = |label: &str, action: Option<Action>, checked: bool| Item {
        label: label.to_owned(),
        keys: "",
        enabled: action.is_some(),
        action,
        checked,
        sub: Vec::new(),
        separator: false,
    };
    let sep = || Item { separator: true, ..line("", None, false) };
    let shows = |label: &str, k: u8| {
        line(label, Some(Action::InfoShows(k)), ui.info_shows.get(usize::from(k)).copied().unwrap_or(false))
    };
    vec![
        shows("Show Memory Usage", 0),
        shows("Show coordinate information", 1),
        shows("Show length information", 2),
        shows("Show work time", 3),
        sep(),
        Item {
            enabled: true,
            sub: vec![line("(Not available)", None, false)],
            ..line("Unit of Coordinate/Length", None, false)
        },
        sep(),
        line("Show Navigator palette", Some(Action::ShowPalette(layout::Palette::Navigator)), false),
        line("Show Sub View palette", Some(Action::ShowPalette(layout::Palette::SubView)), false),
        line("Show Item bank palette", None, false),
        line("Hide Information palette(Y)", Some(Action::HidePalette(layout::Palette::Information)), false),
    ]
}

/// The colour set's menu, its lines as measured: Edit color sets..., Switch color set's list of
/// sets (the shown one ticked), adding a colour, replacing and deleting the chosen one (greyed with
/// no tile chosen, measured), Show Color History palette; the ticks as measured; what isn't built
/// (importing, exporting, materials, naming a colour, the eyedropper, the views, the bars, the
/// order, hiding the palette, the other palettes) greyed.
fn colour_set_menu(e: &Editor) -> Vec<Item> {
    let c = e.colours();
    let item = |label: &str, action: Option<Action>, enabled: bool, checked: bool| Item {
        label: label.to_owned(),
        keys: "",
        enabled: enabled && action.is_some(),
        action,
        checked,
        sub: Vec::new(),
        separator: false,
    };
    let line = |label: &str, action: Option<Action>, enabled: bool| item(label, action, enabled, false);
    let off = |label: &str, checked: bool| item(label, None, false, checked);
    let sep = || Item { separator: true, ..off("", false) };
    let sets: Vec<Item> = c
        .sets
        .iter()
        .take(256)
        .enumerate()
        .map(|(i, s)| item(&s.name, Some(Action::ShowColourSet(i as u8)), true, i == c.current))
        .collect();
    let chosen = c.chosen.is_some();
    vec![
        line("Edit color sets...", Some(Action::ColourSetsDialog), true),
        Item { enabled: !sets.is_empty(), sub: sets, ..off("Switch color set", false) },
        sep(),
        line("Import color set...", Some(Action::ColourSetImport), true),
        line("Export color set...", Some(Action::ColourSetExport), c.set().is_some()),
        off("Register color set as material...", false),
        off("Add color set(I)...", false),
        sep(),
        off("Auto-install downloaded materials", true),
        sep(),
        line("Replace color", Some(Action::ColourReplace), chosen),
        line("Add color(N)", Some(Action::ColourAdd), c.set().is_some()),
        line("Delete color", Some(Action::ColourDelete), chosen),
        line("Change color name...", Some(Action::ColourName), chosen),
        sep(),
        off("Auto-register color in eyedropper", false),
        sep(),
        off("View(S)", false),
        off("Show color set bar", true),
        off("Show command bar", true),
        off("Change Order", false),
        sep(),
        line("Hide Color Set palette", Some(Action::HidePalette(layout::Palette::ColourSet)), true),
        line("Show Color History palette", Some(Action::ShowPalette(layout::Palette::ColourHistory)), true),
        off("Show Color Mixing palette", false),
        line("Show Approximate Color palette(F)", Some(Action::ShowPalette(layout::Palette::ApproximateColour)), true),
        line("Show Intermediate Color palette", Some(Action::ShowPalette(layout::Palette::IntermediateColour)), true),
    ]
}

fn sub_view_menu(ui: &Ui) -> Vec<Item> {
    let sv = &ui.sub_view;
    let has = sv.picture().is_some();
    let line = |label: &str, action: Option<Action>, enabled: bool, checked: bool| Item {
        label: label.to_owned(),
        keys: "",
        action,
        enabled,
        checked,
        sub: Vec::new(),
        separator: false,
    };
    let sep = || Item {
        label: String::new(),
        keys: "",
        action: None,
        enabled: false,
        checked: false,
        sub: Vec::new(),
        separator: true,
    };
    let turns = vec![
        line("Reset Rotation", Some(Action::SubResetRotation), has, false),
        line("Rotate 90°", Some(Action::SubTurnTo(90)), has, false),
        line("Rotate 180°", Some(Action::SubTurnTo(180)), has, false),
        line("Rotate 270°", Some(Action::SubTurnTo(270)), has, false),
        sep(),
        line("Flip Horizontal", Some(Action::SubFlipHorizontal), has, sv.flip_h),
        line("Flip Vertical", Some(Action::SubFlipVertical), has, sv.flip_v),
        sep(),
        line("Rotate Left", Some(Action::SubRotateLeft), has, false),
        line("Rotate Right", Some(Action::SubRotateRight), has, false),
    ];
    let index = sv.pictures.len().checked_sub(1).map_or(0, |_| sv.current);
    vec![
        Item { sub: turns, ..line("Rotate/Flip", None, true, false) },
        line("Zoom In", Some(Action::SubZoomIn), has, false),
        line("Zoom Out", Some(Action::SubZoomOut), has, false),
        sep(),
        line("Fit to Navigator", Some(Action::SubFit), has, sv.fit),
        sep(),
        line("Switch to the eyedropper automatically", Some(Action::SubEyedropper), true, sv.eyedropper),
        line("Show color picker circle when using a pen", None, false, true),
        sep(),
        line("Import...", Some(Action::SubImport), true, false),
        line("Import from clipboard", None, false, false),
        line("Clear", Some(Action::SubClear), has, false),
        sep(),
        line("Image list", Some(Action::SubList), has, false),
        line("To previous image", Some(Action::SubPrevious), has && index > 0, false),
        line("To next image", Some(Action::SubNext), has && index + 1 < sv.pictures.len(), false),
        sep(),
        line("Open image on canvas", Some(Action::SubOpen), has, false),
        sep(),
        line("Show command bar", None, false, true),
        line("Show Rotate/Flip on the command bar", None, false, true),
        sep(),
        line("Hide Sub View palette", Some(Action::HidePalette(layout::Palette::SubView)), true, false),
        line("Show Navigator palette", Some(Action::ShowPalette(layout::Palette::Navigator)), true, false),
    ]
}

/// [`file_info`], with what the documents hold.
fn file_info_with(ui: &Ui, e: &Editor) -> menus::FileInfo {
    let mut info = file_info(ui);
    info.story.comps = ui.has_comps(e);
    info
}

/// What the File menu shows of the documents and the files used lately.
pub(crate) fn file_info(ui: &Ui) -> menus::FileInfo {
    let shown = layout::Palette::all().into_iter().filter(|p| ui.palette_shows(*p)).collect();
    menus::FileInfo {
        docs: ui.doc_count(),
        recent: ui.recent.clone(),
        shown,
        command_bar: ui.work.command_bar,
        scroll_bar: ui.work.scroll_bar,
        advanced: ui.advanced.is_some(),
        always_tabs: ui.work.always_tabs,
        timeline: ui.palette_shows(layout::Palette::Timeline),
        animated: ui.animated,
        recording: ui.lapse_state.0,
        recorded: ui.lapse_state.1,
        selection_launcher: ui.selection_launcher,
        selection_border: ui.selection_border,
        text_launcher: ui.text_launcher,
        object_launcher: ui.object_launcher,
        ruler_bar: ui.ruler_bar,
        revert: ui.location.is_some(),
        pictures: ui.system_pictures,
        story: ui.story_menu(),
        dock: [ui.work.fixed_width, ui.work.fixed_height, ui.work.locked],
        workspaces: ui.workspaces.names(),
        booths: super::strip_pop::booth_lines(&ui.work),
    }
}

/// The tab bar's measured colours (dark interface): the bar, a tab, the shown tab, a tab under the
/// pointer, the names (shown, other).
const TAB_BAR_RGB: u32 = 0x383838;
const TAB_RGB: u32 = 0x4E4E4E;
const TAB_SHOWN_RGB: u32 = 0x677187;
const TAB_HOVER_RGB: u32 = 0x5E677B;
const TAB_TEXT_SHOWN: u32 = 0xDADADA;
const TAB_TEXT: u32 = 0xB2B2B2;
/// A tab's measured width (149 px at 150 %, a pixel apart), the name's inset, the close mark's
/// size and its middle from the tab's right.
const TAB_W: f32 = 149.0 / 1.5;
const TAB_GAP: f32 = 1.0 / 1.5;
const TAB_TEXT_X: f32 = 7.0 / 1.5;
const TAB_CLOSE: f32 = 11.0 / 1.5;
const TAB_CLOSE_RIGHT: f32 = 15.0 / 1.5;

/// The documents' tabs' colours.
struct DocTabLook {
    bar: u32,
    tab: u32,
    shown: u32,
    hover: u32,
    shown_text: u32,
    text: u32,
    /// The close mark, or the dot of a work not saved.
    mark: u32,
}

/// Those in `th` (the light interface's measured on the iPad: the bar the header's grey, a tab the
/// bars', its words `#808080`, the one shown the chosen buttons' blue; under the pointer GUESS).
fn doc_tab_look(th: &Theme) -> DocTabLook {
    DocTabLook {
        bar: th.pick(TAB_BAR_RGB, th.header),
        tab: th.pick(TAB_RGB, th.bar),
        shown: th.pick(TAB_SHOWN_RGB, th.chosen),
        hover: th.pick(TAB_HOVER_RGB, th.group_hover),
        shown_text: th.pick(TAB_TEXT_SHOWN, th.text),
        text: th.pick(TAB_TEXT, 0x808080),
        mark: th.pick(TAB_TEXT, th.icon),
    }
}

/// The documents' tab bar over the canvas window (measured): each document's tab, its name cut
/// to the tab, a close mark (a dot while it isn't saved), the shown one lit and as wide as its
/// name needs; the list of documents at the bar's right end.
fn tab_bar(out: &mut Out, ui: &Ui, e: &Editor, bar: R, th: &Theme) {
    let look = doc_tab_look(th);
    out.rect(bar, look.bar);
    out.hit(bar, Hit::Block);
    let (names, shown) = ui.doc_names();
    let mut x = bar.x;
    let top = bar.y + 1.0 / 1.5;
    let h = bar.bottom() - top;
    for (i, name) in names.iter().enumerate() {
        let star = if i == shown && ui.unsaved(e) { "*" } else { "" };
        // (a work's page: the star after the work's name, measured "Comic 20261217* 3/6")
        let label = super::story::with_star(name, star, ui.tab_is_page(i));
        let w = if i == shown {
            (TAB_TEXT_X + text_width_unkerned(&label, layout::doc_tab_text()) + 2.0 * TAB_CLOSE_RIGHT).max(TAB_W)
        } else {
            TAB_W
        };
        let r = R::new(x, top, w.min(bar.right() - 18.0 - x).max(0.0), h);
        if r.w <= 0.0 {
            break;
        }
        let hovered = ui.hover == Some(Hit::Act(Action::SwitchDoc(i as u8)));
        let fill = if i == shown {
            look.shown
        } else if hovered {
            look.hover
        } else {
            look.tab
        };
        out.rect(r, fill);
        out.hit(r, Hit::Act(Action::SwitchDoc(i as u8)));
        let close = R::new(r.right() - TAB_CLOSE_RIGHT - 6.0, r.y, 12.0, r.h);
        out.clip(R::new(r.x, r.y, (close.x - r.x).max(0.0), r.h));
        let text = R::new(r.x + TAB_TEXT_X, r.y, r.w, r.h);
        let ink = if i == shown { look.shown_text } else { look.text };
        out.system_words(text, label, layout::doc_tab_text(), ink, Align::Left);
        out.unclip();
        if ui.doc_unsaved(e, i) {
            out.disc(close.x + close.w / 2.0, close.y + close.h / 2.0, 2.5, look.mark);
        } else {
            out.icon(R::new(close.x, close.y + (close.h - 12.0) / 2.0, 12.0, 12.0), Icon::Close, TAB_CLOSE, look.mark);
        }
        out.hit(close, Hit::Act(Action::CloseDoc(i as u8)));
        x = r.right() + TAB_GAP;
    }
    let list = R::new(bar.right() - 16.0, top, 16.0, h);
    if ui.menu.is_some_and(|m| m.menu == DOC_MENU) {
        out.rect(list, look.hover);
    }
    out.icon(list, Icon::ChevronDown, 11.0, th.pick(0xBFBFBF, th.icon));
    out.hit(list, Hit::Act(Action::DocList));
}

/// The menu bar's titles' boxes (as measured, edge to edge).
pub(super) fn title_boxes(bar: R, desktop: bool) -> Vec<R> {
    let (edges, px): (&[f32], f32) = match TABLET_TITLE_EDGES.get(1..) {
        Some(tablet) if !desktop => (tablet, 1.0),
        _ => (TITLE_EDGES.as_slice(), 1.5),
    };
    edges.iter().zip(edges.iter().skip(1)).map(|(a, b)| R::new(bar.x + a / px, bar.y, (b - a) / px, bar.h)).collect()
}

/// The tablet app's logo at the menu bar's left: its box (it opens [`menus::logo_items`]).
pub(super) fn logo_box(bar: R) -> R {
    let [from, to, ..] = TABLET_TITLE_EDGES;
    R::new(bar.x + from, bar.y, to - from, bar.h)
}

fn titles_hits(out: &mut Out, ui: &Ui, bar: R) {
    if !ui.desktop {
        out.hit(logo_box(bar), Hit::MenuTitle(LOGO_MENU));
    }
    for (i, r) in title_boxes(bar, ui.desktop).into_iter().enumerate() {
        out.hit(r, Hit::MenuTitle(i as u8));
    }
}

/// The window's own title bar (measured at 150 %: 36 px of the header grey, the window's title in the
/// middle, dimmer; the minimise, maximise and close glyphs 27 px apart, their middles 68, 41 and 14
/// px from the right: a 15 px line 24 px down, a 15 px square from 11 px down, a 13 px cross; pointed
/// at, the maximise glyph turns `#878C96` and the close glyph `#67696F`).
fn title_bar(out: &mut Out, ui: &Ui, e: &Editor, bar: R, th: &Theme) {
    let p = 1.0 / 1.5;
    out.rect(bar, th.header);
    out.hit(bar, Hit::TitleBar);
    let title = ui.window_title(e);
    out.system_words(
        R::new(bar.x + 60.0, bar.y, (bar.w - 120.0).max(0.0), bar.h),
        title,
        layout::TEXT,
        th.text_dim,
        Align::Centre,
    );
    let buttons = [Action::WindowMinimise, Action::WindowMaximise, Action::WindowClose];
    for (k, action) in buttons.into_iter().enumerate() {
        let cx = bar.right() - (68.0 - 27.0 * k as f32) * p;
        let hit = Hit::Act(action);
        let colour = match (k, ui.hover == Some(hit)) {
            (1, true) => th.pick(0x878C96, th.icon_dim),
            (2, true) => th.pick(0x67696F, th.icon_dim),
            _ => th.icon,
        };
        match k {
            0 => out.rect(R::new(cx - 7.5 * p, bar.y + 24.0 * p, 15.0 * p, 1.5 * p), colour),
            1 => out.outline(R::new(cx - 7.5 * p, bar.y + 11.0 * p, 15.0 * p, 15.0 * p), colour, 1.5 * p, 0.0),
            _ => {
                let (cy, d) = (bar.y + 18.0 * p, 6.5 * p);
                out.line(cx - d, cy - d, cx + d, cy + d, colour, 1.5 * p);
                out.line(cx + d, cy - d, cx - d, cy + d, colour, 1.5 * p);
            }
        }
        out.hit(R::new(cx - 13.5 * p, bar.y, 27.0 * p, bar.h), hit);
    }
}

fn menu_bar(out: &mut Out, ui: &Ui, bar: R, th: &Theme) {
    let from = out.shapes.len();
    out.rect(bar, th.bar);
    out.hit(bar, Hit::Block);
    let lit = |out: &mut Out, r: R, menu: u8| {
        let open = ui.menu.is_some_and(|m| m.menu == menu);
        if open || ui.hover == Some(Hit::MenuTitle(menu)) {
            let (y, h) = menu_look(ui).title_lit;
            out.rect(R::new(r.x, r.y + y, r.w, h), if open { th.chosen } else { th.hover });
        }
    };
    if !ui.desktop {
        let logo = logo_box(bar);
        lit(out, logo, LOGO_MENU);
        out.icon(logo, Icon::AppLogo, TABLET_LOGO, th.icon);
        out.hit(logo, Hit::MenuTitle(LOGO_MENU));
    }
    let (words, size) = if ui.desktop { (TITLE_WORDS, title_text()) } else { (TABLET_TITLE_WORDS, TABLET_MENU.text) };
    for (i, (r, title)) in title_boxes(bar, ui.desktop).into_iter().zip(menus::TITLES).enumerate() {
        lit(out, r, i as u8);
        // measured: the words 1 px lower than the bar's middle puts them in the built-in face; the
        // system's face, set lower in its line, 1 px higher and 1 px further left
        let (dx, dy) = if craftstudiopaint_engine::text::interface_face_is_built_in() {
            (0.0, 1.0 / 1.5)
        } else {
            (-1.0 / 1.5, -1.0 / 1.5)
        };
        out.text(
            R::new(r.x + words + dx, r.y + dy, r.w - words, r.h),
            if ui.desktop { title.to_owned() } else { menus::tablet_words(title) },
            size,
            th.text,
            Align::Left,
        );
        out.hit(r, Hit::MenuTitle(i as u8));
    }
    out.system_text_since(from);
}

/// Where line `i` of a menu starts below its panel's top.
fn item_top(items: &[Item], i: usize, look: &MenuLook) -> f32 {
    look.pad + items.iter().take(i).map(|it| if it.separator { look.separator } else { look.item }).sum::<f32>()
}

/// A menu's width: its widest line's words with the room before and after (the desktop's as
/// [`desktop_menu_width`] measures them), at least `least`.
fn menu_width(ui: &Ui, items: &[Item], least: f32) -> f32 {
    let look = menu_look(ui);
    if ui.desktop {
        let measure = |words: &str| menu_text_width() * text_width_unkerned(words, look.text);
        return desktop_menu_width(items, measure).max(least);
    }
    let measure = |words: &str| menu_text_width() * craftstudiopaint_engine::text::interface_advance(words, look.text);
    items.iter().map(|it| look.label_x + measure(&it.label) + look.right).fold(least, f32::max)
}

/// The desktop menus' width from their lines' words, `measure` giving how wide words are drawn at
/// the menus' text size (see [`MENU_MEASURE`]).
pub(crate) fn desktop_menu_width(items: &[Item], measure: impl Fn(&str) -> f32) -> f32 {
    let line = |it: &Item| {
        if it.keys.is_empty() {
            return MENU_MEASURE * measure(&it.label);
        }
        let name = keyed_name(&it.label);
        MENU_MEASURE * (measure(&name) + measure(it.keys)) + MENU_KEYS_ROOM
    };
    MENU_WIDTH_ROOM + items.iter().filter(|it| !it.separator).map(line).fold(0.0, f32::max)
}

/// A line's words as the desktop menus measure them beside its keys: without its key letter's "(X)"
/// and its "...".
fn keyed_name(label: &str) -> String {
    let mut name = label.replace("...", "");
    let letter = |w: &[u8]| matches!(w, [b'(', c, b')'] if c.is_ascii_uppercase() || c.is_ascii_digit());
    while let Some(i) = name.as_bytes().windows(3).position(letter) {
        name.replace_range(i..i + 3, "");
    }
    name
}

/// The tablet app's menus whose panels were measured rim to rim (2.5 px a unit: File 667 px, Window
/// 568): set as measured, whatever our face makes of their widest line (it sets the Window menu's
/// "Always Show Tab in Canvas" wider than the File menu's lines against the measured face). The
/// others take their width from their words ([`menu_width`]).
const TABLET_MENU_WIDTHS: [(u8, f32); 3] = [(0, 667.0 / 2.5), (8, 568.0 / 2.5), (GROUP_MENU, 662.0 / 2.5)];

pub(crate) fn tablet_menu_width(ui: &Ui, menu: u8) -> Option<f32> {
    ui.work.app.then(|| TABLET_MENU_WIDTHS.iter().find(|(m, _)| *m == menu).map(|(_, w)| *w)).flatten()
}

/// The tablet app's submenus measured rim to rim, by their menu and line (2.5 px a unit: the tool
/// group palette's View 763-1058 px, Change Order 763-1083); the others take their words' width.
const TABLET_SUBMENU_WIDTHS: [(u8, &str, f32); 2] =
    [(GROUP_MENU, "View", 296.0 / 2.5), (GROUP_MENU, "Change Order", 321.0 / 2.5)];

fn submenu_width(ui: &Ui, menu: u8, line: &Item) -> f32 {
    let measured = TABLET_SUBMENU_WIDTHS.iter().find(|(m, l, _)| *m == menu && *l == line.label);
    match measured {
        Some((_, _, w)) if ui.work.app => *w,
        _ => menu_width(ui, &line.sub, 0.0),
    }
}

/// A menu's full height: its lines, separators and the room over and under them.
fn menu_height(ui: &Ui, items: &[Item]) -> f32 {
    let look = menu_look(ui);
    item_top(items, items.len(), &look) + look.foot
}

/// The tablet app's scroll arrows' rows at the top and foot of a menu taller than the window, rims
/// included (measured: 49 px, 2.5 a unit, with the arrow, 24 x 14 px, in their middle), and the
/// arrow's size (the chevron's ink 0.4 of its drawing across, the drawing GLYPH_SCALE of the size).
pub(crate) const TABLET_MENU_ARROW_ROW: f32 = 19.6;
pub(crate) const TABLET_MENU_ARROW: f32 = 24.0 / 2.5 / (0.4 * super::draw::GLYPH_SCALE);

/// The scroll arrows' rows of a menu taller than the window: the tablet app's as measured, a line
/// high elsewhere.
fn menu_arrow_row(ui: &Ui) -> f32 {
    if ui.work.app { TABLET_MENU_ARROW_ROW } else { menu_look(ui).item }
}

/// Where an open menu's panel goes.
pub(crate) struct MenuPlace {
    pub x: f32,
    pub y: f32,
    /// Taller than the window: it fills the window's height and scrolls by its arrows.
    pub scrolls: bool,
}

/// An open menu's place: a menu bar's menu under its title's box, the others under their button.
/// In the tablet app one taller than the room under it goes beside its title instead (measured on
/// the tablet: the panel's left rim at the title box's right edge, its top at the window's, its foot
/// at the window's foot), and one taller than the window scrolls.
pub(crate) fn menu_place(ui: &Ui, m: &OpenMenu, items: &[Item]) -> MenuPlace {
    let look = menu_look(ui);
    let a = ui.area;
    let top = if bar_menu(m.menu) { m.anchor.y + look.top } else { m.anchor.bottom() };
    let height = menu_height(ui, items);
    // the desktop app's: kept inside the window by [`menu_panel`] (not measured there)
    if top + height <= a.bottom() + 0.01 || !ui.work.app {
        return MenuPlace { x: m.anchor.x, y: top, scrolls: false };
    }
    let x = if bar_menu(m.menu) { m.anchor.right() } else { m.anchor.x };
    MenuPlace { x, y: (a.bottom() - height).max(a.y), scrolls: height > a.h + 0.01 }
}

/// The most lines an open menu can be scrolled by (0 when it fits).
pub(crate) fn menu_scroll_most(ui: &Ui, e: &Editor, m: &OpenMenu) -> u8 {
    let items = menu_items(ui, e, m.menu);
    if !menu_place(ui, m, &items).scrolls {
        return 0;
    }
    let look = menu_look(ui);
    let room = ui.area.h - 2.0 * menu_arrow_row(ui);
    let all = menu_height(ui, &items);
    (0..items.len()).find(|&s| all - (item_top(&items, s, &look) - look.pad) <= room).unwrap_or(items.len()) as u8
}

/// A submenu's place beside its parent's panel, from the row `row` (that line's top) it opens
/// from: to the right, a little over the parent's rim; where it doesn't fit there, to the left.
/// The tablet's (measured): either way 4 px over the parent's edge (to the right its left rim 3 px
/// inside the parent's right rim: 763 px for 766; to the left its right rim at 1035 for 1032), its
/// top rim at the lit line's top (the line's top 1.5 px down on a whole pixel: Workspace's 214 px,
/// the tool group menu's View 1174 and Change Order 1315). The desktop's the same way (measured at
/// 150 %: the Sharpen submenu's top rim on the lit line's top, 312 px, its left rim at 771 for its
/// parent's right one at 774; to the left as the tablet's, not measured).
fn submenu_place(ui: &Ui, parent: R, row: f32, width: f32) -> (f32, f32) {
    let look = menu_look(ui);
    let l = layout::DEVICE_LINE;
    let room = if ui.desktop { 0.0 } else { look.pad };
    let y = if ui.work.app { ((row + TABLET_MENU_LIT[1] * l) / l + 0.5 + 1e-3).floor() * l } else { row - room };
    let over = if ui.work.app {
        TABLET_SUBMENU_OVER * l
    } else if ui.desktop {
        SUBMENU_OVER
    } else {
        2.0
    };
    let right = parent.right() - over;
    if right + width <= ui.area.right() + 0.01 { (right, y) } else { ((parent.x + over - width).max(ui.area.x), y) }
}

/// The tablet app's submenu opened to the left: how far its right edge reaches over the parent's
/// left edge, in px (measured: the parent's rim at 1032 px, the submenu's at 1035).
pub(crate) const TABLET_SUBMENU_OVER: f32 = 4.0;

/// The tablet app's menu tick (measured, 2.5 px a unit): its ink 19 px square (1061-1079 x 283-301
/// in a panel whose rim is at 1032), its middle 38.5 px in from the rim and 292.5 px down: 25 px
/// under our line's top, which stands on a half pixel there (267.5: our lines are 47.5 px); two
/// strokes 3.75 px wide with round ends, a short one down to the turn and a long one up from it,
/// their middle lines through these points, px from the ink's middle (fitted to the measured ink).
pub(crate) const TABLET_MENU_CHECK: [f32; 2] = [38.5 / 2.5, 25.0 / 2.5];
pub(crate) const TABLET_TICK: [(f32, f32); 3] = [(-7.625, 1.67), (-2.16, 7.625), (7.625, -7.625)];
pub(crate) const TABLET_TICK_STROKE: f32 = 3.75;
/// The tablet app's submenu chevron's ink height (measured: 21 px), and how much of its drawing our
/// thin chevron's ink spans down (7.55 to 16.45 of 24).
pub(crate) const TABLET_SUB_CHEVRON: f32 = 21.0 / 2.5;
/// How far in from the panel's right edge the tablet's submenu chevron's middle stands (measured:
/// its ink 1575-1587 px in a panel to 1599, so its middle 18.5 px in).
pub(crate) const TABLET_SUB_CHEVRON_IN: f32 = 18.5 / 2.5;
pub(crate) const THIN_CHEVRON_INK: f32 = 8.9 / 24.0;

/// A menu's panel `width` across hanging from (x, y), kept inside the window; `parent` is the line
/// of the menu it opens from (a submenu), with that submenu's line for one opened from it; `scroll`,
/// for a menu taller than the window, the lines scrolled past (it then fills the window's height
/// between its arrows' rows). Returns its rectangle and how far its lines sit from where an
/// unscrolled panel's would.
#[allow(clippy::too_many_arguments)]
fn menu_panel(
    out: &mut Out,
    ui: &Ui,
    items: &[Item],
    x: f32,
    y: f32,
    parent: Option<(u8, Option<u8>)>,
    width: f32,
    scroll: Option<u8>,
    th: &Theme,
) -> (R, f32) {
    let first_shape = out.shapes.len();
    let look = menu_look(ui);
    let keys_of = |it: &Item| if look.keys { it.keys } else { "" };
    let item = look.item;
    let a = ui.area;
    let (height, shift) = match scroll {
        Some(s) => {
            let past = item_top(items, (s as usize).min(items.len()), &look) - look.pad;
            (a.h, menu_arrow_row(ui) - past)
        }
        None => (menu_height(ui, items), 0.0),
    };
    let x = x.min(a.right() - width).max(a.x);
    let y = if scroll.is_some() { a.y } else { y.min(a.bottom() - height).max(a.y) };
    // the desktop's panel on whole pixels, as the measured ones stand (egui sets a rectangle's edges
    // on the nearest, a half down and right): its rims, lines, rules, pictures and shadow, and a
    // submenu beside it, then land on the screen's pixels
    let d = ui.density.max(1e-3);
    let whole = |v: f32| (v * d + 1e-3).round() / d;
    let (x, y, width, height) = if ui.desktop {
        (whole(x), whole(y), whole(x + width) - whole(x), whole(y + height) - whole(y))
    } else {
        (x, y, width, height)
    };
    let panel = R::new(x, y, width, height);
    // the tablet app's: a soft shadow all round and lines a device pixel (measured)
    let hair = if ui.work.app { layout::DEVICE_LINE } else { HAIR };
    if ui.work.app {
        tablet_menu_shadow(out, panel);
    } else if ui.desktop {
        menu_shadow(out, panel, 1.0 / d);
    } else {
        out.rect_a(R::new(x + 3.0, y + 3.0, width, height), 0x4000_0000, 0.0);
    }
    out.rect(panel, th.bar);
    out.rect(R::new(x, y, width, hair), th.menu_rim);
    out.rect(R::new(x, y + height - hair, width, hair), th.menu_rim);
    out.rect(R::new(x, y, hair, height), th.menu_rim);
    out.rect(R::new(x + width - hair, y, hair, height), th.menu_rim);
    out.hit(panel, Hit::Block);
    if let Some(s) = scroll {
        // the arrows' rows, and the lines cut between them
        let row = menu_arrow_row(ui);
        let more = y + shift + menu_height(ui, items) > panel.bottom() - row + 0.01;
        for (r, icon, can, down) in [
            (R::new(x, y, width, row), Icon::ChevronUp, s > 0, false),
            (R::new(x, panel.bottom() - row, width, row), Icon::ChevronDown, more, true),
        ] {
            out.icon(r, icon, TABLET_MENU_ARROW, if can { th.text } else { th.text_disabled });
            out.hit(r, Hit::MenuScroll(down));
        }
        out.clip(R::new(x, y + row, width, height - 2.0 * row));
    }
    // the line whose submenu is open beside this panel
    let open_line = match parent {
        None => ui.menu.and_then(|m| m.sub),
        Some((_, None)) => ui.menu.and_then(|m| m.deep),
        Some((_, Some(_))) => None,
    };
    let (words_x, keys_x, words_y) = if ui.desktop { menu_words_shift() } else { (0.0, 0.0, 0.0) };
    for (i, it) in items.iter().enumerate() {
        let top = y + shift + item_top(items, i, &look);
        if it.separator {
            if ui.work.app {
                let [from, before, down] = TABLET_MENU_SEPARATOR.map(|v| v * layout::DEVICE_LINE);
                out.rect(R::new(x + from, top + down, width - from - before, layout::DEVICE_LINE), th.separator);
                continue;
            }
            if ui.desktop {
                let [from, short, down] = MENU_SEPARATOR_LINE;
                out.rect(R::new(x + from, top + down, width - from - short, HAIR), th.separator);
                continue;
            }
            out.hline(x + look.label_x - 0.4, panel.right() - HAIR, top + look.separator / 2.0 - 0.5, th.separator);
            continue;
        }
        let r = R::new(x + 1.0, top, width - 2.0, item);
        let hit = match parent {
            Some((p, Some(s))) => Hit::MenuDeep(p, s, i as u8),
            Some((p, None)) => Hit::MenuItem(p, Some(i as u8)),
            None => Hit::MenuItem(i as u8, None),
        };
        let open = open_line == Some(i as u8) && (parent.is_none() || !it.sub.is_empty());
        let lit = (ui.hover == Some(hit) || open) && it.enabled;
        if lit {
            let b = if ui.work.app {
                // the tablet's on whole pixels, as measured (see `TABLET_MENU_LIT`)
                let l = layout::DEVICE_LINE;
                let [side, down, tall] = TABLET_MENU_LIT.map(|v| v * l);
                R::new(x + side, ((top + down) / l + 0.5 + 1e-3).floor() * l, width - 2.0 * side, tall)
            } else if ui.desktop {
                R::new(x + MENU_LIT_IN, top, width - 2.0 * MENU_LIT_IN, item)
            } else {
                r
            };
            out.rect(b, th.chosen);
        }
        let colour = if it.enabled { th.text } else { th.text_disabled };
        if it.checked {
            if ui.work.app {
                // the tablet's tick as measured: two round-ended strokes
                let [cx, cy] = TABLET_MENU_CHECK;
                let p = TABLET_TICK.map(|(a, b)| (x + cx + a / 2.5, top + cy + b / 2.5));
                let w = TABLET_TICK_STROKE / 2.5;
                for s in p.windows(2) {
                    if let [(x0, y0), (x1, y1)] = *s {
                        out.line(x0, y0, x1, y1, colour, w);
                    }
                }
                for (px, py) in p {
                    out.disc(px, py, w / 2.0, colour);
                }
            } else if ui.desktop {
                let s = MENU_MARK_SIDE;
                let b = R::new(whole(x + MENU_TICK_IN), whole(top + MENU_MARK_DOWN), s, s);
                out.icon(b, Icon::MenuTick, s / super::draw::GLYPH_SCALE, colour);
            } else {
                out.icon(R::new(x + 12.0, top, 18.0, item), Icon::Check, 13.0, colour);
            }
        }
        let label = R::new(x + look.label_x + words_x, top + words_y, width - look.label_x, item);
        out.text(label, it.label.clone(), look.text, colour, Align::Left);
        let keys = keys_of(it);
        if !keys.is_empty() {
            let b = R::new(x + keys_x, top + words_y, width - look.right, item);
            out.text(b, keys, look.text, colour, Align::Right);
        }
        if !it.sub.is_empty() {
            // measured on the tablet: the chevron's ink 8.4 units tall in about 1 unit lines (our
            // thin chevron), its middle 18.5 px in from the panel's right and 0.6 units under the
            // line's
            if ui.work.app {
                let size = TABLET_SUB_CHEVRON / (super::draw::GLYPH_SCALE * THIN_CHEVRON_INK);
                let b = R::new(panel.right() - TABLET_SUB_CHEVRON_IN - 7.0, top + 0.6, 14.0, item);
                out.icon(b, Icon::DockChevronRight, size, colour);
            } else if ui.desktop {
                let s = MENU_MARK_SIDE;
                let b = R::new(whole(panel.right()) - MENU_ARROW_IN, whole(top + MENU_MARK_DOWN), s, s);
                out.icon(b, Icon::MenuArrow, s / super::draw::GLYPH_SCALE, colour);
            } else {
                out.icon(R::new(panel.right() - 6.8 - 7.0, top, 14.0, item), Icon::ChevronRight, 21.0, colour);
            }
        }
        out.hit(r, hit);
    }
    if scroll.is_some() {
        out.unclip();
    }
    out.system_text_since(first_shape);
    (panel, shift)
}

/// The tablet app's lit menu line (its submenu open, or under the pen), in px (measured upright, 2.5
/// a unit: the Window menu's Workspace lit 214-260 for our line 212.5-259.5, to 1595 in a panel to
/// 1599): 4 px in from the panel's sides, from 1.5 px under the line's top (on the nearest whole
/// pixel, a half to the pixel below), 47 px tall.
pub(crate) const TABLET_MENU_LIT: [f32; 3] = [4.0, 1.5, 47.0];

/// The tablet app's menus' separator line (measured on the tablet in px, 2.5 a unit): one device
/// pixel from the words' left (82 px in from the panel's left) to 3 px before the panel's right, 4.5
/// px under the separator row's top (its 8 px middle, a pixel down).
pub(crate) const TABLET_MENU_SEPARATOR: [f32; 3] = [82.0, 3.0, 4.5];

/// The tablet app's menus' and dialog lists' shadow (measured on the tablet, 2.5 px a unit, by how much
/// it darkens what lies beside, over and under a panel: the white canvas beside a menu; New's lists over
/// the dialog's `#3F3F3F` and over their lit box, row for row the same): in 255ths, a pixel at a time
/// from the panel's edge out, nothing 18 px out (at the foot 4 px further, the 4 px straight under the
/// panel darkened as the first).
pub(crate) const TABLET_MENU_SHADOW: [u8; 17] = [26, 26, 23, 22, 19, 15, 13, 10, 7, 6, 4, 3, 2, 1, 1, 1, 1];
/// How much further the shadow reaches under the panel than beside it, in px.
pub(crate) const TABLET_MENU_SHADOW_DROP: f32 = 4.0;

/// The desktop menus' shadow (see `MENU_SHADOW`): rings a screen pixel `p` wide from the panel's
/// rectangle 5 px down and right inwards, then what is left inside them; the panel, laid over,
/// covers its own part (measured at 150 %; in the screen's pixels at any scale, as the system draws
/// it, a guess).
pub(crate) fn menu_shadow(out: &mut Out, panel: R, p: f32) {
    let last = MENU_SHADOW.len() - 1;
    for (k, &dark) in MENU_SHADOW.iter().enumerate() {
        let o = k as f32 * p;
        let (x0, y0) = (panel.x + 5.0 * p + o, panel.y + 5.0 * p + o);
        let (x1, y1) = (panel.right() + 5.0 * p - o, panel.bottom() + 5.0 * p - o);
        let shade = u32::from(dark) << 24;
        if k == last {
            out.rect_a(R::new(x0, y0, x1 - x0, y1 - y0), shade, 0.0);
            continue;
        }
        out.rect_a(R::new(x0, y0, x1 - x0, p), shade, 0.0);
        out.rect_a(R::new(x0, y1 - p, x1 - x0, p), shade, 0.0);
        out.rect_a(R::new(x0, y0 + p, p, y1 - y0 - 2.0 * p), shade, 0.0);
        out.rect_a(R::new(x1 - p, y0 + p, p, y1 - y0 - 2.0 * p), shade, 0.0);
    }
}

/// The tablet app's menu or list panel's shadow round `panel` (see [`TABLET_MENU_SHADOW`]): each band
/// a pixel wide drawn once in its own darkness (rings laid over each other would lose their faint
/// steps over a dark surround, each blend rounded to 8 bits: ours reached 8 px for the measured 12).
fn tablet_menu_shadow(out: &mut Out, panel: R) {
    let px = layout::DEVICE_LINE;
    let mut inner = panel;
    for (k, &dark) in TABLET_MENU_SHADOW.iter().enumerate() {
        let o = (k + 1) as f32 * px;
        let drop = TABLET_MENU_SHADOW_DROP * px;
        let ring = R::new(panel.x - o, panel.y - o, panel.w + 2.0 * o, panel.h + 2.0 * o + drop);
        let shade = u32::from(dark) << 24;
        out.rect_a(R::new(ring.x, ring.y, ring.w, inner.y - ring.y), shade, 0.0);
        out.rect_a(R::new(ring.x, inner.bottom(), ring.w, ring.bottom() - inner.bottom()), shade, 0.0);
        out.rect_a(R::new(ring.x, inner.y, inner.x - ring.x, inner.h), shade, 0.0);
        out.rect_a(R::new(inner.right(), inner.y, ring.right() - inner.right(), inner.h), shade, 0.0);
        inner = ring;
    }
}

/// The text list's blocks: the standard's names and first code points, the basic plane's 153 in
/// the order the reference's list has them (Basic Latin to Specials).
pub const TEXT_BLOCKS: [(&str, u32); 153] = [
    ("Basic Latin", 0x0000),
    ("Latin-1 Supplement", 0x0080),
    ("Latin Extended-A", 0x0100),
    ("Latin Extended-B", 0x0180),
    ("IPA Extensions", 0x0250),
    ("Spacing Modifier Letters", 0x02B0),
    ("Combining Diacritical Marks", 0x0300),
    ("Greek and Coptic", 0x0370),
    ("Cyrillic", 0x0400),
    ("Cyrillic Supplement", 0x0500),
    ("Armenian", 0x0530),
    ("Hebrew", 0x0590),
    ("Arabic", 0x0600),
    ("Syriac", 0x0700),
    ("Arabic Supplement", 0x0750),
    ("Thaana", 0x0780),
    ("NKo", 0x07C0),
    ("Samaritan", 0x0800),
    ("Mandaic", 0x0840),
    ("Devanagari", 0x0900),
    ("Bengali", 0x0980),
    ("Gurmukhi", 0x0A00),
    ("Gujarati", 0x0A80),
    ("Oriya", 0x0B00),
    ("Tamil", 0x0B80),
    ("Telugu", 0x0C00),
    ("Kannada", 0x0C80),
    ("Malayalam", 0x0D00),
    ("Sinhala", 0x0D80),
    ("Thai", 0x0E00),
    ("Lao", 0x0E80),
    ("Tibetan", 0x0F00),
    ("Myanmar", 0x1000),
    ("Georgian", 0x10A0),
    ("Hangul Jamo", 0x1100),
    ("Ethiopic", 0x1200),
    ("Ethiopic Supplement", 0x1380),
    ("Cherokee", 0x13A0),
    ("Unified Canadian Aboriginal Syllabics", 0x1400),
    ("Ogham", 0x1680),
    ("Runic", 0x16A0),
    ("Tagalog", 0x1700),
    ("Hanunoo", 0x1720),
    ("Buhid", 0x1740),
    ("Tagbanwa", 0x1760),
    ("Khmer", 0x1780),
    ("Mongolian", 0x1800),
    ("Unified Canadian Aboriginal Syllabics Extended", 0x18B0),
    ("Limbu", 0x1900),
    ("Tai Le", 0x1950),
    ("New Tai Lue", 0x1980),
    ("Khmer Symbols", 0x19E0),
    ("Buginese", 0x1A00),
    ("Tai Tham", 0x1A20),
    ("Balinese", 0x1B00),
    ("Sundanese", 0x1B80),
    ("Batak", 0x1BC0),
    ("Lepcha", 0x1C00),
    ("Ol Chiki", 0x1C50),
    ("Vedic Extensions", 0x1CD0),
    ("Phonetic Extensions", 0x1D00),
    ("Phonetic Extensions Supplement", 0x1D80),
    ("Combining Diacritical Marks Supplement", 0x1DC0),
    ("Latin Extended Additional", 0x1E00),
    ("Greek Extended", 0x1F00),
    ("General Punctuation", 0x2000),
    ("Superscripts and Subscripts", 0x2070),
    ("Currency Symbols", 0x20A0),
    ("Combining Diacritical Marks for Symbols", 0x20D0),
    ("Letterlike Symbols", 0x2100),
    ("Number Forms", 0x2150),
    ("Arrows", 0x2190),
    ("Mathematical Operators", 0x2200),
    ("Miscellaneous Technical", 0x2300),
    ("Control Pictures", 0x2400),
    ("Optical Character Recognition", 0x2440),
    ("Enclosed Alphanumerics", 0x2460),
    ("Box Drawing", 0x2500),
    ("Block Elements", 0x2580),
    ("Geometric Shapes", 0x25A0),
    ("Miscellaneous Symbols", 0x2600),
    ("Dingbats", 0x2700),
    ("Miscellaneous Mathematical Symbols-A", 0x27C0),
    ("Supplemental Arrows-A", 0x27F0),
    ("Braille Patterns", 0x2800),
    ("Supplemental Arrows-B", 0x2900),
    ("Miscellaneous Mathematical Symbols-B", 0x2980),
    ("Supplemental Mathematical Operators", 0x2A00),
    ("Miscellaneous Symbols and Arrows", 0x2B00),
    ("Glagolitic", 0x2C00),
    ("Latin Extended-C", 0x2C60),
    ("Coptic", 0x2C80),
    ("Georgian Supplement", 0x2D00),
    ("Tifinagh", 0x2D30),
    ("Ethiopic Extended", 0x2D80),
    ("Cyrillic Extended-A", 0x2DE0),
    ("Supplemental Punctuation", 0x2E00),
    ("CJK Radicals Supplement", 0x2E80),
    ("Kangxi Radicals", 0x2F00),
    ("Ideographic Description Characters", 0x2FF0),
    ("CJK Symbols and Punctuation", 0x3000),
    ("Hiragana", 0x3040),
    ("Katakana", 0x30A0),
    ("Bopomofo", 0x3100),
    ("Hangul Compatibility Jamo", 0x3130),
    ("Kanbun", 0x3190),
    ("Bopomofo Extended", 0x31A0),
    ("CJK Strokes", 0x31C0),
    ("Katakana Phonetic Extensions", 0x31F0),
    ("Enclosed CJK Letters and Months", 0x3200),
    ("CJK Compatibility", 0x3300),
    ("CJK Unified Ideographs Extension A", 0x3400),
    ("Yijing Hexagram Symbols", 0x4DC0),
    ("CJK Unified Ideographs", 0x4E00),
    ("Yi Syllables", 0xA000),
    ("Yi Radicals", 0xA490),
    ("Lisu", 0xA4D0),
    ("Vai", 0xA500),
    ("Cyrillic Extended-B", 0xA640),
    ("Bamum", 0xA6A0),
    ("Modifier Tone Letters", 0xA700),
    ("Latin Extended-D", 0xA720),
    ("Syloti Nagri", 0xA800),
    ("Common Indic Number Forms", 0xA830),
    ("Phags-pa", 0xA840),
    ("Saurashtra", 0xA880),
    ("Devanagari Extended", 0xA8E0),
    ("Kayah Li", 0xA900),
    ("Rejang", 0xA930),
    ("Hangul Jamo Extended-A", 0xA960),
    ("Javanese", 0xA980),
    ("Cham", 0xAA00),
    ("Myanmar Extended-A", 0xAA60),
    ("Tai Viet", 0xAA80),
    ("Ethiopic Extended-A", 0xAB00),
    ("Meetei Mayek", 0xABC0),
    ("Hangul Syllables", 0xAC00),
    ("Hangul Jamo Extended-B", 0xD7B0),
    ("High Surrogates", 0xD800),
    ("High Private Use Surrogates", 0xDB80),
    ("Low Surrogates", 0xDC00),
    ("Private Use Area", 0xE000),
    ("CJK Compatibility Ideographs", 0xF900),
    ("Alphabetic Presentation Forms", 0xFB00),
    ("Arabic Presentation Forms-A", 0xFB50),
    ("Variation Selectors", 0xFE00),
    ("Vertical Forms", 0xFE10),
    ("Combining Half Marks", 0xFE20),
    ("CJK Compatibility Forms", 0xFE30),
    ("Small Form Variants", 0xFE50),
    ("Arabic Presentation Forms-B", 0xFE70),
    ("Halfwidth and Fullwidth Forms", 0xFF00),
    ("Specials", 0xFFF0),
];

/// The text list's grid: 16 characters a row from U+0020 to U+FFFF, 9 rows in sight (measured:
/// Basic Latin shows "Unicode: 0x0020 - 0x00AF").
pub const TEXT_LIST_FIRST: u32 = 0x20;
pub const TEXT_LIST_SHOWN: u32 = 9;
/// The grid's rows in all.
pub const TEXT_LIST_ROWS: u32 = (0x1_0000 - TEXT_LIST_FIRST) / 16;
/// A grid row's height and a block list row's, units.
pub const TEXT_LIST_CELL: f32 = 28.0;
pub const TEXT_BLOCK_ROW: f32 = 18.0;

/// The grid row block `b` starts on.
pub fn text_block_row(b: usize) -> u32 {
    TEXT_BLOCKS.get(b).map_or(0, |&(_, c)| (c.max(TEXT_LIST_FIRST) - TEXT_LIST_FIRST) / 16)
}

/// The block code point `code` is in.
pub fn text_block_of(code: u32) -> usize {
    TEXT_BLOCKS.iter().rposition(|(_, c)| *c <= code).unwrap_or(0)
}

/// The text list's first row in sight (the grid scrolled a whole row at a time).
pub fn text_list_top(ui: &Ui) -> u32 {
    let off = ui.scroll.get(&super::hits::ScrollId::TextList).copied().unwrap_or(0.0);
    ((off / TEXT_LIST_CELL).round().max(0.0) as u32).min(TEXT_LIST_ROWS - TEXT_LIST_SHOWN)
}

/// The text list (measured: 448 x 307 units under its row; the block and the font at the top, 16
/// characters a row in a white grid, the shown range and Backspace at the foot). The grid scrolls
/// through the whole basic plane (the wheel, its bar); the block's field opens the blocks' list,
/// a block chosen there scrolls the grid to it, and the field names the block in sight.
fn text_list(out: &mut Out, ui: &mut Ui, e: &Editor, anchor: R, th: &Theme) {
    use super::hits::ScrollId;
    let a = ui.area;
    // (on a screen narrower or lower than it is, a phone's, its cells are smaller: ours)
    let (w, h) = (448.0f32.min(a.w), 307.0f32.min(a.h));
    let cell_h = (h - 55.0) / TEXT_LIST_SHOWN as f32;
    let field_w = 216.0 - (448.0 - w) / 2.0;
    let x = anchor.x.min(a.right() - w).max(a.x);
    let y = if anchor.bottom() + h <= a.bottom() { anchor.bottom() } else { (anchor.y - h).max(a.y) };
    let panel = R::new(x, y, w, h);
    out.rect_a(R::new(x + 3.0, y + 3.0, w, h), 0x4000_0000, 0.0);
    out.rect(panel, th.bar);
    out.outline(panel, th.menu_rim, 1.0, 0.0);
    out.hit(panel, Hit::Block);
    // the grid: 9 rows of 16 from the row in sight
    let grid = R::new(x + 4.0, y + 26.0, w - 15.0, h - 55.0);
    let cw = grid.w / 16.0;
    ui.extents
        .insert(ScrollId::TextList, (TEXT_LIST_ROWS as f32 * TEXT_LIST_CELL, TEXT_LIST_SHOWN as f32 * TEXT_LIST_CELL));
    let top = text_list_top(ui);
    ui.scroll.insert(ScrollId::TextList, top as f32 * TEXT_LIST_CELL);
    let first = TEXT_LIST_FIRST + top * 16;
    let block = text_block_of(first);
    let (name, _) = TEXT_BLOCKS.get(block).copied().unwrap_or(("Basic Latin", 0));
    // the block (a press opens the blocks' list) and the face (the text's own: greyed)
    let block_r = R::new(x + 4.0, y + 4.0, field_w, 18.0);
    out.round(block_r, th.field, 2.0);
    out.text(R::new(block_r.x, block_r.y, block_r.w - 16.0, block_r.h), name, layout::TEXT, th.text, Align::Centre);
    out.icon(R::new(block_r.right() - 16.0, block_r.y, 14.0, block_r.h), Icon::ChevronDown, 12.0, th.icon);
    out.hit(block_r, Hit::TextListBlocks);
    let face_r = R::new(x + 9.0 + field_w, y + 4.0, field_w, 18.0);
    out.round(face_r, th.field, 2.0);
    let face = e
        .editing_text_box()
        .map_or_else(String::new, |t| craftstudiopaint_engine::fonts::chosen(&t.font).info.display());
    out.text(R::new(face_r.x, face_r.y, face_r.w - 16.0, face_r.h), face, layout::TEXT, th.text, Align::Centre);
    out.icon(R::new(face_r.right() - 16.0, face_r.y, 14.0, face_r.h), Icon::ChevronDown, 12.0, th.icon_disabled);
    out.rect(grid, 0xFFFFFF);
    out.hit(grid, Hit::Scroll(ScrollId::TextList));
    for k in 0..TEXT_LIST_SHOWN * 16 {
        let code = first + k;
        let cell = R::new(grid.x + (k % 16) as f32 * cw, grid.y + (k / 16) as f32 * cell_h, cw, cell_h);
        let shown = char::from_u32(code).filter(|c| !c.is_control());
        match shown {
            Some(c) => {
                let size = (cw.min(cell_h) * 0.75).min(16.0);
                out.text(cell, c.to_string(), size, 0x000000, Align::Centre);
                out.hit(cell, Hit::TextListChar(code));
            }
            None => {
                // no character: a crossed box (measured)
                let b = R::new(cell.x + 2.0, cell.y + 3.0, cell.w - 4.0, cell.h - 6.0);
                out.outline(b, 0xB0B0B0, 1.0, 0.0);
                out.line(b.x, b.y, b.right(), b.bottom(), 0xB0B0B0, 1.0);
                out.line(b.right(), b.y, b.x, b.bottom(), 0xB0B0B0, 1.0);
            }
        }
    }
    // the grid's bar: where the rows in sight are among all
    let bar = R::new(grid.right() + 1.0, grid.y, 6.0, grid.h);
    out.rect(bar, th.scroll_track);
    let rows = TEXT_LIST_ROWS as f32;
    let thumb_h = (bar.h * TEXT_LIST_SHOWN as f32 / rows).max(12.0);
    let most = (TEXT_LIST_ROWS - TEXT_LIST_SHOWN) as f32;
    let thumb_y = bar.y + (bar.h - thumb_h) * top as f32 / most;
    out.round(R::new(bar.x + 0.5, thumb_y, 5.0, thumb_h), th.scroll_thumb, 2.0);
    out.hit(bar, Hit::Slider(SliderId::List(ScrollId::TextList)));
    out.text(
        R::new(x + 6.0, y + h - 25.0, 260.0f32.min(w - 98.0), 20.0),
        format!("Unicode: 0x{first:04X} - 0x{:04X}", first + TEXT_LIST_SHOWN * 16 - 1),
        layout::TEXT,
        th.text,
        Align::Left,
    );
    let back = R::new(x + w - 86.0, y + h - 24.0, 81.0, 20.0);
    out.round(back, th.field, 2.0);
    out.text(back, "Backspace", layout::TEXT, th.text, Align::Centre);
    out.hit(back, Hit::Act(Action::TextListBackspace));
    // the blocks' list open: over the grid under the field, scrolled, the block in sight lit
    if ui.text_blocks {
        let list = R::new(block_r.x, block_r.bottom(), block_r.w, grid.bottom() - block_r.bottom());
        out.rect_a(R::new(list.x + 3.0, list.y + 3.0, list.w, list.h), 0x4000_0000, 0.0);
        out.rect(list, th.bar);
        out.outline(list, th.menu_rim, 1.0, 0.0);
        let content = TEXT_BLOCKS.len() as f32 * TEXT_BLOCK_ROW;
        ui.extents.insert(ScrollId::TextBlocks, (content, list.h));
        let max = (content - list.h).max(0.0);
        let off = ui.scroll.get(&ScrollId::TextBlocks).copied().unwrap_or(0.0).clamp(0.0, max);
        ui.scroll.insert(ScrollId::TextBlocks, off);
        out.hit(list, Hit::Scroll(ScrollId::TextBlocks));
        out.clip(list);
        let skip = (off / TEXT_BLOCK_ROW) as usize;
        let fits = (list.h / TEXT_BLOCK_ROW) as usize + 2;
        for (i, (label, _)) in TEXT_BLOCKS.iter().enumerate().skip(skip).take(fits) {
            let r = R::new(list.x + 1.0, list.y + i as f32 * TEXT_BLOCK_ROW - off, list.w - 9.0, TEXT_BLOCK_ROW);
            let hit = Hit::TextListBlock(i as u8);
            if i == block || ui.hover == Some(hit) {
                out.rect(r, th.chosen_row);
            }
            out.text(R::new(r.x + 6.0, r.y, r.w - 8.0, r.h), *label, layout::TEXT, th.text, Align::Left);
            out.hit(r, hit);
        }
        out.unclip();
        let bar = R::new(list.right() - 8.0, list.y, 8.0, list.h);
        out.rect(bar, th.scroll_track);
        let th_h = (list.h * list.h / content).max(16.0);
        let ty = bar.y + (bar.h - th_h) * if max > 0.0 { off / max } else { 0.0 };
        out.round(R::new(bar.x + 1.5, ty, 5.0, th_h), th.scroll_thumb, 2.0);
        out.hit(bar, Hit::Slider(SliderId::List(ScrollId::TextBlocks)));
    }
}

/// An open dropdown's list under its field (above it when there's no room below).
fn popup(out: &mut Out, ui: &mut Ui, p: &super::Popup, th: &Theme) {
    let mut width = p.items.iter().map(|s| text_width(s, layout::TEXT) + 30.0).fold(p.anchor.w, f32::max);
    // the colour slider's pages: 162 px wide at 150 %, the words 58 px in, lines 33 px apart (measured)
    let slider_pages = p.choice == super::hits::ChoiceId::SliderPage;
    if slider_pages {
        width = 108.0;
    }
    // (no wider than the screen, its words squeezed into it: ours)
    let squeezed = width > ui.area.w;
    width = width.min(ui.area.w);
    let item = if slider_pages { 22.0 } else { ui.work.metrics().menu_item };
    let indent = if slider_pages { 58.0 / 1.5 } else { 8.0 };
    let content = p.items.len() as f32 * item + 2.0 * MENU_PAD;
    let a = ui.area;
    // no taller than the screen: a longer list (the blending modes on a phone) scrolls in it
    let height = content.min(a.h);
    let below = p.anchor.bottom() + height <= a.bottom();
    let y = if below { p.anchor.bottom() } else { (p.anchor.y - height).max(a.y) };
    let x = if p.choice == super::hits::ChoiceId::PickWays {
        // the colour settings dialog's ways: 240 px wide at 150 %, its right edge at the arrow's
        // (measured)
        width = width.max(160.0);
        (p.anchor.right() - width).max(a.x)
    } else {
        p.anchor.x.min(a.right() - width).max(a.x)
    };
    let panel = R::new(x, y, width, height);
    out.rect_a(R::new(x + 3.0, y + 3.0, width, height), 0x4000_0000, 0.0);
    out.rect(panel, th.bar);
    out.outline(panel, th.menu_rim, 1.0, 0.0);
    out.hit(panel, Hit::Block);
    let id = ScrollId::Popup;
    let most = content - height;
    if most > 0.0 {
        ui.extents.insert(id, (content, height));
        // (just opened: the chosen row in the middle)
        let chosen = (p.selected.unwrap_or(0) as f32 + 0.5) * item + MENU_PAD - height / 2.0;
        let off = ui.scroll.get(&id).copied().unwrap_or(chosen).clamp(0.0, most);
        ui.scroll.insert(id, off);
        out.hit(panel, Hit::Scroll(id));
    }
    let off = if most > 0.0 { ui.scroll.get(&id).copied().unwrap_or(0.0) } else { 0.0 };
    out.clip(panel);
    for (i, label) in p.items.iter().enumerate() {
        let r = R::new(x + 1.0, y + MENU_PAD + i as f32 * item - off, width - 2.0, item);
        if r.bottom() <= panel.y || r.y >= panel.bottom() {
            continue;
        }
        let hit = Hit::PopupItem(i as u16);
        if p.selected == Some(i) || ui.hover == Some(hit) {
            out.rect(r, th.chosen_row);
        }
        let words = R::new(r.x + indent, r.y, r.w - indent - 4.0, r.h);
        let room = if squeezed { words.w } else { f32::MAX };
        out.text_fitted(words, label.clone(), layout::TEXT, th.text, Align::Left, room);
        out.hit(r, hit);
    }
    out.unclip();
    if most > 0.0 {
        let bar = R::new(panel.right() - 6.0, panel.y + 2.0, 4.0, panel.h - 4.0);
        let h = (bar.h * height / content).max(16.0);
        out.round(R::new(bar.x, bar.y + (bar.h - h) * off / most, bar.w, h), th.scroll_thumb, 2.0);
    }
}

/// The layer palette's palette colours (measured at 150 %: 183 px wide right under the box at its
/// left, a 1 px `#383838` rim; rows 34 px apart from 3 px down, lit 32 px tall and 3 px in from
/// either side; each colour's swatch 25 x 22 px, 8 px in and 5 px down, a 1 px `#C0C0C0` rim, an
/// empty one's rim lighter; the names from 40 px in; another colour opens the colour settings).
fn palette_list(out: &mut Out, ui: &Ui, p: &super::Popup, th: &Theme) {
    let px = 1.0 / 1.5;
    let (width, pitch) = (183.0 * px, 34.0 * px);
    let height = p.items.len() as f32 * pitch + 4.0 * px;
    let a = ui.area;
    let below = p.anchor.bottom() + height <= a.bottom();
    let y = if below { p.anchor.bottom() } else { (p.anchor.y - height).max(a.y) };
    let x = p.anchor.x.min(a.right() - width).max(a.x);
    let panel = R::new(x, y, width, height);
    out.rect_a(R::new(x + 3.0, y + 3.0, width, height), 0x4000_0000, 0.0);
    out.rect(panel, th.list);
    out.outline(panel, th.menu_rim, px, 0.0);
    out.hit(panel, Hit::Block);
    let colours = craftstudiopaint_engine::document::PALETTE_COLOURS;
    for (i, label) in p.items.iter().enumerate() {
        let row = R::new(x + 3.0 * px, y + 3.0 * px + i as f32 * pitch, width - 6.0 * px, 32.0 * px);
        let hit = Hit::PopupItem(i as u16);
        let lit = p.selected == Some(i) || ui.hover == Some(hit);
        if lit {
            out.rect(row, th.chosen_row);
        }
        let swatch = R::new(x + 8.0 * px, row.y + 5.0 * px, 25.0 * px, 22.0 * px);
        match i.checked_sub(1).and_then(|k| colours.get(k)) {
            Some((_, c)) => {
                out.rect(swatch, *c);
                out.outline(swatch, PALETTE_SWATCH_RIM, px, 0.0);
            }
            None => out.outline(swatch, if lit { 0xA7AAAF } else { 0x9F9F9F }, px, 0.0),
        }
        let text_r = R::new(x + 40.0 * px, row.y, row.w - 40.0 * px, row.h);
        out.text(text_r, label.clone(), layout::TEXT, th.text, Align::Left);
        out.hit(row, hit);
    }
}

/// A palette colour swatch's rim (measured `#C0C0C0`).
const PALETTE_SWATCH_RIM: u32 = 0xC0C0C0;

/// The tablet's dialog lists (measured on the New dialog's working profile list and Command Bar
/// Settings' source list, px, 2.5 a unit): right under the box from the box's left, 2 px wider,
/// rimmed `#383838` a pixel wide over the lists' `#3F3F3F`, with the menus' soft shadow; rows
/// `[pitch, top, lit_in, lit_down]` 50 px apart from 2 px in (the rim and a pixel; as much under the
/// last), the lit one `#606A80` 3 px in from the panel's sides and a pixel in from its row's top and
/// foot.
pub const TABLET_PROFILE_ROWS: [f32; 4] = [50.0, 2.0, 3.0, 1.0];
/// Its words `[plain, under a heading]` from 12 and 35 px in (ink; our face's first column a pixel
/// into its box): the source list's rows and the profiles' headings from 12, the profiles from 35,
/// all `#DADADA`.
pub const TABLET_PROFILE_WORDS: [f32; 2] = [11.0, 34.0];
/// New's resolution list on the tablet, rim to rim in px (measured: rims 627 and 751 px for the box's
/// 627 and 689, wider than the box for its words: "1200 dpi"'s ink 637-740, 10 px clear either side).
pub const TABLET_DPI_LIST_W: f32 = 125.0;
/// A tablet dialog's list never narrower than its widest words and this many px after their box (our
/// face's words a little wider than the reference's: room kept where a measured width is too tight).
pub const TABLET_LIST_PAST: f32 = 3.0;
/// The tablet's lists of pictures, px (measured on New's basic expression colour list: the same panel,
/// rows 61 px apart, the lit one 59 px tall): `[pitch, picture's middle, words]`, the pictures' middle
/// 32.5 px in from the panel's left edge and halfway down the row, the words' box 63 px in (ink from
/// 64).
pub const TABLET_PICTURE_ROWS: [f32; 3] = [61.0, 32.5, 63.0];
/// The dialogs' lists that open so on the tablet: New's working profile, size, resolution and basic
/// expression colour lists (measured), its unit, timelapse and preset lists (GUESS: as its others,
/// not captured open), Command Bar Settings' source list (measured).
const TABLET_DIALOG_LISTS: [super::hits::ChoiceId; 8] = [
    super::hits::ChoiceId::WorkingProfile,
    super::hits::ChoiceId::DialogSize,
    super::hits::ChoiceId::DialogDpi,
    super::hits::ChoiceId::BarSource,
    super::hits::ChoiceId::NewExpression,
    super::hits::ChoiceId::NewUnit,
    super::hits::ChoiceId::NewTimelapse,
    super::hits::ChoiceId::NewPreset,
];
/// Its headings' lines `[height, down, from RGB, from CMYK, short]` (measured): 2 px of `#888888` 24 px
/// down the heading's row, from 75 px in for "RGB" and 99 px for "CMYK" to 3 px short of the panel's
/// right.
pub const TABLET_PROFILE_LINE: [f32; 5] = [2.0, 24.0, 75.0, 99.0, 3.0];
pub const TABLET_PROFILE_LINE_INK: u32 = 0x888888;
/// A tablet list's box while its list shows (measured): rimmed white, its fill under `#56678C` at
/// 136 / 255 (`#585858` to `#576074` in New, `#676767` to `#5E677B` in Command Bar Settings; the
/// words and the chevron as they were, the list's shadow darkening its foot). After the list closes
/// the rim stays white, the fill as it was, until another of the dialog's controls is pressed.
pub const TABLET_LIST_OPEN: [u32; 2] = [0xFFFFFF, 0x8856_678C];
const TABLET_LIST_OPEN_LIGHT: [u32; 2] = [0x191919, 0xFFCE_DCF2];

/// Lights the tablet's list box `hit` (see [`TABLET_LIST_OPEN`]): the rim and, while `open`, the fill
/// the dialog drew for it recoloured where they are, so its words and chevron stay over them.
fn light_list_box(out: &mut Out, hit: Hit, open: bool, th: &Theme) {
    let Some(b) = out.hits.iter().rev().find_map(|(r, h)| (*h == hit).then_some(*r)) else {
        return;
    };
    // (the light interface's as the phone's lists there: measured)
    let [rim, tint] = if th.is_light() { TABLET_LIST_OPEN_LIGHT } else { TABLET_LIST_OPEN };
    let under = |dst: u32| {
        let a = tint >> 24;
        let mix = |s: u32| ((((tint >> s) & 0xFF) * a + ((dst >> s) & 0xFF) * (255 - a) + 127) / 255) << s;
        0xFF00_0000 | mix(16) | mix(8) | mix(0)
    };
    let inner = b.inset(layout::DEVICE_LINE);
    let same = |x: f32, y: f32, w: f32, h: f32, r: R| {
        (x - r.x).abs() < 1e-3 && (y - r.y).abs() < 1e-3 && (w - r.w).abs() < 1e-3 && (h - r.h).abs() < 1e-3
    };
    // (a box drawn without a rim: its one square tinted, the rim laid round it)
    let whole = |s: &super::draw::Shape, r: R| matches!(s, super::draw::Shape::Rect { x, y, w, h, .. } if same(*x, *y, *w, *h, r));
    if !out.shapes.iter().any(|s| whole(s, inner)) {
        if let Some(i) = out.shapes.iter().rposition(|s| whole(s, b)) {
            if let Some(super::draw::Shape::Rect { colour, .. }) = out.shapes.get_mut(i).filter(|_| open) {
                *colour = under(*colour);
            }
            let line = layout::DEVICE_LINE;
            let rim = super::draw::Shape::Outline {
                x: b.x,
                y: b.y,
                w: b.w,
                h: b.h,
                colour: 0xFF00_0000 | rim,
                width: line,
                radius: 0.0,
            };
            out.shapes.insert(i + 1, rim);
        }
        return;
    }
    let (mut rim_done, mut fill_done) = (false, !open);
    for s in out.shapes.iter_mut().rev() {
        if let super::draw::Shape::Rect { x, y, w, h, colour, .. } = s {
            if !fill_done && same(*x, *y, *w, *h, inner) {
                *colour = under(*colour);
                fill_done = true;
            } else if !rim_done && same(*x, *y, *w, *h, b) {
                *colour = 0xFF00_0000 | rim;
                rim_done = true;
            }
        }
        if rim_done && fill_done {
            break;
        }
    }
}

/// A dialog's list's headings, each before the row at its place: the working profiles' kinds; New's
/// presets' (read: the stock presets are listed under "Default", the ones added under "User preset";
/// GUESS: drawn as the working profiles' headings, as the phone's list shows its "Default"), `stock` of
/// its `rows` the app's own.
pub(super) fn list_headings(choice: super::hits::ChoiceId, rows: usize, stock: usize) -> Vec<(usize, &'static str)> {
    match choice {
        super::hits::ChoiceId::WorkingProfile => super::dialog::WORKING_PROFILE_HEADINGS.to_vec(),
        super::hits::ChoiceId::NewPreset => {
            let mut h = vec![(0, "Default")];
            if rows > stock {
                h.push((stock, "User preset"));
            }
            h
        }
        _ => Vec::new(),
    }
}

/// A tablet dialog's list (see [`TABLET_PROFILE_ROWS`]): its rows, the working profiles and New's
/// presets under their headings.
fn tablet_list(out: &mut Out, ui: &Ui, p: &super::Popup, th: &Theme) {
    use super::dialog::TABLET_TEXT;
    let l = layout::DEVICE_LINE;
    let stock = match &ui.dialog {
        Some(super::Dialog::NewCanvas(n)) => n.listed_stock(),
        _ => super::dialog::NEW_PRESETS.len(),
    };
    let headings = list_headings(p.choice, p.items.len(), stock);
    let profiles = p.choice == super::hits::ChoiceId::WorkingProfile;
    let pictures = p.choice == super::hits::ChoiceId::NewExpression;
    let [pitch, top, lit_in, lit_down] = TABLET_PROFILE_ROWS.map(|v| v * l);
    let [picture_pitch, picture_mid, picture_words] = TABLET_PICTURE_ROWS;
    let pitch = if pictures { picture_pitch * l } else { pitch };
    let rows = p.items.len() + headings.len();
    // as wide as the box and 2 px (New's resolution list as measured), and never narrower than its
    // words (on whole pixels)
    let [plain_in, under_in] = TABLET_PROFILE_WORDS;
    let words_in = match (pictures, headings.is_empty()) {
        (true, _) => picture_words,
        (false, true) => plain_in,
        (false, false) => under_in,
    };
    let widest = p.items.iter().map(|s| text_width(s, TABLET_TEXT)).fold(0.0, f32::max);
    let words = ((words_in + TABLET_LIST_PAST) * l + widest) / l;
    let measured = if p.choice == super::hits::ChoiceId::DialogDpi { TABLET_DPI_LIST_W * l } else { 0.0 };
    let width = (p.anchor.w + 2.0 * l).max(measured).max(words.ceil() * l);
    let height = rows as f32 * pitch + 2.0 * top;
    let a = ui.area;
    let below = p.anchor.bottom() + height <= a.bottom() + 0.01;
    let y = if below { p.anchor.bottom() } else { (p.anchor.y - height).max(a.y) };
    let panel = R::new(p.anchor.x, y, width, height);
    tablet_menu_shadow(out, panel);
    out.rect(panel, th.list);
    out.outline(panel, th.menu_rim, l, 0.0);
    out.hit(panel, Hit::Block);
    let heading_in = plain_in * l;
    let words_in = words_in * l;
    let [line_h, line_down, rgb_from, cmyk_from, line_short] = TABLET_PROFILE_LINE.map(|v| v * l);
    let row_at = |k: usize| R::new(panel.x, panel.y + top + k as f32 * pitch, width, pitch);
    let mut k = 0;
    for (i, label) in p.items.iter().enumerate() {
        if let Some((h, (_, heading))) = headings.iter().enumerate().find(|(_, (before, _))| *before == i) {
            let r = row_at(k);
            // (the profiles' measured; another heading's as far after its words as RGB's)
            let from = match (profiles, h) {
                (true, 0) => rgb_from,
                (true, _) => cmyk_from,
                _ => rgb_from + text_width(heading, TABLET_TEXT) - text_width("RGB", TABLET_TEXT),
            };
            out.text(R::new(r.x + heading_in, r.y, r.w - heading_in, r.h), *heading, TABLET_TEXT, th.text, Align::Left);
            out.rect(R::new(r.x + from, r.y + line_down, r.w - from - line_short, line_h), TABLET_PROFILE_LINE_INK);
            k += 1;
        }
        let r = row_at(k);
        let hit = Hit::PopupItem(i as u16);
        if p.selected == Some(i) || ui.hover == Some(hit) {
            out.rect(R::new(r.x + lit_in, r.y + lit_down, r.w - 2.0 * lit_in, r.h - 2.0 * lit_down), th.chosen_row);
        }
        if pictures {
            super::dialog::expression_picture(out, r.x + picture_mid * l, r.y + r.h / 2.0, i, th);
        }
        let words = R::new(r.x + words_in, r.y, r.w - words_in - lit_in, r.h);
        out.text(words, label.clone(), TABLET_TEXT, th.text, Align::Left);
        out.hit(r, hit);
        k += 1;
    }
}

/// The font list (measured: 200 units wide under the Font row, a face a row, each named in its
/// own face, the chosen one lit, scrolled; above the row when there's no room below).
fn font_list(out: &mut Out, ui: &mut Ui, p: &super::Popup, th: &Theme) {
    // the faces whose names hold what is searched for, any case (measured: "ari" lists 20 of
    // 462)
    let query = ui.font_search.to_lowercase();
    let shown: Vec<usize> = (0..p.items.len())
        .filter(|i| query.is_empty() || p.items.get(*i).is_some_and(|n| n.to_lowercase().contains(&query)))
        .collect();
    let (search_h, foot_h) = (FONT_ROW, 18.0);
    // (no taller than the screen, a phone on its side: ours)
    let room = ((ui.area.h - 2.0 * MENU_PAD - search_h - foot_h) / FONT_ROW).max(1.0) as usize;
    let rows = shown.len().clamp(1, FONT_LIST_ROWS.min(room));
    let (width, height) = (FONT_LIST_W, rows as f32 * FONT_ROW + 2.0 * MENU_PAD + search_h + foot_h);
    let a = ui.area;
    let below = p.anchor.bottom() + height <= a.bottom();
    let y = if below { p.anchor.bottom() } else { (p.anchor.y - height).max(a.y) };
    let x = p.anchor.x.min(a.right() - width).max(a.x);
    let panel = R::new(x, y, width, height);
    out.rect_a(R::new(x + 3.0, y + 3.0, width, height), 0x4000_0000, 0.0);
    out.rect(panel, th.header);
    out.hit(panel, Hit::Block);
    // the search field on top, its hint while empty
    let search = R::new(x + MENU_PAD, y + MENU_PAD, width - 2.0 * MENU_PAD, search_h - 2.0);
    out.rect(search, th.field);
    out.icon(R::new(search.x, search.y, 20.0, search.h), Icon::ZoomIn, 13.0, th.icon);
    let typing = ui.field.as_ref().is_some_and(|f| f.0 == FieldId::FontSearch);
    let text_r = R::new(search.x + 22.0, search.y, search.w - 26.0, search.h);
    if ui.font_search.is_empty() && !typing {
        out.text(text_r, "Font name", layout::TEXT, th.text_disabled, Align::Left);
    } else if !typing {
        out.text(text_r, ui.font_search.clone(), layout::TEXT, th.text, Align::Left);
    }
    out.hit(text_r, Hit::Field(FieldId::FontSearch));
    let view = R::new(x + MENU_PAD, search.bottom() + 2.0, width - 2.0 * MENU_PAD, rows as f32 * FONT_ROW);
    out.rect(view, th.list);
    let content = shown.len() as f32 * FONT_ROW;
    ui.extents.insert(super::hits::ScrollId::Fonts, (content, view.h));
    let max = (content - view.h).max(0.0);
    let offset = ui.scroll.get(&super::hits::ScrollId::Fonts).copied().unwrap_or(0.0).clamp(0.0, max);
    ui.scroll.insert(super::hits::ScrollId::Fonts, offset);
    out.hit(view, Hit::Scroll(super::hits::ScrollId::Fonts));
    let bar_w = if max > 0.0 { 8.0 } else { 0.0 };
    out.clip(view);
    let first = (offset / FONT_ROW) as usize;
    let faces = craftstudiopaint_engine::fonts::faces();
    for (row, i) in shown.iter().copied().enumerate().skip(first).take(rows + 1) {
        let r = R::new(view.x, view.y + row as f32 * FONT_ROW - offset, view.w - bar_w, FONT_ROW - 1.0 / 1.5);
        let hit = Hit::PopupItem(i.min(u16::MAX as usize) as u16);
        if p.selected == Some(i) {
            out.rect(r, th.font_chosen);
        } else if ui.hover == Some(hit) {
            out.rect(r, th.hover);
        }
        out.rect(R::new(r.x, r.bottom(), r.w, 1.0 / 1.5), th.divider);
        // the name in its own face: a picture the core draws
        let label = R::new(r.x + 2.0, r.y, r.w - 4.0, r.h);
        let colour = th.text;
        if faces.get(i).is_some() {
            let id = super::images::FONT_NAME + i as u64;
            let version = ui.images.want(id, label.w, label.h, ui.density, u64::from(colour), colour as f32);
            out.image(label, id, version);
        }
        out.hit(r, hit);
    }
    out.unclip();
    if max > 0.0 {
        let bar = R::new(view.right() - bar_w, view.y, bar_w, view.h);
        out.rect(bar, th.scroll_track);
        let h = (view.h * view.h / content).max(16.0);
        let ty = bar.y + (bar.h - h) * offset / max;
        out.round(R::new(bar.x + 1.5, ty, 5.0, h), th.scroll_thumb, 2.0);
        out.hit(bar, Hit::Slider(SliderId::List(super::hits::ScrollId::Fonts)));
    }
    // the count shown of all (measured "(20 / 462)")
    let foot = R::new(x + MENU_PAD, view.bottom(), width - 2.0 * MENU_PAD - 4.0, foot_h);
    out.text(foot, format!("({} / {})", shown.len(), p.items.len()), layout::TEXT, th.text, Align::Right);
}

/// One button of the command bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CommandButton {
    /// Its name in the kept layout (`Prefs::command_bar`).
    pub key: &'static str,
    pub icon: Icon,
    pub action: Action,
    /// A narrow button opening a list (the save button's).
    list: Option<u8>,
}

const fn button(key: &'static str, icon: Icon, action: Action) -> CommandButton {
    CommandButton { key, icon, action, list: None }
}

const fn arrange(how: Arrange) -> Action {
    Action::Align(AlignAction::Do(how))
}

/// The command bar's groups, left to right (measured: the menu, touch gestures and the companion
/// app, its button the maker's logo: ours the app's mark | new, open, save and its list | undo, redo
/// | clear, fill, scale/rotate | flip | connect to a phone | support | the bar's settings, opening
/// Command Bar Settings; the ones needing an online service lit, telling it isn't there yet).
const COMMANDS: [&[CommandButton]; 8] = [
    &[
        CommandButton { key: "menu", icon: Icon::Menu, action: Action::Nothing, list: Some(APP_MENU) },
        button("touch", Icon::Touch, Action::TouchGestures),
        button("companion", Icon::AppLogo, Action::NotYet),
    ],
    &[
        button("new", Icon::New, Action::New),
        button("open", Icon::Open, Action::Open),
        button("save", Icon::Save, Action::Save),
        CommandButton { key: "saveList", icon: Icon::ChevronDown, action: Action::Nothing, list: Some(SAVE_MENU) },
    ],
    &[button("undo", Icon::Undo, Action::Cmd(Command::Undo)), button("redo", Icon::Redo, Action::Cmd(Command::Redo))],
    &[
        button("clear", Icon::Clear, Action::Clear),
        button("fill", Icon::ToolFill, Action::Fill),
        button("scaleRotate", Icon::ScaleRotate, Action::Transform(0)),
    ],
    &[button("flipHorizontal", Icon::FlipHorizontal, Action::Cmd(Command::FlipHorizontal))],
    &[button("phone", Icon::Phone, Action::NotYet)],
    &[button("support", Icon::Support, Action::NotYet)],
    &[button("barSettings", Icon::BarSettings, Action::BarSettings)],
];

/// The tablet app's first group: the menu, Hide all palettes, touch gestures and the companion app
/// (measured).
const TABLET_FIRST: &[CommandButton] = &[
    CommandButton { key: "menu", icon: Icon::Menu, action: Action::Nothing, list: Some(APP_MENU) },
    button("hidePalettes", Icon::HidePalettes, Action::HidePalettes),
    button("touch", Icon::Touch, Action::TouchGestures),
    button("companion", Icon::AppLogo, Action::NotYet),
];

/// The commands Command Bar Settings' Add puts on the bar besides the bar's own (those our icons draw
/// so far), each with its key, its picture and its menu line's action; any other menu line needs its
/// own picture first (`tools/icons/draw_icons.py`, our style).
const ADDABLE: &[CommandButton] = &[
    button("zoomIn", Icon::ZoomIn, Action::Cmd(Command::ZoomIn)),
    button("zoomOut", Icon::ZoomOut, Action::Cmd(Command::ZoomOut)),
    button("actualSize", Icon::ActualSize, Action::Cmd(Command::ActualSize)),
    button("fit", Icon::Fit, Action::Cmd(Command::Fit)),
    button("rotateLeft", Icon::RotateLeft, Action::Cmd(Command::RotateLeft)),
    button("rotateRight", Icon::RotateRight, Action::Cmd(Command::RotateRight)),
    button("resetRotation", Icon::ResetRotation, Action::Cmd(Command::ResetRotation)),
    button("flipVertical", Icon::FlipVertical, Action::FlipVertical),
    button("deselect", Icon::Deselect, Action::Deselect),
    button("invertSelection", Icon::Invert, Action::InvertSelection),
    button("expandSelection", Icon::Expand, Action::ExpandSelection),
    button("shrinkSelection", Icon::Shrink, Action::ShrinkSelection),
    button("crop", Icon::Crop, Action::CropToSelection),
    button("newRasterLayer", Icon::NewRaster, Action::Layer(LayerAction::NewLayer)),
    button("duplicateLayer", Icon::Duplicate, Action::Layer(LayerAction::Duplicate)),
    button("deleteLayer", Icon::Delete, Action::Layer(LayerAction::Delete)),
    button("mergeDown", Icon::MergeDown, Action::Layer(LayerAction::MergeDown)),
    button("cut", Icon::Cut, Action::Cut),
    button("copy", Icon::Copy, Action::Copy),
    button("paste", Icon::Paste, Action::Paste),
    button("clearOutside", Icon::DeleteOutside, Action::ClearOutside),
    button("selectAll", Icon::SelectAll, Action::SelectAll),
    button("reselect", Icon::Reselect, Action::Reselect),
    button("fitNavigator", Icon::FitNavigator, Action::FitNavigator),
    button("newVectorLayer", Icon::NewVector, Action::Layer(LayerAction::NewVector)),
    button("newLayerFolder", Icon::NewFolder, Action::Layer(LayerAction::NewFolder)),
    button("layerMask", Icon::Mask, Action::Layer(LayerAction::Mask)),
    button("applyMask", Icon::ApplyMask, Action::Layer(LayerAction::ApplyMask)),
    button("referenceLayer", Icon::Reference, Action::Layer(LayerAction::Reference)),
    button("draftLayer", Icon::Draft, Action::Layer(LayerAction::Draft)),
    button("clipBelow", Icon::Clip, Action::Layer(LayerAction::Clip)),
    button("lockLayer", Icon::Lock, Action::Layer(LayerAction::Lock)),
    button("lockAlpha", Icon::LockAlpha, Action::Layer(LayerAction::LockAlpha)),
    button("transferDown", Icon::TransferDown, Action::Layer(LayerAction::TransferDown)),
    button("mergeVisible", Icon::MergeVisible, Action::Layer(LayerAction::MergeVisible)),
    button("flatten", Icon::Flatten, Action::Layer(LayerAction::Flatten)),
    button("saveAs", Icon::SaveAs, Action::SaveAs),
    button("close", Icon::CloseDoc, Action::Close),
    button("revert", Icon::Revert, Action::Revert),
    button("canvasSize", Icon::CanvasSize, Action::CanvasSize),
    button("imageResolution", Icon::ImageResolution, Action::ImageResolution),
    button("grid", Icon::Grid, Action::Grid),
    button("rulerBar", Icon::RulerBar, Action::RulerBar),
    button("quickMask", Icon::QuickMask, Action::QuickMask),
    button("colourGamut", Icon::ColourGamut, Action::ColourGamut),
    button("preferences", Icon::Preferences, Action::Preferences),
    button("toneCurve", Icon::ToneCurve, Action::Adjust(AdjustKind::ToneCurve)),
    button("brightnessContrast", Icon::BrightnessContrast, Action::Adjust(AdjustKind::BrightnessContrast)),
    button("hueSaturation", Icon::HueSaturation, Action::Adjust(AdjustKind::HueSaturation)),
    button("gaussianBlur", Icon::GaussianBlur, Action::Adjust(AdjustKind::Gaussian)),
    button("levelCorrection", Icon::LevelCorrection, Action::Adjust(AdjustKind::Levels)),
    button("freeTransform", Icon::FreeTransform, Action::Transform(3)),
    button("flipLayerHorizontal", Icon::FlipLayerHorizontal, Action::Transform(1)),
    button("flipLayerVertical", Icon::FlipLayerVertical, Action::Transform(2)),
    button("rotate90", Icon::Rotate90, Action::RotateTo(90)),
    button("rotate180", Icon::Rotate180, Action::RotateTo(180)),
    button("rotate270", Icon::Rotate270, Action::RotateTo(270)),
    button("snapRulers", Icon::SnapRulers, Action::SnapRulers),
    button("snapSpecial", Icon::SnapSpecial, Action::SnapSpecial),
    button("snapGrid", Icon::SnapGrid, Action::SnapGrid),
    button("snapGuides", Icon::SnapGuides, Action::SnapGuides),
    button("snapCanvas", Icon::SnapCanvas, Action::SnapCanvas),
    button("layerAbove", Icon::LayerAbove, Action::Layer(LayerAction::ChooseAbove)),
    button("layerBelow", Icon::LayerBelow, Action::Layer(LayerAction::ChooseBelow)),
    button("rasterize", Icon::Rasterize, Action::Layer(LayerAction::Rasterize)),
    button("convertLayer", Icon::ConvertLayer, Action::ConvertLayer),
    button("pasteShown", Icon::PasteShown, Action::PasteShown),
    button("posterize", Icon::Posterize, Action::Adjust(AdjustKind::Posterize)),
    button("reverseGradient", Icon::ReverseGradient, Action::Adjust(AdjustKind::Reverse)),
    button("colourBalance", Icon::ColourBalance, Action::Adjust(AdjustKind::ColourBalance)),
    button("binarize", Icon::Binarize, Action::Adjust(AdjustKind::Binarize)),
    button("gradientMap", Icon::GradientMap, Action::Adjust(AdjustKind::GradientMap)),
    button("colourMatch", Icon::ColourMatch, Action::Adjust(AdjustKind::ColorMatch)),
    button("blur", Icon::Blur, Action::Adjust(AdjustKind::Blur)),
    button("blurStrong", Icon::BlurStrong, Action::Adjust(AdjustKind::BlurStrong)),
    button("motionBlur", Icon::MotionBlur, Action::Adjust(AdjustKind::Motion)),
    button("radialBlur", Icon::RadialBlur, Action::Adjust(AdjustKind::Radial)),
    button("lineWidth", Icon::LineWidth, Action::Adjust(AdjustKind::LineWidth)),
    button("panorama", Icon::Panorama, Action::Adjust(AdjustKind::Panorama)),
    button("curvedSurface", Icon::CurvedSurface, Action::Adjust(AdjustKind::Curved)),
    button("fishEye", Icon::FishEye, Action::Adjust(AdjustKind::FishEye)),
    button("geometricDistortion", Icon::GeometricDistortion, Action::Adjust(AdjustKind::Geometric)),
    button("pinch", Icon::Pinch, Action::Adjust(AdjustKind::Pinch)),
    button("polarCoordinates", Icon::PolarCoordinates, Action::Adjust(AdjustKind::Polar)),
    button("ripple", Icon::Ripple, Action::Adjust(AdjustKind::Ripple)),
    button("twirl", Icon::Twirl, Action::Adjust(AdjustKind::Twirl)),
    button("wave", Icon::Wave, Action::Adjust(AdjustKind::Wave)),
    button("zigZag", Icon::ZigZag, Action::Adjust(AdjustKind::ZigZag)),
    button("mosaic", Icon::Mosaic, Action::Adjust(AdjustKind::Mosaic)),
    button("perlinNoise", Icon::PerlinNoise, Action::Adjust(AdjustKind::PerlinNoise)),
    button("sharpen", Icon::Sharpen, Action::Adjust(AdjustKind::Sharpen)),
    button("sharpenMore", Icon::SharpenMore, Action::Adjust(AdjustKind::SharpenMore)),
    button("unsharpMask", Icon::UnsharpMask, Action::Adjust(AdjustKind::UnsharpMask)),
    button("scale", Icon::Scale, Action::Transform(8)),
    button("rotate", Icon::Rotate, Action::Transform(9)),
    button("distort", Icon::Distort, Action::Transform(4)),
    button("skew", Icon::Skew, Action::Transform(5)),
    button("perspective", Icon::Perspective, Action::Transform(6)),
    button("meshTransformation", Icon::Mesh, Action::Transform(7)),
    button("puppetWarp", Icon::PuppetWarp, Action::Transform(10)),
    button("newBrightnessContrast", Icon::NewBrightnessContrast, Action::NewCorrection(AdjustKind::BrightnessContrast)),
    button("newHueSaturation", Icon::NewHueSaturation, Action::NewCorrection(AdjustKind::HueSaturation)),
    button("newPosterize", Icon::NewPosterize, Action::NewCorrection(AdjustKind::Posterize)),
    button("newReverseGradient", Icon::NewReverseGradient, Action::NewCorrection(AdjustKind::Reverse)),
    button("newLevelCorrection", Icon::NewLevelCorrection, Action::NewCorrection(AdjustKind::Levels)),
    button("newToneCurve", Icon::NewToneCurve, Action::NewCorrection(AdjustKind::ToneCurve)),
    button("newColourBalance", Icon::NewColourBalance, Action::NewCorrection(AdjustKind::ColourBalance)),
    button("newBinarize", Icon::NewBinarize, Action::NewCorrection(AdjustKind::Binarize)),
    button("newGradientMap", Icon::NewGradientMap, Action::NewCorrection(AdjustKind::GradientMap)),
    button("newFromClipboard", Icon::NewFromClipboard, Action::NewFromClipboard),
    // File > Import's pictures, what the photo library gives and takes, and other apps
    button("newFromPhoto", Icon::NewFromPhoto, Action::Import(ImportFrom::NewFromPhoto)),
    button("importImage", Icon::ImportImage, Action::Import(ImportFrom::Image)),
    button("importPattern", Icon::ImportPattern, Action::Import(ImportFrom::Pattern)),
    button("importPhoto", Icon::ImportPhoto, Action::Import(ImportFrom::Photo)),
    button("importCamera", Icon::ImportCamera, Action::Import(ImportFrom::Camera)),
    button("exportPhoto", Icon::SavePicture, Action::ExportPhoto),
    button("shareCanvas", Icon::ShareOut, Action::ShareCanvas),
    button("exportCraft", Icon::ExportCraft, Action::Export(FileKind::Project)),
    button("exportClip", Icon::ExportClip, Action::Export(FileKind::Clip)),
    button("exportBmp", Icon::ExportBmp, Action::Export(FileKind::Bmp)),
    button("exportJpeg", Icon::ExportJpeg, Action::Export(FileKind::Jpeg)),
    button("exportPng", Icon::ExportPng, Action::ExportPng),
    button("exportTiff", Icon::ExportTiff, Action::Export(FileKind::Tiff)),
    button("exportTga", Icon::ExportTga, Action::Export(FileKind::Tga)),
    button("exportWebp", Icon::ExportWebp, Action::Export(FileKind::Webp)),
    button("exportPsb", Icon::ExportPsb, Action::Export(FileKind::Psb)),
    button("exportPsd", Icon::ExportPsd, Action::ExportPsd),
    button("exportPdf", Icon::ExportPdf, Action::ExportPdf),
    // File > Export animation's lines and Window > Timeline
    button("exportSequence", Icon::ExportSequence, Action::Anim(AnimAction::ExportSequence)),
    button("exportGif", Icon::ExportGif, Action::Anim(AnimAction::ExportFile(FileKind::Gif))),
    button("exportApng", Icon::ExportApng, Action::Anim(AnimAction::ExportFile(FileKind::Apng))),
    button("exportWebpAnimation", Icon::ExportWebpAnim, Action::Anim(AnimAction::ExportFile(FileKind::WebpAnim))),
    button("exportMovie", Icon::ExportMovie, Action::Anim(AnimAction::ExportFile(FileKind::Avi))),
    button("showTimeline", Icon::TlEditTimeline, Action::Anim(AnimAction::TimelinePalette)),
    button("batchExport", Icon::BatchExport, Action::BatchExport),
    button("recordTimelapse", Icon::RecordTimelapse, Action::LapseRecord),
    button("exportTimelapse", Icon::ExportTimelapse, Action::LapseExport),
    button("quit", Icon::Quit, Action::Quit),
    button("about", Icon::About, Action::About),
    button("shareLog", Icon::ShareLog, Action::ShareLog),
    button("simpleMode", Icon::SimpleMode, Action::SimpleMode(true)),
    button("resetLayout", Icon::ResetLayout, Action::ResetLayout),
    button("desktopLayout", Icon::LayoutDesktop, Action::Layout(LayoutKind::Desktop)),
    button("tabletLayout", Icon::LayoutTablet, Action::Layout(LayoutKind::Tablet)),
    button("registerWorkspace", Icon::WorkspaceRegister, Action::WorkspaceRegister),
    button("manageWorkspace", Icon::WorkspaceManage, Action::WorkspaceManage),
    button("workspaceImportSettings", Icon::WorkspaceImportSettings, Action::WorkspaceImportSettings),
    button("reloadWorkspace", Icon::WorkspaceReload, Action::WorkspaceReload),
    button("importWorkspace", Icon::WorkspaceImport, Action::WorkspaceImport),
    button("exportWorkspace", Icon::WorkspaceExport, Action::WorkspaceExport),
    button(
        "illustrationWorkspace",
        Icon::WorkspaceIllustration,
        Action::WorkspaceLoad(super::workspaces::Which::Stock(0)),
    ),
    button("comicWorkspace", Icon::WorkspaceComic, Action::WorkspaceLoad(super::workspaces::Which::Stock(1))),
    button("commandBar", Icon::CommandBar, Action::CommandBar),
    button("advancedToolSettings", Icon::AdvancedSettings, Action::Advanced),
    button("hideTitleBar", Icon::HideTitleBar, Action::HideTitleBar),
    button("alwaysTabs", Icon::AlwaysTabs, Action::AlwaysTabs),
    // the palettes' lines: their tabs' pictures (the two without a tab, ours)
    button("showTool", Icon::ShowTools, Action::TogglePalette(Palette::Tool)),
    button("showToolGroup", Icon::TabToolGroup, Action::TogglePalette(Palette::ToolGroup)),
    button("showToolSettings", Icon::TabToolSettings, Action::TogglePalette(Palette::ToolSettings)),
    button("showToolSliders", Icon::ShowToolSliders, Action::TogglePalette(Palette::ToolSlider)),
    button("showColourWheel", Icon::TabColourWheel, Action::TogglePalette(Palette::ColourWheel)),
    button("showColourSlider", Icon::TabColourSlider, Action::TogglePalette(Palette::ColourSlider)),
    button("showColourSet", Icon::TabColourSet, Action::TogglePalette(Palette::ColourSet)),
    button("showIntermediate", Icon::TabIntermediate, Action::TogglePalette(Palette::IntermediateColour)),
    button("showApproximate", Icon::TabApproximate, Action::TogglePalette(Palette::ApproximateColour)),
    button("showColourHistory", Icon::TabColourHistory, Action::TogglePalette(Palette::ColourHistory)),
    button("showLayer", Icon::TabLayer, Action::TogglePalette(Palette::Layer)),
    button("showLayerProperty", Icon::TabLayerProperty, Action::TogglePalette(Palette::LayerProperty)),
    button("showNavigator", Icon::TabNavigator, Action::TogglePalette(Palette::Navigator)),
    button("showSubView", Icon::TabSubView, Action::TogglePalette(Palette::SubView)),
    button("showHistory", Icon::TabHistory, Action::TogglePalette(Palette::History)),
    button("showAutoAction", Icon::TabAutoAction, Action::TogglePalette(Palette::AutoAction)),
    button("showAlign", Icon::TabAlign, Action::TogglePalette(Palette::AlignDistribute)),
    button("showLayerSearch", Icon::TabLayerSearch, Action::TogglePalette(Palette::LayerSearch)),
    button("showLayerComps", Icon::TabLayerComps, Action::TogglePalette(Palette::LayerComps)),
    button("showInformation", Icon::TabInformation, Action::TogglePalette(Palette::Information)),
    button("showBrushSize", Icon::ShowBrushSize, Action::TogglePalette(Palette::BrushSize)),
    button("showQuickAccess", Icon::QuickAccess, Action::TogglePalette(Palette::QuickAccess)),
    button("showMaterial0", Icon::MaterialPattern, Action::TogglePalette(Palette::Material(0))),
    button("showMaterial1", Icon::GroupBackground, Action::TogglePalette(Palette::Material(1))),
    button("showMaterial2", Icon::Tone, Action::TogglePalette(Palette::Material(2))),
    button("showMaterial3", Icon::FramePanels, Action::TogglePalette(Palette::Material(3))),
    button("showMaterial4", Icon::ImageMaterial, Action::TogglePalette(Palette::Material(4))),
    button("showMaterial5", Icon::MaterialIllustration, Action::TogglePalette(Palette::Material(5))),
    button("showMaterial6", Icon::MaterialCube, Action::TogglePalette(Palette::Material(6))),
    button("showMaterial7", Icon::MaterialBody, Action::TogglePalette(Palette::Material(7))),
    button("showMaterial8", Icon::MaterialHead, Action::TogglePalette(Palette::Material(8))),
    button("showMaterial9", Icon::MaterialPose, Action::TogglePalette(Palette::Material(9))),
    // Window › Palette dock's three locks
    button("fixDockWidth", Icon::DockWidth, Action::PaletteDock(0)),
    button("lockPaletteHeight", Icon::LockHeight, Action::PaletteDock(1)),
    button("lockPalettePosition", Icon::LockMark, Action::PaletteDock(2)),
    // View's last lines
    button("zoom200", Icon::Zoom200, Action::Zoom200),
    button("resetDisplay", Icon::ResetDisplay, Action::Cmd(Command::ResetDisplay)),
    button("printSize", Icon::PrintSize, Action::PrintSize),
    button("scrollBar", Icon::ScrollBar, Action::ScrollBar),
    button("selectionBorder", Icon::SelectionBorder, Action::SelectionBorder),
    button("selectionLauncher", Icon::SelectionLauncher, Action::SelectionLauncher),
    button("textLauncher", Icon::TextLauncher, Action::TextLauncher),
    button("objectLauncher", Icon::ObjectLauncher, Action::ObjectLauncher),
    button("gridSettings", Icon::GridSettings, Action::GridSettings),
    button("cropMarks", Icon::CropMarks, Action::Story(crate::ui::story::StoryAction::CropMarks)),
    // View's Story Information, Story's View and Webtoon reading direction, File's Export webtoon
    button("storyInformation", Icon::StoryInformation, Action::Story(StoryAction::Information)),
    button("pageByPage", Icon::PageByPage, Action::Story(StoryAction::View(false))),
    button("webtoonView", Icon::WebtoonView, Action::Story(StoryAction::View(true))),
    button("webtoonRightToLeft", Icon::WebtoonRightToLeft, Action::Story(StoryAction::WebtoonWay(true))),
    button("webtoonLeftToRight", Icon::WebtoonLeftToRight, Action::Story(StoryAction::WebtoonWay(false))),
    button("exportWebtoon", Icon::ExportWebtoon, Action::Story(StoryAction::ExportWebtoon)),
    // Edit's last lines
    button("toDrawingColour", Icon::ToDrawingColour, Action::ToDrawingColour),
    button("brightnessToOpacity", Icon::BrightnessToOpacity, Action::BrightnessToOpacity),
    button("transformOk", Icon::TransformOk, Action::TransformOk),
    button("transformCancel", Icon::TransformCancel, Action::TransformCancel),
    button("pickScreenColour", Icon::PickScreenColour, Action::PickScreenColour),
    // Layer's last lines
    button("newGradientLayer", Icon::NewGradientLayer, Action::Layer(LayerAction::NewGradient)),
    button("newFillLayer", Icon::NewFillLayer, Action::Layer(LayerAction::NewFill)),
    button("newFoilLayer", Icon::NewFoilLayer, Action::FoilLayer),
    button("newToneLayer", Icon::NewToneLayer, Action::Layer(LayerAction::NewTone)),
    button("newTextLayer", Icon::NewTextLayer, Action::Layer(LayerAction::NewText)),
    button("newFrameFolder", Icon::NewFrameFolder, Action::NewFrameFolder),
    button("new3dLayer", Icon::New3dLayer, Action::New3dLayer),
    button("cube3d", Icon::Cube3d, Action::AddPrimitive(Primitive::Cube)),
    button("sphere3d", Icon::Sphere3d, Action::AddPrimitive(Primitive::Sphere)),
    button("prism3d", Icon::Prism3d, Action::AddPrimitive(Primitive::Prism)),
    button("pyramid3d", Icon::Pyramid3d, Action::AddPrimitive(Primitive::Pyramid)),
    button("plane3d", Icon::Plane3d, Action::AddPrimitive(Primitive::Plane)),
    button("polygon3d", Icon::Polygon3d, Action::AddPrimitive(Primitive::Polygon)),
    button("perspectiveRuler", Icon::PerspectiveRuler, Action::NewPerspectiveRuler),
    button("groupLayer", Icon::GroupLayer, Action::Layer(LayerAction::Group)),
    button("ungroupLayer", Icon::UngroupLayer, Action::Layer(LayerAction::Ungroup)),
    button("deleteEmptyLayers", Icon::DeleteEmpty, Action::Layer(LayerAction::DeleteEmpty)),
    button("deleteHiddenLayers", Icon::DeleteHidden, Action::Layer(LayerAction::DeleteHidden)),
    button("hideDrafts", Icon::HideDrafts, Action::Layer(LayerAction::HideDrafts)),
    button("maskOutside", Icon::MaskOutside, Action::Layer(LayerAction::MaskOutside)),
    button("maskSelection", Icon::MaskSelection, Action::Layer(LayerAction::MaskSelection)),
    button("editMask", Icon::EditMask, Action::Layer(LayerAction::EditMask)),
    button("layerName", Icon::LayerName, Action::LayerName),
    button("selectionFromLayer", Icon::SelectionFromLayer, Action::Layer(LayerAction::SelectionNew)),
    button("selectionAddLayer", Icon::SelectionAddLayer, Action::Layer(LayerAction::SelectionAdd)),
    button("selectionRemoveLayer", Icon::SelectionRemoveLayer, Action::Layer(LayerAction::SelectionRemove)),
    button("linesTones", Icon::LinesTones, Action::LinesTones),
    button("mergeVisibleNew", Icon::MergeVisibleNew, Action::Layer(LayerAction::MergeVisibleNew)),
    button("layerTop", Icon::LayerTop, Action::Layer(LayerAction::OrderTop)),
    button("layerUp", Icon::LayerUp, Action::Layer(LayerAction::MoveUp)),
    button("layerDown", Icon::LayerDown, Action::Layer(LayerAction::MoveDown)),
    button("layerBottom", Icon::LayerBottom, Action::Layer(LayerAction::OrderBottom)),
    // the last Edit and Layer lines
    button("outlineSelection", Icon::OutlineSelection, Action::OutlineSelection),
    button("canvasClockwise", Icon::CanvasClockwise, Action::TurnCanvas(0)),
    button("canvasHalf", Icon::CanvasHalf, Action::TurnCanvas(1)),
    button("canvasAnticlockwise", Icon::CanvasAnticlockwise, Action::TurnCanvas(2)),
    button("canvasFlipHorizontal", Icon::CanvasFlipHorizontal, Action::TurnCanvas(3)),
    button("canvasFlipVertical", Icon::CanvasFlipVertical, Action::TurnCanvas(4)),
    button("canvasProperties", Icon::CanvasProperties, Action::CanvasProperties),
    button("divideEqually", Icon::DivideEqually, Action::DivideEqually),
    button("maskOnOff", Icon::MaskOnOff, Action::Layer(LayerAction::MaskOnOff)),
    button("showMaskArea", Icon::ShowMaskArea, Action::Layer(LayerAction::ShowMaskArea)),
    button("maskLink", Icon::MaskLink, Action::Layer(LayerAction::MaskLink)),
    button("showLayerSwitch", Icon::ShowLayer, Action::Layer(LayerAction::ShowLayer)),
    button("paletteInFolder", Icon::PaletteInFolder, Action::Layer(LayerAction::PaletteInFolder)),
    button("paletteOnCanvas", Icon::PaletteOnCanvas, Action::Layer(LayerAction::PaletteOnCanvas)),
    button("selectionIntersectLayer", Icon::SelectionIntersectLayer, Action::Layer(LayerAction::SelectionIntersect)),
    button("mergeSelected", Icon::MergeSelected, Action::Layer(LayerAction::MergeSelected)),
    button("modifierKeys", Icon::ModifierKeys, Action::ModifierKeys(false)),
    button("shortcutKeys", Icon::ShortcutKeys, menus::SHORTCUTS),
    button("penPressure", Icon::PenPressure, menus::PEN_PRESSURE),
    button("selectVectorsOverlapping", Icon::SelectVectorsOverlapping, Action::SelectVectors(false)),
    button("selectVectorsWithin", Icon::SelectVectorsWithin, Action::SelectVectors(true)),
    button("toSelectionLayer", Icon::ToSelectionLayer, Action::ToSelectionLayer),
    button("selectionLayerToSelection", Icon::SelectionLayerToSelection, Action::SelectionFromLayer),
    button("blurBorder", Icon::BlurBorder, Action::BlurBorder),
    // Edit > Align/Distribute
    button("alignTop", Icon::EdgesTop, arrange(Arrange::Align(Edge::Top))),
    button("alignBottom", Icon::EdgesBottom, arrange(Arrange::Align(Edge::Bottom))),
    button("alignLeft", Icon::EdgesLeft, arrange(Arrange::Align(Edge::Left))),
    button("alignRight", Icon::EdgesRight, arrange(Arrange::Align(Edge::Right))),
    button("alignVerticalCentres", Icon::EdgesVerticalCentres, arrange(Arrange::Align(Edge::VerticalCentre))),
    button("alignHorizontalCentres", Icon::EdgesHorizontalCentres, arrange(Arrange::Align(Edge::HorizontalCentre))),
    button("distributeTop", Icon::DistributeTop, arrange(Arrange::Distribute(Edge::Top))),
    button("distributeBottom", Icon::DistributeBottom, arrange(Arrange::Distribute(Edge::Bottom))),
    button("distributeLeft", Icon::DistributeLeft, arrange(Arrange::Distribute(Edge::Left))),
    button("distributeRight", Icon::DistributeRight, arrange(Arrange::Distribute(Edge::Right))),
    button(
        "distributeVerticalCentres",
        Icon::DistributeVerticalCentres,
        arrange(Arrange::Distribute(Edge::VerticalCentre)),
    ),
    button(
        "distributeHorizontalCentres",
        Icon::DistributeHorizontalCentres,
        arrange(Arrange::Distribute(Edge::HorizontalCentre)),
    ),
    button("spaceDown", Icon::SpaceDown, arrange(Arrange::Space(true))),
    button("spaceAcross", Icon::SpaceAcross, arrange(Arrange::Space(false))),
    button("alignToObjects", Icon::BaseObjects, Action::Align(AlignAction::Base(AlignBase::Objects))),
    button("alignToCanvas", Icon::BaseCanvas, Action::Align(AlignAction::Base(AlignBase::Canvas))),
    button("alignToSelection", Icon::BaseSelection, Action::Align(AlignAction::Base(AlignBase::Selection))),
    button("alignToGuide", Icon::BaseGuide, Action::Align(AlignAction::Base(AlignBase::Guide))),
    button("alignToAuto", Icon::BaseAuto, Action::Align(AlignAction::Base(AlignBase::Auto))),
    button("alignTextPixels", Icon::TextPixels, Action::Align(AlignAction::TextPixels)),
    button("alignVectorPaths", Icon::VectorPaths, Action::Align(AlignAction::Paths)),
];

/// The selection launcher's buttons no menu line runs (the launcher's own pictures), and its
/// settings button (View's line).
const LAUNCHER_ONLY: &[CommandButton] = &[
    button("cutPaste", Icon::CutPaste, Action::CutPaste),
    button("copyPaste", Icon::CopyPaste, Action::CopyPaste),
    button("toneFromSelection", Icon::Tone, Action::ToneFromSelection),
    button("launcherSettings", Icon::LauncherSettings, Action::LauncherSettings),
];

/// The selection launcher as made, left to right by its buttons' keys (measured: the last after a
/// separator).
const LAUNCHER_KEYS: [&[&str]; 2] = [
    &[
        "deselect",
        "crop",
        "invertSelection",
        "expandSelection",
        "shrinkSelection",
        "clear",
        "clearOutside",
        "cutPaste",
        "copyPaste",
        "scaleRotate",
        "fill",
        "toneFromSelection",
    ],
    &["launcherSettings"],
];

/// Every button a bar can hold: the command bar's own, the ones Add puts on it, the launcher's own.
fn every_button() -> impl Iterator<Item = &'static CommandButton> {
    TABLET_FIRST.iter().chain(COMMANDS.iter().flat_map(|g| g.iter())).chain(ADDABLE.iter()).chain(LAUNCHER_ONLY.iter())
}

/// The button kept as `key`: one of the app's own, a tool's, or one of the settings' other lists'.
fn known_button(key: &str) -> Option<CommandButton> {
    let tool = || {
        let own = super::bar_tools::button(key).or_else(|| super::bar_lists::button(key));
        own.map(|(key, icon, action)| button(key, icon, action))
    };
    every_button().find(|b| b.key == key).copied().or_else(tool)
}

/// The selection launcher's groups: the kept `layout` (each button by its key; unknown keys and
/// emptied groups left out), or the launcher as made.
pub(crate) fn launcher_groups(layout: Option<&[Vec<String>]>, phone: bool) -> Vec<Vec<CommandButton>> {
    let known = |key: &str| known_button(key).filter(|b| b.list.is_none());
    match layout {
        Some(layout) => layout
            .iter()
            .map(|g| g.iter().filter_map(|k| known(k)).collect::<Vec<_>>())
            .filter(|g| !g.is_empty())
            .collect(),
        // the phone's as shipped: the first five and its settings, no line between (measured)
        None if phone => {
            let settings = LAUNCHER_KEYS[1].iter();
            vec![LAUNCHER_KEYS[0].iter().take(5).chain(settings).filter_map(|k| known(k)).collect()]
        }
        None => LAUNCHER_KEYS.iter().map(|g| g.iter().filter_map(|k| known(k)).collect()).collect(),
    }
}

/// The picture of the button `key` (the bar's own or one Add puts on it).
pub(crate) fn button_icon(key: &str) -> Option<Icon> {
    every_button().find(|b| b.key == key).map(|b| b.icon)
}

/// Every button's key, the bar's own and the ones Add puts on it.
#[cfg(test)]
pub(crate) fn every_key() -> Vec<&'static str> {
    every_button().map(|b| b.key).collect()
}

/// The keys of the buttons Add puts on the bar besides its own, with their pictures.
#[cfg(test)]
pub(crate) fn addable() -> Vec<(&'static str, Icon)> {
    ADDABLE.iter().map(|b| (b.key, b.icon)).collect()
}

/// A button's picture and what it does, by its key (Quick Access's items).
pub(crate) fn button_named(key: &str) -> Option<(Icon, Action)> {
    every_button().find(|b| b.key == key && b.list.is_none()).map(|b| (b.icon, b.action))
}

/// Every button's key (Quick Access's search).
pub(crate) fn button_keys() -> Vec<&'static str> {
    every_button().filter(|b| b.list.is_none()).map(|b| b.key).collect()
}

/// The key of the button that runs `action` (a menu line's), for Command Bar Settings' Add.
pub(crate) fn button_key(action: Action) -> Option<&'static str> {
    if let Action::TakeTool(key) = action {
        return Some(key);
    }
    let own = every_button().find(|b| b.list.is_none() && b.action == action).map(|b| b.key);
    own.or_else(|| super::bar_lists::key(action))
}

/// The command bar's groups as made in this app (its default layout).
fn default_groups(desktop: bool) -> Vec<Vec<CommandButton>> {
    let mut groups: Vec<Vec<CommandButton>> = COMMANDS.iter().map(|g| g.to_vec()).collect();
    if !desktop && let Some(first) = groups.first_mut() {
        *first = TABLET_FIRST.to_vec();
    }
    groups
}

/// The command bar's default layout by its buttons' keys.
#[cfg(test)]
pub(crate) fn default_bar(desktop: bool) -> Vec<Vec<String>> {
    default_groups(desktop).iter().map(|g| g.iter().map(|b| b.key.to_owned()).collect()).collect()
}

/// The command bar's groups in this app: the kept `layout` (each button by its key; unknown keys and
/// emptied groups left out), or the default layout.
pub(crate) fn command_groups(desktop: bool, layout: Option<&[Vec<String>]>) -> Vec<Vec<CommandButton>> {
    let Some(layout) = layout else { return default_groups(desktop) };
    layout
        .iter()
        .map(|g| g.iter().filter_map(|k| known_button(k)).collect::<Vec<_>>())
        .filter(|g| !g.is_empty())
        .collect()
}

/// The phone's command bar as shipped, after the way back to the start screen, by its buttons' keys (measured:
/// see `mobile::COMMAND_BUTTONS`, the same with the phone's pictures).
pub(crate) const PHONE_KEYS: [&str; 8] = ["save", "undo", "redo", "clear", "scaleRotate", "copy", "cut", "paste"];

/// The phone's command bar's groups: as changed on the phone (`kept`), else as shipped with the commands added
/// to the other layouts' bar (`other`) after them, as before the phone's was changed by itself.
pub(crate) fn phone_groups(
    desktop: bool,
    kept: Option<&[Vec<String>]>,
    other: Option<&[Vec<String>]>,
) -> Vec<Vec<CommandButton>> {
    if let Some(kept) = kept {
        let mut groups = command_groups(desktop, Some(kept));
        for g in &mut groups {
            g.retain(|b| b.list.is_none());
        }
        groups.retain(|g| !g.is_empty());
        return groups;
    }
    let mut own: Vec<CommandButton> = PHONE_KEYS.iter().filter_map(|k| known_button(k)).collect();
    if other.is_some() {
        let first: Vec<&str> = default_groups(desktop).iter().flatten().map(|b| b.key).collect();
        let added = command_groups(desktop, other).into_iter().flatten();
        own.extend(added.filter(|b| b.list.is_none() && !first.contains(&b.key) && !PHONE_KEYS.contains(&b.key)));
    }
    vec![own]
}

/// The command bar laid out: each shown button's group, place in it and rectangle, the separators'
/// lines, and on the tablet the chevron holding the buttons that didn't fit (from group `hidden`'s
/// button `cut`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CommandLayout {
    pub buttons: Vec<(usize, usize, R)>,
    pub separators: Vec<f32>,
    pub overflow: Option<R>,
    pub hidden: usize,
    pub cut: usize,
}

impl CommandButton {
    /// The save button's list: a narrow button with a small chevron.
    fn is_drop(&self) -> bool {
        self.list.is_some() && self.icon == Icon::ChevronDown
    }
}

/// A command bar button's width: the save button's list narrower.
fn command_width(b: &CommandButton, m: &layout::Metrics, button: f32) -> f32 {
    if b.is_drop() { m.command_drop } else { button }
}

/// Lays the command bar out (measured on the tablet: every button 42 units while all fit; else 28,
/// the buttons that fit before a 24 unit chevron at the bar's right end, a group's first ones
/// staying without the rest (with the layer palette open: New and Open of the file group), the
/// separator after the last whole group shown while it clears the chevron; the desktop's bar keeps
/// its buttons and clips them).
pub(crate) fn command_layout(ui: &Ui, kept: Option<&[Vec<String>]>, bar: R) -> CommandLayout {
    let m = ui.work.metrics();
    let groups = command_groups(ui.desktop, kept);
    let span = |button: f32, n: usize| {
        groups.iter().take(n).map(|g| g.iter().map(|b| command_width(b, &m, button)).sum::<f32>()).sum::<f32>()
            + n.saturating_sub(1) as f32 * m.command_gap
    };
    let (button, overflow) = if ui.desktop || span(m.command_button, groups.len()) <= bar.w {
        (m.command_button, None)
    } else if span(layout::NARROW_COMMAND, groups.len()) <= bar.w {
        (layout::NARROW_COMMAND, None)
    } else {
        let chevron = R::new(bar.right() - layout::OVERFLOW_BUTTON, bar.y, layout::OVERFLOW_BUTTON, bar.h);
        (layout::NARROW_COMMAND, Some(chevron))
    };
    // the first button that doesn't fit before the chevron
    let (mut hidden, mut cut) = (groups.len(), 0);
    if let Some(c) = overflow {
        let mut x = bar.x;
        'fit: for (g, group) in groups.iter().enumerate() {
            if g > 0 {
                x += m.command_gap;
            }
            for (i, b) in group.iter().enumerate() {
                x += command_width(b, &m, button);
                if x > c.x {
                    (hidden, cut) = (g, i);
                    break 'fit;
                }
            }
        }
    }
    let mut out = CommandLayout { buttons: Vec::new(), separators: Vec::new(), overflow, hidden, cut };
    let mut x = bar.x;
    for (g, group) in groups.iter().enumerate() {
        if g > 0 {
            let line = x + m.command_gap / 2.0 - 0.5;
            let starts = g < hidden || (g == hidden && cut > 0);
            if starts || overflow.is_some_and(|c| g == hidden && line + 1.0 <= c.x) {
                out.separators.push(line);
            }
            x += m.command_gap;
        }
        for (i, b) in group.iter().enumerate() {
            if g > hidden || (g == hidden && i >= cut) {
                return out;
            }
            let w = command_width(b, &m, button);
            out.buttons.push((g, i, R::new(x, bar.y, w, bar.h)));
            x += w;
        }
    }
    out
}

/// Whether the menu line of the switch `a` is ticked, from what the menus read (`file_info`).
fn ticked(files: &menus::FileInfo, e: &Editor, a: Action) -> bool {
    match a {
        Action::CommandBar => files.command_bar,
        Action::Advanced => files.advanced,
        Action::AlwaysTabs => files.always_tabs,
        Action::TogglePalette(p) => files.shown.contains(&p),
        Action::ScrollBar => files.scroll_bar,
        Action::SelectionBorder => e.selection().is_some() && files.selection_border,
        Action::SelectionLauncher => files.selection_launcher,
        Action::TextLauncher => files.text_launcher,
        Action::ObjectLauncher => files.object_launcher,
        Action::Story(crate::ui::story::StoryAction::CropMarks) => files.story.page_open && files.story.marks,
        Action::Story(StoryAction::Information) => files.story.information == Some(true),
        Action::Story(StoryAction::View(webtoon)) => files.story.work && files.story.webtoon == webtoon,
        Action::Story(StoryAction::WebtoonWay(left)) => files.story.webtoon && files.story.wrap_left == left,
        Action::Layer(la) => {
            let layer = e.document().layer(e.layer());
            let mask = layer.and_then(|l| l.mask.as_ref());
            match la {
                LayerAction::MaskOnOff => mask.is_some_and(|m| m.enabled),
                LayerAction::ShowMaskArea => e.show_mask_area(),
                LayerAction::MaskLink => mask.is_some_and(|m| m.linked),
                LayerAction::ShowLayer => layer.is_some_and(|l| l.visible),
                LayerAction::PaletteInFolder => layer.is_some_and(|l| l.palette_in_folder),
                LayerAction::PaletteOnCanvas => layer.is_some_and(|l| l.palette_on_canvas),
                _ => false,
            }
        }
        _ => false,
    }
}

/// A command bar button drawn in `r`: lit, hovered or greyed by the state, with its hit.
fn command_button(out: &mut Out, ui: &Ui, e: &Editor, t: &Touches, b: &CommandButton, r: R, th: &Theme) {
    let m = ui.work.metrics();
    let (hit, lit, enabled) = match (b.list, b.action) {
        (Some(m), _) => (Hit::MenuTitle(m), ui.menu.is_some_and(|o| o.menu == m), true),
        (None, a) => {
            let lit = button_lit(ui, e, t, a);
            let enabled = command_enabled(ui, e, a);
            (Hit::Act(a), lit, enabled)
        }
    };
    if lit {
        out.rect(r, th.chosen);
    } else if enabled && ui.hover == Some(hit) {
        out.rect(r, th.hover);
    }
    // measured on the tablet: the narrow buttons keep the icons' size
    let size = if b.is_drop() { layout::SMALL_ICON } else { layout::ICON.min(m.command_bar - 6.0) };
    // a sub tool with a colour of its own: a tile of it behind the icon, the icon dark (as on the Tool
    // palette, measured there)
    let tile = if let Action::TakeTool(key) = b.action { super::bar_tools::tile(e, key) } else { None };
    if let Some(c) = tile {
        let side = r.w.min(r.h) * 31.0 / 37.0;
        out.rect(r.centred(side, side), c);
    }
    let ink = match (tile, enabled) {
        (Some(_), _) => 0x4D4D4D,
        (None, true) => th.icon,
        (None, false) => th.icon_disabled,
    };
    super::bar_lists::picture(out, r, b.icon, b.action, size, ink, th);
    if enabled {
        out.hit(r, hit);
    }
}

/// Whether a bar's button running `a` shows lit: a switch while it is on, a settings button while
/// its dialog shows.
pub(super) fn button_lit(ui: &Ui, e: &Editor, t: &Touches, a: Action) -> bool {
    match a {
        // the tablet app's reads "use different tools with fingers and pen": lit while a
        // finger doesn't draw (measured: unlit with fingers drawing); the desktop's lit
        // while they do (measured lit)
        Action::TouchGestures => t.settings.finger_drawing != ui.work.app,
        Action::Cmd(Command::FlipHorizontal) => e.flipped(),
        // measured: lit while its dialog shows (the launcher's: ours, the same)
        Action::BarSettings | Action::LauncherSettings => settings_shown(ui, a),
        // the switches Add puts on the bar lit while on, as the flip button (ours: not
        // measured for them)
        Action::Grid => e.grid().shown,
        Action::RulerBar => ui.ruler_bar,
        Action::QuickMask => e.quick_mask_on(),
        Action::SnapRulers => e.snap_rulers(),
        Action::SnapSpecial => e.snap_special(),
        Action::SnapGrid => e.snap_grid(),
        Action::SnapGuides => e.snap_switches().guides,
        Action::SnapCanvas => e.snap_switches().canvas,
        Action::Layout(kind) => ui.work.kind == kind,
        Action::TakeTool(key) => super::bar_tools::in_hand(ui, e, key),
        Action::Align(a) => super::align::on(e, a),
        // (ours)
        Action::PopPalette(p) => ui.pop_bar && ui.work.pop == Some(p),
        Action::LapseRecord => e.lapse().recording(),
        // Window's and View's switches lit while their menu lines are ticked (ours)
        Action::CommandBar
        | Action::Advanced
        | Action::AlwaysTabs
        | Action::TogglePalette(_)
        | Action::ScrollBar
        | Action::SelectionBorder
        | Action::SelectionLauncher
        | Action::TextLauncher
        | Action::ObjectLauncher
        | Action::Story(
            StoryAction::CropMarks | StoryAction::Information | StoryAction::View(_) | StoryAction::WebtoonWay(_),
        ) => ticked(&file_info(ui), e, a),
        // the layer's switches lit while their menu lines are ticked (ours)
        Action::Layer(
            LayerAction::MaskOnOff
            | LayerAction::ShowMaskArea
            | LayerAction::MaskLink
            | LayerAction::ShowLayer
            | LayerAction::PaletteInFolder
            | LayerAction::PaletteOnCanvas,
        ) => ticked(&menus::FileInfo::default(), e, a),
        _ => false,
    }
}

/// Whether Command Bar Settings (`BarSettings`) or Selection Launcher Settings (`LauncherSettings`)
/// shows.
fn settings_shown(ui: &Ui, a: Action) -> bool {
    use super::bar_settings::Bar;
    let bar = match a {
        Action::LauncherSettings => Bar::Launcher,
        _ if ui.on_phone() => Bar::Phone,
        _ => Bar::Command,
    };
    matches!(&ui.dialog, Some(super::Dialog::BarSettings(b)) if b.bar == bar)
}

/// Whether a bar's button running `a` can be pressed (as its menu line).
pub(super) fn command_enabled(ui: &Ui, e: &Editor, a: Action) -> bool {
    let paintable = e.document().layer(e.layer()).is_some_and(|l| l.paintable());
    match a {
        Action::Cmd(Command::Undo) => e.can_undo(),
        Action::Cmd(Command::Redo) => e.can_redo(),
        // (what goes to all the layers chosen is greyed only when none of them can take it)
        Action::Clear => e.can_act(Act::Clear) || e.deletes_3d(),
        Action::Fill => e.can_act(Act::Fill),
        Action::ClearOutside => e.can_act(Act::Clear),
        Action::CutPaste => paintable,
        Action::Transform(0) => e.can_act(Act::Transform),
        // the added ones as their menu lines
        Action::Transform(10) => e.can_act(Act::Bend) && !e.transforming(),
        Action::Transform(1..=9) => e.can_act(Act::Transform) && !e.transforming(),
        Action::TransformOk | Action::TransformCancel => e.transforming(),
        Action::PasteShown => e.can_paste(),
        Action::Layer(LayerAction::Rasterize) => e.can_rasterize(),
        Action::ConvertLayer => e.document().layer(e.layer()).is_some_and(|l| !l.is_folder()),
        Action::Deselect
        | Action::ExpandSelection
        | Action::ShrinkSelection
        | Action::CropToSelection
        | Action::BlurBorder => e.selection().is_some(),
        Action::Layer(LayerAction::Delete) => e.can_delete_layer(),
        Action::Layer(LayerAction::MergeDown) => e.can_merge_down(),
        Action::Layer(LayerAction::MergeVisible) => e.can_merge_visible(),
        Action::Layer(LayerAction::Duplicate) => e.document().layer(e.layer()).is_some(),
        Action::Layer(LayerAction::MergeSelected) => e.can_merge_selected(),
        Action::OutlineSelection | Action::Layer(LayerAction::SelectionIntersect) => e.selection().is_some(),
        Action::TurnCanvas(_) | Action::CanvasProperties => !e.transforming(),
        Action::Story(crate::ui::story::StoryAction::CropMarks) => {
            matches!(ui.story.shown, crate::ui::story::TabKind::Page { .. })
        }
        Action::Story(StoryAction::Information) => ui.story_menu().information.is_some(),
        Action::Story(StoryAction::View(_)) => ui.story_menu().work,
        Action::Story(StoryAction::ApplyComps) => ui.has_comps(e),
        Action::Story(StoryAction::WebtoonWay(_) | StoryAction::ExportWebtoon) => ui.story_menu().webtoon,
        Action::DivideEqually => e.document().frame_folder_of(e.layer()).is_some(),
        Action::Layer(LayerAction::MaskOnOff | LayerAction::ShowMaskArea | LayerAction::MaskLink) => {
            e.document().layer(e.layer()).is_some_and(|l| l.mask.is_some())
        }
        Action::Layer(LayerAction::ShowLayer) => e.document().layer(e.layer()).is_some(),
        Action::Layer(LayerAction::PaletteInFolder | LayerAction::PaletteOnCanvas) => {
            e.document().layer(e.layer()).is_some_and(|l| l.palette.is_some())
        }
        // measured: greyed while the document has nothing to save
        Action::Save => ui.unsaved(e),
        Action::LapseExport => e.lapse().frames() > 0,
        // the drawing tools' own (as their menu lines, and greyed in Quick Access: measured)
        Action::Cmd(Command::BrushSizeUp | Command::BrushSizeDown)
        | Action::DuplicateSubTool
        | Action::ToolProperties => e.tools().op().is_none(),
        // (greyed once its tool was deleted)
        Action::TakeTool(key) => super::bar_tools::there(e, key),
        // (greyed once its auto action was deleted or renamed elsewhere)
        Action::Auto(a) => super::auto_action::enabled(ui, a),
        Action::Comps(a) => super::layer_comps::enabled(ui, e, a),
        Action::Nothing => false,
        _ => true,
    }
}

fn command_bar(out: &mut Out, ui: &Ui, e: &Editor, t: &Touches, bar: R, th: &Theme) {
    out.rect(bar, th.bar);
    // measured at 150 %: a 1 px line along its top, under the menu bar, between the docks (the
    // tablet's one device pixel)
    let top = if ui.work.app { layout::DEVICE_LINE } else { 1.0 / 1.5 };
    out.rect(R::new(bar.x, bar.y, bar.w, top), th.splitter);
    out.hit(bar, Hit::Block);
    out.clip(bar);
    let kept = e.prefs().command_bar.as_deref();
    let groups = command_groups(ui.desktop, kept);
    let l = command_layout(ui, kept, bar);
    for x in &l.separators {
        if ui.work.app {
            out.vline(*x, bar.y + 1.0, bar.bottom(), th.separator);
        } else {
            // measured at 150 %: one pixel right of the gap's middle, from the second pixel under
            // the top line to the bar's foot
            let from = bar.y + 2.0 * top;
            out.rect(R::new(x + 0.5, from, top, bar.bottom() - from), th.separator);
        }
    }
    for &(g, i, r) in &l.buttons {
        if let Some(b) = groups.get(g).and_then(|g| g.get(i)) {
            command_button(out, ui, e, t, b, r, th);
        }
    }
    if let Some(c) = l.overflow {
        let hit = Hit::MenuTitle(OVERFLOW_MENU);
        if ui.menu.is_some_and(|o| o.menu == OVERFLOW_MENU) {
            out.rect(c, th.chosen);
        } else if ui.hover == Some(hit) {
            out.rect(c, th.hover);
        }
        out.icon(c, Icon::MoreChevron, layout::OVERFLOW_BUTTON, th.icon);
        out.hit(c, hit);
    }
    out.unclip();
}

/// Where bar `of` stands (none: it doesn't show; Quick Access has its own palette).
pub(crate) fn bar_rect(ui: &Ui, e: &Editor, of: super::bar_settings::Bar) -> Option<R> {
    match of {
        super::bar_settings::Bar::Command => Some(ui.layout_frame().command_bar).filter(|r| r.h > 0.0),
        super::bar_settings::Bar::Launcher => launcher_rect(ui, e, ui.canvas_rect()),
        // (the phone's page shows its bar's buttons itself; nothing is dragged there)
        super::bar_settings::Bar::QuickAccess | super::bar_settings::Bar::Phone => None,
    }
}

/// Bar `of`'s buttons shown in `r`: each one's group, place in it and rectangle.
fn bar_buttons(ui: &Ui, e: &Editor, of: super::bar_settings::Bar, r: R) -> Vec<(usize, usize, R)> {
    if of == super::bar_settings::Bar::Command {
        return command_layout(ui, e.prefs().command_bar.as_deref(), r).buttons;
    }
    launcher_layout(&launcher_groups(e.prefs().selection_launcher.as_deref(), ui.mobile_shown()), r).0
}

/// Bar `of`'s button at (`x`, `y`), greyed or not: its group and place in it.
pub(crate) fn bar_button_at(
    ui: &Ui,
    e: &Editor,
    of: super::bar_settings::Bar,
    x: f32,
    y: f32,
) -> Option<(usize, usize, CommandButton)> {
    let bar = bar_rect(ui, e, of).filter(|r| r.contains(x, y))?;
    let (g, i, _) = bar_buttons(ui, e, of, bar).into_iter().find(|b| b.2.contains(x, y))?;
    let groups = of.groups(ui.desktop, ui.mobile_shown(), e.prefs());
    Some((g, i, *groups.get(g)?.get(i)?))
}

/// A bar button's words while it is dragged: its tip's.
pub(crate) fn button_words(ui: &Ui, e: &Editor, b: &CommandButton) -> String {
    let words = if b.list.is_some() { None } else { super::tips::text(ui, e, Hit::Act(b.action)) };
    words.unwrap_or_default()
}

/// Where a command dragged from Command Bar Settings' tree lands when let go at (`x`, `y`): over the
/// bar, outside the dialog (`dialog`), before the button whose middle the pointer is left of (else
/// after the last one shown); its group, its place in it and the x of the line marking it. Aimed at
/// the selection launcher: over the launcher (drawn over the dialog), the same way.
pub(crate) fn bar_drop_at(
    ui: &Ui,
    e: &Editor,
    to: super::bar_settings::Bar,
    dialog: R,
    x: f32,
    y: f32,
) -> Option<(usize, usize, f32)> {
    if to == super::bar_settings::Bar::Command && dialog.contains(x, y) {
        return None;
    }
    let bar = bar_rect(ui, e, to).filter(|r| r.contains(x, y))?;
    let buttons = bar_buttons(ui, e, to, bar);
    if let Some(k) = buttons.iter().position(|(_, _, r)| x < r.x + r.w / 2.0) {
        let &(g, i, r) = buttons.get(k)?;
        // left of the line before it: after the last button of the group before
        if let Some(&(pg, pi, p)) = k.checked_sub(1).and_then(|k| buttons.get(k))
            && pg != g
            && x < (p.right() + r.x) / 2.0
        {
            return Some((pg, pi + 1, p.right()));
        }
        return Some((g, i, r.x));
    }
    match buttons.last() {
        Some(&(g, i, r)) => Some((g, i + 1, r.right())),
        None => Some((0, 0, bar.x + LAUNCHER_IN)),
    }
}

/// The colour of the line marking where a dragged command lands on the bar (ours: the sub tool
/// list's drop line's red).
const BAR_DROP_LINE: u32 = 0xDC5A5F;

/// Draws command or tool `drag` on its way to the bar `bar`: a red line where it will land (`line`,
/// across), its words at the pointer (ours).
pub(super) fn bar_drag_marks(
    out: &mut Out,
    drag: &super::bar_settings::BarDrag,
    bar: R,
    line: Option<f32>,
    th: &Theme,
) {
    let (x, y) = drag.at;
    if let Some(lx) = line {
        out.rect(R::new(lx - 1.0, bar.y + 2.0, 2.0, bar.h - 4.0), BAR_DROP_LINE);
    }
    // (a button without words of its own, the Save button's list: its picture)
    if drag.label.is_empty() {
        let icon = known_button(drag.key).map_or(Icon::ChevronDown, |b| b.icon);
        out.icon(R::new(x - 12.0, y - 12.0, 24.0, 24.0), icon, 18.0, th.icon);
        return;
    }
    let w = text_width(&drag.label, layout::TEXT) + 12.0;
    let ghost = R::new(x - w / 2.0, y - 12.0, w, 24.0);
    out.rect_a(ghost, 0xC000_0000 | th.chosen, 2.0);
    out.text(ghost, drag.label.clone(), layout::TEXT, th.text, Align::Centre);
}

/// While Command Bar Settings shows (in `dialog`), the bar's buttons shown choose themselves for its
/// Delete and Add Separator, the one chosen framed in the chosen colour (ours); the presses stop at
/// the dialog's top. A line dragged from its tree follows the pointer, a red line on the bar where
/// it will land (ours).
fn bar_picks(out: &mut Out, ui: &Ui, e: &Editor, d: &super::bar_settings::BarSettings, dialog: R, th: &Theme) {
    let chosen = d.button;
    // Quick Access chooses its items in the palette: they stay pressable beside the dialog (read: its
    // note says to choose them there)
    if d.bar == super::bar_settings::Bar::QuickAccess {
        let items: Vec<(R, Hit)> = out.hits.iter().filter(|(_, h)| matches!(h, Hit::QuickItem(_))).copied().collect();
        for (r, h) in items {
            if dialog.intersect(&r).w <= 0.0 {
                out.hit(r, h);
            }
        }
        return;
    }
    if d.bar == super::bar_settings::Bar::Launcher {
        launcher_picks(out, ui, e, d, dialog, th);
        return;
    }
    let bar = ui.layout_frame().command_bar;
    if let Some(drag) = &d.drag {
        let line = bar_drop_at(ui, e, d.bar, dialog, drag.at.0, drag.at.1).map(|l| l.2);
        bar_drag_marks(out, drag, bar, line, th);
    }
    if bar.h <= 0.0 {
        return;
    }
    let l = command_layout(ui, e.prefs().command_bar.as_deref(), bar);
    let line = if ui.work.app { 2.0 * layout::DEVICE_LINE } else { 2.0 / 1.5 };
    for &(g, i, r) in &l.buttons {
        let (Ok(g), Ok(i)) = (u8::try_from(g), u8::try_from(i)) else { continue };
        if chosen == Some((g, i)) {
            out.outline(r.inset(line / 2.0), th.chosen, line, 0.0);
        }
        let over = r.x < dialog.right() && dialog.x < r.right() && dialog.y < r.bottom();
        let bottom = if over { r.bottom().min(dialog.y) } else { r.bottom() };
        if bottom > r.y {
            out.hit(R::new(r.x, r.y, r.w, bottom - r.y), Hit::BarButton(g, i));
        }
    }
}

/// While Selection Launcher Settings shows, the launcher stands over the dialog (ours: with no
/// selection, at the canvas window's top middle) and its buttons choose themselves for Delete and
/// Add Separator, the one chosen framed; a line dragged from the tree marks where it will land.
fn launcher_picks(out: &mut Out, ui: &Ui, e: &Editor, d: &super::bar_settings::BarSettings, dialog: R, th: &Theme) {
    let Some(r) = launcher_rect(ui, e, ui.canvas_rect()) else { return };
    out.rect(r, th.launcher_rim);
    out.rect(r.inset(1.0 / 1.5), th.launcher);
    out.hit(r, Hit::Block);
    let groups = launcher_groups(e.prefs().selection_launcher.as_deref(), ui.mobile_shown());
    let (buttons, lines) = launcher_layout(&groups, r);
    for x in lines {
        out.vline(x, r.y + 4.0, r.bottom() - 4.0, th.hover);
    }
    let line = if ui.work.app { 2.0 * layout::DEVICE_LINE } else { 2.0 / 1.5 };
    for (g, i, b) in buttons {
        let Some(button) = groups.get(g).and_then(|g| g.get(i)) else { continue };
        if b.right() > r.right() + 0.5 {
            break;
        }
        super::bar_lists::picture(out, b, button.icon, button.action, 18.0, th.icon, th);
        let (Ok(g), Ok(i)) = (u8::try_from(g), u8::try_from(i)) else { continue };
        if d.button == Some((g, i)) {
            out.outline(b.inset(line / 2.0), th.chosen, line, 0.0);
        }
        out.hit(b, Hit::BarButton(g, i));
    }
    if let Some(drag) = &d.drag {
        let line = bar_drop_at(ui, e, d.bar, dialog, drag.at.0, drag.at.1).map(|l| l.2);
        bar_drag_marks(out, drag, r, line, th);
    }
}

/// The command bar's groups that didn't fit, stacked in a column under its chevron (measured: from
/// the chevron's left edge, down from the bar's foot, a 28 unit button each, a 20 unit line between
/// groups, a two-line rim and a soft shadow).
fn command_overflow(out: &mut Out, ui: &Ui, e: &Editor, t: &Touches, anchor: R, th: &Theme) {
    let f = ui.layout_frame();
    let kept = e.prefs().command_bar.as_deref();
    let l = command_layout(ui, kept, f.command_bar);
    let groups = command_groups(ui.desktop, kept);
    let rest: Vec<&[CommandButton]> = groups
        .iter()
        .enumerate()
        .skip(l.hidden)
        .map(|(g, group)| if g == l.hidden { group.get(l.cut..).unwrap_or(&[]) } else { group.as_slice() })
        .collect();
    let n = rest.iter().map(|g| g.len()).sum::<usize>();
    if n == 0 {
        return;
    }
    let side = layout::NARROW_COMMAND;
    let panel = R::new(
        anchor.x,
        anchor.bottom() + ui.work.metrics().command_line,
        side + 2.0 * HAIR,
        n as f32 * side + 2.0 * HAIR,
    );
    out.rect_a(R::new(panel.x + 2.0, panel.y + 2.0, panel.w, panel.h), 0x4000_0000, 0.0);
    out.rect(panel, th.bar);
    out.outline(panel, th.splitter, HAIR, 0.0);
    out.hit(panel, Hit::Block);
    let mut y = panel.y + HAIR;
    for (g, group) in rest.iter().enumerate() {
        if g > 0 {
            let mid = panel.x + panel.w / 2.0;
            out.hline(mid - layout::OVERFLOW_LINE / 2.0, mid + layout::OVERFLOW_LINE / 2.0, y - 0.5, th.separator);
        }
        for b in group.iter() {
            command_button(out, ui, e, t, b, R::new(panel.x + HAIR, y, side, side), th);
            y += side;
        }
    }
}

/// The canvas window's own bars: zoom and angle with their wedges, and the scroll bars.
fn canvas_bars(out: &mut Out, ui: &Ui, e: &Editor, f: &layout::Frame, th: &Theme) {
    let b = f.bottom_bar;
    out.rect(b, th.bar);
    out.hit(b, Hit::Block);
    out.rect(R::new(f.vscroll.x, f.vscroll.y, f.vscroll.w, f.vscroll.h + b.h), th.scroll_track);
    out.rect(R::new(f.vscroll.x, b.y, f.vscroll.w, b.h), th.bar);
    let field = |out: &mut Out, r: R, text: String, id: super::hits::FieldId| {
        out.rect(r, th.list);
        if ui.field.as_ref().is_none_or(|f| f.0 != id) {
            let size = layout::words_text(layout::TEXT - 1.0);
            out.text(R::new(r.x + 3.0, r.y, r.w - 4.0, r.h), text, size, th.text, Align::Left);
        }
        out.hit(r, Hit::Field(id));
    };
    let wedge = |out: &mut Out, r: R, t: f32, id: SliderId| {
        out.rect(r, th.track);
        out.rect(R::new(r.x, r.y + r.h * 0.45, r.w * t.clamp(0.0, 1.0), r.h * 0.55), th.scroll_thumb);
        out.rect(R::new(r.x + r.w * t.clamp(0.0, 1.0) - 1.0, r.y, 2.0, r.h), th.icon);
        out.hit(r, Hit::Slider(id));
    };
    let row = R::new(b.x, b.y + 1.5, b.w, b.h - 3.0);
    let zoom_text = format!("{:.1}", e.zoom() * 100.0);
    let angle_text = format!("{:.1}", e.rotation_degrees());
    let angle_at = (e.rotation_degrees() + 180.0) / 360.0;
    let scroll_from = if ui.work.size == layout::InterfaceSize::Mouse {
        // the mouse sizes (measured at 150 %): wider fields and wedges, and buttons beside them
        // (zoom out, in, 100 %; turn left, right, back), then a button folding them away
        let px = |v: f32| v / 1.5;
        let mut x = row.x;
        if !ui.bar_folded {
            field(out, R::new(x + px(1.0), row.y, px(84.0), row.h), zoom_text, super::hits::FieldId::Zoom);
            wedge(out, R::new(x + px(85.0), row.y, px(63.0), row.h), zoom_position(e.zoom()), SliderId::Zoom);
            let button = |out: &mut Out, centre: f32, icon: Icon, action: Action| {
                let r = R::new(x + px(centre) - 10.0, b.y, 20.0, b.h);
                out.icon(r, icon, 11.0, th.icon);
                out.hit(r, Hit::Act(action));
            };
            button(out, 164.5, Icon::ZoomOut, Action::Cmd(Command::ZoomOut));
            button(out, 194.5, Icon::ZoomIn, Action::Cmd(Command::ZoomIn));
            button(out, 224.5, Icon::ActualSize, Action::Cmd(Command::ActualSize));
            field(out, R::new(x + px(242.0), row.y, px(70.0), row.h), angle_text, super::hits::FieldId::Angle);
            wedge(out, R::new(x + px(312.0), row.y, px(76.0), row.h), angle_at, SliderId::Angle);
            button(out, 405.0, Icon::RotateLeft, Action::Cmd(Command::RotateLeft));
            button(out, 433.0, Icon::RotateRight, Action::Cmd(Command::RotateRight));
            button(out, 464.0, Icon::ResetRotation, Action::RotateTo(0));
            x += px(480.0);
        }
        let fold = R::new(x, b.y, px(18.0), b.h);
        out.rect(fold, th.scroll_thumb);
        out.icon(fold, if ui.bar_folded { Icon::ChevronRight } else { Icon::ChevronLeft }, 9.0, th.icon);
        out.hit(fold, Hit::Act(Action::FoldBar));
        fold.right() - row.x
    } else {
        let (w, h) = VALUE_BOX;
        let zoom = R::new(b.x + VALUE_GAPS.0, b.y + (b.h - h) / 2.0, w, h);
        let angle = R::new(zoom.right() + VALUE_GAPS.1, zoom.y, w, h);
        let zoom_at = zoom_position(e.zoom());
        value_box(out, ui, b, zoom, (zoom_text, zoom_at), (FieldId::Zoom, SliderId::Zoom), th);
        value_box(out, ui, b, angle, (angle_text, angle_at), (FieldId::Angle, SliderId::Angle), th);
        VALUE_SCROLL_FROM
    };
    // View › Scroll Bar off: no scroll bars (the zoom and angle rows stay)
    if !ui.work.scroll_bar {
        return;
    }
    // the scroll bars: where the window sits along all the view can scroll over
    let (cw, ch) = e.canvas_size();
    let track = R::new(row.x + scroll_from, b.y, (f.vscroll.x - row.x - scroll_from).max(0.0), b.h);
    let (h0, h1, v0, v1) = scroll_thumbs(e, f.canvas, ui.density, cw, ch);
    out.rect(track, th.scroll_track);
    let thumb = R::new(track.x + track.w * h0, track.y + 2.0, (track.w * (h1 - h0)).max(8.0), track.h - 4.0);
    out.round(thumb, th.scroll_thumb, 2.0);
    out.hit(track, Hit::Slider(SliderId::HScroll));
    // measured at 150 %: the vertical thumb 16 px across in its 18 px track, its ends round
    let vt = f.vscroll;
    let inset = 1.0 / 1.5;
    let vthumb = R::new(vt.x + inset, vt.y + vt.h * v0, (vt.w - 2.0 * inset).max(0.0), (vt.h * (v1 - v0)).max(8.0));
    out.round(vthumb, th.scroll_thumb, vthumb.w / 2.0);
    out.hit(vt, Hit::Slider(SliderId::VScroll));
}

/// The touch sizes' zoom and angle boxes in the canvas window's bottom bar (measured at 150 %): each
/// 104 x 19 px with its rim, centred down the bar, the zoom's 5 px in from the bar's left and the
/// angle's 10 px after it; the scroll bar from 228 px in.
const VALUE_BOX: (f32, f32) = (104.0 / 1.5, 19.0 / 1.5);
const VALUE_GAPS: (f32, f32) = (5.0 / 1.5, 10.0 / 1.5);
const VALUE_SCROLL_FROM: f32 = 228.0 / 1.5;
/// How far past its box a right-kept number's text ends (measured at 150 %: "3.6" and "-110.8" bright
/// on the rim's column, their edges 1.2 px past the box; our digits end about half a pixel inside their
/// text, so the text ends 2 px past the box).
const NUMBER_PAST_BOX: f32 = 2.0 / 1.5;
/// The angle box's wave (measured at 150 %, fitted to a fifth of a pixel): across the box (`u`, 0 to
/// 1, its rim included) the dark part stands `0.5 + 0.555 cos(2π (u - peak) / period)` of the
/// inside's height, held within 0 to 1, between its outer crossings of half height (10.5 and 94.5 px
/// in); past them it runs straight to the corners, full 1.5 px in and empty 103.5 px in (the wave
/// spans the inside's 102 px, half a pixel right of the box's middle: measured columns 17.0 and 16.1
/// px tall at the left end, 0.9 at the right).
const WAVE_PEAK: f32 = 0.7067;
const WAVE_PERIOD: f32 = 0.8077;
const WAVE_SPAN: f32 = 102.0 / 104.0;

fn angle_wave(u: f32) -> f32 {
    let wave = |u: f32| 0.5 + 0.555 * (std::f32::consts::TAU * (u - WAVE_PEAK) / WAVE_PERIOD).cos();
    // the middle crossing (rising), the outer two half a period either side, the ends at the corners
    let mid = WAVE_PEAK - WAVE_PERIOD / 4.0;
    let (first, last) = (mid - WAVE_PERIOD / 2.0, mid + WAVE_PERIOD / 2.0);
    let (start, end) = (mid - WAVE_SPAN / 2.0, mid + WAVE_SPAN / 2.0);
    let v = if u >= last {
        0.5 * (end - u) / (end - last)
    } else if u <= first {
        1.0 - 0.5 * (u - start) / (first - start)
    } else {
        wave(u)
    };
    v.clamp(0.0, 1.0)
}

/// A value's box in the canvas window's bottom bar (`bar`), the touch sizes' (measured at 150 %): a
/// dark shape inside (the zoom's the wedge under the box's diagonal, bottom left to top right; the
/// angle's a wave), a 1 px light rim drawn over it see-through (its corners half as strong), the
/// number in the interface's text from 3 px in, and a knob 6 px across, the bar's height, at the
/// value's place `t` (a 1 px rim round a fill, the theme's `knob`). The number keeps away from the
/// knob: with the knob left of the middle it keeps right, running a little past the box (measured at
/// 3.6 % and -110.8: bright on the rim's column, its edge 1.2 px beyond). A press anywhere in the
/// box, the number too, slides the value over the box's whole width (measured: a press on "102.9"
/// set 3.6 %; presses at 540, 585 and 650 set 964.1 %, -110.8 and 114.2). The shapes stay put
/// whatever the values (measured at 3.6, 102.9 and 964.1 %, -110.8, 0.0 and 114.2).
fn value_box(
    out: &mut Out,
    ui: &Ui,
    bar: R,
    r: R,
    (text, t): (String, f32),
    (field, slider): (FieldId, SliderId),
    th: &Theme,
) {
    let px = |v: f32| v / 1.5;
    let one = px(1.0);
    let inside = r.inset(one);
    out.clip(r);
    if slider == SliderId::Angle {
        // the wave in columns a pixel wide, each standing on the box's foot through the rim
        let n = (inside.w / one).round().max(1.0) as usize;
        let cw = inside.w / n as f32;
        for i in 0..n {
            let x = inside.x + cw * i as f32;
            let tall = angle_wave((x + cw / 2.0 - r.x) / r.w) * inside.h;
            if tall > 0.0 {
                out.rect(R::new(x, inside.bottom() - tall, cw, tall + one), th.track);
            }
        }
    } else {
        // the wedge: a line as thick as the box is tall along the box's diagonal, on its lower side,
        // long enough past both corners for the box to cut its ends off
        let len = r.w.hypot(r.h).max(1e-3);
        let (dx, dy) = (r.w / len, -r.h / len);
        let (nx, ny) = (r.h / len * r.h / 2.0, r.w / len * r.h / 2.0);
        let (x0, y0) = (r.x + nx - dx * r.h, r.bottom() + ny - dy * r.h);
        let (x1, y1) = (r.right() + nx + dx * r.h, r.y + ny + dy * r.h);
        out.line(x0, y0, x1, y1, th.track, r.h);
    }
    out.unclip();
    value_rim(out, r, one, th);
    if ui.field.as_ref().is_none_or(|f| f.0 != field) {
        let (side, past) = if t < 0.5 { (Align::Right, NUMBER_PAST_BOX) } else { (Align::Left, 0.0) };
        let at = R::new(r.x + px(3.0), r.y, r.w - px(3.0) + past, r.h);
        out.text(at, text, layout::TEXT, th.text, side);
    }
    let knob = R::new(r.x + r.w * t.clamp(0.0, 1.0) - px(3.0), bar.y, px(6.0), bar.h);
    // lit while the pointer is anywhere over its box (measured at 150 %, no press: the zoom's knob
    // 509-514 at 102.9 % lit alike with the pointer at 470, 505 and 540 in its box, the angle's knob
    // unlit; as it was again with the pointer off the box; both themes)
    let lit = ui.hover == Some(Hit::Slider(slider));
    let [knob_rim, knob_fill] = if lit { th.knob_lit } else { th.knob };
    out.rimmed(knob, knob_rim, knob_fill, one, one, 0.0);
    out.hit(r, Hit::Slider(slider));
}

/// The value boxes' rim round `r`: `one` thick of the theme's see-through light grey over what is
/// under it, its corner pixels fainter (the colour slider's tracks take it too, measured).
pub(super) fn value_rim(out: &mut Out, r: R, one: f32, th: &Theme) {
    let (rim, corner) = (th.value_rim, th.value_corner);
    let (across, down) = (r.w - 2.0 * one, r.h - 2.0 * one);
    for side in [
        R::new(r.x + one, r.y, across, one),
        R::new(r.x + one, r.bottom() - one, across, one),
        R::new(r.x, r.y + one, one, down),
        R::new(r.right() - one, r.y + one, one, down),
    ] {
        out.rect_a(side, rim, 0.0);
    }
    for (x, y) in [(r.x, r.y), (r.right() - one, r.y), (r.x, r.bottom() - one), (r.right() - one, r.bottom() - one)] {
        out.rect_a(R::new(x, y, one, one), corner, 0.0);
    }
}

/// The selection border's dashes and the step they march by, screen pixels (measured: 4 black,
/// 4 white, one pixel every 0.2 s).
pub const DASH: f32 = 4.0;
pub const ANTS_STEP: f64 = 0.2;
/// The most border segments drawn dashed (more: drawn plain).
const MAX_DASHED: usize = 20_000;

/// The launcher's size and button pitch (measured: 560 × 41 px, 42 px a button, at 150 %, as made:
/// thirteen buttons, the last after a separator).
pub const LAUNCHER_W: f32 = 560.0 / 1.5;
pub const LAUNCHER_H: f32 = 41.0 / 1.5;
pub const LAUNCHER_PITCH: f32 = 28.0;
/// The room before its first button and a separator's room, units (ours, within the measured
/// width).
const LAUNCHER_IN: f32 = 2.0;
const LAUNCHER_SEP: f32 = 6.0;

/// The launcher's width holding `n` buttons in `groups` groups: the measured width as made (13
/// in 2), a button's pitch and a separator's room more or less for each one more or less (ours);
/// an empty launcher one pitch wide.
pub fn launcher_width(n: usize, groups: usize) -> f32 {
    let (n, groups) = (n.max(1) as f32, groups.max(1) as f32);
    LAUNCHER_W + LAUNCHER_PITCH * (n - 13.0) + LAUNCHER_SEP * (groups - 2.0)
}

/// The launcher in `r` laid out: each button's group, place in it and rectangle, and the x of
/// each separator's line (between groups).
pub(crate) fn launcher_layout(groups: &[Vec<CommandButton>], r: R) -> (Vec<(usize, usize, R)>, Vec<f32>) {
    let (mut buttons, mut lines) = (Vec::new(), Vec::new());
    let mut x = r.x + LAUNCHER_IN;
    for (g, group) in groups.iter().enumerate() {
        if g > 0 {
            lines.push(x + LAUNCHER_SEP / 2.0);
            x += LAUNCHER_SEP;
        }
        for i in 0..group.len() {
            buttons.push((g, i, R::new(x, r.y, LAUNCHER_PITCH, r.h)));
            x += LAUNCHER_PITCH;
        }
    }
    (buttons, lines)
}

/// Where the selection launcher stands, units: centred under the selection, kept in the canvas
/// window (see `LAUNCHER_GAP`); with no selection, while Selection Launcher Settings shows, at
/// the canvas window's top middle (ours).
pub(crate) fn launcher_rect(ui: &Ui, e: &Editor, canvas: R) -> Option<R> {
    let groups = launcher_groups(e.prefs().selection_launcher.as_deref(), ui.mobile_shown());
    let w = launcher_width(groups.iter().map(Vec::len).sum(), groups.len()).min(canvas.w);
    let full = launcher_width(groups.iter().map(Vec::len).sum(), groups.len());
    // Simple Mode's controls float over the canvas: the launcher keeps clear of them
    let canvas = if ui.simple { super::simple::launcher_room(ui, w, LAUNCHER_H + 12.0) } else { canvas };
    let (mid, bottom) = match e.selection() {
        Some(sel) => {
            let d = ui.density.max(1e-3);
            let m = e.to_screen();
            let b = sel.bounds;
            let corners = [(b.x0, b.y0), (b.x1, b.y0), (b.x0, b.y1), (b.x1, b.y1)].map(|(x, y)| {
                let s = m.apply(Vec2::new(x as f32, y as f32));
                (s.x / d, s.y / d)
            });
            let (x0, x1) =
                corners.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, c), p| (a.min(p.0), c.max(p.0)));
            ((x0 + x1) / 2.0, corners.iter().fold(f32::NEG_INFINITY, |a, p| a.max(p.1)))
        }
        None => (canvas.x + canvas.w / 2.0 + LAUNCHER_LEFT - LAUNCHER_W / 2.0, canvas.y),
    };
    // measured as made: 2 px left of centred, whatever its width (ours)
    let left = mid - LAUNCHER_LEFT + (LAUNCHER_W - full) / 2.0 + (full - w) / 2.0;
    let x = left.clamp(canvas.x, (canvas.right() - w).max(canvas.x));
    let y = (bottom + LAUNCHER_GAP).clamp(canvas.y, (canvas.bottom() - LAUNCHER_H - 12.0).max(canvas.y));
    (x.is_finite() && y.is_finite()).then(|| R::new(x, y, w, LAUNCHER_H))
}
/// The text being typed: its box's colour and its room round the text (canvas pixels), and the
/// gap from the box to the bar under it (measured: 59 px at 150 %).
const TEXT_BOX: u32 = 0x0097FF;
/// Selected characters: a blue so faint it shows `#F3F8FF` over white (measured), and its frame.
const TEXT_SELECTION_FILL: u32 = 0x0C00_6AFF;
const TEXT_SELECTION_FRAME: u32 = 0xA0C8FF;
pub(crate) const TEXT_BOX_PAD: f32 = 5.0;
/// A text box's handles: their size and how far round them a press takes them (units; the
/// measured discs about 5 px across at 150 %).
const TEXT_HANDLE: f32 = 4.0;
/// The caret drawn on a turned text or one round a circle, screen pixels wide (ours).
const TEXT_CARET: f32 = 2.0;

/// Whether the caret of text `t` is drawn on the canvas rather than by the typing field: when it
/// is turned or round a circle (the field stays upright).
pub(crate) fn caret_drawn(t: &craftstudiopaint_engine::text::TextBox) -> bool {
    t.turn() != 0.0 || t.circle.is_some()
}
const TEXT_HANDLE_REACH: f32 = 6.0;

/// A text's handle at (`x`, `y`), `size` times as large as it is at first: its disc's square, and where
/// a press takes it.
fn text_handle((x, y): (f32, f32), size: f32) -> (R, R) {
    let square = |half: f32| R::new(x - half * size, y - half * size, 2.0 * half * size, 2.0 * half * size);
    (square(TEXT_HANDLE / 2.0), square(TEXT_HANDLE_REACH))
}
/// The handles' fill (measured `#52A3D9`), and the turning handle's: how far out its ring's middle
/// sits from the frame's top, the ring's radius and rim (measured 45 px out, 12 px across,
/// `#87BFE4`, at 150 %).
const TEXT_HANDLE_FILL: u32 = 0x52A3D9;
const TEXT_TURN_REACH: f32 = 30.0;
const TEXT_TURN_RING: f32 = 4.0;
const TEXT_TURN_RIM: u32 = 0x87BFE4;
const TEXT_BAR_GAP: f32 = 59.0 / 1.5;
/// The font list's rows (measured 36 px at 150 %), its width and how many rows show.
pub const FONT_ROW: f32 = 24.0;
const FONT_LIST_W: f32 = 200.0;
const FONT_LIST_ROWS: usize = 9;
/// Where the launcher sits by its selection (measured at 150 %): its top 24 px under the
/// selection's bottom edge, its left edge 282 px left of the selection's middle (2 px left of
/// centred).
const LAUNCHER_GAP: f32 = 24.0 / 1.5;
const LAUNCHER_LEFT: f32 = 282.0 / 1.5;

/// The transform's box (measured: a 1 px `#0097FF` line, discs `#52A3D9` with a white rim at the
/// corners and the sides' middles, the turning handle above the top's middle on a line, a "+" in
/// the middle) and its bar under the box (settings, OK, Cancel).
/// The control point tool's line under the pointer (measured): a thin red line along its path,
/// its control points as white discs with a red rim, its ends as red-rimmed squares.
fn point_line(out: &mut Out, d: f32, f: &crate::editor::correct::PointFrame, canvas: R) {
    let k = out.handle();
    out.clip(canvas);
    for w in f.path.windows(2) {
        if let [a, b] = w {
            out.line(a.x / d, a.y / d, b.x / d, b.y / d, OBJECT_PATH, 1.0 / d.max(1.0));
        }
    }
    let last = f.points.len().saturating_sub(1);
    for (i, q) in f.points.iter().enumerate() {
        let (x, y) = (q.x / d, q.y / d);
        if i == 0 || i == last || f.corners.get(i).copied().unwrap_or(false) {
            let sq = R::new(x - 3.7 * k, y - 3.7 * k, 7.4 * k, 7.4 * k);
            out.rect(sq, 0xFFFFFF);
            out.outline(sq, OBJECT_POINT_RIM, 1.0, 0.0);
        } else {
            out.disc(x, y, 3.7 * k, OBJECT_POINT_RIM);
            out.disc(x, y, 3.0 * k, 0xFFFFFF);
        }
    }
    out.unclip();
}

/// The object tool's picked lines (measured): a thin red line along each path, its control points
/// (white discs with a red rim, the one last pressed green), a thin box round the paths and the
/// box with its handles and turning handle round them, as the transform's.
fn object_box(out: &mut Out, d: f32, f: &crate::editor::object::ObjectFrame, canvas: R) {
    let k = out.handle();
    out.clip(canvas);
    for path in &f.paths {
        for w in path.windows(2) {
            if let [a, b] = w {
                out.line(
                    a.x / d,
                    a.y / d,
                    b.x / d,
                    b.y / d,
                    if f.reference { OBJECT_REFERENCE } else { OBJECT_PATH },
                    1.0 / d.max(1.0),
                );
            }
        }
    }
    let quad = |out: &mut Out, q: &[Vec2; 4]| {
        for i in 0..4 {
            let (Some(&a), Some(&b)) = (q.get(i), q.get((i + 1) % 4)) else { continue };
            out.line(a.x / d, a.y / d, b.x / d, b.y / d, OBJECT_BOX, 1.0 / d.max(1.0) * 1.5);
        }
    };
    quad(out, &f.inner);
    quad(out, &f.corners);
    let p: Vec<(f32, f32)> = f.corners.iter().map(|c| (c.x / d, c.y / d)).collect();
    if let (Some(&tl), Some(&tr), Some(&br), Some(&bl)) = (p.first(), p.get(1), p.get(2), p.get(3)) {
        let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let top = mid(tl, tr);
        let (tx, ty) = (f.turn.x / d, f.turn.y / d);
        out.line(top.0, top.1, tx, ty, OBJECT_BOX, 1.0);
        for (x, y) in [tl, top, tr, mid(tr, br), br, mid(br, bl), bl, mid(bl, tl)] {
            out.disc(x, y, 4.0 * k, 0xFFFFFF);
            out.disc(x, y, 3.4 * k, 0x52A3D9);
        }
        out.disc(tx, ty, 4.0 * k, 0x5CA8DB);
        out.disc(tx, ty, 3.3 * k, 0xFFFFFF);
    }
    let rim = if f.reference { OBJECT_REFERENCE } else { OBJECT_POINT_RIM };
    for (i, q) in f.points.iter().enumerate() {
        let (x, y) = (q.x / d, q.y / d);
        out.disc(x, y, 3.7 * k, rim);
        out.disc(x, y, 3.0 * k, if f.chosen == Some(i) { OBJECT_POINT_CHOSEN } else { 0xFFFFFF });
    }
    // a focus and its handle, a speed lines' angle handles: red squares and the red line between
    for (a, b) in &f.links {
        out.line(a.x / d, a.y / d, b.x / d, b.y / d, OBJECT_PATH, 1.0 / d.max(1.0));
    }
    for q in &f.squares {
        let (x, y) = (q.x / d, q.y / d);
        out.rect(R::new(x - 3.5 * k, y - 3.5 * k, 7.0 * k, 7.0 * k), OBJECT_POINT_RIM);
        out.rect(R::new(x - 2.5 * k, y - 2.5 * k, 5.0 * k, 5.0 * k), 0xFFFFFF);
    }
    out.unclip();
}

/// The object tool's colours (measured): the boxes, the path line, the points' rim and the point
/// last pressed.
const OBJECT_BOX: u32 = 0x0097FF;
const OBJECT_PATH: u32 = 0xFF4433;
const OBJECT_POINT_RIM: u32 = 0xFF4433;
const OBJECT_POINT_CHOSEN: u32 = 0x00D123;
/// A lines layer's reference as the object tool shows it (measured blue).
const OBJECT_REFERENCE: u32 = 0x6F8FEF;

/// The ring under the transform box (measured).
const RING: u32 = 0xFFA638;

/// The transform box's turning handle, ring under it and reference point (screen pixels).
struct BoxMarks {
    turn: Option<Vec2>,
    ring: Option<Vec2>,
    pivot: Option<Vec2>,
}

fn transform_box(out: &mut Out, ui: &Ui, corners: &[Vec2; 4], marks: BoxMarks, canvas: R, th: &Theme) {
    let d = ui.density;
    box_marks(out, d, corners, marks, canvas);
    let p: Vec<(f32, f32)> = corners.iter().map(|c| (c.x / d, c.y / d)).collect();
    // the bar, centred under the box, kept in the canvas window
    let bottom = p.iter().fold(f32::NEG_INFINITY, |a, q| a.max(q.1));
    let (x0, x1) = p.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), q| (a.min(q.0), b.max(q.0)));
    let phone = ui.mobile_shown();
    let [w, h, gap] = if phone { super::mobile::TRANSFORM_BAR } else { [112.0, 28.0, TEXT_BAR_GAP] };
    let x = ((x0 + x1) / 2.0 - w / 2.0).clamp(canvas.x, (canvas.right() - w).max(canvas.x));
    let y = (bottom + gap).clamp(canvas.y, (canvas.bottom() - h - 2.0).max(canvas.y));
    if !(x.is_finite() && y.is_finite()) {
        return;
    }
    if phone {
        super::mobile::transform_bar(out, R::new(x, y, w, h), th);
        return;
    }
    let bar = R::new(x, y, w, 28.0);
    out.round(bar, th.launcher, 2.0);
    for (i, (icon, action)) in
        [(Icon::PenEdit, None), (Icon::Check, Some(Action::TransformOk)), (Icon::Close, Some(Action::TransformCancel))]
            .into_iter()
            .enumerate()
    {
        let b = R::new(bar.x + 4.0 + i as f32 * 36.0, bar.y, 34.0, bar.h);
        out.icon(b, icon, 16.0, if action.is_some() { th.icon } else { th.icon_disabled });
        if let Some(a) = action {
            out.hit(b, Hit::Act(a));
        }
    }
}

/// A box's lines, handles and marks (see [`transform_box`]).
fn box_marks(out: &mut Out, d: f32, corners: &[Vec2; 4], marks: BoxMarks, canvas: R) {
    let BoxMarks { turn, ring, pivot } = marks;
    let k = out.handle();
    let p: Vec<(f32, f32)> = corners.iter().map(|c| (c.x / d, c.y / d)).collect();
    out.clip(canvas);
    for i in 0..4 {
        let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % 4)) else { continue };
        out.line(a.0, a.1, b.0, b.1, 0x0097FF, 1.0 / d.max(1.0) * 1.5);
    }
    let (Some(&tl), Some(&tr), Some(&br), Some(&bl)) = (p.first(), p.get(1), p.get(2), p.get(3)) else {
        out.unclip();
        return;
    };
    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let top = mid(tl, tr);
    if let Some(turn) = turn {
        let (tx, ty) = (turn.x / d, turn.y / d);
        out.line(top.0, top.1, tx, ty, 0x0097FF, 1.0);
    }
    // the ring under the box: an orange ring on an orange stem (measured `#FFA638`)
    if let Some(ring) = ring {
        let (bottom, (rx, ry)) = (mid(br, bl), (ring.x / d, ring.y / d));
        out.line(bottom.0, bottom.1, rx, ry, RING, 1.0);
        out.disc(rx, ry, 5.0 * k, RING);
        out.disc(rx, ry, 4.0 * k, 0xFFFFFF);
    }
    let handles = [tl, top, tr, mid(tr, br), br, mid(br, bl), bl, mid(bl, tl)];
    for (x, y) in handles {
        out.disc(x, y, 5.0 * k, 0xFFFFFF);
        out.disc(x, y, 4.0 * k, 0x52A3D9);
    }
    if let Some(turn) = turn {
        out.disc(turn.x / d, turn.y / d, 5.0 * k, 0x87BFE4);
        out.disc(turn.x / d, turn.y / d, 4.0 * k, 0xFFFFFF);
    }
    // the reference point: a "+" (the box's middle until dragged)
    let c = pivot.map_or(mid(tl, br), |q| (q.x / d, q.y / d));
    out.line(c.0 - 5.0, c.1, c.0 + 5.0, c.1, 0x555555, 1.0);
    out.line(c.0, c.1 - 5.0, c.0, c.1 + 5.0, 0x555555, 1.0);
    out.unclip();
}

/// A mesh's grid lines and square points (measured: blue lines, white squares with a blue rim).
fn mesh_grid(out: &mut Out, d: f32, cols: usize, rows: usize, pts: &[Vec2], canvas: R) {
    out.clip(canvas);
    let at = |c: usize, r: usize| pts.get(r * cols + c).map(|p| (p.x / d, p.y / d));
    for r in 0..rows {
        for c in 0..cols {
            let Some(a) = at(c, r) else { continue };
            for b in
                [at(c + 1, r).filter(|_| c + 1 < cols), at(c, r + 1).filter(|_| r + 1 < rows)].into_iter().flatten()
            {
                out.line(a.0, a.1, b.0, b.1, 0x0097FF, 1.0);
            }
        }
    }
    for p in pts {
        let k = out.handle();
        let s = R::new(p.x / d - 4.0 * k, p.y / d - 4.0 * k, 8.0 * k, 8.0 * k);
        out.rect(s, 0xFFFFFF);
        out.outline(s, 0x0097FF, 1.0, 0.0);
    }
    out.unclip();
}

/// Puppet warp's mesh (thin blue sides), pins (rings, a chosen one filled) and the one chosen
/// pin's turning knob on a stem (ours: not measured).
fn puppet_marks(
    out: &mut Out,
    d: f32,
    sides: &[(Vec2, Vec2)],
    pins: &[(Vec2, bool)],
    knob: Option<(Vec2, Vec2)>,
    canvas: R,
) {
    out.clip(canvas);
    for (a, b) in sides {
        out.line(a.x / d, a.y / d, b.x / d, b.y / d, 0x0097FF, 0.6);
    }
    let size = out.handle();
    if let Some((pin, k)) = knob {
        out.line(pin.x / d, pin.y / d, k.x / d, k.y / d, 0x0097FF, 1.0);
        out.disc(k.x / d, k.y / d, 5.0 * size, 0x87BFE4);
        out.disc(k.x / d, k.y / d, 4.0 * size, 0xFFFFFF);
    }
    for (p, on) in pins {
        let half = 5.0 * size;
        let r = R::new(p.x / d - half, p.y / d - half, 2.0 * half, 2.0 * half);
        out.rect(r, if *on { 0x0097FF } else { 0xFFFFFF });
        out.outline(r, 0x0097FF, 1.5, half);
    }
    out.unclip();
}

/// The mesh's chosen grid points filled with the grid's blue, and Select grid points' rectangle
/// as it is dragged (ours: not measured).
fn mesh_chosen(out: &mut Out, d: f32, pts: &[Vec2], chosen: &[bool], rect: Option<(Vec2, Vec2)>, canvas: R) {
    out.clip(canvas);
    for (p, _) in pts.iter().zip(chosen).filter(|(_, on)| **on) {
        let k = out.handle();
        out.rect(R::new(p.x / d - 3.0 * k, p.y / d - 3.0 * k, 6.0 * k, 6.0 * k), 0x0097FF);
    }
    if let Some((a, b)) = rect {
        let (x0, y0) = (a.x.min(b.x) / d, a.y.min(b.y) / d);
        let r = R::new(x0, y0, (a.x - b.x).abs() / d, (a.y - b.y).abs() / d);
        out.outline(r, 0x0097FF, 1.0, 0.0);
    }
    out.unclip();
}

/// A perspective ruler's eye level's colour (measured; its rulers' others in Ruler/Unit's colours).
const EYE_LEVEL: u32 = 0x9ACDFF;
/// A perspective ruler's handles (measured blue).
const PERSPECTIVE_HANDLE: u32 = 0x3C9BE0;
/// A ruler being made: thin black (measured).
const RULER_SKETCH: u32 = 0x000000;
/// The closest the grid's lines come on screen before the divisions halve and then the gap doubles
/// (4 px).
const GRID_MIN_GAP: f32 = 4.0;

/// Ruler/Unit's colour `rgb` at its opacity `percent`, `0xAARRGGBB` (measured: the grid's lines
/// and divisions and the rulers in its colours at 40 %; a ruler showed #CD9AFF over white).
pub(crate) fn ruler_colour(rgb: u32, percent: u32) -> u32 {
    (((percent.min(100) * 255 + 50) / 100) << 24) | (rgb & 0xFF_FFFF)
}
/// A frame being made: a thin dark grey outline, its corners 11 px squares (measured at 150 %).
const FRAME_SKETCH: u32 = 0x555555;
const FRAME_CORNER: f32 = 11.0 / 1.5;

/// View › Ruler Bar (measured at 100 %): a 20 px bar along the canvas window's top and its left, a
/// 1 px light line on each bar's inner edge, light ticks counting canvas pixels from the window's
/// inner corner (where the measured run had its 0, with the image elsewhere in the window): a short
/// tick every tenth of a numbered step, a longer one at its half, a full one at each number written
/// beside it (up the left bar); a white mark at the pointer.
const RULER_BAR: f32 = 20.0;
pub(crate) const RULER_BAR_SIDE: f32 = RULER_BAR + 1.0;
const RULER_BAR_FILL: u32 = 0x4E4E4E;
const RULER_BAR_INK: u32 = 0xC6C6C6;
const RULER_BAR_MARK: u32 = 0xFFFFFF;
const RULER_BAR_TEXT: f32 = 13.5;
/// Ticks' lengths: a tenth of a step, its half.
const RULER_TICK: f32 = 4.0;
const RULER_TICK_HALF: f32 = 7.0;
/// The numbered step: the least multiple of 20 canvas pixels whose numbers stand at least 50 units
/// apart on screen (measured at 25, 33.3, 50, 66.7, 100, 150, 200 and 400 %: 200, 160, 100, 80, 60,
/// 40, 40 and 20, always in tenths with a longer tick at the half); closer in than 400 % 10 once
/// they stand as far apart, and never less (measured at 800, 1600 and 3200 %).
const RULER_STEP_GAP: f64 = 50.0;
const RULER_STEP_BASE: f64 = 20.0;
const RULER_STEP_LEAST: f64 = 10.0;

/// A ruler bar's tick: how far along (units from its 0), how long, and its number if it has one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RulerTick {
    pub at: f32,
    pub len: f32,
    pub label: Option<i64>,
}

/// The ticks along `len` units of a ruler bar whose 0 (the image's edge) lies `zero` units from the
/// bar's start, before it, on it or past it, at `per_px` units a canvas pixel: numbered both ways
/// from 0, counting up each way (measured: no minus).
pub(crate) fn ruler_ticks(zero: f32, len: f32, per_px: f32) -> Vec<RulerTick> {
    if !(zero.is_finite() && len.is_finite() && per_px.is_finite() && per_px > 0.0 && len > 0.0) {
        return Vec::new();
    }
    let per = f64::from(per_px);
    let gap = RULER_STEP_GAP - 1e-3;
    let step = if RULER_STEP_LEAST * per >= gap {
        RULER_STEP_LEAST
    } else {
        RULER_STEP_BASE * (gap / (RULER_STEP_BASE * per)).ceil().max(1.0)
    };
    // tenths, at least 5 units apart
    let part = step / 10.0;
    let (unit, zero) = (part * per, f64::from(zero));
    let (first, last) = ((-zero / unit).ceil(), ((f64::from(len) - zero) / unit).floor());
    if !(first.abs() < 1e12 && last.abs() < 1e12) {
        return Vec::new();
    }
    let (first, last) = (first as i64, last as i64);
    (first..=last.min(first.saturating_add(20_000)))
        .map(|k| {
            let at = (zero + k as f64 * unit) as f32;
            let n = k.unsigned_abs();
            if n % 10 == 0 {
                RulerTick { at, len: RULER_BAR, label: Some((n as f64 * part).round() as i64) }
            } else if n % 5 != 0 {
                RulerTick { at, len: RULER_TICK, label: None }
            } else {
                RulerTick { at, len: RULER_TICK_HALF, label: None }
            }
        })
        .collect()
}

fn ruler_bars(out: &mut Out, ui: &Ui, e: &Editor, canvas: R, th: &Theme) {
    if !ui.ruler_bar {
        return;
    }
    let d = ui.density.max(1e-3);
    let m = e.to_screen();
    let per_px = (m.a * m.a + m.b * m.b).sqrt() / d;
    let [fill, ink, mark] =
        [th.pick(RULER_BAR_FILL, th.bar), th.pick(RULER_BAR_INK, th.icon), th.pick(RULER_BAR_MARK, 0x000000)];
    let (x0, y0, s) = (canvas.x, canvas.y, RULER_BAR_SIDE);
    // 0 at the image's top left corner, wherever the view puts it (measured)
    let o = m.apply(Vec2::new(0.0, 0.0));
    let (zx, zy) = (o.x / d - (x0 + s), o.y / d - (y0 + s));
    out.clip(canvas);
    out.rect(R::new(x0, y0, canvas.w, RULER_BAR), fill);
    out.rect(R::new(x0, y0, RULER_BAR, canvas.h), fill);
    out.rect(R::new(x0, y0 + RULER_BAR, canvas.w, 1.0), ink);
    out.rect(R::new(x0 + RULER_BAR, y0, 1.0, canvas.h), ink);
    out.clip(R::new(x0 + s, y0, (canvas.w - s).max(0.0), RULER_BAR));
    for t in ruler_ticks(zx, canvas.w - s, per_px) {
        let x = x0 + s + t.at.floor();
        out.rect(R::new(x, y0 + RULER_BAR - t.len, 1.0, t.len), ink);
        if let Some(n) = t.label {
            out.text(R::new(x + 3.0, y0 + 2.0, 64.0, 13.0), n.to_string(), RULER_BAR_TEXT, ink, Align::Left);
        }
    }
    out.unclip();
    out.clip(R::new(x0, y0 + s, RULER_BAR, (canvas.h - s).max(0.0)));
    for t in ruler_ticks(zy, canvas.h - s, per_px) {
        let y = y0 + s + t.at.floor();
        out.rect(R::new(x0 + RULER_BAR - t.len, y, t.len, 1.0), ink);
        if let Some(n) = t.label {
            let n = n.to_string();
            let long = n.len() as f32 * RULER_BAR_TEXT * 0.55;
            out.text_up(R::new(x0 + 2.0, y + 3.0, 13.0, long), n, RULER_BAR_TEXT, ink);
        }
    }
    out.unclip();
    // the pointer's place, while it is over the canvas window
    let (px, py) = ui.pointer_at;
    if px >= x0 + s && py >= y0 + s && px < canvas.right() && py < canvas.bottom() {
        out.rect(R::new(px.floor(), y0, 1.0, RULER_BAR), mark);
        out.rect(R::new(x0, py.floor(), RULER_BAR, 1.0), mark);
    }
    out.unclip();
}

/// What [`build`] draws over the canvas and what moves there with it, but the selection's border (it may
/// have a great many lines): by it [`Ui::overlay_key`] tells whether any of it changed. Nothing when
/// nothing shows there.
pub(super) fn over_canvas(ui: &Ui, e: &Editor, t: &Touches) -> Vec<Shape> {
    let th = &ui.theme.colours().for_app(ui.work.app);
    let mut out = Out::without_border();
    if ui.simple {
        canvas_overlay(&mut out, ui, e, ui.canvas_rect(), th);
    } else if ui.mobile_shown() {
        let canvas = super::mobile::frame_of(ui).canvas;
        canvas_overlay(&mut out, ui, e, canvas, th);
        ui.draw_page_marks(&mut out, e, canvas);
    } else {
        let canvas = ui.layout_frame().canvas;
        canvas_overlay(&mut out, ui, e, canvas, th);
        ui.draw_page_marks(&mut out, e, canvas);
        ruler_bars(&mut out, ui, e, canvas, th);
    }
    super::size_ring::draw(&mut out, ui, e, t);
    if out.shapes.iter().all(|s| matches!(s, Shape::Clip { .. } | Shape::Unclip)) {
        out.shapes.clear();
    }
    out.shapes
}

/// What shows over the canvas: the selection's border marching, the shape, polyline or gradient
/// being drawn, the selection launcher under the selection, the text being typed.
pub(super) fn canvas_overlay(out: &mut Out, ui: &Ui, e: &Editor, canvas: R, th: &Theme) {
    #[cfg(test)]
    let from = out.shapes.len();
    draw_over_canvas(out, ui, e, canvas, th);
    #[cfg(test)]
    {
        out.over = from..out.shapes.len();
    }
}

/// The selection's border as far as it has marched.
pub(super) fn selection_border(out: &mut Out, ui: &Ui, e: &Editor) {
    let d = ui.density.max(1e-3);
    let m = e.to_screen();
    let at = |p: Vec2| {
        let s = m.apply(p);
        (s.x / d, s.y / d)
    };
    // View › Selection Border unticked: the border goes (ours, not measured). The border stands on
    // the screen pixels just inside the selection's edge (measured at 100 %: a 400 x 260 selection's
    // dashes on its first and last columns and rows), so each side moves half a pixel inwards.
    if let Some(sel) = e.selection().filter(|_| ui.selection_border) {
        let phase = (ui.ants % 8) as f32;
        let dashed = sel.outline.len() <= MAX_DASHED;
        for seg in sel.outline.iter() {
            let (p, q) = (Vec2::new(seg[0], seg[1]), Vec2::new(seg[2], seg[3]));
            let (a, b) = (at(p), at(q));
            let inside = at(p + Vec2::new(seg[4], seg[5]));
            let (nx, ny) = (inside.0 - a.0, inside.1 - a.1);
            let len = (nx * nx + ny * ny).sqrt();
            let k = if len > 1e-6 { 0.5 / (d * len) } else { 0.0 };
            let (ox, oy) = (nx * k, ny * k);
            dashes(out, (a.0 + ox, a.1 + oy), (b.0 + ox, b.1 + oy), d, phase, dashed);
        }
    }
}

fn draw_over_canvas(out: &mut Out, ui: &Ui, e: &Editor, canvas: R, th: &Theme) {
    super::animation::output_frame(out, ui.density.max(1e-3), e, canvas);
    let d = ui.density.max(1e-3);
    let m = e.to_screen();
    let at = |p: Vec2| {
        let s = m.apply(p);
        (s.x / d, s.y / d)
    };
    let job = e.job_overlay();
    let size = e.handle_scale();
    out.handles = Some(size);
    out.clip(canvas);
    // View › Grid under the rulers: the divisions, then the main lines over them
    let scale = (m.a * m.a + m.b * m.b).sqrt().max(1e-6);
    let grid = e.grid_lines(GRID_MIN_GAP * d / scale);
    let p = e.prefs();
    let [snapping, not_snapping, line, division, ..] = p.ruler_colours.map(|c| ruler_colour(c, p.ruler_opacity));
    if !grid.is_empty() {
        let (w, h) = e.canvas_size();
        let (w, h) = (w as f32, h as f32);
        for main in [false, true] {
            for g in grid.iter().filter(|g| g.main == main) {
                let (a, b) = if g.down {
                    (Vec2::new(g.at, 0.0), Vec2::new(g.at, h))
                } else {
                    (Vec2::new(0.0, g.at), Vec2::new(w, g.at))
                };
                let (pa, pb) = (at(a), at(b));
                out.line_a(pa.0, pa.1, pb.0, pb.1, if main { line } else { division }, 1.0);
            }
        }
    }
    // the chosen layer's rulers: thin lines (measured) in the snapping ruler's colour while View ›
    // Snap to rulers is on (Snap to special rulers for the special and perspective rulers and the
    // guides), else the ruler's not snapping (read: Ruler/Unit's colours at its opacity; GUESS:
    // which switch each ruler follows), a symmetry ruler across the whole canvas window with a
    // small cross at its first point
    let ruler_ink = |r: &craftstudiopaint_engine::rulers::Ruler| {
        let ordinary = r.snaps() || matches!(r, craftstudiopaint_engine::rulers::Ruler::Symmetry { .. });
        let on = if ordinary { e.snap_rulers() } else { e.snap_special() };
        if on { snapping } else { not_snapping }
    };
    for r in e.rulers_shown() {
        let ink = ruler_ink(&r);
        let (a, b) = r.ends();
        let (pa, pb) = (at(a), at(b));
        match &r {
            craftstudiopaint_engine::rulers::Ruler::Line { .. } => out.line_a(pa.0, pa.1, pb.0, pb.1, ink, 1.0),
            craftstudiopaint_engine::rulers::Ruler::Perspective { points, guides, flags } => {
                // measured: the eye level light blue across, each guide lilac from its point on
                // past the window, the upright line, a small lilac cross on each point
                let far = canvas.w + canvas.h;
                let endless = |out: &mut Out, p: (f32, f32), q: (f32, f32), colour: u32| {
                    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                    let len = (dx * dx + dy * dy).sqrt();
                    if len > 1e-3 {
                        let k = far * 2.0 / len;
                        out.line_a(p.0 - dx * k, p.1 - dy * k, p.0 + dx * k, p.1 + dy * k, colour, 1.0);
                    }
                };
                if let Some((o, way)) = r.eye_level() {
                    endless(out, at(o), at(o + way * 100.0), 0xFF00_0000 | EYE_LEVEL);
                }
                if let Some((o, way)) = r.upright() {
                    endless(out, at(o), at(o + way * 100.0), ink);
                }
                // a point at infinity: its guides run its way through their handles, no cross
                let infinite = |k: usize| flags.points.get(k).and_then(|f| f.infinite);
                for (k, g) in guides {
                    let Some(vp) = points.get(usize::from(*k)) else { continue };
                    if let Some(a) = infinite(usize::from(*k)) {
                        endless(out, at(*g), at(*g + Vec2::new(a.cos(), a.sin()) * 100.0), ink);
                        continue;
                    }
                    let (p, q) = (at(*vp), at(*g));
                    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                    let k = far * 2.0 / len;
                    out.line_a(p.0, p.1, p.0 + dx * k, p.1 + dy * k, ink, 1.0);
                }
                for (k, vp) in points.iter().enumerate() {
                    if infinite(k).is_some() {
                        continue;
                    }
                    let (x, y) = at(*vp);
                    out.line_a(x - 5.0, y, x + 5.0, y, ink, 2.0);
                    out.line_a(x, y - 5.0, x, y + 5.0, ink, 2.0);
                }
            }
            // a parallel line ruler and a guide: their line across the whole canvas window (ours)
            craftstudiopaint_engine::rulers::Ruler::Parallel { .. }
            | craftstudiopaint_engine::rulers::Ruler::Guide { .. } => {
                let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
                let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                let far = (canvas.w + canvas.h) * 2.0 / len;
                out.line_a(pa.0 - dx * far, pa.1 - dy * far, pa.0 + dx * far, pa.1 + dy * far, ink, 1.0);
            }
            // a radial line ruler: rays every 30° from its centre out past the window, a cross on
            // the centre (ours)
            craftstudiopaint_engine::rulers::Ruler::Radial { .. } => {
                let far = (canvas.w + canvas.h) * 2.0;
                for k in 0..12 {
                    let (s, c) = (k as f32 * std::f32::consts::PI / 6.0).sin_cos();
                    out.line_a(pa.0 + c * 8.0, pa.1 + s * 8.0, pa.0 + c * far, pa.1 + s * far, ink, 1.0);
                }
                out.line_a(pa.0 - 5.0, pa.1, pa.0 + 5.0, pa.1, ink, 1.0);
                out.line_a(pa.0, pa.1 - 5.0, pa.0, pa.1 + 5.0, ink, 1.0);
            }
            craftstudiopaint_engine::rulers::Ruler::Symmetry { .. } => {
                let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
                let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                let far = (canvas.w + canvas.h) * 2.0 / len;
                out.line_a(pa.0 - dx * far, pa.1 - dy * far, pa.0 + dx * far, pa.1 + dy * far, ink, 1.0);
                out.line_a(pa.0 - 5.0, pa.1, pa.0 + 5.0, pa.1, ink, 1.0);
                out.line_a(pa.0, pa.1 - 5.0, pa.0, pa.1 + 5.0, ink, 1.0);
            }
            _ => {
                for w in r.path().windows(2) {
                    if let [p, q] = w {
                        let (p, q) = (at(*p), at(*q));
                        out.line_a(p.0, p.1, q.0, q.1, ink, 1.0);
                    }
                }
                // a radial curve's and a concentric circle's centre: a small cross (ours)
                if let craftstudiopaint_engine::rulers::Ruler::RadialCurve { centre, .. }
                | craftstudiopaint_engine::rulers::Ruler::Concentric { centre, .. } = &r
                {
                    let (x, y) = at(*centre);
                    out.line_a(x - 5.0, y, x + 5.0, y, ink, 1.0);
                    out.line_a(x, y - 5.0, x, y + 5.0, ink, 1.0);
                }
            }
        }
    }
    // a ruler being made (measured): thin black, a curve's points as small circles, an ellipse
    // with a cross at its middle
    match e.ruler_sketch() {
        Some(crate::editor::rulers::RulerSketch::Curve { points, path }) => {
            for w in path.windows(2) {
                if let [p, q] = w {
                    let (p, q) = (at(*p), at(*q));
                    out.line(p.0, p.1, q.0, q.1, RULER_SKETCH, 1.0);
                }
            }
            for p in points {
                let (x, y) = at(p);
                out.ring(x, y, 3.5, RULER_SKETCH, 0.7);
            }
        }
        Some(crate::editor::rulers::RulerSketch::Bezier { anchors, path }) => {
            // measured: the curve thin black, each anchor a small circle with a line to its
            // handle's grey dot (and the handle mirrored)
            for w in path.windows(2) {
                if let [p, q] = w {
                    let (p, q) = (at(*p), at(*q));
                    out.line(p.0, p.1, q.0, q.1, RULER_SKETCH, 1.0);
                }
            }
            for (i, (a, h)) in anchors.iter().enumerate() {
                let (x, y) = at(*a);
                let (hx, hy) = at(*h);
                out.line(x, y, hx, hy, RULER_SKETCH, 0.7);
                out.disc(hx, hy, 3.0, 0x555555);
                if i > 0 {
                    let (mx, my) = (2.0 * x - hx, 2.0 * y - hy);
                    out.line(x, y, mx, my, RULER_SKETCH, 0.7);
                    out.disc(mx, my, 3.0, 0x555555);
                }
                out.ring(x, y, 3.5, RULER_SKETCH, 0.7);
            }
        }
        Some(crate::editor::rulers::RulerSketch::Guide { a, b }) => {
            // measured: a thin dark line through the drag's ends across the view
            let (p, q) = (at(a), at(b));
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len > 1e-3 {
                let k = (canvas.w + canvas.h) * 2.0 / len;
                out.line(p.0 - dx * k, p.1 - dy * k, p.0 + dx * k, p.1 + dy * k, 0x555555, 1.0);
            }
        }
        Some(crate::editor::rulers::RulerSketch::Ellipse { centre, path }) => {
            for w in path.windows(2) {
                if let [p, q] = w {
                    let (p, q) = (at(*p), at(*q));
                    out.line(p.0, p.1, q.0, q.1, RULER_SKETCH, 1.0);
                }
            }
            let (x, y) = at(centre);
            out.line(x - 5.0, y, x + 5.0, y, RULER_SKETCH, 1.0);
            out.line(x, y - 5.0, x, y + 5.0, RULER_SKETCH, 1.0);
        }
        None => {}
    }
    // a frame being made (measured): its outline thin dark grey (a cross at a rectangle's
    // middle, squares at a polyline's corners), the pen's line as wide as the frame's, or the
    // gutter's edges inside the frames a division crosses
    match e.frame_sketch().or_else(|| e.comic_sketch()) {
        Some(crate::editor::frames::FrameSketch::Line { path, points, handles }) => {
            for w in path.windows(2) {
                if let [p, q] = w {
                    let (p, q) = (at(*p), at(*q));
                    out.line(p.0, p.1, q.0, q.1, FRAME_SKETCH, 1.0 / d);
                }
            }
            for (p, h) in handles {
                let (p, h) = (at(p), at(h));
                out.line(p.0, p.1, h.0, h.1, FRAME_SKETCH, 1.0 / d);
                out.disc(h.0, h.1, 3.0, FRAME_SKETCH);
            }
            for (p, mark) in points {
                let (x, y) = at(p);
                let h = FRAME_CORNER / 2.0;
                if mark != crate::editor::frames::Mark::Circle {
                    out.outline(R::new(x - h, y - h, FRAME_CORNER, FRAME_CORNER), FRAME_SKETCH, 1.0 / d, 0.0);
                }
                if mark != crate::editor::frames::Mark::Square {
                    out.ring(x, y, 3.0, FRAME_SKETCH, 0.7);
                }
            }
        }
        Some(crate::editor::frames::FrameSketch::Outline { points, closed, centre }) => {
            let pts: Vec<(f32, f32)> = points.iter().map(|p| at(*p)).collect();
            let n = pts.len();
            for i in 0..n {
                if i + 1 == n && !closed {
                    break;
                }
                let (Some(a), Some(b)) = (pts.get(i), pts.get((i + 1) % n)) else { continue };
                out.line(a.0, a.1, b.0, b.1, FRAME_SKETCH, 1.0 / d);
            }
            if let Some(c) = centre {
                let (x, y) = at(c);
                out.line(x - 5.0, y, x + 5.0, y, FRAME_SKETCH, 1.0 / d);
                out.line(x, y - 5.0, x, y + 5.0, FRAME_SKETCH, 1.0 / d);
            }
        }
        Some(crate::editor::frames::FrameSketch::Pen { points, width }) => {
            let w = (width * e.zoom() / d).max(1.0 / d);
            for pair in points.windows(2) {
                if let [p, q] = pair {
                    let (p, q) = (at(*p), at(*q));
                    out.line(p.0, p.1, q.0, q.1, 0x000000, w);
                }
            }
        }
        Some(crate::editor::frames::FrameSketch::Cuts(cuts)) => {
            for (p, q) in cuts {
                let (p, q) = (at(p), at(q));
                out.line(p.0, p.1, q.0, q.1, FRAME_SKETCH, 1.0 / d);
            }
        }
        None => {}
    }
    let from = out.shapes.len();
    if !out.no_border {
        selection_border(out, ui, e);
    }
    out.border = from..out.shapes.len();
    if let Some(o) = &job {
        let pts: Vec<(f32, f32)> = o.points.iter().map(|p| at(*p)).collect();
        let n = pts.len();
        for i in 0..n {
            if i + 1 == n && !o.closed {
                break;
            }
            let (Some(a), Some(b)) = (pts.get(i), pts.get((i + 1) % n)) else { continue };
            match o.solid {
                Some(colour) => out.line(a.0, a.1, b.0, b.1, colour, o.line_width() / d),
                None => dashes(out, *a, *b, d, 0.0, true),
            }
        }
    }
    out.unclip();
    if let Some(f) = e.object_frame() {
        object_box(out, d, &f, canvas);
    }
    // the object tool on a keyed layer (the official help): its box with its handles, the handle
    // turning it and the cross its turn goes about
    if matches!(super::palettes::slot_mode(ui.slot), crate::touch::ToolMode::Operation(0))
        && let Some(b) = e.key_box()
    {
        box_marks(out, d, &b.corners, BoxMarks { turn: Some(b.turn), ring: None, pivot: Some(b.centre) }, canvas);
    }
    // Select area by dragging (measured): a 1 px #555555 rectangle while it is dragged out
    if let Some((a, b)) = e.object_area_rect() {
        let lo = Vec2::new(a.x.min(b.x), a.y.min(b.y)) * (1.0 / d);
        let hi = Vec2::new(a.x.max(b.x), a.y.max(b.y)) * (1.0 / d);
        let px = 1.0 / d;
        out.clip(canvas);
        out.line(lo.x, lo.y, hi.x, lo.y, AREA_RECT, px);
        out.line(hi.x, lo.y, hi.x, hi.y, AREA_RECT, px);
        out.line(hi.x, hi.y, lo.x, hi.y, AREA_RECT, px);
        out.line(lo.x, hi.y, lo.x, lo.y, AREA_RECT, px);
        out.unclip();
    }
    // with the object tool, a perspective ruler's handles (measured): a blue bullseye on each
    // vanishing point, a half-filled disc on the eye level with a dot each side, each guide's
    // white circle with its blue dots and diamond, the cross that moves it all
    if matches!(super::palettes::slot_mode(ui.slot), crate::touch::ToolMode::Operation(0)) {
        out.clip(canvas);
        let h = e.perspective_handles();
        let dot = |out: &mut Out, q: Vec2| {
            out.disc(q.x / d, q.y / d, 3.0 * size, 0xFFFFFF);
            out.disc(q.x / d, q.y / d, 2.2 * size, PERSPECTIVE_HANDLE);
        };
        for q in &h.points {
            out.disc(q.x / d, q.y / d, 5.0 * size, 0xFFFFFF);
            out.disc(q.x / d, q.y / d, 4.2 * size, PERSPECTIVE_HANDLE);
            out.disc(q.x / d, q.y / d, 2.0 * size, 0xFFFFFF);
            out.disc(q.x / d, q.y / d, 1.2 * size, PERSPECTIVE_HANDLE);
        }
        if let Some((c, dots)) = h.level {
            out.disc(c.x / d, c.y / d, 4.5 * size, 0xFFFFFF);
            out.ring(c.x / d, c.y / d, 4.5 * size, PERSPECTIVE_HANDLE, 1.2);
            out.rect(R::new(c.x / d - 4.0 * size, c.y / d, 8.0 * size, 3.5 * size), PERSPECTIVE_HANDLE);
            for q in dots {
                dot(out, q);
            }
        }
        for (c, dots, diamond) in &h.guides {
            out.disc(c.x / d, c.y / d, 4.5 * size, 0xFFFFFF);
            out.ring(c.x / d, c.y / d, 4.5 * size, PERSPECTIVE_HANDLE, 1.0);
            for q in dots {
                dot(out, *q);
            }
            let (x, y, s) = (diamond.x / d, diamond.y / d, 4.0 * size);
            for (a, b) in
                [((x, y - s), (x + s, y)), ((x + s, y), (x, y + s)), ((x, y + s), (x - s, y)), ((x - s, y), (x, y - s))]
            {
                out.line(a.0, a.1, b.0, b.1, PERSPECTIVE_HANDLE, 1.0);
            }
        }
        // the chosen 3D layer's ground grid, the picked object's box and its manipulator
        if let Some(m) = e.manipulator_3d() {
            super::draw3d::manipulator(out, &m, d);
        }
        // a frame folder chosen (measured): each frame's corners as small squares framed red, a
        // blue disc on each side's middle, a pale yellow wedge outside it pointing out
        if let Some(fh) = e.frame_handles() {
            for (_, _, q) in &fh.corners {
                let r = R::new(q.x / d - 3.5 * size, q.y / d - 3.5 * size, 7.0 * size, 7.0 * size);
                out.rect(r, 0xFFFFFF);
                out.outline(r, 0xE03030, 1.0, 0.0);
            }
            for (_, _, q) in &fh.sides {
                out.disc(q.x / d, q.y / d, 4.5 * size, 0xFFFFFF);
                out.disc(q.x / d, q.y / d, 3.6 * size, PERSPECTIVE_HANDLE);
            }
            for (_, _, q, n) in &fh.wedges {
                let (x, y) = (q.x / d, q.y / d);
                let t = Vec2::new(-n.y, n.x);
                let (n, t) = (*n * size, t * size);
                let tip = (x + n.x * 4.0, y + n.y * 4.0);
                let a = (x - n.x * 3.0 + t.x * 4.5, y - n.y * 3.0 + t.y * 4.5);
                let b = (x - n.x * 3.0 - t.x * 4.5, y - n.y * 3.0 - t.y * 4.5);
                for k in 0..6 {
                    let s = k as f32 / 6.0;
                    out.line(tip.0, tip.1, a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s, 0xFFF59A, 1.5);
                }
                out.line(tip.0, tip.1, a.0, a.1, 0x6B5A00, 1.0);
                out.line(a.0, a.1, b.0, b.1, 0x6B5A00, 1.0);
                out.line(b.0, b.1, tip.0, tip.1, 0x6B5A00, 1.0);
            }
        }
        if let Some(q) = h.mover {
            let (x, y) = (q.x / d, q.y / d);
            out.disc(x, y, 9.0, 0xFFFFFF);
            out.line(x - 6.0, y, x + 6.0, y, PERSPECTIVE_HANDLE, 1.4);
            out.line(x, y - 6.0, x, y + 6.0, PERSPECTIVE_HANDLE, 1.4);
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let (tx, ty) = (x + dx * 6.0, y + dy * 6.0);
                out.line(tx, ty, tx - dx * 2.5 - dy * 2.0, ty - dy * 2.5 - dx * 2.0, PERSPECTIVE_HANDLE, 1.2);
                out.line(tx, ty, tx - dx * 2.5 + dy * 2.0, ty - dy * 2.5 + dx * 2.0, PERSPECTIVE_HANDLE, 1.2);
            }
        }
        out.unclip();
    }
    if matches!(super::palettes::slot_mode(ui.slot), crate::touch::ToolMode::Correct(_))
        && let Some(f) = e.point_frame()
    {
        point_line(out, d, &f, canvas);
    }
    // the liquify tool's straight line while it is dragged out (thin black, as a ruler being made:
    // ours)
    if let Some((a, b)) = e.liquify_line() {
        out.clip(canvas);
        out.line(a.x / d, a.y / d, b.x / d, b.y / d, RULER_SKETCH, 1.0);
        out.unclip();
    }
    if let Some((corners, turn)) = e.transform_frame() {
        let turn = e.transform_mode().is_none_or(|m| m.turns()).then_some(turn);
        let marks = BoxMarks { turn, ring: e.transform_ring(), pivot: e.transform_pivot() };
        match e.transform_puppet_screen() {
            Some((sides, pins)) => puppet_marks(out, d, &sides, &pins, e.transform_pin_knob(), canvas),
            None => transform_box(out, ui, &corners, marks, canvas, th),
        }
        if let Some((cols, rows, pts)) = e.transform_mesh_screen() {
            mesh_grid(out, d, cols, rows, &pts, canvas);
            mesh_chosen(out, d, &pts, e.transform_mesh_chosen().unwrap_or(&[]), e.transform_mesh_rect(), canvas);
        }
        // the lines the box or a handle has snapped to
        let guides = e.transform_snap_guides();
        if !guides.is_empty() {
            use crate::editor::snapping::{GUIDE_COLOUR, GUIDE_WIDTH};
            out.clip(canvas);
            for (a, b) in guides {
                out.line(a.x / d, a.y / d, b.x / d, b.y / d, GUIDE_COLOUR, GUIDE_WIDTH);
            }
            out.unclip();
        }
        return;
    }
    // the object tool's bars over a 3D layer
    if matches!(super::palettes::slot_mode(ui.slot), crate::touch::ToolMode::Operation(0)) && job.is_none() {
        super::draw3d::bars(out, ui, e, canvas, th);
    }
    // the launcher, centred under the selection, kept in the canvas window (over the dialog while
    // its settings show: `bar_picks`)
    if e.selection().is_some()
        && ui.selection_launcher
        && job.is_none()
        && e.editing_text().is_none()
        && !settings_shown(ui, Action::LauncherSettings)
        && let Some(r) = launcher_rect(ui, e, canvas)
    {
        launcher(out, ui, e, r, th);
    }
    // the text being typed: its box (5 canvas pixels round the text, measured) takes the typing,
    // a small bar centred under it keeps or drops it
    if let (Some(b), Some((upright, turn))) = (e.editing_text_bounds(), e.editing_text_corners(0.0)) {
        let turned = turn != 0.0;
        let corners = if turned {
            upright.map(&at)
        } else {
            [(b[0], b[1]), (b[2], b[1]), (b[0], b[3]), (b[2], b[3])].map(|(x, y)| at(Vec2::new(x, y)))
        };
        let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for (x, y) in corners {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let pad = TEXT_BOX_PAD * e.zoom() / d;
        let line = e.editing_text_box().map_or(12.0, |t| t.size_px(e.document().dpi)) * e.zoom() / d;
        let w = (x1 - x0).max(line.max(6.0));
        let field = R::new(x0 - pad, y0 - pad, w + 2.0 * pad, (y1 - y0).max(line) + 2.0 * pad);
        if !field.x.is_finite() || !field.y.is_finite() {
            return;
        }
        // the frame as it shows: turned with the text (measured), else the field's rectangle
        let frame: [(f32, f32); 4] = if turned {
            match e.editing_text_corners(TEXT_BOX_PAD) {
                Some((c, _)) => c.map(&at),
                None => return,
            }
        } else {
            [(field.x, field.y), (field.right(), field.y), (field.right(), field.bottom()), (field.x, field.bottom())]
        };
        // the selected characters: a pale blue band framed blue round each line's run (measured
        // `#F3F8FF` over white, a 1 px `#A0C8FF` frame), the text showing through; turned with a
        // turned text (each character's own on a circle)
        let text = e.editing_text_box();
        let round = text.is_some_and(|t| t.circle.is_some());
        let mut runs: Vec<[f32; 4]> = Vec::new();
        for c in e.text_selection_boxes() {
            match runs
                .iter_mut()
                .find(|r| !round && (r[1] - c[1]).abs() < 0.5 && (r[3] - c[3]).abs() < 0.5 && c[0] <= r[2] + 0.5)
            {
                Some(r) => r[2] = r[2].max(c[2]),
                None => runs.push(c),
            }
        }
        let dpi = e.document().dpi;
        for r in runs {
            if let Some(t) = text.filter(|_| turned) {
                // the band's corners as the text shows them: filled by a line its height thick
                let q = [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])]
                    .map(|(x, y)| t.turned_point(x, y, dpi))
                    .map(|(x, y)| at(Vec2::new(x, y)));
                let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                let (l, rt) = (mid(q[0], q[3]), mid(q[1], q[2]));
                let thick = (q[3].0 - q[0].0).hypot(q[3].1 - q[0].1);
                if thick.is_finite() && l.0.is_finite() && rt.0.is_finite() {
                    out.line_a(l.0, l.1, rt.0, rt.1, TEXT_SELECTION_FILL, thick);
                    for (k, a) in q.iter().enumerate() {
                        let b = q.get((k + 1) % 4).copied().unwrap_or(*a);
                        out.line(a.0, a.1, b.0, b.1, TEXT_SELECTION_FRAME, 1.0 / d);
                    }
                }
                continue;
            }
            let pts = [(r[0], r[1]), (r[2], r[3])].map(|(x, y)| at(Vec2::new(x, y)));
            let band = R::new(
                pts[0].0.min(pts[1].0),
                pts[0].1.min(pts[1].1),
                (pts[1].0 - pts[0].0).abs(),
                (pts[1].1 - pts[0].1).abs(),
            );
            if band.w.is_finite() && band.h.is_finite() {
                out.rect_a(band, TEXT_SELECTION_FILL, 0.0);
                out.outline(band, TEXT_SELECTION_FRAME, 1.0 / d, 0.0);
            }
        }
        // a turned text's or a circle's caret is drawn here, turned with the text (the typing
        // field over it stays upright and shows none)
        if let (Some(t), Some((a, b))) = (text.filter(|t| caret_drawn(t)), e.editing_text_caret()) {
            let (a, b) = (at(a), at(b));
            out.line(a.0, a.1, b.0, b.1, t.colour.rgb_hex(), TEXT_CARET / d);
        }
        if turned {
            for (k, a) in frame.iter().enumerate() {
                let b = frame.get((k + 1) % 4).copied().unwrap_or(*a);
                out.line(a.0, a.1, b.0, b.1, TEXT_BOX, 1.0 / d);
            }
        } else {
            out.outline(field, TEXT_BOX, 1.0 / d, 0.0);
        }
        out.hit(field, Hit::Field(super::hits::FieldId::CanvasText));
        // round a circle: the circle (a guide) and the handles at its stretch's start and end
        if let Some((c, r, start, end)) = e.editing_text_circle() {
            let (cx, cy) = at(c);
            let rr = r * e.zoom() / d;
            if rr.is_finite() && rr > 0.5 {
                out.ring(cx, cy, rr, TEXT_BOX, 1.0 / d);
            }
            for (k, p) in [start, end].into_iter().enumerate() {
                let (hx, hy) = at(p);
                let (dot, grab) = text_handle((hx, hy), size);
                out.round(dot, TEXT_HANDLE_FILL, dot.w / 2.0);
                out.hit(grab, Hit::TextArc(k as u8));
            }
        }
        // a box's handles on its frame: its corners and sides' middles (measured: small discs on
        // the frame; a side's dragged the box narrows and its lines wrap again)
        let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let [tl, tr, br, bl] = frame;
        if e.editing_text_box().is_some_and(|t| t.frame_size().is_some()) {
            let places = [tl, mid(tl, tr), tr, mid(tr, br), br, mid(br, bl), bl, mid(bl, tl)];
            for (k, (cx, cy)) in places.into_iter().enumerate() {
                let (dot, grab) = text_handle((cx, cy), size);
                out.round(dot, TEXT_HANDLE_FILL, dot.w / 2.0);
                out.hit(grab, Hit::TextHandle(k as u8));
            }
        }
        // the turning handle: a ring on a stem out from the top's middle, square to the top
        // (measured: its middle 45 px out at 150 %, 12 px across, the stem the frame's blue)
        let top = mid(tl, tr);
        let (ux, uy) = (tr.0 - tl.0, tr.1 - tl.1);
        let len = ux.hypot(uy);
        if len > 1e-3 && len.is_finite() {
            // out of the box: the top's normal pointing away from the bottom
            let (mut nx, mut ny) = (uy / len, -ux / len);
            let bottom = mid(bl, br);
            if (bottom.0 - top.0) * nx + (bottom.1 - top.1) * ny > 0.0 {
                (nx, ny) = (-nx, -ny);
            }
            let (cx, cy) = (top.0 + nx * TEXT_TURN_REACH, top.1 + ny * TEXT_TURN_REACH);
            let r = TEXT_TURN_RING * size;
            out.line(top.0, top.1, cx - nx * r, cy - ny * r, TEXT_BOX, 1.0 / d);
            out.disc(cx, cy, r, TEXT_TURN_RIM);
            out.disc(cx, cy, r - 1.0 / d, 0xFFFFFF);
            let grab = R::new(cx - r - 3.0, cy - r - 3.0, 2.0 * r + 6.0, 2.0 * r + 6.0);
            out.hit(grab, Hit::TextTurn);
        }
        if !ui.text_launcher {
            return;
        }
        let bar = ui.text_launcher_rect(field, canvas, [92.0, 28.0, TEXT_BAR_GAP]);
        out.round(bar, th.launcher, 2.0);
        for (i, (icon, action)) in
            [(Icon::PenEdit, None), (Icon::Check, Some(Action::TextDone)), (Icon::Close, Some(Action::TextCancel))]
                .into_iter()
                .enumerate()
        {
            let b = R::new(bar.x + i as f32 * 30.0 + 1.0, bar.y, 30.0, bar.h);
            out.icon(b, icon, 18.0, if action.is_some() { th.icon } else { th.icon_disabled });
            match action {
                Some(a) => out.hit(b, Hit::Act(a)),
                None => out.hit(b, Hit::Block),
            }
        }
    }
}

/// A border line from `a` to `b` (units): white under black dashes of [`DASH`] screen pixels
/// (`density` a unit), moved on by `phase` pixels; plain black when not `dashed`.
fn dashes(out: &mut Out, a: (f32, f32), b: (f32, f32), density: f32, phase: f32, dashed: bool) {
    let width = 1.0 / density;
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    if !(len.is_finite() && len > 0.0) {
        return;
    }
    if !dashed {
        out.line(a.0, a.1, b.0, b.1, 0x000000, width);
        return;
    }
    out.line(a.0, a.1, b.0, b.1, 0xFFFFFF, width);
    let px = len * density;
    let (ux, uy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    // where the pattern stands at `a`: by its place on the screen, so joined lines run on
    let start = ((a.0 + a.1) * density - phase).rem_euclid(2.0 * DASH);
    let mut s = -start;
    while s < px {
        let (s0, s1) = (s.max(0.0), (s + DASH).min(px));
        if s1 > s0 {
            let (t0, t1) = (s0 / density, s1 / density);
            out.line(a.0 + ux * t0, a.1 + uy * t0, a.0 + ux * t1, a.1 + uy * t1, 0x000000, width);
        }
        s += 2.0 * DASH;
    }
}

/// The selection launcher in `r`: its buttons as kept (Selection Launcher Settings), a line between
/// groups.
fn launcher(out: &mut Out, ui: &Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.launcher_rim);
    // (measured on the phone: the light interface's ground #F2F2F2, its grip #E5E5E5)
    let light = ui.mobile_shown() && ui.theme() == ThemeKind::Light;
    let (ground, grip_ink) =
        if light { (super::mobile::LAUNCHER, super::mobile::LAUNCHER_GRIP) } else { (th.launcher, th.launcher_grip) };
    out.rect(r.inset(1.0 / 1.5), ground);
    out.hit(r, Hit::Block);
    let groups = launcher_groups(e.prefs().selection_launcher.as_deref(), ui.mobile_shown());
    let (buttons, lines) = launcher_layout(&groups, r);
    for x in lines {
        out.vline(x, r.y + 4.0, r.bottom() - 4.0, th.hover);
    }
    for (g, i, b) in buttons {
        let Some(button) = groups.get(g).and_then(|g| g.get(i)) else { continue };
        if b.right() > r.right() + 0.5 {
            break;
        }
        // greyed (nothing to work on): dimmer than the rest, still seen on the bar; the settings
        // button lit while its dialog shows (ours, as the command bar's)
        let enabled = command_enabled(ui, e, button.action);
        let hit = Hit::Act(button.action);
        if settings_shown(ui, button.action) && button.action == Action::LauncherSettings {
            out.rect(b.inset(1.0), th.chosen);
        } else if enabled && ui.hover == Some(hit) {
            out.rect(b.inset(1.0), th.hover);
        }
        let ink = if enabled { th.icon } else { th.text_disabled };
        super::bar_lists::picture(out, b, button.icon, button.action, 18.0, ink, th);
        if enabled {
            out.hit(b, hit);
        }
    }
    // the grip under it
    let grip = R::new(r.x + r.w / 2.0 - 70.0 / 3.0, r.bottom() + 16.0 / 1.5, 140.0 / 3.0, 8.0 / 1.5);
    out.round(grip, grip_ink, grip.h / 2.0);
}

/// Where the zoom sits along the zoom wedge, 0..1 (log scale over the zoom steps).
pub fn zoom_position(z: f32) -> f32 {
    let (lo, hi) = (crate::editor::MIN_ZOOM_STEP, crate::editor::MAX_ZOOM_STEP);
    if !(z.is_finite() && z > 0.0) {
        return 0.0;
    }
    ((z / lo).ln() / (hi / lo).ln()).clamp(0.0, 1.0)
}

/// The canvas's box on the screen (units).
fn canvas_box(e: &Editor, density: f32, cw: u32, ch: u32) -> (f32, f32, f32, f32) {
    let m = e.to_screen();
    let corners = [(0.0, 0.0), (cw as f32, 0.0), (0.0, ch as f32), (cw as f32, ch as f32)];
    let mut b = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for (x, y) in corners {
        let p = m.apply(Vec2::new(x, y));
        let (px, py) = (p.x / density, p.y / density);
        b = (b.0.min(px), b.1.min(py), b.2.max(px), b.3.max(py));
    }
    b
}

/// How far the view can scroll each way (units): the canvas with half the window round it, and
/// the window.
pub fn scroll_extent(e: &Editor, window: R, density: f32, cw: u32, ch: u32) -> (f32, f32) {
    let (t0, t1, s0, s1) = extent_spans(e, window, density, cw, ch);
    (t1 - t0, s1 - s0)
}

fn extent_spans(e: &Editor, w: R, density: f32, cw: u32, ch: u32) -> (f32, f32, f32, f32) {
    let (x0, y0, x1, y1) = canvas_box(e, density, cw, ch);
    let (hx, hy) = (w.w / 2.0, w.h / 2.0);
    let ok = |v: f32, d: f32| if v.is_finite() { v } else { d };
    (
        ok(x0 - hx, w.x).min(w.x),
        ok(x1 + hx, w.right()).max(w.right()),
        ok(y0 - hy, w.y).min(w.y),
        ok(y1 + hy, w.bottom()).max(w.bottom()),
    )
}

/// The scroll bars' thumbs as shares of their tracks: across (start, end), down (start, end).
fn scroll_thumbs(e: &Editor, w: R, density: f32, cw: u32, ch: u32) -> (f32, f32, f32, f32) {
    let (x0, x1, y0, y1) = extent_spans(e, w, density, cw, ch);
    let share = |a: f32, b: f32, lo: f32, hi: f32| {
        let span = (hi - lo).max(1e-3);
        (((a - lo) / span).clamp(0.0, 1.0), ((b - lo) / span).clamp(0.0, 1.0))
    };
    let (h0, h1) = share(w.x, w.right(), x0, x1);
    let (v0, v1) = share(w.y, w.bottom(), y0, y1);
    (h0, h1, v0, v1)
}

/// A column: its header, then its booths (or, collapsed, its icon strip).
#[allow(clippy::too_many_arguments)]
fn column(out: &mut Out, ui: &mut Ui, e: &Editor, t: &Touches, side: Side, c: u8, col: &Column, r: R, th: &Theme) {
    out.rect(r, th.header);
    // the marks on the header: the tablet app's a shade lighter than its greyed icons (measured)
    let mark = if ui.work.app { th.tablet_mark } else { th.icon_disabled };
    out.hit(r, Hit::Block);
    let (head, _) = r.split_top(layout::HEADER);
    // the tablet app's right strip keeps no line under its header (measured): the line runs under the
    // dock beside it alone, to the strip's rail
    let app_strip = ui.work.app && col.pinned_strip;
    let strip_w = ui.work.metrics().strip;
    // (the tablet app's folded column: its bar runs on under its header, measured)
    let folded_bar = ui.work.app && col.collapsed && !col.strip && side == Side::Left;
    let line = match (app_strip, col.collapsed, side) {
        _ if folded_bar => R::new(r.x, head.bottom(), 0.0, 0.0),
        (false, _, _) => R::new(r.x, head.bottom(), r.w, ui.work.metrics().header_line),
        (true, true, _) => R::new(r.x, head.bottom(), 0.0, 0.0),
        (true, false, Side::Right) => R::new(r.x, head.bottom(), r.w - strip_w, ui.work.metrics().header_line),
        (true, false, Side::Left) => R::new(r.x + strip_w, head.bottom(), r.w - strip_w, ui.work.metrics().header_line),
    };
    out.rect(line, th.splitter);
    let collapse = Hit::Collapse { side, col: c };
    if app_strip && col.collapsed {
        if col.strip {
            strip(out, ui, side, c, col, r, th);
        } else {
            // folded to its bar by its double chevron: a double chevron pointing in unfolds it
            out.icon(head, Icon::DockChevronsLeft, DOCK_CHEVRON, mark);
            out.hit(head, Hit::Fold { side, col: c });
        }
        return;
    }
    // a strip kept while open sits at the column's outer edge, the column beside it
    let r = if col.pinned_strip && !col.collapsed {
        let (strip_r, rest) = if side == Side::Right { r.split_right(strip_w) } else { r.split_left(strip_w) };
        strip(out, ui, side, c, col, strip_r, th);
        // (the tablet app's strip draws its own rail against the dock)
        if !app_strip {
            out.rect(
                R::new(if side == Side::Right { strip_r.x - 1.0 } else { strip_r.right() }, r.y, 1.0, r.h),
                th.splitter,
            );
        }
        rest
    } else {
        r
    };
    let (head, _) = r.split_top(layout::HEADER);
    // the desktop's right strip beside a dock holds that dock's chevrons (measured: the dock's own
    // header only its grip)
    let desktop_strip = side == Side::Right && col.booths.is_empty();
    let beside = if side == Side::Right {
        ui.work.right.iter().enumerate().find(|(k, d)| *k != usize::from(c) && d.booths.is_empty() == !desktop_strip)
    } else {
        None
    };
    if desktop_strip && !col.strip {
        // folded to its bar by its double chevron (the dock beside it hidden too): only a double chevron
        // pointing in, 10.5 px in from the bar's left (measured at 150 %)
        let b = R::new(head.x, head.y, head.w.min(14.0), head.h);
        out.icon(b, Icon::DockChevronsLeft, DOCK_CHEVRON, mark);
        out.hit(b, Hit::Collapse { side, col: c });
        return;
    }
    if desktop_strip && let Some((k, dock)) = beside {
        strip_chevrons(out, side, k as u8, c, dock.collapsed, head, mark);
    }
    let holds_group = col.booths.iter().any(|b| b.tabs.contains(&layout::Palette::ToolGroup));
    if col.collapsed {
        if side == Side::Left && holds_group && col.strip {
            // measured: the tool group's column folded by its single chevron into a strip of its
            // palettes' icons, its double chevron still at its left and the single one where it was,
            // pointing in; either opens it again
            let px = 1.0 / 1.5;
            let b = R::new(head.x, head.y, 20.0 * px, head.h);
            out.icon(b, Icon::DockChevronsLeft, DOCK_CHEVRON, mark);
            out.hit(b, collapse);
            let one = R::new(head.x + 44.0 * px, head.y, 20.0 * px, head.h);
            out.icon(one, Icon::DockChevronRight, DOCK_CHEVRON, mark);
            out.hit(one, Hit::Fold { side, col: c });
        } else if !desktop_strip && beside.is_none() {
            // expand: towards the canvas
            let icon = if side == Side::Left { Icon::DockChevronsRight } else { Icon::DockChevronsLeft };
            let b = R::new(head.x, head.y, head.w.min(24.0), head.h);
            let b = if side == Side::Right { R::new(head.right() - b.w, b.y, b.w, b.h) } else { b };
            out.icon(b, icon, DOCK_CHEVRON, mark);
            out.hit(b, collapse);
        }
        if col.strip {
            strip(out, ui, side, c, col, r, th);
        }
        return;
    }
    // measured at 150 %: a left column's double chevron 10 px in from its left (ink 13 x 12 px, 1.3
    // px lines, dim), its grip's middle 9 px in from its right (three 1 px lines 3 px apart, 18 px
    // tall); the tool group's column a single chevron 54 px in too (measured: it folds the column into
    // a strip of its palettes' icons); a right dock's grip 8.5 px in from its left
    let px = 1.0 / 1.5;
    if side == Side::Left {
        let b = R::new(head.x, head.y, 20.0 * px, head.h);
        out.icon(b, Icon::DockChevronsLeft, DOCK_CHEVRON, mark);
        out.hit(b, collapse);
        if holds_group {
            let one = R::new(head.x + 44.0 * px, head.y, 20.0 * px, head.h);
            out.icon(one, Icon::DockChevronLeft, DOCK_CHEVRON, mark);
            out.hit(one, Hit::Fold { side, col: c });
        }
        grip(out, head, head.right() - 12.0 * px, ui.density, ui.work.app, th);
    } else {
        // (the tablet app's dock beside its strip: its header only its grip, the strip's header holding
        // the chevrons, measured)
        if beside.is_none() && !app_strip {
            let b = R::new(head.right() - 20.0 * px, head.y, 20.0 * px, head.h);
            out.icon(b, Icon::DockChevronsRight, DOCK_CHEVRON, mark);
            out.hit(b, collapse);
        }
        grip(out, head, head.x + 5.0 * px, ui.density, ui.work.app, th);
    }
    let m = ui.work.metrics();
    // the tablet app's palettes stop a device pixel over the screen's foot, a line under them
    // (measured: #313131 along the last row under the palettes and the canvas window, upright and in
    // landscape, the folded strips running to the foot)
    let (foot, r) = r.split_bottom(if ui.work.app { layout::DEVICE_LINE } else { 0.0 });
    for (i, (booth_r, split)) in layout::booths(col, r, &m).into_iter().enumerate() {
        // (a booth that doesn't show, all its palettes hidden or the column on another's page, has no room)
        let Some(booth) = col.booths.get(i).filter(|_| col.booth_shown(i)) else { continue };
        let content = tab_row(out, ui, side, c, i as u8, booth, booth_r, th);
        if let Some(p) = booth.palette() {
            palettes::draw(out, ui, e, t, p, content, th);
        }
        if split.h > 0.0 {
            out.rect(split, th.splitter);
            out.hit(
                R::new(split.x, split.y - 2.0, split.w, split.h + 4.0),
                Hit::BoothSplit { side, col: c, booth: i as u8 },
            );
        }
    }
    if foot.h > 0.0 {
        out.rect(foot, th.splitter);
    }
}

/// A dock header's grip: three lines a pixel wide, 3 px apart, the first's left at `x` (units), 18 px
/// tall from 6 px down the header (measured at 150 %, `#676767`), set on whole pixels at `density` so
/// they stay crisp.
/// The tablet app's lines are one device pixel (`app`; measured: x 81, 86 and 91 px, 168 to 197
/// down, at 2.5 px a unit).
fn grip(out: &mut Out, head: R, x: f32, density: f32, app: bool, th: &Theme) {
    let d = if density.is_finite() && density > 0.0 { density } else { 1.0 };
    let px = 1.0 / 1.5;
    let snap = |v: f32| (v * d).round() / d;
    let w = if app { 1.0 / d } else { (px * d).round().max(1.0) / d };
    let y = snap(head.y + 6.0 * px);
    let h = snap(head.y + 24.0 * px) - y;
    for k in 0..3 {
        out.rect(R::new(snap(x + 3.0 * px * k as f32), y, w, h), th.pick(GRIP, 0x949494));
    }
}

/// The dock headers' grips' lines (measured; in the light interface `#949494`).
const GRIP: u32 = 0x676767;

/// The dock headers' chevrons' size (units): their ink 13 x 12 px at 150 %, as measured.
const DOCK_CHEVRON: f32 = 16.0;

/// The desktop's right strip's header: the dock beside it's single chevron 13 px in from the strip's
/// header's left and its double one 11 px in from its right (measured at 150 %), both pointing out while the
/// dock is open, in while it is hidden. The single one hides or shows that dock (measured: the dock's
/// column gone, the strip staying); the double one folds the strip itself to a bar, the dock hidden with
/// it (measured).
fn strip_chevrons(out: &mut Out, side: Side, dock: u8, strip_col: u8, collapsed: bool, head: R, mark: u32) {
    let px = 1.0 / 1.5;
    let hit = Hit::Collapse { side, col: dock };
    let (one, two) = if collapsed {
        (Icon::DockChevronLeft, Icon::DockChevronsLeft)
    } else {
        (Icon::DockChevronRight, Icon::DockChevronsRight)
    };
    let a = R::new(head.x + 5.0 * px, head.y, 16.0 * px, head.h);
    out.icon(a, one, DOCK_CHEVRON, mark);
    out.hit(a, hit);
    let b = R::new(head.right() - 22.0 * px, head.y, 22.0 * px, head.h);
    out.icon(b, two, DOCK_CHEVRON, mark);
    out.hit(b, Hit::Collapse { side, col: strip_col });
}

/// Palette `p`'s menu: the tool group's, the tool settings', the layer palette's, the Sub View's, the
/// colour history's and the colour set's, the colour grids' and Information's (the other palettes'
/// menus aren't built).
pub(super) fn palette_menu(p: layout::Palette) -> Option<u8> {
    use layout::Palette as P;
    match p {
        P::ToolGroup => Some(GROUP_MENU),
        P::ToolSettings => Some(super::SETTINGS_MENU),
        P::Layer => Some(LAYER_MENU),
        P::SubView => Some(SUB_MENU),
        P::ColourHistory => Some(HISTORY_MENU),
        P::ColourSet => Some(COLOUR_SET_MENU),
        P::IntermediateColour => Some(BLEND_MENU),
        P::ApproximateColour => Some(APPROX_MENU),
        P::Information => Some(INFO_MENU),
        P::Material(k) => Some(super::MATERIAL_MENU + k),
        P::QuickAccess => Some(super::QUICK_MENU),
        P::AutoAction => Some(super::AUTO_MENU),
        P::AlignDistribute => Some(super::ALIGN_MENU),
        P::LayerSearch => Some(super::SEARCH_MENU),
        P::LayerComps => Some(super::COMPS_MENU),
        _ => None,
    }
}

/// The tablet app's palette tabs (measured, 2.5 px a unit; see `tab_row`): the first tab's face 52 px
/// from the booth's first pixel (the tool group's from 155 with the booth from 103, the layer palette's
/// from 824 with it from 772, a folded strip's from 53 with it from 1), its line the pixel before.
pub(crate) const TABLET_TAB_FROM: f32 = 52.0 / 2.5;
pub(crate) const TABLET_TAB_HEIGHT: f32 = 52.0 / 2.5;
const TABLET_TAB_BAND: f32 = 13.0 / 2.5;

/// The band of a palette's colour at the foot of its booth's tab row: where the palette's grey begins
/// (the tablet app's 13 px on whole pixels).
pub(super) fn tab_band(ui: &Ui) -> f32 {
    if ui.work.app { TABLET_TAB_BAND } else { layout::TAB_BAND }
}

/// The words' size: the tablet's capitals are 19 px, but its face is narrower than ours (measured
/// ink: "Layer" 64 px, "Layer Properties" 190, "History" 86), so ours are set a little smaller to
/// take the same room (capitals 18.2 px) and the tabs come out as wide as the tablet's. Fitted to the
/// measured tabs' faces ("Tool Group" 212 px, "Layer" 145, "Layer Properties" 274, "History" 169): this
/// size gives 212, 147, 274 and 165 on whole pixels, the least error the four allow (at 0.957 "Tool
/// Group" and "Layer Properties" came out a pixel wide).
pub(crate) const TABLET_TAB_TEXT: f32 = 19.0 / 2.5 / 0.733 * TABLET_TAB_FIT;
const TABLET_TAB_FIT: f32 = 0.954;
const TABLET_TAB_WORDS: f32 = 72.0 / 2.5;
const TABLET_TAB_END: f32 = 9.5 / 2.5;
const TABLET_TAB_WORDS_H: f32 = 50.0 / 2.5;
/// The desktop's named tabs (measured at 150 %: Navigator, Tool Group and Color Wheel): the words
/// from 43 px into the face (their ink 43-44 px in), the face 4.3 px longer than their advance in
/// the system's face (47.3 px more than the name), the icon's middle 21.2 px in (an icon tab's at
/// its middle).
pub(crate) const DESKTOP_TAB_WORDS: f32 = 43.0 / 1.5;
pub(crate) const DESKTOP_TAB_END: f32 = 4.3 / 1.5;
const DESKTOP_TAB_ICON: f32 = 21.2 / 1.5;
/// The tab icons' size: the reference's are drawn larger than ours were at 13 (the largest side of
/// their ink: the Tool Group's 37 px, the sliders' 41, Layer's 39; ours 30, 32 and 35), so ours are
/// a fifth larger, each within 3 px of its measured side.
const TABLET_TAB_ICON: f32 = 15.6;
const TABLET_TAB_ICON_X: f32 = 35.5 / 2.5;
/// The tab icons' middle under the tab's top (measured upright: the sliders' ink 237-259 px under a tab
/// from 222, ours 232-255 at 22 px; the Tool Group's ink 231-267 and Layer's 230-268, their middles 249).
const TABLET_TAB_ICON_Y: f32 = 26.5 / 2.5;
const TABLET_TAB_BOLD: f32 = 1.1 / 2.5;
/// A tab behind showing its icon alone: 72 device pixels between its lines (measured: the tool group's
/// two behind 368-439 and 441-512 px, lines at 440 and 513).
pub(crate) const TABLET_ICON_TAB: f32 = 72.0 / 2.5;

/// The width of the second line the tablet app draws down an open dock's left beside the right strip
/// (one device pixel, measured), or 0.
fn dock_line(ui: &Ui, side: Side, col: &Column) -> f32 {
    if side == Side::Right && ui.work.app && !col.collapsed && col.pinned_strip { layout::DEVICE_LINE } else { 0.0 }
}

/// A booth's tab row; returns the room left for its palette.
#[allow(clippy::too_many_arguments)]
fn tab_row(out: &mut Out, ui: &Ui, side: Side, c: u8, b: u8, booth: &layout::Booth, r: R, th: &Theme) -> R {
    let (row, content) = r.split_top(ui.work.metrics().tab_row);
    out.rect(row, th.header);
    // the tablet app's band 13 px on whole pixels (measured: 261-273 px under the header's 209-260,
    // the tabs behind stopping at 259)
    let band = tab_band(ui);
    out.rect(R::new(row.x, row.bottom() - band, row.w, band), th.bar);
    // the tablet app's open dock beside the right strip: its menu mark and tabs count from the pixel
    // after its second line, as a column's do from its booth's first pixel (measured: the layer
    // palette's mark 789-806 px and first tab from 824 with the line at 771, the tool group's 120-137
    // and 155 with its booth from 103)
    let cols = if side == Side::Left { &ui.work.left } else { &ui.work.right };
    let lined = cols.get(usize::from(c)).map_or(0.0, |k| dock_line(ui, side, k));
    let row = R::new(row.x + lined, row.y, row.w - lined, row.h);
    // measured at 150 %: the menu mark's middle 16 px in, the first tab's line 32 px in
    let px = 1.0 / 1.5;
    let menu = if ui.work.app {
        // the tablet's menus open from this box's left and foot (`TABLET_PALETTE_MENU`), on whole
        // pixels: from the pixels the row stands nearest (on the tablet it stood a sixth of a pixel
        // short of them: the panel at 109.5 x 260.5 px from the old box)
        let l = layout::DEVICE_LINE;
        let [left, foot] = TABLET_PALETTE_MENU;
        let (x, y) = (((row.x / l).round() + left) * l, ((row.y / l).round() + foot) * l);
        R::new(x, row.y + 6.0, 16.0, y - row.y - 6.0)
    } else {
        R::new(row.x + 16.0 * px - 8.0, row.y + 6.0, 16.0, layout::TAB_HEIGHT - layout::TAB_BAND)
    };
    if ui.work.app {
        // the tablet app's (measured, 2.5 px a unit): three bars 18 x 2.5 px, 7.5 px apart, the
        // headers' marks' grey, the middle one's centre 26 px in and 27.75 px down the row
        let (cx, cy) = (row.x + TAB_MENU_MARK[0], row.y + TAB_MENU_MARK[1]);
        let [_, _, w, h, gap] = TAB_MENU_MARK;
        for k in [-1.0, 0.0, 1.0] {
            out.rect(R::new(cx - w / 2.0, cy + k * gap - h / 2.0, w, h), th.tablet_mark);
        }
    } else {
        // the desktop's (measured at 150 %: three bars 10.4 x 1.5 px, 4.5 px apart, the middle one's
        // centre 16.5 px in and 16.25 px down the row, its own grey)
        let [cx, cy, w, h, gap] = DESKTOP_TAB_MARK;
        for k in [-1.0, 0.0, 1.0] {
            let bar = R::new(row.x + cx - w / 2.0, row.y + cy + k * gap - h / 2.0, w, h);
            out.soft_rect(bar, th.tab_mark, 1.0 / ui.density.max(0.1));
        }
    }
    // its empty part drags the booth whole (`docking`)
    out.hit(row, Hit::BoothGrip { side, col: c, booth: b });
    if let Some(m) = booth.tabs.get(booth.front).copied().and_then(palette_menu) {
        out.hit(menu, Hit::MenuTitle(m));
    }
    // the tablet app's (measured, 2.5 px a unit): the first tab's face 52 px in, its top 52 px over
    // the palette, lines one device pixel; the icon's middle 35.5 px in and 26.5 px down (a tab behind
    // cuts it at its face's foot, the front tab's runs on into the band), the words
    // from 72 px in, bold, capitals 19 px (ours fitted to the words' width: `TABLET_TAB_TEXT`), 9.5 px
    // short of the tab's right; the front tab's words
    // #DADADA and icon #B2B2B2, those behind #828282 and #7F7F7F
    let tablet = ui.work.app;
    let line = if tablet { layout::DEVICE_LINE } else { px };
    let size = if tablet { TABLET_TAB_TEXT } else { layout::tab_text() };
    let (words_x, words_end) =
        if tablet { (TABLET_TAB_WORDS, TABLET_TAB_END) } else { (DESKTOP_TAB_WORDS, DESKTOP_TAB_END) };
    let tab_h = if tablet { TABLET_TAB_HEIGHT } else { layout::TAB_HEIGHT };
    // (the tablet's tabs on whole pixels from the pixel the row stands nearest)
    let mut x = if tablet { (row.x / line).round() * line + TABLET_TAB_FROM } else { row.x + 33.0 * px };
    out.clip(row);
    // every tab shows its name when they all fit and the front one whole, the ones behind greyed;
    // else those behind show their icons alone and the front one its name, as wide as it is or as
    // the room left after the icon tabs beside it, its words cut (measured: "Sub View", "Layer
    // Properties", "History" named beside the front tab; the tool group's other two as icons; at
    // 150 % "Navigator" and "Sub View" both named, but with Information in front the two behind as
    // icons and Information whole; Approximate Color third of four in front, cut 44 px and a line
    // short of the row's end)
    // (the desktop's measured without pair kerning, as the measured faces are)
    let title = |p: &layout::Palette| super::materials::palette_title(ui, *p);
    let measure = |p: &layout::Palette| {
        if tablet {
            craftstudiopaint_engine::text::interface_advance(&title(p), size)
        } else {
            text_width_unkerned(&title(p), size)
        }
    };
    // a material palette's tab (measured on the desktop): its picture 17 px across where the others' is
    // 21, 6 px further left and 5 px higher, its words 13 px further left and 6 px higher
    let small = |p: &layout::Palette| !tablet && matches!(p, layout::Palette::Material(_));
    let words_x = |p: &layout::Palette| if small(p) { words_x - 13.0 * px } else { words_x };
    let full = |p: &layout::Palette| words_x(p) + measure(p) + words_end;
    // 2 units a tab for its lines (named, Information in front would end at 2503 px, past the row's
    // 2494)
    let all: f32 = booth.tabs.iter().map(|p| full(p) + 2.0).sum();
    // the last tab may run past the edge (measured: "History" cut by the dock's edge), not the front
    let last = booth.tabs.last().map_or(0.0, |p| full(p) / 2.0);
    let to_front: f32 = booth.tabs.iter().take(booth.front + 1).map(|p| full(p) + 2.0).sum();
    let front_whole = x + to_front <= row.right();
    let named_all = x + all - last <= row.right() && front_whole;
    // the icon tabs: 44 px at 150 % on the desktop, 72 device pixels on the tablet (measured: the tool
    // group's two behind "Tool Group", faces 368-439 and 441-512, their icons' ink centred)
    let icon_w = if tablet { TABLET_ICON_TAB } else { 44.0 * px };
    let after = booth.tabs.len().saturating_sub(booth.front + 1) as f32;
    for (i, p) in booth.tabs.iter().enumerate() {
        let front = i == booth.front;
        let named = front || named_all;
        let label_w = measure(p);
        let w = match (named_all, front) {
            (true, _) => full(p),
            // its own line and the icon tabs after it, each with its line, left at the row's end
            (false, true) => full(p).min(row.right() - x - line - after * (icon_w + line)).max(icon_w),
            (false, false) => icon_w,
        };
        let cut = named && w < full(p) - 1e-3;
        // (the tablet's on whole pixels)
        let w = if tablet { (w / line).round() * line } else { w };
        let tab = R::new(x, row.bottom() - tab_h, w, tab_h);
        // measured: each tab framed by a line above and at its sides (one line between two tabs),
        // the ones behind stopping a pixel over the band (on the tablet the front tab's lines too,
        // its face running on into the band)
        let fill = if front { tab } else { R::new(tab.x, tab.y, tab.w, tab.h - band - line) };
        let sides = if tablet { tab.h - band - line } else { fill.h };
        out.rect(fill, th.bar);
        out.rect(R::new(tab.x - line, tab.y - line, tab.w + 2.0 * line, line), th.splitter);
        out.rect(R::new(tab.x - line, tab.y, line, sides), th.splitter);
        out.rect(R::new(tab.right(), tab.y, line, sides), th.splitter);
        let [behind, behind_icon] = th.tab_behind;
        let (colour, icon_colour) = if front { (th.text, th.icon) } else { (behind, behind_icon) };
        // measured: the front tab's words cut at its face's edge ("Approximate Co")
        if cut {
            out.clip(tab);
        }
        if tablet {
            let (words, icon) = if front { (th.text, th.icon) } else { (th.icon_dim, th.icon_dim) };
            let s = TABLET_TAB_ICON;
            let mid = if named { TABLET_TAB_ICON_X } else { w / 2.0 };
            let at = R::new(tab.x + mid - s / 2.0, tab.y + TABLET_TAB_ICON_Y - s / 2.0, s, s);
            out.clip(fill);
            out.icon(at, palettes::tab_icon(*p), s, icon);
            out.unclip();
            if named {
                // bold: the words twice, a device pixel apart
                for dx in [0.0, TABLET_TAB_BOLD] {
                    let r = R::new(tab.x + words_x(p) + dx, tab.y, label_w + 4.0, TABLET_TAB_WORDS_H);
                    out.system_words(r, title(p), size, words, Align::Left);
                }
            }
        } else {
            let mid = if named { DESKTOP_TAB_ICON } else { w / 2.0 };
            let [icon_down, words_down] = DESKTOP_TAB_DOWN;
            let (mid, icon_down, words_down, ink) = match (small(p), named) {
                (true, true) => (mid - 6.0 * px, icon_down - 5.0 * px, words_down - 6.0 * px, 14.0 * 17.0 / 21.0),
                (true, false) => (mid, icon_down - 5.0 * px, words_down, 14.0 * 17.0 / 21.0),
                _ => (mid, icon_down, words_down, 14.0),
            };
            let room = tab.h - layout::TAB_BAND + 2.0;
            let at = R::new(tab.x + mid - 8.0, tab.y + icon_down, 16.0, room);
            // (a tab behind cuts its icon at its face's foot, as the tablet's does: measured)
            out.clip(fill);
            out.icon(at, palettes::tab_icon(*p), ink, icon_colour);
            out.unclip();
            if named {
                out.system_words(
                    R::new(tab.x + words_x(p), tab.y + words_down, label_w + 4.0, room),
                    title(p),
                    size,
                    colour,
                    Align::Left,
                );
            }
        }
        if cut {
            out.unclip();
        }
        out.hit(tab, Hit::Tab { side, col: c, booth: b, tab: i as u8 });
        x += w + line;
    }
    out.unclip();
    content
}

/// A collapsed column's icon strip: a button a palette, grouped by booth.
fn strip(out: &mut Out, ui: &Ui, side: Side, c: u8, col: &Column, r: R, th: &Theme) {
    if ui.work.app && col.pinned_strip {
        tablet_strip(out, ui, side, c, col, r, th);
        return;
    }
    let step = ui.work.metrics().strip_button;
    let mut y = r.y + layout::HEADER + ui.work.metrics().header_line + 2.0;
    // the desktop's strip at the right edge (measured): a tab for each palette of the dock beside
    // it, set in one well (the front palettes' tabs joined to the rail, their icons bright; a press
    // brings that palette forward), then the four material palettes (not built)
    if col.booths.is_empty() && side == Side::Right {
        let dock = ui.work.right.iter().enumerate().find(|(k, d)| *k != usize::from(c) && !d.booths.is_empty());
        if let Some((k, dock)) = dock {
            desktop_strip(out, ui, side, k as u8, dock, r, th);
        }
        return;
    }
    for (b, booth) in col.booths.iter().enumerate() {
        // (the page booth's palettes have buttons of their own beside a dock's other booths)
        if booth.tabs.is_empty() || (booth.paged() && !col.booths.iter().all(layout::Booth::paged)) {
            continue;
        }
        for (i, p) in booth.tabs.iter().enumerate() {
            let button = R::new(r.x + 2.0, y, r.w - 4.0, step);
            let hit = Hit::StripIcon { side, col: c, booth: b as u8, tab: i as u8 };
            let shown = !col.collapsed && booth.front == i;
            out.rect(
                button,
                if shown {
                    th.chosen
                } else if ui.hover == Some(hit) {
                    th.hover
                } else {
                    th.bar
                },
            );
            out.outline(button, th.splitter, 1.0, 0.0);
            out.icon(button, palettes::tab_icon(*p), layout::ICON, th.icon);
            out.hit(button, hit);
            y += step;
        }
        y += layout::STRIP_GAP;
    }
    // the tablet's strip ends with the four material palettes too (measured: Layer, Layer
    // Properties, History, then the materials)
    if side == Side::Right && col.pinned_strip {
        materials(out, ui, r, y, step, th);
    }
}

/// The material palettes the strips' buttons open, with their pictures.
const STRIP_MATERIAL_ICONS: [Icon; 4] =
    [Icon::MaterialPattern, Icon::MaterialBody, Icon::MaterialHead, Icon::MaterialPose];

/// The material palettes with a button on the right strip, each with its picture.
fn strip_materials(w: &layout::Workspace) -> impl Iterator<Item = (u8, Icon)> {
    layout::STRIP_MATERIALS.into_iter().zip(STRIP_MATERIAL_ICONS).filter(|(k, _)| w.strip_material(*k))
}

/// The material palettes' buttons from `y` down a strip, lit while their palette shows.
fn materials(out: &mut Out, ui: &Ui, r: R, mut y: f32, step: f32, th: &Theme) {
    for (k, icon) in strip_materials(&ui.work) {
        let button = R::new(r.x + 2.0, y, r.w - 4.0, step);
        let shows = ui.work.shows(layout::Palette::Material(k));
        let hit = Hit::Act(Action::ShowMaterial(k));
        out.rect(
            button,
            if shows {
                th.chosen
            } else if ui.hover == Some(hit) {
                th.hover
            } else {
                th.bar
            },
        );
        out.outline(button, th.splitter, 1.0, 0.0);
        out.icon(button, icon, layout::ICON, th.icon);
        out.hit(button, hit);
        y += step;
    }
}

/// The tablet app's right strip (measured on the tablet in px, 2.5 a unit, from the strip's left and
/// its column's top): its buttons 3 px in and 104 px across, one-pixel lines round a `#4E4E4E` face;
/// the first group's palettes in one frame from 52 px down, 263/3 px a palette inside its lines; each
/// other button 95 px tall with its lines, 4 px between them and after the group; then the four
/// material palettes and the timeline (by its picture: frames and keys), not built; the header's
/// single chevron's middle 18 px in, the double one's 18 px before the strip's right.
pub(crate) const TABLET_STRIP_PX: f32 = 2.5;
pub(crate) const TABLET_STRIP_X: (f32, f32) = (3.0, 104.0);
pub(crate) const TABLET_STRIP_TOP: f32 = 52.0;
pub(crate) const TABLET_STRIP_SLOT: f32 = 263.0 / 3.0;
pub(crate) const TABLET_STRIP_BUTTON: f32 = 95.0;
pub(crate) const TABLET_STRIP_GAP: f32 = 4.0;
pub(crate) const TABLET_STRIP_CHEVRON: f32 = 18.0;
/// The strip while its dock shows (measured): a rail at its left from the header's foot (a line, two
/// light pixels, a line), the group's frame a well (`#3B3B3B`, a light pixel inside its top, right and
/// foot lines), its tabs between lines from 12 px under the frame's top to 12 px over its foot, the
/// front one 76 px tall and joined to the rail, the ones behind sharing the rest (two side by side
/// with no line between), each tab's right line 93 px in.
pub(crate) const TABLET_STRIP_TABS_IN: f32 = 12.0;
pub(crate) const TABLET_STRIP_FRONT: f32 = 76.0;
pub(crate) const TABLET_STRIP_TAB_RIGHT: f32 = 93.0;

/// The tablet app's right strip (see [`TABLET_STRIP_X`]): its header's chevrons (the dock's single
/// one pointing in while the dock is hidden, out while it shows, opening or closing it; the strip's
/// double one pointing out, folding the strip to its bar), the first group in one frame (a well with
/// tabs while the dock shows), then the other buttons.
fn tablet_strip(out: &mut Out, ui: &Ui, side: Side, c: u8, col: &Column, r: R, th: &Theme) {
    let px = |v: f32| v / TABLET_STRIP_PX;
    let line = px(1.0);
    let (head, _) = r.split_top(layout::HEADER);
    let open = !col.collapsed;
    let k = TABLET_STRIP_CHEVRON;
    let one = R::new(r.x, head.y, px(2.0 * k), head.h);
    out.icon(one, if open { Icon::DockChevronRight } else { Icon::DockChevronLeft }, DOCK_CHEVRON, th.tablet_mark);
    out.hit(one, Hit::Collapse { side, col: c });
    let two = R::new(r.right() - px(2.0 * k), head.y, px(2.0 * k), head.h);
    out.icon(two, Icon::DockChevronsRight, DOCK_CHEVRON, th.tablet_mark);
    out.hit(two, Hit::Fold { side, col: c });
    if open {
        let h = (r.bottom() - head.bottom()).max(0.0);
        out.rect(R::new(r.x, head.bottom(), line, h), th.splitter);
        out.rect(R::new(r.x + line, head.bottom(), 2.0 * line, h), th.bar);
        out.rect(R::new(r.x + 3.0 * line, head.bottom(), line, h), th.splitter);
    }
    let (x, w) = (r.x + px(TABLET_STRIP_X.0), px(TABLET_STRIP_X.1));
    let mut y = r.y + px(TABLET_STRIP_TOP);
    for (b, booth) in col.booths.iter().enumerate() {
        if booth.paged() || booth.tabs.is_empty() {
            continue;
        }
        let n = booth.tabs.len();
        let frame = R::new(x, y, w, 2.0 * line + n as f32 * px(TABLET_STRIP_SLOT));
        let hit = |i: usize| Hit::StripIcon { side, col: c, booth: b as u8, tab: i as u8 };
        if open {
            out.rect(frame, th.strip_well);
            out.outline(frame, th.splitter, line, 0.0);
            out.rect(R::new(frame.x + line, frame.y + line, frame.w - 2.0 * line, line), th.bar);
            out.rect(R::new(frame.right() - 2.0 * line, frame.y + line, line, frame.h - 2.0 * line), th.bar);
            out.rect(R::new(frame.x + line, frame.bottom() - 2.0 * line, frame.w - 2.0 * line, line), th.bar);
            // (none in front while the column shows its page)
            let front = if col.booth_shown(b) { booth.front } else { usize::MAX };
            // two tabs behind the front one side by side have no line between them
            let joined = |i: usize| i > 0 && i != front && i - 1 != front;
            let lines = 2 + (1..n).filter(|&i| !joined(i)).count();
            let span = frame.h - 2.0 * px(TABLET_STRIP_TABS_IN);
            let behind = if n > 1 {
                ((span - lines as f32 * line - px(TABLET_STRIP_FRONT)) / (n - 1) as f32).max(0.0)
            } else {
                0.0
            };
            let rule_w = px(TABLET_STRIP_TAB_RIGHT - TABLET_STRIP_X.0 + 1.0);
            let mut ty = frame.y + px(TABLET_STRIP_TABS_IN);
            for (i, p) in booth.tabs.iter().enumerate() {
                if !joined(i) {
                    out.rect(R::new(frame.x, ty, rule_w, line), th.splitter);
                    ty += line;
                }
                let is_front = i == front;
                let h = if is_front { px(TABLET_STRIP_FRONT) } else { behind };
                let fill = if is_front {
                    R::new(r.x + line, ty, px(TABLET_STRIP_TAB_RIGHT - 1.0), h)
                } else {
                    R::new(frame.x + line, ty, px(TABLET_STRIP_TAB_RIGHT - TABLET_STRIP_X.0 - 1.0), h)
                };
                out.rect(fill, th.bar);
                out.rect(R::new(r.x + px(TABLET_STRIP_TAB_RIGHT), ty, line, h), th.splitter);
                let face = R::new(frame.x, ty, frame.w, h);
                let lit = is_front || ui.hover == Some(hit(i));
                out.icon(face, palettes::tab_icon(*p), layout::ICON, if lit { th.icon } else { th.icon_dim });
                out.hit(face, hit(i));
                ty += h;
            }
            out.rect(R::new(frame.x, ty, rule_w, line), th.splitter);
        } else {
            out.rect(frame, th.bar);
            out.outline(frame, th.splitter, line, 0.0);
            for (i, p) in booth.tabs.iter().enumerate() {
                let slot = R::new(
                    frame.x + line,
                    frame.y + line + i as f32 * px(TABLET_STRIP_SLOT),
                    frame.w - 2.0 * line,
                    px(TABLET_STRIP_SLOT),
                );
                if ui.hover == Some(hit(i)) {
                    out.rect(slot, th.hover);
                }
                out.icon(slot, palettes::tab_icon(*p), layout::ICON, th.icon);
                out.hit(slot, hit(i));
            }
        }
        y = frame.bottom() + px(TABLET_STRIP_GAP);
    }
    let timeline = Action::Anim(super::animation::AnimAction::TimelinePalette);
    let more = page_buttons(&ui.work, col).into_iter().map(|(icon, p, action)| (icon, action, Some(ui.work.shows(p))));
    for (icon, action, page) in more.chain([(Icon::Timeline, timeline, None)]) {
        let b = R::new(x, y, w, px(TABLET_STRIP_BUTTON));
        let hit = Hit::Act(action);
        let fill = match page {
            Some(true) => th.strip_well,
            None if ui.work.shows(Palette::Timeline) => th.chosen,
            _ if ui.hover == Some(hit) => th.hover,
            _ => th.bar,
        };
        out.rect(b, fill);
        out.outline(b, th.splitter, line, 0.0);
        if page == Some(true) {
            // (ours, as the groups' front tab: a tab joined to the rail in a well)
            let inner = R::new(b.x + line, b.y + line, b.w - 2.0 * line, b.h - 2.0 * line);
            out.outline(inner, th.bar, line, 0.0);
            let rule_w = px(TABLET_STRIP_TAB_RIGHT - TABLET_STRIP_X.0 + 1.0);
            let tab = R::new(b.x, b.y + px(TABLET_STRIP_TABS_IN), rule_w, b.h - 2.0 * px(TABLET_STRIP_TABS_IN));
            out.rect(tab, th.splitter);
            let h = tab.h - 2.0 * line;
            out.rect(R::new(r.x + line, tab.y + line, px(TABLET_STRIP_TAB_RIGHT - 1.0), h), th.bar);
        }
        out.icon(b, icon, layout::ICON, th.icon);
        out.hit(b, hit);
        y = b.bottom() + px(TABLET_STRIP_GAP);
    }
}

/// A screen pixel at 150 %, in units (the strip's measured pixels).
const STRIP_PX: f32 = 1.0 / 1.5;

/// Each of a strip's tab heights in screen pixels at 150 % (measured: the front palette's 45, one
/// behind it 46, two behind it side by side 97 together with no line between).
pub(crate) fn strip_tab_heights(tabs: usize, front: usize) -> Vec<f32> {
    (0..tabs)
        .map(|i| {
            if i == front {
                45.0
            } else {
                let behind = |j: Option<usize>| j.is_some_and(|j| j < tabs && j != front);
                if behind(i.checked_sub(1)) || behind(Some(i + 1)) { 48.5 } else { 46.0 }
            }
        })
        .collect()
}

/// The desktop's right strip (measured at 150 %, pixels from the strip's left and the dock's top):
/// a rail (a line, two light pixels, a line) at 0-3; the palettes' tabs in a well from 68 down
/// (its frame a line and a light pixel), each group's tabs one under another with a line between,
/// 8 px of well between groups; then the four material palettes' buttons, 55 px with 6 px between.
fn desktop_strip(out: &mut Out, ui: &Ui, side: Side, k: u8, dock: &Column, r: R, th: &Theme) {
    let px = |n: f32| n * STRIP_PX;
    let line = |out: &mut Out, x0: f32, x1: f32, y: f32| {
        out.rect(R::new(r.x + px(x0), y, px(x1 - x0 + 1.0), px(1.0)), th.splitter)
    };
    let top = r.y;
    // the rail, from the header's foot down
    let rail_top = top + px(30.0);
    let rail_h = (r.bottom() - rail_top).max(0.0);
    out.rect(R::new(r.x, rail_top, px(1.0), rail_h), th.splitter);
    out.rect(R::new(r.x + px(1.0), rail_top, px(2.0), rail_h), th.bar);
    out.rect(R::new(r.x + px(3.0), rail_top, px(1.0), rail_h), th.splitter);
    // the tabs' places first, to size the well
    let mut tabs = Vec::new();
    let mut y = top + px(40.0);
    for (b, booth) in dock.booths.iter().enumerate() {
        if booth.paged() {
            continue;
        }
        if b > 0 {
            y += px(1.0 + 8.0);
        }
        let n = booth.tabs.len();
        let heights = strip_tab_heights(n, booth.front);
        // two tabs behind the front one side by side have no line between them
        let behind = |i: usize| i < n && i != booth.front;
        for (i, (p, h)) in booth.tabs.iter().zip(heights).enumerate() {
            let front = !dock.collapsed && dock.booth_shown(b) && booth.front == i;
            let joined_above = i > 0 && behind(i) && behind(i - 1);
            let joined_below = behind(i) && behind(i + 1);
            tabs.push((b, i, *p, front, joined_above, joined_below, y, h));
            y += px(h + if joined_below { 0.0 } else { 1.0 });
        }
    }
    let well_bottom = y + px(5.0);
    // the well: a line and a light pixel round it (the rail's line its left side)
    line(out, 3.0, 62.0, top + px(32.0));
    out.rect(R::new(r.x + px(4.0), top + px(33.0), px(58.0), px(1.0)), th.bar);
    out.rect(R::new(r.x + px(4.0), top + px(34.0), px(57.0), (well_bottom - top - px(34.0)).max(0.0)), th.strip_well);
    out.rect(R::new(r.x + px(61.0), top + px(34.0), px(1.0), (well_bottom - top - px(34.0)).max(0.0)), th.bar);
    out.rect(R::new(r.x + px(62.0), top + px(33.0), px(1.0), (well_bottom - top - px(33.0)).max(0.0)), th.splitter);
    out.rect(R::new(r.x + px(4.0), well_bottom, px(58.0), px(1.0)), th.bar);
    line(out, 3.0, 62.0, well_bottom + px(1.0));
    for &(b, i, p, front, joined_above, joined_below, ty, h) in &tabs {
        // a tab: a line above (none between two behind the front one) and below, its right side a
        // line; the front one joins the rail and its right line is two pixels, two pixels in
        let fill =
            if front { R::new(r.x + px(1.0), ty, px(52.0), px(h)) } else { R::new(r.x + px(4.0), ty, px(51.0), px(h)) };
        let right = if front { 54.0 } else { 55.0 };
        if !joined_above {
            line(out, 3.0, right, ty - px(1.0));
        }
        if !joined_below {
            line(out, 3.0, right, ty + px(h));
        }
        out.rect(fill, th.bar);
        if front {
            out.rect(R::new(r.x + px(53.0), ty, px(2.0), px(h)), th.splitter);
        } else {
            out.rect(R::new(r.x + px(55.0), ty, px(1.0), px(h)), th.splitter);
        }
        let hit = Hit::Tab { side, col: k, booth: b as u8, tab: i as u8 };
        let lit = front || ui.hover == Some(hit);
        let face = R::new(r.x + px(4.0), ty, px(51.0), px(h));
        out.icon(face, palettes::tab_icon(p), layout::ICON, if lit { th.icon } else { th.icon_dim });
        out.hit(R::new(r.x + px(1.0), ty - px(1.0), px(55.0), px(h + 2.0)), hit);
    }
    // the page's palettes without a button of their own (measured: Quick Access gets one while it is
    // open), then the material palettes' four
    let mut y = well_bottom + px(2.0 + 4.0 + 1.0);
    for (icon, p, action) in page_buttons(&ui.work, dock) {
        line(out, 3.0, 62.0, y - px(1.0));
        let face = R::new(r.x + px(4.0), y, px(58.0), px(55.0));
        let shows = ui.work.shows(p);
        let hit = Hit::Act(action);
        if shows {
            // measured: a tab joined to the rail, 41 px in a well between two lines, as a group's front one
            out.rect(face, th.bar);
            out.rect(R::new(face.x, y + px(1.0), px(57.0), px(53.0)), th.strip_well);
            line(out, 3.0, 55.0, y + px(6.0));
            out.rect(R::new(r.x + px(1.0), y + px(7.0), px(54.0), px(41.0)), th.bar);
            out.rect(R::new(r.x + px(55.0), y + px(7.0), px(1.0), px(41.0)), th.splitter);
            line(out, 3.0, 55.0, y + px(48.0));
        } else {
            out.rect(face, th.bar);
        }
        out.rect(R::new(r.x + px(62.0), y, px(1.0), px(55.0)), th.splitter);
        line(out, 3.0, 62.0, y + px(55.0));
        let lit = shows || ui.hover == Some(hit);
        out.icon(face, icon, layout::ICON, if lit { th.icon } else { th.icon_dim });
        out.hit(face, hit);
        y += px(55.0 + 6.0);
    }
}

/// The buttons a right strip has under its groups: one for each palette open on the dock's page that has
/// none of its own there, then the material palettes' (four as shipped).
fn page_buttons(w: &layout::Workspace, dock: &Column) -> Vec<(Icon, layout::Palette, Action)> {
    let own = |p: &layout::Palette| matches!(p, layout::Palette::Material(k) if w.strip_material(*k));
    let open = dock.booths.iter().filter(|b| b.paged()).flat_map(|b| b.tabs.iter().copied());
    open.filter(|p| !own(p))
        .map(|p| (palettes::tab_icon(p), p, Action::TogglePalette(p)))
        .chain(strip_materials(w).map(|(k, icon)| (icon, layout::Palette::Material(k), Action::ShowMaterial(k))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_follow_one_another_edge_to_edge() {
        let b = title_boxes(R::new(0.0, 0.0, 1000.0, 24.0), true);
        assert_eq!(b.len(), 10);
        // measured at 150 %: the first box from 5 px, the last to 795 px
        assert!((b[0].x * 1.5 - 5.0).abs() < 1e-3 && (b[9].right() * 1.5 - 795.0).abs() < 1e-3);
        for k in 1..10 {
            assert!((b[k].x - b[k - 1].right()).abs() < 1e-3);
        }
        assert!(
            zoom_position(crate::editor::MIN_ZOOM_STEP) == 0.0 && zoom_position(crate::editor::MAX_ZOOM_STEP) == 1.0
        );
    }

    #[test]
    fn titles_stand_where_measured() {
        // where each title's words start at 150 % (px), measured: within 4 px
        let measured = [23.0, 81.0, 142.0, 235.0, 352.0, 426.0, 503.0, 575.0, 644.0, 744.0];
        let b = title_boxes(R::new(0.0, 0.0, 1707.0, 24.0), true);
        for ((r, title), want) in b.iter().zip(menus::TITLES).zip(measured) {
            let words = (r.x + TITLE_WORDS) * 1.5;
            assert!((words - want).abs() <= 2.0, "{title}: {words} px, measured {want}");
        }
    }
}
