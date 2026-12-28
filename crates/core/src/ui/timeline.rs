//! The Timeline palette, laid out as measured at 150 % on the desktop (the numbers below are its
//! pixels there over 1.5): under the canvas window across its column, a tab row, a row of buttons
//! with the frame readout at its right, the timeline list beside the frame ruler, then a track per
//! animation folder (and the paper's) with the layers' names, eyes and cel thumbnails at the left
//! and their frames at the right.

use craftstudiopaint_engine::animation::{KeyRow, LayerKeys, RowKey, Timeline};
use craftstudiopaint_engine::document::{Layer, LayerId};

use super::Ui;
use super::animation::AnimAction;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, Hit, ScrollId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::editor::Editor;

/// The booth's height with the line over it (measured: 301 px).
pub const BOOTH_HEIGHT: f32 = 301.0 / 1.5;
/// Its rows from its top (measured): the 2 px line, the tab row (31 px), the buttons (44 px), a
/// line, the ruler (43 px), a line.
const TOP_LINE: f32 = 2.0 / 1.5;
const TAB_ROW: f32 = 31.0 / 1.5;
const TOOL_ROW: f32 = 44.0 / 1.5;
const RULER_ROW: f32 = 43.0 / 1.5;
const LINE: f32 = 1.0 / 1.5;
/// Its columns from its left (measured): a 2 px line, a 30 px strip, a line, the tracks' heads
/// (209 px), a line, then a margin (6 px) and the start marker's slot (15 px) before frame 1 (from 708
/// px with the frames from 687).
const LEFT_LINE: f32 = 2.0 / 1.5;
const STRIP: f32 = 30.0 / 1.5;
const HEAD: f32 = 209.0 / 1.5;
const MARGIN: f32 = 6.0 / 1.5;
/// A frame's width at the first zoom (measured: 15 px), and the zoom steps (GUESS: the buttons
/// halve or double it in steps, from a third to four times).
pub const FRAME_W: f32 = 15.0 / 1.5;
pub const ZOOMS: [f32; 7] = [0.33, 0.5, 0.75, 1.0, 1.5, 2.0, 4.0];
pub const FIRST_ZOOM: usize = 3;
/// An animation folder's track and another track (measured: 129 px; the paper's GUESS at the
/// tablet's ratio of 185 to 244).
const FOLDER_TRACK: f32 = 129.0 / 1.5;
const LAYER_TRACK: f32 = 98.0 / 1.5;
/// A track's name row and its cel thumbnails (measured: 64 x 50 px, 40 px under the track's top).
const NAME_ROW: f32 = 40.0 / 1.5;
const THUMB_W: f32 = 64.0 / 1.5;
const THUMB_H: f32 = 50.0 / 1.5;
/// The horizontal scroll bar at the foot (measured: 12 px over a 2 px line).
const HBAR: f32 = 14.0 / 1.5;

/// The colours measured in the dark theme (the light theme's: [`in_theme`]).
mod colour {
    /// The ruler's every other second, and the tracks' (measured `#61646E`, `#444548`).
    pub const RULER_LIT: u32 = 0x61646E;
    pub const TRACK_LIT: u32 = 0x444548;
    /// The lines between frames, the division lines (every `division` frames), in plain and lit
    /// seconds.
    pub const FRAME_LINE: u32 = 0x3D3D3D;
    pub const DIVISION_LINE: u32 = 0x373737;
    pub const FRAME_LINE_LIT: u32 = 0x424245;
    pub const DIVISION_LINE_LIT: u32 = 0x353536;
    /// The frame shown: its column in the ruler and down the tracks, and its marker.
    pub const CURRENT_RULER: u32 = 0xA64040;
    pub const CURRENT_TRACK: u32 = 0x6B3838;
    pub const CURRENT_MARK: u32 = 0xE37D7D;
    /// The playback range's markers (blue squares, a line down the tracks).
    pub const RANGE: u32 = 0x2B77AE;
    /// The lines between tracks, and the chosen track's name row.
    pub const TRACK_RIM: u32 = 0x979797;
    /// A keyed layer's keys (measured).
    pub const KEY: u32 = 0xB0B0B0;
    /// The dark line under each track (measured: #313131).
    pub const TRACK_LINE: u32 = 0x313131;
    pub const CHOSEN_TRACK: u32 = 0x5A5F6A;
    /// The ruler's words and the timeline list's box.
    pub const RULER_TEXT: u32 = 0xDADADA;
    pub const LIST_BOX: u32 = 0x676767;
    pub const LIST_RIM: u32 = 0x8A8A8A;
    /// Outside the playback range a lit second is lit half as much (measured on the ruler: #57595E
    /// against #61646E over #4E4E4E; on a track about half too).
    pub const RULER_LIT_OUT: u32 = 0x57595E;
    pub const TRACK_LIT_OUT: u32 = 0x424244;
}

/// The light theme's colours in those' places (not measured, GUESS: as far from its bars and lists as
/// the dark ones are from theirs).
const LIGHT: [(u32, u32); 19] = [
    (colour::RULER_LIT, 0xDAE2EC),
    (colour::TRACK_LIT, 0xDADDE3),
    (colour::FRAME_LINE, 0xDADADA),
    (colour::DIVISION_LINE, 0xC2C2C2),
    (colour::FRAME_LINE_LIT, 0xCFD2D8),
    (colour::DIVISION_LINE_LIT, 0xB9BCC2),
    (colour::CURRENT_RULER, 0xE79A9A),
    (colour::CURRENT_TRACK, 0xF0C6C6),
    (colour::CURRENT_MARK, 0xC84B4B),
    (colour::RANGE, 0x2B77AE),
    (colour::TRACK_RIM, 0xAEAEAE),
    (colour::KEY, 0x6B6B6B),
    (colour::TRACK_LINE, 0xB8B8B8),
    (colour::CHOSEN_TRACK, 0xCCD8E3),
    (colour::RULER_TEXT, 0x333333),
    (colour::LIST_BOX, 0xFFFFFF),
    (colour::LIST_RIM, 0x8A8A8A),
    (colour::RULER_LIT_OUT, 0xE5E9EE),
    (colour::TRACK_LIT_OUT, 0xE0E2E5),
];

