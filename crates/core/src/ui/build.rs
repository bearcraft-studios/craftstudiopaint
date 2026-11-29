//! Lays a frame out: the menu bar, the command bar, the docks' columns with their headers, booths
//! and tabs (each palette's inside is `palettes.rs`), the canvas window's bars, then whatever is
//! open over them (a menu, a list, a dialog).

use craftstudiopaint_engine::geom::Vec2;

use super::draw::{Align, Out, R};
use super::hits::{Action, Hit, SliderId};
use super::icons::Icon;
use super::layout::{self, Column, Side};
use super::menus::{self, Item};
use super::theme::Theme;
use super::{APP_MENU, SAVE_MENU, Ui, palettes};
use crate::commands::Command;
use crate::editor::Editor;
use crate::touch::Touches;

/// How wide `text` is at `size`, units.
pub fn text_width(text: &str, size: f32) -> f32 {
    craftstudiopaint_engine::text::advance(text, size)
}

/// A menu's padding either side of its title on the menu bar, and where the first one starts.
const TITLE_PAD: f32 = 11.0;
const TITLE_START: f32 = 4.0;
/// A menu's lines: their height, a separator's, where the label and keys sit.
const ITEM: f32 = 22.0;
const SEPARATOR: f32 = 5.0;
const LABEL_X: f32 = 39.0;
const KEYS_RIGHT: f32 = 40.0;
const MENU_PAD: f32 = 2.0;

/// The frame.
pub fn build(ui: &mut Ui, e: &Editor, t: &Touches) -> Out {
    let th = ui.theme.colours();
    let mut out = Out::default();
    let f = layout::frame(&ui.work, ui.area);
    // the window under everything: the canvas shows through the canvas window
    let a = ui.area;
    out.rect(R::new(a.x, a.y, a.w, f.canvas.y - a.y), th.bar);
    menu_bar(&mut out, ui, f.menu_bar, th);
    command_bar(&mut out, ui, e, t, f.command_bar, th);
    out.rect(R::new(f.command_bar.x, f.command_bar.bottom(), f.command_bar.w, layout::COMMAND_LINE), th.splitter);
    canvas_bars(&mut out, ui, e, &f, th);
    canvas_overlay(&mut out, ui, e, f.canvas, th);
    for (side, list) in [(Side::Left, &f.left), (Side::Right, &f.right)] {
        for (i, (rect, split)) in list.iter().enumerate() {
            let cols = if side == Side::Left { &ui.work.left } else { &ui.work.right };
            let Some(col) = cols.get(i).cloned() else { continue };
            column(&mut out, ui, e, t, side, i as u8, &col, *rect, th);
            out.rect(*split, th.splitter);
            if !col.collapsed {
                // the splitter, a little wider to take the pointer
                out.hit(
                    R::new(split.x - 2.0, split.y, split.w + 4.0, split.h),
                    Hit::ColumnSplit { side, col: i as u8 },
                );
            }
        }
    }
    // over everything: the dialog, then the open menu or list over it (a press elsewhere closes it)
    if let Some(d) = ui.dialog.clone() {
        let field = ui.field.as_ref().map(|f| f.0);
        d.draw(&mut out, ui.area, th, field);
    }
    if ui.menu.is_some() || ui.popup.is_some() {
        out.hit(ui.area, Hit::Backdrop);
        if ui.menu.is_some_and(|m| m.menu < SAVE_MENU) {
            titles_hits(&mut out, f.menu_bar);
        }
    }
    if let Some(m) = ui.menu {
        let items = menu_items(ui, e, m.menu);
        let panel = menu_panel(&mut out, ui, &items, m.anchor.x, m.anchor.bottom(), None, th);
        if let Some(s) = m.sub
            && let Some(item) = items.get(s as usize)
            && !item.sub.is_empty()
        {
            let y = item_top(&items, s as usize) + panel.y;
            menu_panel(&mut out, ui, &item.sub, panel.right() - 2.0, y - MENU_PAD, Some(s), th);
        }
    }
    if let Some(p) = ui.popup.clone() {
        popup(&mut out, ui, &p, th);
    }
    out
}

/// The lines of menu `m` (a menu bar menu, the save button's list, the menu button's list).
pub fn menu_items(ui: &Ui, e: &Editor, m: u8) -> Vec<Item> {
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
        APP_MENU => menus::TITLES
            .iter()
            .enumerate()
            .map(|(i, title)| {
                let sub = menus::items(i, e, ui.work.kind, ui.desktop);
                Item {
                    label: (*title).to_owned(),
                    keys: "",
                    action: None,
                    enabled: sub.iter().any(|s| s.enabled),
                    checked: false,
                    sub,
                    separator: false,
                }
            })
            .collect(),
        i => menus::items(i as usize, e, ui.work.kind, ui.desktop),
    }
}

/// The menu bar's titles' boxes.
fn title_boxes(bar: R) -> Vec<R> {
    let mut x = bar.x + TITLE_START;
    menus::TITLES
        .iter()
        .map(|t| {
            let w = text_width(t, layout::TEXT) + 2.0 * TITLE_PAD;
            let r = R::new(x, bar.y, w, bar.h);
            x += w;
            r
        })
        .collect()
}

fn titles_hits(out: &mut Out, bar: R) {
    for (i, r) in title_boxes(bar).into_iter().enumerate() {
        out.hit(r, Hit::MenuTitle(i as u8));
    }
}

fn menu_bar(out: &mut Out, ui: &Ui, bar: R, th: &Theme) {
    out.rect(bar, th.bar);
    out.hit(bar, Hit::Block);
    for (i, (r, title)) in title_boxes(bar).into_iter().zip(menus::TITLES).enumerate() {
        let open = ui.menu.is_some_and(|m| m.menu == i as u8);
        if open || ui.hover == Some(Hit::MenuTitle(i as u8)) {
            out.rect(R::new(r.x + 1.0, r.y + 2.0, r.w - 2.0, r.h - 3.0), if open { th.chosen } else { th.hover });
        }
        out.text(r, title, layout::TEXT, th.text, Align::Centre);
        out.hit(r, Hit::MenuTitle(i as u8));
    }
}

/// Where line `i` of a menu starts below its panel's top.
fn item_top(items: &[Item], i: usize) -> f32 {
    MENU_PAD + items.iter().take(i).map(|it| if it.separator { SEPARATOR } else { ITEM }).sum::<f32>()
}

/// A menu's panel hanging from (x, y), kept inside the window; `parent` is the line of the menu
/// it opens from (a submenu). Returns its rectangle.
fn menu_panel(out: &mut Out, ui: &Ui, items: &[Item], x: f32, y: f32, parent: Option<u8>, th: &Theme) -> R {
    let width = items
        .iter()
        .map(|it| {
            let keys = if it.keys.is_empty() { 0.0 } else { text_width(it.keys, layout::TEXT) + 24.0 };
            LABEL_X + text_width(&it.label, layout::TEXT) + keys + KEYS_RIGHT
        })
        .fold(180.0f32, f32::max);
    let height = item_top(items, items.len()) + MENU_PAD;
    let a = ui.area;
    let x = x.min(a.right() - width).max(a.x);
    let y = y.min(a.bottom() - height).max(a.y);
    let panel = R::new(x, y, width, height);
    out.rect_a(R::new(x + 3.0, y + 3.0, width, height), 0x4000_0000, 0.0);
    out.rect(panel, th.bar);
    out.outline(panel, th.menu_rim, 1.0, 0.0);
    out.hit(panel, Hit::Block);
    let open_sub = ui.menu.and_then(|m| m.sub);
    for (i, it) in items.iter().enumerate() {
        let top = y + item_top(items, i);
        if it.separator {
            out.hline(x + LABEL_X - 5.0, panel.right() - 3.0, top + SEPARATOR / 2.0 - 0.5, th.separator);
            continue;
        }
        let r = R::new(x + 1.0, top, width - 2.0, ITEM);
        let hit = match parent {
            Some(p) => Hit::MenuItem(p, Some(i as u8)),
            None => Hit::MenuItem(i as u8, None),
        };
        let lit = (ui.hover == Some(hit) || (parent.is_none() && open_sub == Some(i as u8))) && it.enabled;
        if lit {
            out.rect(r, th.chosen);
        }
        let colour = if it.enabled { th.text } else { th.text_disabled };
        if it.checked {
            out.icon(R::new(x + 12.0, top, 18.0, ITEM), Icon::Check, 13.0, colour);
        }
        out.text(R::new(x + LABEL_X, top, width - LABEL_X, ITEM), it.label.clone(), layout::TEXT, colour, Align::Left);
        if !it.keys.is_empty() {
            out.text(R::new(x, top, width - KEYS_RIGHT, ITEM), it.keys, layout::TEXT, colour, Align::Right);
        }
        if !it.sub.is_empty() {
            out.icon(R::new(panel.right() - 20.0, top, 14.0, ITEM), Icon::ChevronRight, 12.0, colour);
        }
        out.hit(r, hit);
    }
    panel
}