/// `dark`, one of [`colour`]'s, as `th` shows it.
fn in_theme(th: &Theme, dark: u32) -> u32 {
    let light = LIGHT.iter().find(|(d, _)| *d == dark).map_or(dark, |(_, l)| *l);
    th.pick(dark, light)
}

/// A key's diamond (the official help's pictures at 100 %: 11 px across, its middle 17.5 px under its
/// track's top; the one chosen framed two pixels round in #FF5252), as the size its picture is
/// drawn at.
pub const KEY_MARK: f32 = 11.0 * (24.0 / 20.0) / super::draw::GLYPH_SCALE;
const KEY_DOWN: f32 = 17.5;
const KEY_CHOSEN: u32 = 0xFF5252;
/// How far from a key's middle a press still takes it.
const KEY_REACH: f32 = 6.0;

/// The palette's state: its zoom step and the key pressed on a track (the layer it is of, its frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimelineView {
    pub zoom: usize,
    pub key: Option<(LayerId, u32)>,
}

impl Default for TimelineView {
    fn default() -> Self {
        TimelineView { zoom: FIRST_ZOOM, key: None }
    }
}

impl TimelineView {
    /// A frame's width now, units.
    pub fn frame_w(&self) -> f32 {
        FRAME_W * ZOOMS.get(self.zoom).copied().unwrap_or(1.0)
    }

    pub fn zoom_by(&mut self, step: i32) -> bool {
        let to = (self.zoom as i32 + step).clamp(0, ZOOMS.len() as i32 - 1) as usize;
        let moved = to != self.zoom;
        self.zoom = to;
        moved
    }
}

/// A button of the tool row: its place (its middle from the booth's left, measured), picture and
/// what it does (none: greyed, not built).
struct Button {
    x: f32,
    icon: Icon,
    action: Option<AnimAction>,
}

/// The tool row's buttons, their middles measured from the booth's left at 150 % (px over 1.5),
/// in the official help's order.
fn buttons(e: &Editor, playing: bool) -> Vec<Button> {
    let at = |px: f32| (px - 444.0) / 1.5;
    let anim = e.timeline().is_some();
    let some = |a: AnimAction, live: bool| if live { Some(a) } else { None };
    let moves = e.frame_moves();
    vec![
        Button { x: at(495.0), icon: Icon::TlGraph, action: None },
        Button { x: at(552.0), icon: Icon::TlEditTimeline, action: None },
        Button { x: at(595.0), icon: Icon::TlNewTimeline, action: Some(AnimAction::NewTimelineDialog) },
        Button { x: at(650.0), icon: Icon::TlZoomOut, action: Some(AnimAction::ZoomOut) },
        Button { x: at(694.0), icon: Icon::TlZoomIn, action: Some(AnimAction::ZoomIn) },
        Button { x: at(751.0), icon: Icon::TlStart, action: some(AnimAction::GoStart, moves[0]) },
        Button { x: at(792.0), icon: Icon::TlPrevious, action: some(AnimAction::GoPrevious, moves[2]) },
        Button {
            x: at(835.0),
            icon: if playing { Icon::TlStop } else { Icon::TlPlay },
            action: some(AnimAction::PlayStop, anim),
        },
        Button { x: at(878.0), icon: Icon::TlNext, action: some(AnimAction::GoNext, moves[3]) },
        Button { x: at(920.0), icon: Icon::TlEnd, action: some(AnimAction::GoEnd, moves[1]) },
        Button { x: at(975.0), icon: Icon::TlLoop, action: some(AnimAction::PlaySetting(2), anim) },
        Button { x: at(1033.0), icon: Icon::TlNewFolder, action: some(AnimAction::NewFolder, anim) },
        Button { x: at(1076.0), icon: Icon::TlNewCel, action: some(AnimAction::NewCel, e.can_new_cel()) },
        Button {
            x: at(1118.0),
            icon: Icon::TlAssignCel,
            action: some(AnimAction::AssignCelDialog, anim && e.chosen_anim_folder().is_some()),
        },
        Button { x: at(1160.0), icon: Icon::TlRemoveCel, action: some(AnimAction::RemoveCel, e.key_here().is_some()) },
        Button { x: at(1215.0), icon: Icon::TlOnion, action: some(AnimAction::Onion, anim) },
        Button { x: at(1272.0), icon: Icon::TlAddKey, action: some(AnimAction::AddKeyframe, e.can_add_keyframe()) },
        Button {
            x: at(1340.0),
            icon: Icon::TlDeleteKey,
            action: some(AnimAction::DeleteKeyframe, e.key_here_on_layer().is_some()),
        },
        Button { x: at(1380.0), icon: Icon::TlEnableKeys, action: some(AnimAction::ToggleKeyframes, anim) },
        Button { x: at(1423.0), icon: Icon::TlEditKeys, action: some(AnimAction::EditKeyed, e.keyframes_on()) },
    ]
}

/// The Keyframe interpolation list's arrow (measured: its middle at 1300 px, a box 24 x 36 px with an
/// arrow, boxed while the chosen layer's keyframes are on).
const INTERP_ARROW: (f32, f32) = ((1300.0 - 444.0) / 1.5, 24.0 / 1.5);