/// An open dropdown's list under its field (above it when there's no room below).
fn popup(out: &mut Out, ui: &Ui, p: &super::Popup, th: &Theme) {
    let width = p.items.iter().map(|s| text_width(s, layout::TEXT) + 30.0).fold(p.anchor.w, f32::max);
    let height = p.items.len() as f32 * ITEM + 2.0 * MENU_PAD;
    let a = ui.area;
    let below = p.anchor.bottom() + height <= a.bottom();
    let y = if below { p.anchor.bottom() } else { (p.anchor.y - height).max(a.y) };
    let x = p.anchor.x.min(a.right() - width).max(a.x);
    let panel = R::new(x, y, width, height);
    out.rect_a(R::new(x + 3.0, y + 3.0, width, height), 0x4000_0000, 0.0);
    out.rect(panel, th.bar);
    out.outline(panel, th.menu_rim, 1.0, 0.0);
    out.hit(panel, Hit::Block);
    for (i, label) in p.items.iter().enumerate() {
        let r = R::new(x + 1.0, y + MENU_PAD + i as f32 * ITEM, width - 2.0, ITEM);
        let hit = Hit::PopupItem(i as u16);
        if p.selected == Some(i) || ui.hover == Some(hit) {
            out.rect(r, th.chosen_row);
        }
        out.text(R::new(r.x + 8.0, r.y, r.w - 12.0, r.h), label.clone(), layout::TEXT, th.text, Align::Left);
        out.hit(r, hit);
    }
}

/// One button of the command bar.
#[derive(Clone, Copy)]
struct CommandButton {
    icon: Icon,
    action: Action,
    /// A narrow button opening a list (the save button's).
    list: Option<u8>,
}

const fn button(icon: Icon, action: Action) -> CommandButton {
    CommandButton { icon, action, list: None }
}

/// The command bar's groups, left to right (what the app has of the measured bar).
const COMMANDS: [&[CommandButton]; 5] = [
    &[
        CommandButton { icon: Icon::Menu, action: Action::Nothing, list: Some(APP_MENU) },
        button(Icon::Touch, Action::TouchGestures),
    ],
    &[
        button(Icon::New, Action::New),
        button(Icon::Open, Action::Open),
        button(Icon::Save, Action::Save),
        CommandButton { icon: Icon::ChevronDown, action: Action::Nothing, list: Some(SAVE_MENU) },
    ],
    &[button(Icon::Undo, Action::Cmd(Command::Undo)), button(Icon::Redo, Action::Cmd(Command::Redo))],
    &[button(Icon::Clear, Action::Clear), button(Icon::ToolFill, Action::Fill)],
    &[button(Icon::FlipHorizontal, Action::Cmd(Command::FlipHorizontal))],
];

fn command_bar(out: &mut Out, ui: &Ui, e: &Editor, t: &Touches, bar: R, th: &Theme) {
    let m = ui.work.metrics();
    out.rect(bar, th.bar);
    out.hit(bar, Hit::Block);
    out.clip(bar);
    let paintable = e.document().layer(e.layer()).is_some_and(|l| l.paintable());
    let mut x = bar.x;
    for (g, group) in COMMANDS.iter().enumerate() {
        if g > 0 {
            out.vline(x + m.command_gap / 2.0 - 0.5, bar.y + 1.0, bar.bottom(), th.separator);
            x += m.command_gap;
        }
        for b in group.iter() {
            let w = if b.list.is_some() && b.icon == Icon::ChevronDown { m.command_drop } else { m.command_button };
            let r = R::new(x, bar.y, w, bar.h);
            let (hit, lit, enabled) = match (b.list, b.action) {
                (Some(m), _) => (Hit::MenuTitle(m), ui.menu.is_some_and(|o| o.menu == m), true),
                (None, a) => {
                    let lit = match a {
                        Action::TouchGestures => t.settings.finger_drawing,
                        Action::Cmd(Command::FlipHorizontal) => e.flipped(),
                        _ => false,
                    };
                    let enabled = match a {
                        Action::Cmd(Command::Undo) => e.can_undo(),
                        Action::Cmd(Command::Redo) => e.can_redo(),
                        Action::Clear | Action::Fill => paintable,
                        _ => true,
                    };
                    (Hit::Act(a), lit, enabled)
                }
            };
            if lit {
                out.rect(r, th.chosen);
            } else if enabled && ui.hover == Some(hit) {
                out.rect(r, th.hover);
            }
            let size = if w < m.command_button { layout::SMALL_ICON } else { layout::ICON.min(m.command_bar - 6.0) };
            out.icon(r, b.icon, size, if enabled { th.icon } else { th.icon_disabled });
            if enabled {
                out.hit(r, hit);
            }
            x += w;
        }
    }
    out.unclip();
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
            out.text(R::new(r.x + 3.0, r.y, r.w - 4.0, r.h), text, layout::TEXT - 1.0, th.text, Align::Left);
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
    field(out, R::new(row.x + 2.0, row.y, 40.0, row.h), format!("{:.1}", e.zoom() * 100.0), super::hits::FieldId::Zoom);
    wedge(out, R::new(row.x + 44.0, row.y, 30.0, row.h), zoom_position(e.zoom()), SliderId::Zoom);
    field(
        out,
        R::new(row.x + 78.0, row.y, 32.0, row.h),
        format!("{:.1}", e.rotation_degrees()),
        super::hits::FieldId::Angle,
    );
    wedge(out, R::new(row.x + 112.0, row.y, 30.0, row.h), (e.rotation_degrees() + 180.0) / 360.0, SliderId::Angle);
    // the scroll bars: where the window sits along all the view can scroll over
    let (cw, ch) = e.canvas_size();
    let track = R::new(row.x + 150.0, b.y, (f.vscroll.x - row.x - 150.0).max(0.0), b.h);
    let (h0, h1, v0, v1) = scroll_thumbs(e, f.canvas, ui.density, cw, ch);
    out.rect(track, th.scroll_track);
    let thumb = R::new(track.x + track.w * h0, track.y + 2.0, (track.w * (h1 - h0)).max(8.0), track.h - 4.0);
    out.round(thumb, th.scroll_thumb, 2.0);
    out.hit(track, Hit::Slider(SliderId::HScroll));
    let vt = f.vscroll;
    let vthumb = R::new(vt.x + 2.0, vt.y + vt.h * v0, vt.w - 4.0, (vt.h * (v1 - v0)).max(8.0));
    out.round(vthumb, th.scroll_thumb, 2.0);
    out.hit(vt, Hit::Slider(SliderId::VScroll));
}