/// A key's diamond with its middle at (`x`, `y`): in its interpolation's colour, small and hollow when
/// only some of the row is keyed, framed red when chosen.
fn key_mark(out: &mut Out, x: f32, y: f32, key: RowKey, chosen: bool) {
    let at = R::new(x - 8.0, y - 8.0, 16.0, 16.0);
    if chosen {
        out.icon(at, Icon::KeyWhole, KEY_MARK * 15.0 / 11.0, KEY_CHOSEN);
    }
    let icon = if key.whole { Icon::KeyWhole } else { Icon::KeyPart };
    out.icon(at, icon, KEY_MARK, crate::panels::key_colour(key.interp));
}

/// The frame of the key of `keys` under `x` in a frames area starting at `x0` (none: no key is).
pub fn key_under(keys: &LayerKeys, x0: f32, x: f32, fw: f32, scroll: f32) -> Option<u32> {
    let off = |f: u32| (frame_x(x0, f, fw, scroll) - x).abs();
    let frames = keys.frames(KeyRow::Transform).into_iter();
    frames.filter(|f| off(*f) <= KEY_REACH).min_by(|a, b| off(*a).total_cmp(&off(*b)))
}

/// A button's square (measured: the loop button's lit square 36 px).
const BUTTON: f32 = 36.0 / 1.5;
/// The lit button's colour (measured: loop play on).
const BUTTON_LIT: u32 = 0x677187;

/// The tracks listed top first: each animation folder and each layer outside them, in the layer
/// palette's order (measured: a layer has a track before its keyframes are on), a layer folder's
/// layers under it while the palette shows them (GUESS: folded with the palette's), then the
/// paper's.
pub fn tracks(e: &Editor) -> Vec<Option<LayerId>> {
    fn go(list: &[Layer], out: &mut Vec<Option<LayerId>>) {
        for l in list.iter().rev() {
            out.push(Some(l.id));
            if l.is_folder() && !l.anim_folder && l.open {
                go(&l.children, out);
            }
        }
    }
    let mut out = Vec::new();
    go(&e.document().layers, &mut out);
    if e.document().paper.present {
        out.push(None);
    }
    out
}

fn track_height(e: &Editor, t: Option<LayerId>) -> f32 {
    match t.and_then(|id| e.document().layer(id)) {
        Some(l) if l.anim_folder => FOLDER_TRACK,
        // a layer folder's is its name row alone (the official help's picture)
        Some(l) if l.is_folder() => NAME_ROW,
        _ => LAYER_TRACK,
    }
}

/// Where the parts of the booth `r` are: the tab row, the buttons, the list and ruler, the heads and
/// the frames of the tracks, the scroll bar.
pub struct Parts {
    pub tab: R,
    pub tools: R,
    pub list: R,
    pub ruler: R,
    pub heads: R,
    pub frames: R,
    pub hbar: R,
}

/// The booth's places at the canvas window's foot.
pub fn parts(r: R) -> Parts {
    parts_in(r, true)
}

/// The booth's places (`foot`: at the canvas window's foot, with its own line and tab row over them),
/// or those of a room a booth or a floating window gives it (its tab row is the booth's).
pub fn parts_in(r: R, foot: bool) -> Parts {
    parts_with(r, foot, 1)
}

/// [`parts_in`] with the buttons in `rows` rows (the phone's: [`in_rows`]).
fn parts_with(r: R, foot: bool, rows: usize) -> Parts {
    let tool_rows = rows as f32 * TOOL_ROW;
    let (top_line, tab_row) = if foot { (TOP_LINE, TAB_ROW) } else { (0.0, 0.0) };
    let x0 = r.x + LEFT_LINE + STRIP + LINE;
    let y_tab = r.y + top_line;
    let y_tools = y_tab + tab_row;
    let y_ruler = y_tools + tool_rows + LINE;
    let y_tracks = y_ruler + RULER_ROW + LINE;
    let bottom = r.bottom() - HBAR;
    let frames_x = x0 + HEAD + LINE;
    Parts {
        tab: R::new(r.x, y_tab, r.w, tab_row),
        tools: R::new(x0, y_tools, r.right() - x0, tool_rows),
        list: R::new(x0, y_ruler, HEAD - 5.0 / 1.5, RULER_ROW),
        ruler: R::new(frames_x, y_ruler, r.right() - frames_x, RULER_ROW),
        heads: R::new(x0, y_tracks, HEAD, (bottom - y_tracks).max(0.0)),
        frames: R::new(frames_x, y_tracks, r.right() - frames_x, (bottom - y_tracks).max(0.0)),
        hbar: R::new(frames_x, bottom, r.right() - frames_x, HBAR),
    }
}

/// The tool row's middles `xs` (in order) in a room `w` units wide that is narrower than the row, a
/// phone's: in rows under one another, each from the row's left, the gaps in it as measured. Each one's
/// row and its middle (ours, not measured on a phone).
fn in_rows(xs: &[f32], w: f32) -> Vec<(usize, f32)> {
    let left = LEFT_LINE + STRIP + LINE + BUTTON / 2.0;
    let (mut row, mut from) = (0, xs.first().copied().unwrap_or(0.0));
    let mut out = Vec::with_capacity(xs.len());
    for x in xs {
        if left + x - from + BUTTON / 2.0 > w && *x > from {
            row += 1;
            from = *x;
        }
        out.push((row, left + x - from));
    }
    out
}