/// The selection border's dashes and the step they march by, screen pixels (measured: 4 black,
/// 4 white, one pixel every 0.2 s).
pub const DASH: f32 = 4.0;
pub const ANTS_STEP: f64 = 0.2;
/// The most border segments drawn dashed (more: drawn plain).
const MAX_DASHED: usize = 20_000;

/// The selection launcher's buttons, left to right (measured), and what each does (none: not
/// built yet, shown greyed); the last stands after a separator.
const LAUNCHER: [(Icon, Option<Action>); 13] = [
    (Icon::Deselect, Some(Action::Deselect)),
    (Icon::Crop, None),
    (Icon::Invert, Some(Action::InvertSelection)),
    (Icon::Expand, Some(Action::ExpandSelection)),
    (Icon::Shrink, Some(Action::ShrinkSelection)),
    (Icon::Clear, Some(Action::Clear)),
    (Icon::DeleteOutside, Some(Action::ClearOutside)),
    (Icon::CutPaste, Some(Action::CutPaste)),
    (Icon::CopyPaste, Some(Action::CopyPaste)),
    (Icon::ScaleRotate, None),
    (Icon::ToolFill, Some(Action::Fill)),
    (Icon::Tone, Some(Action::ToneFromSelection)),
    (Icon::LauncherSettings, None),
];

/// The launcher's size and button pitch, and how far under the selection it sits (measured:
/// 560 × 41 px, 42 px a button, 25 px under it, at 150 %).
pub const LAUNCHER_W: f32 = 560.0 / 1.5;
pub const LAUNCHER_H: f32 = 41.0 / 1.5;
const LAUNCHER_PITCH: f32 = 28.0;
const LAUNCHER_GAP: f32 = 25.0 / 1.5;