/// The x of frame `f`'s left edge in a frames area starting at `x0`, scrolled by `scroll`.
pub fn frame_x(x0: f32, f: u32, fw: f32, scroll: f32) -> f32 {
    x0 + MARGIN + FRAME_W + f as f32 * fw - scroll
}

/// The frame under `x` in a frames area starting at `x0` (none left of frame 1).
pub fn frame_at(x0: f32, x: f32, fw: f32, scroll: f32) -> Option<u32> {
    let d = x - (x0 + MARGIN + FRAME_W) + scroll;
    (d >= 0.0).then(|| (d / fw.max(0.1)).floor() as u32)
}

/// The room's size the booth at the foot gives the palette: under its line and tab row.
pub fn foot_room(r: R) -> R {
    R::new(r.x, r.y + TOP_LINE + TAB_ROW, r.w, (r.h - TOP_LINE - TAB_ROW).max(0.0))
}

/// Draws the palette in the booth at the canvas window's foot `r` (with its line and tab row).
pub fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    body(out, ui, e, r, th, true);
}

/// Draws the palette in a room `r` a booth or a floating window gives it, wherever it is put.
pub fn draw_room(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    body(out, ui, e, r, th, false);
}

fn body(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme, foot: bool) {
    out.hit(r, Hit::Block);
    out.rect(r, th.bar);
    let top_line = if foot { TOP_LINE } else { 0.0 };
    if foot {
        out.rect(R::new(r.x, r.y, r.w, TOP_LINE), th.splitter);
    }
    let playing = e.playing();
    let buttons = buttons(e, playing);
    // a phone's room is narrower than the tool row: its buttons, then the readout, in rows (ours)
    let mut middles: Vec<f32> = buttons.iter().map(|b| b.x).chain([INTERP_ARROW.0]).collect();
    middles.sort_by(f32::total_cmp);
    let rowed = if ui.mobile_shown() { in_rows(&middles, r.w) } else { Vec::new() };
    let place = |x: f32| middles.iter().position(|m| *m == x).and_then(|i| rowed.get(i)).copied().unwrap_or((0, x));
    let last = rowed.last().copied().unwrap_or((0, 0.0));
    let readout_row = last.0 + usize::from(last.1 + BUTTON / 2.0 + READOUT > r.w);
    let p = parts_with(r, foot, readout_row + 1);
    let tool_row = |i: usize| R::new(p.tools.x, p.tools.y + i as f32 * TOOL_ROW, p.tools.w, TOOL_ROW);
    // the strip down the left with the menu mark and the folding chevrons (measured: 30 px wide)
    let strip = R::new(r.x + LEFT_LINE, p.tab.bottom(), STRIP, r.bottom() - p.tab.bottom());
    out.rect(R::new(r.x, r.y + top_line, LEFT_LINE, r.h - top_line), th.splitter);
    out.rect(strip, th.header);
    out.rect(R::new(strip.right(), strip.y, LINE, strip.h), th.splitter);
    out.icon(R::new(strip.x, strip.bottom() - 20.0, strip.w, 16.0), Icon::ChevronsDown, 10.0, th.icon_dim);
    if foot {
        foot_tab(out, r, &p, th);
    }
    // the buttons
    let looped = e.play_settings().looped;
    for b in &buttons {
        let (row, x) = place(b.x);
        let sq = R::new(r.x + x - BUTTON / 2.0, tool_row(row).y + (TOOL_ROW - BUTTON) / 2.0, BUTTON, BUTTON);
        // (measured: loop play, and Enable keyframes on this layer while they are on)
        let lit = match b.action {
            Some(AnimAction::PlaySetting(2)) => looped,
            Some(AnimAction::ToggleKeyframes) => e.keyframes_on(),
            Some(AnimAction::EditKeyed) => e.key_editing(),
            _ => false,
        };
        if lit {
            out.rect(sq, th.pick(BUTTON_LIT, th.chosen));
        }
        let ink = if b.action.is_some() { th.icon } else { th.icon_disabled };
        out.icon(sq, b.icon, 15.0, ink);
        match b.action {
            Some(a) => out.hit(sq, Hit::Act(Action::Anim(a))),
            None => out.hit(sq, Hit::Block),
        }
    }
    let (row, x) = place(INTERP_ARROW.0);
    let arrow =
        R::new(r.x + x - INTERP_ARROW.1 / 2.0, tool_row(row).y + (TOOL_ROW - BUTTON) / 2.0, INTERP_ARROW.1, BUTTON);
    if e.keyframes_on() {
        out.rect(arrow, in_theme(th, colour::LIST_RIM));
        out.rect(arrow.inset(LINE), in_theme(th, colour::LIST_BOX));
        out.hit(arrow, Hit::Choice(ChoiceId::Anim(super::animation::KEY_INTERP_LIST)));
    } else {
        out.hit(arrow, Hit::Block);
    }
    out.icon(arrow, Icon::ChevronDown, 11.0, th.icon);
    let Some(t) = e.timeline() else {
        // no timeline: the palette's rows empty
        out.rect(p.ruler, th.bar);
        return;
    };
    readout(out, t, tool_row(readout_row), th);
    // the timeline list (measured: a box across the heads' column in the ruler's row)
    let list = p.list;
    out.rect(list, in_theme(th, colour::LIST_RIM));
    out.rect(list.inset(LINE), in_theme(th, colour::LIST_BOX));
    out.text(R::new(list.x, list.y, list.w - 18.0, list.h), t.name.clone(), TEXT, th.text, Align::Centre);
    out.icon(R::new(list.right() - 20.0, list.y, 18.0, list.h), Icon::ChevronDown, 12.0, th.icon);
    out.hit(list, Hit::Choice(ChoiceId::Anim(super::animation::TIMELINE_LIST)));
    let fw = ui.timeline.frame_w();
    let last = t.biggest_end.max(t.end).max(t.current + 1);
    let content = MARGIN + FRAME_W + (last as f32 + 30.0) * fw;
    let scroll = horizontal(out, ui, &p, content, th);
    ruler(out, t, &p, fw, scroll, th);
    track_rows(out, ui, e, t, &p, fw, scroll, th);
}