/// What shows over the canvas: the selection's border marching, the shape, polyline or gradient
/// being drawn, the selection launcher under the selection, the text being typed.
fn canvas_overlay(out: &mut Out, ui: &Ui, e: &Editor, canvas: R, th: &Theme) {
    let d = ui.density.max(1e-3);
    let m = e.to_screen();
    let at = |p: Vec2| {
        let s = m.apply(p);
        (s.x / d, s.y / d)
    };
    let job = e.job_overlay();
    out.clip(canvas);
    if let Some(sel) = e.selection() {
        let phase = (ui.ants % 8) as f32;
        let dashed = sel.outline.len() <= MAX_DASHED;
        for seg in sel.outline.iter() {
            let a = at(Vec2::new(seg[0], seg[1]));
            let b = at(Vec2::new(seg[2], seg[3]));
            dashes(out, a, b, d, phase, dashed);
        }
    }
    if let Some(o) = &job {
        let pts: Vec<(f32, f32)> = o.points.iter().map(|p| at(*p)).collect();
        let n = pts.len();
        for i in 0..n {
            if i + 1 == n && !o.closed {
                break;
            }
            let (Some(a), Some(b)) = (pts.get(i), pts.get((i + 1) % n)) else { continue };
            dashes(out, *a, *b, d, 0.0, true);
        }
    }
    out.unclip();
    // the launcher, centred under the selection, kept in the canvas window
    if let Some(sel) = e.selection()
        && job.is_none()
        && e.editing_text().is_none()
    {
        let b = sel.bounds;
        let corners =
            [(b.x0, b.y0), (b.x1, b.y0), (b.x0, b.y1), (b.x1, b.y1)].map(|(x, y)| at(Vec2::new(x as f32, y as f32)));
        let (x0, x1) = corners.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, c), p| (a.min(p.0), c.max(p.0)));
        let bottom = corners.iter().fold(f32::NEG_INFINITY, |a, p| a.max(p.1));
        let w = LAUNCHER_W.min(canvas.w);
        let x = ((x0 + x1) / 2.0 - w / 2.0).clamp(canvas.x, (canvas.right() - w).max(canvas.x));
        let y = (bottom + LAUNCHER_GAP).clamp(canvas.y, (canvas.bottom() - LAUNCHER_H - 12.0).max(canvas.y));
        if x.is_finite() && y.is_finite() {
            launcher(out, ui, e, R::new(x, y, w, LAUNCHER_H), th);
        }
    }
    // the text being typed: its box takes the typing, a small bar under it keeps or drops it
    if let Some((_, corner, height, text)) = e.editing_text() {
        let (x, y) = at(corner);
        let zoom = e.zoom();
        let h = (height * zoom / d).max(6.0);
        let w = (text_width(&text, h) + h).max(h * 2.0);
        let field = R::new(x - 4.0, y - 2.0, w + 8.0, h * 1.25 + 4.0);
        out.outline(R::new(x - 1.0, y - 1.0, w + 2.0, h * 1.25 + 2.0), 0x2E9BF0, 1.0, 0.0);
        out.hit(field, Hit::Field(super::hits::FieldId::CanvasText));
        let bar = R::new(x, field.bottom() + 24.0, 92.0, 29.0);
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

/// The selection launcher in `r`.
fn launcher(out: &mut Out, ui: &Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.launcher_rim);
    out.rect(r.inset(1.0 / 1.5), th.launcher);
    out.hit(r, Hit::Block);
    let paintable = e.document().layer(e.layer()).is_some_and(|l| l.paintable());
    let mut x = r.x + 2.0;
    for (i, (icon, action)) in LAUNCHER.iter().enumerate() {
        if i + 1 == LAUNCHER.len() {
            out.vline(x + 3.0, r.y + 4.0, r.bottom() - 4.0, th.hover);
            x += 6.0;
        }
        let b = R::new(x, r.y, LAUNCHER_PITCH, r.h);
        x += LAUNCHER_PITCH;
        let enabled = match action {
            Some(Action::Clear | Action::ClearOutside | Action::CutPaste | Action::Fill) => paintable,
            Some(_) => true,
            None => false,
        };
        let hit = action.map(Hit::Act);
        if enabled && hit.is_some() && ui.hover == hit {
            out.rect(b.inset(1.0), th.hover);
        }
        // greyed (not built, or nothing to work on): dimmer than the rest, still seen on the bar
        out.icon(b, *icon, 18.0, if enabled { th.icon } else { th.text_disabled });
        if enabled && let Some(h) = hit {
            out.hit(b, h);
        }
    }
    // the grip under it
    let grip = R::new(r.x + r.w / 2.0 - 70.0 / 3.0, r.bottom() + 16.0 / 1.5, 140.0 / 3.0, 8.0 / 1.5);
    out.round(grip, th.launcher_grip, grip.h / 2.0);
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
    out.hit(r, Hit::Block);
    let (head, _) = r.split_top(layout::HEADER);
    out.rect(R::new(r.x, head.bottom(), r.w, layout::HEADER_LINE), th.splitter);
    let collapse = Hit::Collapse { side, col: c };
    // a strip kept while open sits at the column's outer edge, the column beside it
    let r = if col.pinned_strip && !col.collapsed {
        let (strip_r, rest) = if side == Side::Right {
            r.split_right(ui.work.metrics().strip)
        } else {
            r.split_left(ui.work.metrics().strip)
        };
        strip(out, ui, side, c, col, strip_r, th);
        out.rect(
            R::new(if side == Side::Right { strip_r.x - 1.0 } else { strip_r.right() }, r.y, 1.0, r.h),
            th.splitter,
        );
        rest
    } else {
        r
    };
    let (head, _) = r.split_top(layout::HEADER);
    if col.collapsed {
        // expand: towards the canvas
        let icon = if side == Side::Left { Icon::ChevronsRight } else { Icon::ChevronsLeft };
        let b = R::new(head.x, head.y, head.w.min(24.0), head.h);
        let b = if side == Side::Right { R::new(head.right() - b.w, b.y, b.w, b.h) } else { b };
        out.icon(b, icon, 12.0, th.icon);
        out.hit(b, collapse);
        if col.strip {
            strip(out, ui, side, c, col, r, th);
        }
        return;
    }
    let (icon, b) = if side == Side::Left {
        (Icon::ChevronsLeft, R::new(head.x, head.y, 18.0, head.h))
    } else {
        (Icon::ChevronsRight, R::new(head.right() - 18.0, head.y, 18.0, head.h))
    };
    out.icon(b, icon, 12.0, th.icon);
    out.hit(b, collapse);
    let grip = if side == Side::Left {
        R::new(head.right() - 14.0, head.y, 12.0, head.h)
    } else {
        R::new(head.x + 2.0, head.y, 12.0, head.h)
    };
    out.icon(grip, Icon::Grip, 12.0, th.separator);
    let m = ui.work.metrics();
    for (i, (booth_r, split)) in layout::booths(col, r, &m).into_iter().enumerate() {
        let Some(booth) = col.booths.get(i) else { continue };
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
}

/// A booth's tab row; returns the room left for its palette.
#[allow(clippy::too_many_arguments)]
fn tab_row(out: &mut Out, ui: &Ui, side: Side, c: u8, b: u8, booth: &layout::Booth, r: R, th: &Theme) -> R {
    let (row, content) = r.split_top(ui.work.metrics().tab_row);
    out.rect(row, th.header);
    out.rect(R::new(row.x, row.bottom() - layout::TAB_BAND, row.w, layout::TAB_BAND), th.bar);
    let menu = R::new(row.x + 1.0, row.y + 6.0, 16.0, layout::TAB_HEIGHT - layout::TAB_BAND);
    out.icon(menu, Icon::Menu, 11.0, th.icon);
    let mut x = row.x + 18.0;
    out.clip(row);
    for (i, p) in booth.tabs.iter().enumerate() {
        let front = i == booth.front;
        let label_w = text_width(p.name(), layout::TEXT);
        let full = 4.0 + 16.0 + 4.0 + label_w + 8.0;
        let w = if front && x + full <= row.right() { full } else { 28.0 };
        let tab = R::new(x, row.bottom() - layout::TAB_HEIGHT, w, layout::TAB_HEIGHT);
        out.rect(tab, th.bar);
        let colour = if front { th.text } else { th.text_disabled };
        out.icon(
            R::new(tab.x + 4.0, tab.y, 16.0, tab.h - layout::TAB_BAND + 2.0),
            palettes::tab_icon(*p),
            14.0,
            colour,
        );
        if w > 28.0 {
            out.text(
                R::new(tab.x + 24.0, tab.y, label_w + 4.0, tab.h - layout::TAB_BAND + 2.0),
                p.name(),
                layout::TEXT,
                colour,
                Align::Left,
            );
        }
        out.hit(tab, Hit::Tab { side, col: c, booth: b, tab: i as u8 });
        x += w + 2.0;
    }
    out.unclip();
    content
}

/// A collapsed column's icon strip: a button a palette, grouped by booth.
fn strip(out: &mut Out, ui: &Ui, side: Side, c: u8, col: &Column, r: R, th: &Theme) {
    let step = ui.work.metrics().strip_button;
    let mut y = r.y + layout::HEADER + layout::HEADER_LINE + 2.0;
    for (b, booth) in col.booths.iter().enumerate() {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_follow_one_another_with_their_padding() {
        let b = title_boxes(R::new(0.0, 0.0, 1000.0, 24.0));
        assert_eq!(b.len(), 10);
        assert_eq!(b[0].x, TITLE_START);
        assert!((b[1].x - b[0].right()).abs() < 1e-3);
        assert!(b[0].w > 2.0 * TITLE_PAD + 10.0 && b[0].w < 2.0 * TITLE_PAD + 30.0, "{:?}", b[0]);
        assert!(
            zoom_position(crate::editor::MIN_ZOOM_STEP) == 0.0 && zoom_position(crate::editor::MAX_ZOOM_STEP) == 1.0
        );
    }
}