/// The foot booth's tab row: the menu mark and the palette's one tab (measured: 100 px across from 64 px
/// in), which drags the palette out.
fn foot_tab(out: &mut Out, r: R, p: &Parts, th: &Theme) {
    out.rect(p.tab, th.header);
    let menu = R::new(r.x + 40.0 / 1.5, p.tab.y, 16.0, p.tab.h);
    out.icon(menu, Icon::Menu, 11.0, th.icon);
    let tab = R::new(r.x + 64.0 / 1.5, p.tab.y + 8.0 / 1.5, 100.0 / 1.5, p.tab.h - 8.0 / 1.5);
    out.rect(tab, th.splitter);
    let inner = R::new(tab.x + LINE, tab.y + LINE, tab.w - 2.0 * LINE, tab.h - LINE);
    out.rect(inner, th.bar);
    out.icon(R::new(inner.x + 4.0, inner.y, 16.0, inner.h), Icon::Timeline, 12.0, th.icon);
    out.system_words(
        R::new(inner.x + 22.0, inner.y, inner.w - 22.0, inner.h),
        "Timeline",
        TEXT * 0.85,
        th.text,
        Align::Left,
    );
    out.hit(tab, Hit::FootTab);
}

/// The readout's room at the tool row's right: its five slots and the gap after them.
const READOUT: f32 = (5.0 * 53.0 + 29.0) / 1.5;

/// The readout at the tool row's right: the frame shown, the range's first and last (measured
/// "1 / 1 / 120", from 1).
fn readout(out: &mut Out, t: &Timeline, tools: R, th: &Theme) {
    let right = tools.right() - 29.0 / 1.5;
    let slot = 53.0 / 1.5;
    let items = [
        (t.current + 1).to_string(),
        "/".into(),
        (t.start + 1).to_string(),
        "/".into(),
        t.end.max(t.start + 1).to_string(),
    ];
    for (k, s) in items.iter().rev().enumerate() {
        let b = R::new(right - slot * (k as f32 + 1.0), tools.y, slot, tools.h);
        out.text(b, s.clone(), TEXT, th.text, if k == 0 { Align::Right } else { Align::Centre });
    }
}

/// The scroll bar under the frames; how far they are scrolled.
fn horizontal(out: &mut Out, ui: &mut Ui, p: &Parts, content: f32, th: &Theme) -> f32 {
    let id = ScrollId::TimelineFrames;
    let view = p.frames.w;
    ui.extents.insert(id, (content, view));
    let max = (content - view).max(0.0);
    let offset = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, max);
    ui.scroll.insert(id, offset);
    out.rect(p.hbar, th.scroll_track);
    if max > 0.0 {
        let share = (view / content).clamp(0.05, 1.0);
        let w = p.hbar.w * share;
        let x = p.hbar.x + (p.hbar.w - w) * (offset / max);
        out.round(R::new(x, p.hbar.y + 2.0 / 1.5, w, p.hbar.h - 4.0 / 1.5), th.scroll_thumb, 3.0);
    }
    out.hit(p.hbar, Hit::Scroll(id));
    offset
}

/// The ruler: seconds lit in turn, a line every frame, the division's frames numbered (measured: 1,
/// 7, 13 ... with division 6), the seconds over them, the range's markers and the frame shown.
fn ruler(out: &mut Out, t: &Timeline, p: &Parts, fw: f32, scroll: f32, th: &Theme) {
    let r = p.ruler;
    out.rect(r, th.bar);
    out.clip(r);
    let fps = t.fps.max(1);
    let first = super::timeline::frame_at(r.x, r.x, fw, scroll).unwrap_or(0);
    let shown = (r.w / fw.max(0.1)).ceil() as u32 + 2;
    let frames = first..first.saturating_add(shown);
    // the lit seconds first, so a number running past its frame isn't covered by the next one's
    for f in frames.clone().filter(|f| (f / fps) % 2 == 1) {
        let lit = if (t.start..t.end).contains(&f) {
            in_theme(th, colour::RULER_LIT)
        } else {
            in_theme(th, colour::RULER_LIT_OUT)
        };
        out.rect(R::new(frame_x(r.x, f, fw, scroll), r.y, fw, r.h), lit);
    }
    for f in frames {
        let x = frame_x(r.x, f, fw, scroll);
        let division = t.division.max(1);
        let tick = if f % division == 0 { r.h * 0.45 } else { r.h * 0.15 };
        out.rect(R::new(x, r.bottom() - tick, LINE, tick), in_theme(th, colour::DIVISION_LINE));
        if f % division == 0 {
            out.text(
                R::new(x + 2.0, r.y + r.h * 0.45, 40.0, r.h * 0.5),
                (f + 1).to_string(),
                TEXT * 0.85,
                in_theme(th, colour::RULER_TEXT),
                Align::Left,
            );
        }
        if f > 0 && f % fps == 0 {
            out.text(
                R::new(x + 2.0, r.y, 40.0, r.h * 0.5),
                (f / fps).to_string(),
                TEXT * 0.85,
                in_theme(th, colour::RULER_TEXT),
                Align::Left,
            );
        }
    }
    let end_x = frame_x(r.x, t.end, fw, scroll);
    // the range's markers: blue squares in the slots before its first and after its last frame
    let sx = frame_x(r.x, t.start, fw, scroll) - FRAME_W;
    out.rect(R::new(sx, r.y, FRAME_W, r.h), in_theme(th, colour::RANGE));
    out.rect(R::new(end_x, r.y, FRAME_W.min(fw), r.h), in_theme(th, colour::RANGE));
    // the frame shown
    let cx = frame_x(r.x, t.current, fw, scroll);
    out.rect(R::new(cx, r.y, fw, r.h), in_theme(th, colour::CURRENT_RULER));
    out.rect(R::new(cx, r.y, fw, r.h * 0.45), in_theme(th, colour::CURRENT_MARK));
    out.text(
        R::new(cx, r.y, fw.max(12.0), r.h * 0.45),
        (t.current + 1).to_string(),
        TEXT * 0.8,
        0xFFFFFF,
        Align::Centre,
    );
    out.unclip();
    out.hit(r, Hit::TimelineRuler);
}

/// The tracks: each one's head (its eye, name with the cel shown, the cel's thumbnail and name) and
/// its frames (the frame lines, the frame shown, a thumbnail and name at each key).
#[allow(clippy::too_many_arguments)]
fn track_rows(out: &mut Out, ui: &mut Ui, e: &Editor, t: &Timeline, p: &Parts, fw: f32, scroll: f32, th: &Theme) {
    let list = tracks(e);
    let content: f32 = list.iter().map(|t| track_height(e, *t)).sum();
    let id = ScrollId::TimelineTracks;
    ui.extents.insert(id, (content, p.frames.h));
    let max = (content - p.frames.h).max(0.0);
    let top = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, max);
    ui.scroll.insert(id, top);
    out.rect(p.frames, th.list);
    let fps = t.fps.max(1);
    let all = R::new(p.heads.x, p.heads.y, p.frames.right() - p.heads.x, p.frames.h);
    out.clip(all);
    let mut y = p.heads.y - top;
    let chosen_folder = e.chosen_anim_folder();
    let ui_key = ui.timeline.key;
    let doc = e.document();
    for track in list {
        let h = track_height(e, track);
        let folder_track = track.filter(|id| doc.layer(*id).is_some_and(|l| l.anim_folder));
        let layer_track = track.filter(|_| folder_track.is_none());
        let row = R::new(p.frames.x, y, p.frames.w, h);
        let head = R::new(p.heads.x, y, p.heads.w, h);
        // the frames: seconds lit in turn, a line after each frame, heavier at the division
        out.clip(R::new(p.frames.x, p.frames.y, p.frames.w, p.frames.h));
        let first = frame_at(row.x, row.x, fw, scroll).unwrap_or(0);
        let n = (row.w / fw.max(0.1)).ceil() as u32 + 2;
        for f in first..first.saturating_add(n) {
            let x = frame_x(row.x, f, fw, scroll);
            let lit = (f / fps) % 2 == 1;
            if lit {
                let c = if (t.start..t.end).contains(&f) {
                    in_theme(th, colour::TRACK_LIT)
                } else {
                    in_theme(th, colour::TRACK_LIT_OUT)
                };
                out.rect(R::new(x, row.y, fw, h), c);
            }
            let division = (f + 1) % t.division.max(1) == 0;
            let line = match (lit, division) {
                (false, false) => in_theme(th, colour::FRAME_LINE),
                (false, true) => in_theme(th, colour::DIVISION_LINE),
                (true, false) => in_theme(th, colour::FRAME_LINE_LIT),
                (true, true) => in_theme(th, colour::DIVISION_LINE_LIT),
            };
            out.rect(R::new(x + fw - LINE, row.y, LINE, h), line);
        }
        let cx = frame_x(row.x, t.current, fw, scroll);
        out.rect(R::new(cx, row.y, fw, h), in_theme(th, colour::CURRENT_TRACK));
        let sx = frame_x(row.x, t.start, fw, scroll);
        out.rect(R::new(sx - LINE, row.y, LINE, h), in_theme(th, colour::RANGE));
        let keys = track.and_then(|id| t.keys(id));
        // its transform's keys on its name row; those of what its other rows hold, folded away, as
        // carets on its foot (the official help's pictures; measured at 150 %: a caret's outline, its
        // tip 7 px up at the key frame's left edge, 13 px across, #B0B0B0)
        let marks = |out: &mut Out, cels: &[u32]| {
            let Some(k) = keys else { return };
            let px = 1.0 / 1.5;
            let foot = row.y + h - 2.0 * px;
            for f in k.frames(KeyRow::Opacity).iter().chain(cels) {
                let x = frame_x(row.x, *f, fw, scroll);
                out.line(x - 6.0 * px, foot, x, foot - 7.0 * px, in_theme(th, colour::KEY), LINE);
                out.line(x, foot - 7.0 * px, x + 6.0 * px, foot, in_theme(th, colour::KEY), LINE);
                out.rect(R::new(x - 6.5 * px, foot - LINE / 2.0, 13.0 * px, LINE), in_theme(th, colour::KEY));
            }
            for f in k.frames(KeyRow::Transform) {
                if let Some(key) = k.key_at(KeyRow::Transform, f) {
                    let chosen = ui_key == Some((k.layer, f));
                    key_mark(out, frame_x(row.x, f, fw, scroll), row.y + KEY_DOWN, key, chosen);
                }
            }
        };
        if let Some(layer) = layer_track {
            // it starts with the layer's picture (measured)
            if doc.layer(layer).is_some_and(|l| !l.is_folder()) {
                let x = frame_x(row.x, 0, fw, scroll);
                if x + THUMB_W > row.x && x < row.right() {
                    cel_thumb(out, ui, e, layer, R::new(x, row.y + NAME_ROW, THUMB_W, THUMB_H), th);
                }
            }
            marks(out, &[]);
            out.unclip();
            out.hit(R::new(row.x, row.y.max(p.frames.y), row.w, h), Hit::TimelineTrack(layer));
        } else if let Some(folder) = folder_track {
            let names: Vec<(LayerId, String)> = doc
                .layer(folder)
                .map(|f| f.children.iter().map(|c| (c.id, c.name.clone())).collect())
                .unwrap_or_default();
            if let Some(tr) = t.track(folder) {
                for (i, k) in tr.keys.iter().enumerate() {
                    let x = frame_x(row.x, k.frame, fw, scroll);
                    if x > row.right() || x + THUMB_W < row.x {
                        continue;
                    }
                    // each key's picture and name end where the next key starts (measured: a cel held
                    // two frames shows two frames of its picture; an empty key shows nothing)
                    let next = tr.keys.get(i + 1).map_or(f32::MAX, |n| frame_x(row.x, n.frame, fw, scroll));
                    let span = R::new(x, row.y + NAME_ROW, (next - x).min(THUMB_W), h - NAME_ROW);
                    out.clip(span);
                    let thumb = R::new(x, row.y + NAME_ROW, THUMB_W, THUMB_H);
                    if let Some(c) = k.cel.as_deref() {
                        match names.iter().rev().find(|(_, n)| n == c) {
                            Some((cel, _)) => cel_thumb(out, ui, e, *cel, thumb, th),
                            // a name no cel has yet: its box empty
                            None => out.outline(thumb, th.icon_dim, LINE, 0.0),
                        }
                        out.text(
                            R::new(x + 2.0, thumb.bottom() + 2.0, 60.0, 16.0),
                            c.to_owned(),
                            TEXT * 0.85,
                            th.text,
                            Align::Left,
                        );
                    }
                    out.unclip();
                }
            }
            let cels: Vec<u32> =
                t.track(folder).map(|tr| tr.keys.iter().map(|k| k.frame).collect()).unwrap_or_default();
            marks(out, &cels);
            out.unclip();
            out.hit(R::new(row.x, row.y.max(p.frames.y), row.w, h), Hit::TimelineTrack(folder));
        } else {
            out.unclip();
            out.hit(R::new(row.x, row.y.max(p.frames.y), row.w, h), Hit::TimelineRuler);
        }
        // the head: the eye's column, the name row (lit when its folder is chosen), the thumbnail
        out.rect(head, th.bar);
        let eye_w = 29.0 / 1.5;
        let name_row = R::new(head.x + eye_w + LINE, head.y, head.w - eye_w - LINE, NAME_ROW);
        out.rect(R::new(head.x + eye_w, head.y, LINE, head.h), th.splitter);
        let chosen = track.is_some() && (track == chosen_folder || (layer_track.is_some() && track == Some(e.layer())));
        if chosen {
            out.rect(name_row, in_theme(th, colour::CHOSEN_TRACK));
        }
        let (name, visible, cel) = match track {
            Some(f) => {
                let l = doc.layer(f);
                (
                    l.map_or_else(String::new, |l| l.name.clone()),
                    l.is_some_and(|l| l.visible),
                    // a keyed layer's row reads its transform (measured: "Layer 1 : Transform", "Layer
                    // 1 :" before its keyframes are on)
                    if keys.is_some() {
                        "Transform".to_owned()
                    } else if folder_track.is_some() {
                        doc.shown_cel(f).map(str::to_owned).unwrap_or_default()
                    } else {
                        String::new()
                    },
                )
            }
            None => ("Paper".to_owned(), doc.paper.visible, String::new()),
        };
        let eye = R::new(head.x, head.y, eye_w, NAME_ROW);
        if visible {
            out.icon(eye, Icon::Eye, 13.0, th.text);
        }
        out.hit(
            eye,
            match track {
                Some(f) => Hit::LayerEye(f),
                None => Hit::PaperEye,
            },
        );
        // its kind's picture, then a box with a plus (measured at 150 %: the picture 8 px in and 22 px
        // wide, the box 40 px in and 17 px across, the name from 63 px; the box opens the track's
        // own rows: not built)
        let kind = R::new(name_row.x + 8.0 / 1.5, name_row.y, 22.0 / 1.5, name_row.h);
        let kind_icon = match (folder_track, layer_track) {
            (Some(_), _) => Icon::TlAnimFolder,
            (None, Some(l)) if doc.layer(l).is_some_and(Layer::is_folder) => Icon::Folder,
            (None, Some(_)) => Icon::NewRaster,
            _ => Icon::Paper,
        };
        out.icon(kind, kind_icon, 14.0, th.text);
        let side = 17.0 / 1.5;
        let plus = R::new(name_row.x + 40.0 / 1.5, name_row.y + (name_row.h - side) / 2.0, side, side);
        out.outline(plus, th.text, LINE, 0.0);
        out.rect(R::new(plus.x + 3.0, plus.y + side / 2.0 - LINE / 2.0, side - 6.0, LINE), th.text);
        out.rect(R::new(plus.x + side / 2.0 - LINE / 2.0, plus.y + 3.0, LINE, side - 6.0), th.text);
        let text_x = name_row.x + 63.0 / 1.5;
        out.clip(name_row);
        out.text(
            R::new(text_x, name_row.y, name_row.right() - text_x, name_row.h),
            format!("{name} : {cel}").trim_end().to_owned(),
            // measured: smaller than the palettes' words (about 0.9 of them)
            TEXT * 0.9,
            th.text,
            Align::Left,
        );
        out.unclip();
        if let Some(f) = folder_track {
            out.hit(name_row, Hit::LayerRow(f));
            // the folder's cels side by side, bottom first, each with its name under it, the one
            // chosen framed (measured: 1, 2, 3 in a strip under the name)
            let cels: Vec<(LayerId, String)> =
                doc.layer(f).map(|fl| fl.children.iter().map(|c| (c.id, c.name.clone())).collect()).unwrap_or_default();
            let strip = R::new(name_row.x + 1.0, head.y + NAME_ROW, name_row.w - 1.0, h - NAME_ROW);
            out.clip(strip);
            for (k, (id, name)) in cels.iter().enumerate() {
                let thumb = R::new(strip.x + k as f32 * (THUMB_W + LINE), strip.y, THUMB_W, THUMB_H);
                if *id == e.layer() {
                    out.rect(R::new(thumb.x, thumb.bottom(), THUMB_W, 18.0), in_theme(th, colour::CHOSEN_TRACK));
                }
                cel_thumb(out, ui, e, *id, thumb, th);
                if *id == e.layer() {
                    out.outline(thumb, th.pick(0xFFFFFF, th.text_chosen), LINE, 0.0);
                }
                out.text(
                    R::new(thumb.x + 2.0, thumb.bottom() + 1.0, THUMB_W, 16.0),
                    name.clone(),
                    TEXT * 0.85,
                    th.text,
                    Align::Left,
                );
                out.hit(thumb, Hit::LayerRow(*id));
            }
            out.unclip();
        } else if let Some(l) = layer_track {
            out.hit(name_row, Hit::LayerRow(l));
            if doc.layer(l).is_some_and(|l| !l.is_folder()) {
                let thumb = R::new(name_row.x + 1.0, head.y + NAME_ROW, THUMB_W, THUMB_H);
                cel_thumb(out, ui, e, l, thumb, th);
            }
        } else {
            out.hit(name_row, Hit::PaperRow);
        }
        // the track's lines (measured at 150 %: in the frames, light lines 1 and 11 px under its top
        // (its clip's band) and 2 px over its foot; a dark line under it across the heads too)
        let px = 1.0 / 1.5;
        for ly in [y + px, y + 11.0 * px, y + h - 2.0 * px] {
            out.rect(R::new(p.frames.x, ly, p.frames.w, LINE), in_theme(th, colour::TRACK_RIM));
        }
        out.rect(R::new(head.x, y + h - px, p.frames.right() - head.x, LINE), in_theme(th, colour::TRACK_LINE));
        y += h;
    }
    out.unclip();
    out.hit(R::new(p.frames.right() - 1.0, p.frames.y, 1.0, p.frames.h), Hit::Scroll(id));
}

/// A cel's thumbnail in `r` (transparent parts white: the palette's display settings as shipped,
/// GUESS), in a dark rim.
fn cel_thumb(out: &mut Out, ui: &mut Ui, e: &Editor, cel: LayerId, r: R, th: &Theme) {
    let id = super::images::CEL_THUMBNAIL + cel;
    let v = ui.images.want_thumb(id, r.w, r.h, ui.density, e.revision(), 0.0, super::images::THUMB_FLAT);
    out.rect(r.inset(-LINE), th.divider);
    out.image(r, id, v);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_stand_where_measured_and_are_found_back_from_the_pointer() {
        // frame 1 from 708 px with the frames' area from 687 at 150 %: 21 px in, 15 px each
        let x0 = 687.0 / 1.5;
        assert!((frame_x(x0, 0, FRAME_W, 0.0) * 1.5 - 708.0).abs() < 1e-3);
        assert!((frame_x(x0, 6, FRAME_W, 0.0) * 1.5 - 798.0).abs() < 1e-3, "frame 7 from 798 px");
        assert_eq!(frame_at(x0, 708.0 / 1.5, FRAME_W, 0.0), Some(0));
        assert_eq!(frame_at(x0, 722.9 / 1.5, FRAME_W, 0.0), Some(0));
        assert_eq!(frame_at(x0, 723.1 / 1.5, FRAME_W, 0.0), Some(1));
        assert_eq!(frame_at(x0, 700.0 / 1.5, FRAME_W, 0.0), None, "the start marker's slot isn't a frame");
        assert_eq!(frame_at(x0, 708.0 / 1.5, FRAME_W, 30.0), Some(3), "scrolled 3 frames on");
    }

    #[test]
    fn the_booth_is_laid_out_as_measured() {
        let p = parts(R::new(444.0 / 1.5, 1226.0 / 1.5, (2131.0 - 444.0) / 1.5, BOOTH_HEIGHT));
        assert!((p.tools.y * 1.5 - 1259.0).abs() < 1e-3, "the buttons from 1259 px");
        assert!((p.ruler.y * 1.5 - 1304.0).abs() < 1e-3, "the ruler from 1304 px");
        assert!((p.heads.y * 1.5 - 1348.0).abs() < 1e-3, "the tracks from 1348 px");
        assert!((p.heads.x * 1.5 - 477.0).abs() < 1e-3, "the heads from 477 px");
        assert!((p.frames.x * 1.5 - 687.0).abs() < 1e-3, "the frames from 687 px");
        assert!(((p.hbar.y + p.hbar.h) * 1.5 - 1527.0).abs() < 1e-3);
        let mut v = TimelineView::default();
        assert_eq!(v.frame_w(), FRAME_W);
        assert!(v.zoom_by(1) && v.frame_w() > FRAME_W);
        assert!(!TimelineView { zoom: ZOOMS.len() - 1, key: None }.zoom_by(1));
    }
}
