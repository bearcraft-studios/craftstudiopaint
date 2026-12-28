//! Simple Mode: the touch interface over the same document and tools. The canvas fills the window
//! under floating controls: a row of round buttons at the top, the tool bar with the colours at the
//! left, the layer strip at the right, the size and opacity sliders and the mode switch button at
//! the bottom (measured on a 640 x 1024 unit tablet in portrait, the status bar's 40 units above
//! the window; the numbers here count from the window's own edges).

use super::draw::{Align, Out, R, Shape};
use super::hits::{Action, Hit, ScrollId, SliderId};
use super::icons::Icon;
use super::menus::Item;
use super::{Editor, Ui, images, palettes};
use crate::commands::Command;
use crate::layers::{self, LayerAction};
use crate::touch::ToolMode;
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::tools::SubTool;

pub mod light;
pub mod phone;

/// The top row's round buttons: their size, their top, the outer ones' distance from the
/// window's sides and the distance between neighbours' middles.
pub const BUTTON: f32 = 40.0;
pub const TOP: f32 = 9.2;
pub const EDGE: f32 = 18.0;
pub const STEP: f32 = 56.0;
/// The undo and redo pill: its width and its icons' distance apart.
pub const PILL: f32 = 90.0;
const PILL_ICONS: f32 = 42.0;
/// The tool bar: its left, width and top, the room left under it; its tools' first middle (from
/// its top). It is as tall as the window allows, at most the tallest measured.
pub const BAR_X: f32 = 18.0;
pub const BAR_W: f32 = 40.0;
pub const BAR_TOP: f32 = 74.4;
const BAR_BELOW: f32 = 76.0;
pub const TOOL_FIRST: f32 = 26.7;
/// The tool bar as measured in a short (landscape) and a tall (portrait) window: its height, its
/// tools' step and its separator (from its top). The tools spread with the height in between.
const BAR_SHORT: (f32, f32, f32) = (449.6, 35.0, 327.2);
const BAR_TALL: (f32, f32, f32) = (534.8, 44.3, 408.0);
/// The shortest the bar gets: its icons (24 across) then touch.
const BAR_MIN: f32 = 348.9;
/// The main, sub and clear colours' middles, up from the bar's foot (they keep their place while
/// the tools spread).
const MAIN_UP: f32 = 95.2;
const SUB_UP: f32 = 72.0;
const CLEAR_UP: f32 = 35.0;
/// The colours' discs and their rim (blue round the one drawn with, grey round the others).
const DISC: f32 = 25.2;
const RING: f32 = 2.2;
/// The layer strip: its width (to the window's right edge), its top, its inner padding and boxes'
/// width, the + box's and the list button's heights and tops, the thumbnails' step and the paper
/// row; the + box's folded corner (its legs, its inset from the box's corner); the grabber beside
/// the strip (its width and height, its gap to the strip).
pub const LAYERS_W: f32 = 74.4;
const LAYERS_TOP: f32 = 75.2;
const LAYERS_PAD: f32 = 7.2;
pub const LAYER_BOX: f32 = 55.2;
const PLUS_TOP: f32 = 10.0;
const PLUS_H: f32 = 54.8;
const DOTS_TOP: f32 = 70.0;
const DOTS_H: f32 = 27.6;
const THUMBS_TOP: f32 = 102.4;
const THUMB_STEP: f32 = 60.4;
const PAPER_H: f32 = 29.6;
const CHEVRON_H: f32 = 29.6;
const THUMB_FRAME: f32 = 2.4;
const CORNER: (f32, f32) = (13.6, 3.0);
const GRABBER: (f32, f32, f32) = (4.8, 54.8, 5.2);
/// The room the strip leaves under it when there are more layers than fit (ours: they scroll then).
const LAYERS_BELOW: f32 = 8.0;
/// A folder's thumbnail and its open or close mark (a box at its foot's left), the lines down the
/// strip's edge beside a folder's layers (one per folder, this far apart), a hidden layer's veil.
const FOLDER_FILL: u32 = 0x3A3A3A;
pub const FOLDER_MARK: f32 = 18.0;
const NEST_STEP: f32 = 2.0;
const NEST_LINE: u32 = 0x757575;
const HIDDEN_VEIL: u32 = 0x99202020;
/// The bottom row: the sliders' middle line above the window's bottom. Each slider is a pad, its
/// track, a gap and its value box; the two are as long as the window allows between the margins
/// (within the longest and shortest), the gap between them, and centred.
pub const SLIDERS_UP: f32 = 57.6;
/// A window narrower than this is a phone's (the system's usual line between the two).
const NARROW: f32 = 600.0;
const SLIDER_LONGEST: f32 = 370.0;
const SLIDER_SHORTEST: f32 = 150.0;
const SLIDER_MARGIN: f32 = 30.0;
const SLIDER_GAP: f32 = 19.0;
const SLIDER_PAD: f32 = 18.0;
const TRACK_TO_BOX: f32 = 17.0;
pub const VALUE_BOX: (f32, f32) = (58.0, 17.0);
const KNOB: f32 = 22.0;
/// The mode switch button: a disc this wide, its middle this far from the left and bottom edges.
pub const SWITCH: f32 = 50.0;
pub const SWITCH_IN: f32 = 37.0;
/// Its picture's size (measured in both modes: the picture's ink 77 px across and 78 down in the
/// 125 px disc, centred; ours, a card between two turning arrows, 20 of its 24 units across).
pub const SWITCH_ICON: f32 = 27.4;
/// The room a new canvas leaves at each side when fitted.
pub const FIT_MARGIN: f32 = 4.4;
/// The brush list and colour cards: left, right and top; their heights (the most: a short window
/// leaves this much room under them).
const CARD: (f32, f32, f32) = (75.0, 443.0, 82.0);
const CARD_H: f32 = 818.0;
const COLOUR_CARD_H: f32 = 564.0;
const CARD_BELOW: f32 = 84.0;
const CATEGORY_W: f32 = 90.0;
const CATEGORY_FIRST: f32 = 83.0;
const CATEGORY_STEP: f32 = 75.0;
const SUB_FIRST: f32 = 50.0;
const SUB_H: f32 = 60.0;
const SUB_STEP: f32 = 69.0;
/// A sub tool's box: its stroke's picture under its name (its top and its most height; the picture's
/// shape is the sub tool list's, as large as fits) and the room under the last box.
const SUB_STROKE: (f32, f32) = (19.0, 38.0);
const SUB_FOOT: f32 = 10.0;
/// The room a card leaves at the window's right on a screen narrower than the measured one.
const CARD_SIDE: f32 = 8.0;
/// The colour card (from its top left): the hex's left and middle; the ring's middle, outer radius
/// and band; the square; the markers' radius and their white rim; the tabs' labels' middle line,
/// their line, its first left and each tab's width, how much shorter the blue is; the colour set's header
/// (top, height, list mark's and name's left) and its tiles (top, bottom of what shows, size).
const HEX: (f32, f32) = (12.0, 30.0);
pub const RING_MID: (f32, f32) = (184.0, 145.4);
pub const RING_OUTER: f32 = 123.8;
pub const RING_BAND: f32 = 29.6;
pub const SV_SIDE: f32 = 128.0;
pub const MARKER: f32 = 14.8;
const MARKER_RIM: f32 = 2.0;
const TABS_MID: f32 = 287.0;
const TABS_LINE: f32 = 305.5;
const TABS_LEFT: f32 = 9.0;
pub const TAB_W: f32 = 175.0;
const TAB_BLUE_LESS: f32 = 3.0;
const SET_HEAD: (f32, f32, f32, f32) = (322.4, 38.0, 24.0, 62.0);
const TILES_TOP: f32 = 362.4;
const TILES_BOTTOM: f32 = 552.0;
const TILES_TO_FOOT: f32 = 9.6;
pub const TILE: (f32, f32) = (43.5, 40.0);
/// The colour card's tabs.
pub const COLOUR_TABS: [&str; 2] = ["Color Set", "Color Slider"];

/// Measured colours (dark: switching to Simple Mode turns the dark interface on).
pub const SURROUND: u32 = 0x2D2D2D;
/// The round buttons: about 80 % opaque (read `#232323` over the surround, `#4D4D4D` over white).
pub const BUTTON_FILL: u32 = 0xCC202020;
const BAR_FILL: u32 = 0xF2202020;
const ICON: u32 = 0xE0E0E0;
/// The logo button's picture: the maker's logo 53 x 42 px of ink at 2.5 px a unit (measured); ours
/// the app's mark, as wide.
pub const LOGO: f32 = 21.2;
pub const BLUE: u32 = 0x2196F3;
const RIM: u32 = 0x525252;
const PLUS_RIM: u32 = 0x474747;
const DOTS_RIM: u32 = 0x4D4D4D;
// (a level from the menu's ground, which the light interface turns another way)
const PAPER_RIM: u32 = 0x434343;
const BOX: u32 = 0x212121;
pub const SWITCH_FILL: u32 = 0xB241_4141;
pub const SWITCH_RING: f32 = 1.2;
const SAVE_GREYED: u32 = 0x616161;
pub const SWITCH_RIM: u32 = 0xCACACA;
/// The colour card's fill: about 97 % opaque (reads `#202020` over the surround, `#272727` over white).
const CARD_FILL: u32 = 0xF61F1F1F;
const SET_FILL: u32 = 0x424242;
const CARD_ROW: u32 = 0x3A3A3A;

/// The tool bar, top to bottom: its icon and the tool palette slot it takes (none: the filters'
/// list). The brush button takes the brush category chosen last.
pub const TOOLS: [(Icon, Option<u8>); 9] = [
    (Icon::ToolPen, Some(slot_of("Pen"))),
    (Icon::ToolEraser, Some(ERASER)),
    (Icon::MoveWays, Some(slot_of("Operation"))),
    (Icon::ToolSelection, Some(SELECTION)),
    (Icon::ToolFill, Some(slot_of("Fill"))),
    (Icon::ToolRuler, Some(slot_of("Ruler"))),
    (Icon::ToolFigure, Some(slot_of("Figure"))),
    (Icon::ToolEyedropper, Some(slot_of("Eyedropper"))),
    (Icon::Tone, None),
];

/// The tool palette's slots of the selection tools and of the erasers.
pub const SELECTION: u8 = slot_of("Selection area");
pub const ERASER: u8 = slot_of("Eraser");

/// The menu bar's Filter menu, which the filters' button opens.
pub(crate) const FILTER_MENU: u8 = 7;

/// The tool palette's slot of the tool named `name`, looked up as the app is built: a name the palette
/// hasn't got stops the build, so a slot put in or moved there can't give a button another tool.
#[allow(clippy::panic, clippy::indexing_slicing)]
pub(crate) const fn slot_of(name: &str) -> u8 {
    let mut i = 0;
    while i < palettes::SLOTS.len() {
        let (a, b) = (palettes::SLOTS[i].name.as_bytes(), name.as_bytes());
        let mut k = 0;
        while k < a.len() && k < b.len() && a[k] == b[k] {
            k += 1;
        }
        if k == a.len() && k == b.len() {
            return i as u8;
        }
        i += 1;
    }
    panic!("the tool palette has no such tool")
}

/// The brush list's categories, top to bottom: the name and the tool palette slot (the first,
/// downloads, isn't built: greyed).
pub const CATEGORIES: [(&str, u8); 8] = [
    ("Download", slot_of("Downloads")),
    ("Pen", slot_of("Pen")),
    ("Sketch", slot_of("Sketch")),
    ("Brush", slot_of("Brush")),
    ("Spray", slot_of("Airbrush")),
    ("Blend", slot_of("Blend")),
    ("Decoration", slot_of("Decoration")),
    ("Eraser", ERASER),
];

/// Whether the tool palette's slot `slot` is one the brush button takes: a category's but the eraser's.
pub fn is_brush(slot: u8) -> bool {
    slot != ERASER && slot != CATEGORIES[0].1 && CATEGORIES.iter().any(|(_, s)| *s == slot)
}

/// The tool bar's button for the tool in hand, the tool palette's `slot`: none for a tool only Studio
/// Mode has, whose place any button then takes.
pub fn tool_of_slot(slot: u8) -> Option<u8> {
    if is_brush(slot) {
        return Some(0);
    }
    TOOLS.iter().position(|(_, s)| *s == Some(slot)).map(|i| i as u8)
}

/// The menu's lines, in the measured order and groups (a separator before each group's first).
pub fn menu() -> Vec<(&'static str, Option<Action>, bool)> {
    vec![
        ("New canvas", Some(Action::SimpleStart), false),
        ("Open another canvas", Some(Action::SimpleStart), false),
        ("Save Duplicate", Some(Action::SaveAs), false),
        ("Export image", Some(Action::ExportPng), true),
        ("Export timelapse", Some(Action::LapseExport), false),
        ("Flip Horizontal View", Some(Action::Cmd(Command::FlipHorizontal)), true),
        ("See reference images", None, false),
        // (ours: to Studio Mode's timeline; a strip of frames of its own, as the reference has, isn't built)
        ("Create animation", Some(Action::SimpleAnimation), true),
        ("Canvas setting", None, true),
        ("Preferences", Some(Action::Preferences), false),
        ("Switch to Studio Mode", Some(Action::SimpleSwitch), false),
        ("Help", None, true),
        // (ours: what the testers send)
        ("Share Log...", Some(Action::ShareLog), false),
    ]
}

/// The menu button's and the layer list button's menus: their width, the gap under the button, the
/// room above and below the lines, each line's and each separator's height, the words' left and
/// size, the separator's rule (its inset at each side, its top in the separator); colours.
pub const MENU_W: f32 = 210.0;
pub const MENU_GAP: f32 = 5.6;
const MENU_PAD: f32 = 9.0;
pub const MENU_ROW: f32 = 35.8;
pub const MENU_SEP: f32 = 9.0;
const MENU_TEXT: (f32, f32) = (17.2, 14.0);
const MENU_RULE: (f32, f32) = (16.0, 3.7);
const MENU_FILL: u32 = 0x424242;
const MENU_RULE_RGB: u32 = 0x505050;
const MENU_GREYED: u32 = 0x8A8A8A;

/// A menu's panel hung from its right edge `right` and top `top` (kept inside the window), its
/// lines pressed as the menu's own.
pub fn menu_panel(out: &mut Out, area: R, items: &[Item], right: f32, top: f32) -> R {
    let lines: f32 = items.iter().map(|i| if i.separator { MENU_SEP } else { MENU_ROW }).sum();
    // (a window lower than the menu, a phone on its side: its lines draw together, the last in reach)
    let k = ((area.h - MENU_PAD * 2.0) / lines.max(1.0)).clamp(0.1, 1.0);
    let (row, sep) = (MENU_ROW * k, MENU_SEP * k);
    let h = MENU_PAD * 2.0 + lines * k;
    let x = (right - MENU_W).max(area.x);
    let y = top.min(area.bottom() - h).max(area.y);
    let panel = R::new(x, y, MENU_W, h);
    // a soft shadow
    for k in 1..=4 {
        let k = k as f32;
        out.rect_a(R::new(x - k, y - k + 1.5, MENU_W + k * 2.0, h + k * 2.0), 0x0E00_0000, 8.0 + k);
    }
    out.round(panel, MENU_FILL, 8.0);
    out.hit(panel, Hit::Block);
    let mut top = y + MENU_PAD;
    for (i, it) in items.iter().enumerate() {
        if it.separator {
            out.rect(R::new(x + MENU_RULE.0, top + MENU_RULE.1 * k, MENU_W - MENU_RULE.0 * 2.0, 0.8), MENU_RULE_RGB);
            top += sep;
            continue;
        }
        let words = R::new(x + MENU_TEXT.0, top, MENU_W - MENU_TEXT.0 - 8.0, row);
        out.text(words, it.label.clone(), MENU_TEXT.1, if it.enabled { 0xFFFFFF } else { MENU_GREYED }, Align::Left);
        out.hit(R::new(x, top, MENU_W, row), Hit::MenuItem(i as u8, None));
        top += row;
    }
    panel
}

/// The layer list button's lines (a separator after the first).
pub fn layer_menu() -> Vec<(&'static str, Option<Action>, bool)> {
    vec![
        ("Add folder", Some(Action::Layer(LayerAction::NewFolder)), false),
        ("Add from images", None, true),
        ("Take photo and add", None, false),
        // (every shown layer's picture on a new layer, as Studio Mode's Merge visible to new layer)
        ("Add merged layer", Some(Action::Layer(LayerAction::MergeVisibleNew)), false),
    ]
}

/// What is open over the canvas in Simple Mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Card {
    #[default]
    None,
    /// The brush (or eraser) list of the tool bar's button pressed again.
    Brushes,
    /// The phone's tools.
    Tools,
    /// The colour card of the main or sub colour pressed again.
    Colour,
    /// The chosen layer's settings (its thumbnail pressed twice, or swiped to the left).
    Layer,
    /// The start sheet: a new canvas from the presets, or another drawing.
    Start,
    /// The question before Studio Mode comes back.
    SwitchAsk,
}

/// The tool bar: as tall as the window leaves room for under the top row, within the measured
/// tallest and the shortest that keeps its icons apart.
pub fn bar_rect(area: R) -> R {
    let h = (area.h - BAR_TOP - BAR_BELOW - (sliders_up(area) - SLIDERS_UP)).clamp(BAR_MIN, BAR_TALL.0);
    R::new(area.x + BAR_X, area.y + BAR_TOP, BAR_W, h)
}

/// The bar's step between tools and its separator (from its top), spread between the two measured
/// layouts by its height.
fn bar_spread(bar: R) -> (f32, f32) {
    let t = (bar.h - BAR_SHORT.0) / (BAR_TALL.0 - BAR_SHORT.0);
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    (lerp(BAR_SHORT.1, BAR_TALL.1), lerp(BAR_SHORT.2, BAR_TALL.2))
}

/// The distance between the tool bar's tools.
pub fn tool_step(area: R) -> f32 {
    bar_spread(bar_rect(area)).0
}

/// Where the tool bar's `i`th tool's button is.
pub fn tool_rect(area: R, i: usize) -> R {
    let step = tool_step(area);
    let y = area.y + BAR_TOP + TOOL_FIRST + step * i as f32;
    R::new(area.x + BAR_X, y - step / 2.0, BAR_W, step)
}

/// The middle of the tool bar's main (0), sub (1) or clear (2) colour.
pub fn colour_mid(area: R, i: usize) -> (f32, f32) {
    let bar = bar_rect(area);
    let up = [MAIN_UP, SUB_UP, CLEAR_UP].get(i).copied().unwrap_or(MAIN_UP);
    (bar.x + BAR_W / 2.0, bar.bottom() - up)
}

/// The top row's buttons from the left (logo, save, tips) and from the right (materials, menu),
/// and the undo / redo pill.
pub fn top_left(area: R, i: usize) -> R {
    R::new(area.x + EDGE + STEP * i as f32, area.y + TOP, BUTTON, BUTTON)
}
pub fn top_right(area: R, i: usize) -> R {
    R::new(area.right() - EDGE - BUTTON - STEP * i as f32, area.y + TOP, BUTTON, BUTTON)
}
pub fn pill(area: R) -> R {
    let materials = top_right(area, 1);
    R::new(materials.x - (STEP - BUTTON) - PILL, area.y + TOP, PILL, BUTTON)
}

/// The mode switch button at `s` (measured in both modes: a 1.2-unit #CACACA ring round a fill
/// that reads #454545 over #4E4E4E, #3B3B3B over #2D2D2D and #7A7A7A over white: #414141 at 70 %;
/// its picture as big as the reference's, [`SWITCH_ICON`]).
pub fn switch_button(out: &mut Out, s: R, action: Action) {
    out.rect_a(s, SWITCH_FILL, s.h / 2.0);
    out.outline(s, SWITCH_RIM, SWITCH_RING, s.h / 2.0);
    out.icon(s, Icon::ModeSwitch, SWITCH_ICON, SWITCH_RIM);
    out.hit(s, Hit::Act(action));
}

/// The mode switch button.
pub fn switch_rect(area: R) -> R {
    R::new(area.x + SWITCH_IN - SWITCH / 2.0, area.bottom() - SWITCH_IN - SWITCH / 2.0, SWITCH, SWITCH)
}

/// How far the sliders' middle line stands from the window's bottom: as measured, or on a phone's narrow
/// window over the mode switch button, which would lie on the size slider's start (ours).
pub fn sliders_up(area: R) -> f32 {
    if area.w < NARROW { SWITCH_IN + SWITCH / 2.0 + KNOB / 2.0 + 5.0 } else { SLIDERS_UP }
}

/// The size (0) or opacity (1) slider's track, left and right from the window's left: each
/// slider as long as half the window between the margins allows, within the longest and the
/// shortest, the two centred with their gap.
pub fn track_span(area: R, i: usize) -> (f32, f32) {
    let long = ((area.w - SLIDER_MARGIN * 2.0 - SLIDER_GAP) / 2.0).clamp(SLIDER_SHORTEST, SLIDER_LONGEST);
    let left = (area.w - long * 2.0 - SLIDER_GAP) / 2.0 + (long + SLIDER_GAP) * i as f32;
    (left + SLIDER_PAD, left + long - VALUE_BOX.0 - TRACK_TO_BOX)
}

/// A slider's track (taking the pointer a knob's height tall) and its value box.
pub fn track(area: R, i: usize) -> R {
    let (l, r) = track_span(area, i);
    let y = area.bottom() - sliders_up(area);
    R::new(area.x + l, y - KNOB / 2.0, r - l, KNOB)
}
pub fn value_box(area: R, i: usize) -> R {
    let x = area.x + track_span(area, i).1 + TRACK_TO_BOX;
    R::new(x, area.bottom() - sliders_up(area) - VALUE_BOX.1 / 2.0, VALUE_BOX.0, VALUE_BOX.1)
}

/// The layer strip, as tall as its rows.
pub fn layers_rect(area: R, rows: usize) -> R {
    let h = THUMBS_TOP + THUMB_STEP * rows as f32 + PAPER_H + CHEVRON_H;
    R::new(area.right() - LAYERS_W, area.y + LAYERS_TOP, LAYERS_W, h)
}

/// The layer strip as it stands: down to where it has to stop (then its thumbnails scroll).
fn strip_rect(ui: &Ui, a: R, rows: usize) -> R {
    if ui.simple_phone() {
        return phone::strip_rect(a, rows);
    }
    let r = layers_rect(a, rows);
    R::new(r.x, r.y, r.w, r.h.min(a.bottom() - LAYERS_BELOW - r.y))
}

/// The strip's part its thumbnails stand in.
fn thumbs_view(ui: &Ui, strip: R) -> R {
    let under = PAPER_H + if ui.simple_phone() { phone::STRIP_FOOT } else { CHEVRON_H };
    R::new(strip.x, strip.y + THUMBS_TOP, strip.w, (strip.h - THUMBS_TOP - under).max(0.0))
}

/// How far the strip's thumbnails are scrolled, `rows` of them in `view`.
fn thumbs_scrolled(ui: &Ui, view: R, rows: usize) -> f32 {
    let most = (THUMB_STEP * rows as f32 - view.h).max(0.0);
    ui.scroll.get(&ScrollId::SimpleThumbs).copied().unwrap_or(0.0).clamp(0.0, most)
}

/// Where the layer list button's menu hangs: its right edge and top (left of the strip, level
/// with the button; not measured).
pub(crate) fn layer_menu_anchor(ui: &Ui) -> R {
    let strip = strip_rect(ui, ui.area, 0);
    R::new(strip.x - 8.0, strip.y + DOTS_TOP, 1.0, 1.0)
}

/// A folder thumbnail's open or close mark.
pub fn folder_mark(thumb: R) -> R {
    let inner = thumb.inset(THUMB_FRAME);
    R::new(inner.x + 1.0, inner.bottom() - FOLDER_MARK - 1.0, FOLDER_MARK, FOLDER_MARK)
}

/// A press that went this far to the left of where it started, more across than down, is a swipe
/// (a layer swiped this way shows its settings).
pub const SWIPE: f32 = 24.0;
pub fn is_swipe_left(from: (f32, f32), to: (f32, f32)) -> bool {
    let (dx, dy) = (from.0 - to.0, (to.1 - from.1).abs());
    dx >= SWIPE && dx > dy
}

/// A finger held this long on a thumbnail, still, before it moves drags the layer up or down the
/// strip (ours: the system's usual long press); moved sooner it doesn't.
pub const HOLD: f64 = 0.5;
pub fn held_to_drag(held: f64, start: (f32, f32), last: (f32, f32), slop: f32) -> bool {
    held >= HOLD && (last.0 - start.0).abs() <= slop && (last.1 - start.1).abs() <= slop
}

/// The brush size slider's position (0 to 1) for a size in pixels, as the slider reads it.
fn size_position(px: f32) -> f32 {
    use craftstudiopaint_engine::subtool::{MAX_SIZE, MIN_SIZE};
    if px <= MIN_SIZE || MIN_SIZE <= 0.0 {
        return 0.0;
    }
    ((px / MIN_SIZE).ln() / (MAX_SIZE / MIN_SIZE).ln()).clamp(0.0, 1.0)
}

fn round_button(out: &mut Out, r: R, icon: Icon, rgb: u32) {
    round_button_sized(out, r, icon, 22.0, rgb);
}

fn round_button_sized(out: &mut Out, r: R, icon: Icon, size: f32, rgb: u32) {
    out.rect_a(r, BUTTON_FILL, r.h / 2.0);
    out.icon(r, icon, size, rgb);
}

/// The tips button's light bulb (our own drawing): a globe, its neck and two bands under it.
fn bulb(out: &mut Out, r: R, rgb: u32) {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0 - 2.4);
    out.ring(cx, cy, 6.4, rgb, 1.4);
    out.line(cx - 3.0, cy + 5.6, cx - 2.6, cy + 7.6, rgb, 1.4);
    out.line(cx + 3.0, cy + 5.6, cx + 2.6, cy + 7.6, rgb, 1.4);
    out.line(cx - 3.0, cy + 9.0, cx + 3.0, cy + 9.0, rgb, 1.4);
    out.line(cx - 2.0, cy + 11.2, cx + 2.0, cy + 11.2, rgb, 1.4);
}

/// Draws Simple Mode's controls (the canvas shows through everywhere else).
pub fn draw(out: &mut Out, ui: &mut Ui, e: &Editor) {
    if ui.simple_phone() {
        phone::draw(out, ui, e);
        return;
    }
    let a = ui.area;
    // the top row: logo, save (greyed while there is nothing to save), tips; undo and redo;
    // materials (not built: greyed), menu
    let logo = top_left(a, 0);
    round_button_sized(out, logo, Icon::AppLogo, LOGO, ICON);
    out.hit(logo, Hit::Act(Action::SimpleStart));
    let save = top_left(a, 1);
    round_button(out, save, Icon::DownloadTray, if ui.unsaved(e) { ICON } else { SAVE_GREYED });
    out.hit(save, Hit::Act(Action::Save));
    let p = pill(a);
    // (the tips aren't built: left out where a phone's top row has no room for them)
    let tips = top_left(a, 2);
    if tips.right() < p.x {
        out.rect_a(tips, BUTTON_FILL, tips.h / 2.0);
        bulb(out, tips, 0x6A6A6A);
    }
    out.rect_a(p, BUTTON_FILL, p.h / 2.0);
    let mid = p.x + p.w / 2.0;
    for (i, (icon, cmd, can)) in
        [(Icon::Undo, Command::Undo, e.can_undo()), (Icon::Redo, Command::Redo, e.can_redo())].into_iter().enumerate()
    {
        let x = mid + PILL_ICONS * (i as f32 - 0.5);
        let r = R::new(x - PILL_ICONS / 2.0, p.y, PILL_ICONS, p.h);
        out.icon(r, icon, 20.0, if can { ICON } else { 0x6A6A6A });
        out.hit(r, Hit::Act(Action::Cmd(cmd)));
    }
    round_button(out, top_right(a, 1), Icon::ImageMaterial, 0x6A6A6A);
    let menu = top_right(a, 0);
    round_button(out, menu, Icon::MoreDots, ICON);
    out.hit(menu, Hit::Act(Action::SimpleMenu));

    tool_bar(out, ui, e, a);
    layer_strip(out, ui, e, a);
    sliders(
        out,
        e,
        [0, 1].map(|i| (track(a, i), value_box(a, i))),
        KNOB,
        1.0 / ui.density.max(0.1),
        ui.theme() == super::theme::ThemeKind::Light,
    );

    switch_button(out, switch_rect(a), Action::SimpleSwitch);

    match ui.card {
        Card::None | Card::Tools => {}
        Card::Brushes => brush_card(out, ui, e, a),
        Card::Colour => colour_card(out, ui, e, a),
        Card::Layer => layer_card(out, ui, e, a),
        Card::Start => start_sheet(out, ui, a),
        Card::SwitchAsk => switch_ask(out, ui, a),
    }
}

fn tool_bar(out: &mut Out, ui: &Ui, e: &Editor, a: R) {
    let bar = bar_rect(a);
    out.rect_a(bar, BAR_FILL, BAR_W / 2.0);
    out.hit(bar, Hit::Block);
    for (i, (icon, slot)) in TOOLS.iter().enumerate() {
        let r = tool_rect(a, i);
        let chosen = slot.is_some() && tool_of_slot(ui.slot) == Some(i as u8);
        out.icon(r, *icon, 22.0, if chosen { BLUE } else { ICON });
        out.hit(r, Hit::Act(Action::SimpleTool(i as u8)));
    }
    let y = bar.y + bar_spread(bar).1;
    out.rect(R::new(bar.x + 8.0, y, BAR_W - 16.0, 0.8), 0x555555);
    let clear = e.clear_colour();
    let lit = if clear {
        2
    } else if ui.sub_active {
        1
    } else {
        0
    };
    // the sub colour under the main one, then the clear one: each disc in a rim, blue round the
    // one drawn with
    let r = DISC / 2.0;
    let (main, sub) = ui.shown_colours(e);
    for (i, rgb) in [(1, sub), (0, main)] {
        let (cx, cy) = colour_mid(a, i);
        out.disc(cx, cy, r + RING, if lit == i { BLUE } else { RIM });
        out.disc(cx, cy, r, rgb.rgb_hex());
        out.hit(R::new(cx - r, cy - r, DISC, DISC), Hit::Act(Action::SimpleColour(i as u8)));
    }
    let (cx, cy) = colour_mid(a, 2);
    round_checker(out, cx, cy, r);
    out.ring(cx, cy, r + RING / 2.0, if lit == 2 { BLUE } else { RIM }, RING);
    out.hit(R::new(cx - r, cy - r, DISC, DISC).inset(-RING), Hit::Act(Action::SimpleColour(2)));
}

/// The clear colour's disc: a checker inside a circle `r` round (`cx`, `cy`), its grey cells cut
/// to the circle in thin strips (the rim drawn over hides their ends).
fn round_checker(out: &mut Out, cx: f32, cy: f32, r: f32) {
    const CELL: f32 = 3.2;
    const STRIP: f32 = 0.8;
    out.disc(cx, cy, r, 0xFFFFFF);
    let (x0, y0) = (cx - r, cy - r);
    let cells = (r * 2.0 / CELL).ceil() as usize;
    let strips = (r * 2.0 / STRIP).ceil() as usize;
    for k in 0..strips {
        let y = y0 + STRIP * k as f32;
        let dy = (y + STRIP / 2.0 - cy).abs();
        let half = (r * r - dy * dy).max(0.0).sqrt();
        let row = ((y - y0) / CELL) as usize;
        for col in (0..cells).filter(|c| (c + row) % 2 == 1) {
            let left = (x0 + CELL * col as f32).max(cx - half);
            let right = (x0 + CELL * (col + 1) as f32).min(cx + half);
            if right > left {
                out.rect(R::new(left, y, right - left, STRIP), 0xD2D2D2);
            }
        }
    }
}

fn layer_strip(out: &mut Out, ui: &mut Ui, e: &Editor, a: R) {
    let panel = layers::layer_panel(e);
    let rows: Vec<_> = if ui.simple_layers_folded { Vec::new() } else { panel.rows.iter().collect() };
    let strip = strip_rect(ui, a, rows.len());
    out.rect_a(R::new(strip.x, strip.y, strip.w + 20.0, strip.h), BAR_FILL, 12.0);
    out.hit(strip, Hit::Block);
    // the grabber beside it, at its middle height
    let (gw, gh, gap) = GRABBER;
    out.rect_a(R::new(strip.x - gap - gw, strip.y + (strip.h - gh) / 2.0, gw, gh), BAR_FILL, gw / 2.0);
    let x = strip.x + LAYERS_PAD;
    let plus = R::new(x, strip.y + PLUS_TOP, LAYER_BOX, PLUS_H);
    out.outline(plus, PLUS_RIM, 2.0, 8.0);
    // its folded corner at the foot's right
    let (leg, inset) = CORNER;
    let (cx, cy) = (plus.right() - inset, plus.bottom() - inset);
    half_square(out, R::new(cx - leg, cy - leg, leg, leg), cx + cy - leg, false, PLUS_RIM);
    out.icon(plus, Icon::AddPlain, 24.0, ICON);
    out.hit(plus, Hit::Act(Action::Layer(LayerAction::NewLayer)));
    let dots = R::new(x, strip.y + DOTS_TOP, LAYER_BOX, DOTS_H);
    out.outline(dots, DOTS_RIM, 2.0, 8.0);
    out.icon(dots, Icon::MoreDots, 18.0, ICON);
    out.hit(dots, Hit::Act(Action::SimpleLayerMenu));
    let view = thumbs_view(ui, strip);
    let off = thumbs_scrolled(ui, view, rows.len());
    ui.scroll.insert(ScrollId::SimpleThumbs, off);
    ui.extents.insert(ScrollId::SimpleThumbs, (THUMB_STEP * rows.len() as f32, view.h));
    out.hit(view, Hit::Scroll(ScrollId::SimpleThumbs));
    let scrolls = THUMB_STEP * rows.len() as f32 > view.h + 0.01;
    if scrolls {
        out.clip(view);
    }
    for (i, row) in rows.into_iter().enumerate() {
        let thumb = R::new(x, view.y + THUMB_STEP * i as f32 - off, LAYER_BOX, LAYER_BOX);
        if thumb.bottom() <= view.y || thumb.y >= view.bottom() {
            continue;
        }
        // a folder's layers: a line down the strip's edge for each folder they are in
        for d in 0..row.depth {
            out.vline(strip.x + 2.0 + NEST_STEP * d as f32, thumb.y, thumb.bottom(), NEST_LINE);
        }
        if row.selected {
            out.round(thumb, BLUE, 6.0);
        }
        out.round(thumb.inset(THUMB_FRAME), 0x000000, 4.0);
        let pic = thumb.inset(THUMB_FRAME + 0.8);
        if row.folder {
            out.round(pic, FOLDER_FILL, 4.0);
            out.icon(pic, Icon::Folder, 26.0, ICON);
        } else {
            out.checker(pic, 4.0, 0xFFFFFF, 0xCCCCCC);
            let id = images::THUMBNAIL + row.id;
            let v = ui.images.want(id, pic.w, pic.h, ui.density, e.revision(), 0.0);
            out.image(pic, id, v);
        }
        if !row.visible {
            out.rect_a(pic, HIDDEN_VEIL, 0.0);
        }
        out.hit(thumb, Hit::LayerRow(row.id));
        if row.folder {
            // its open or close mark at the thumbnail's foot (over the row's own hit)
            let mark = folder_mark(thumb);
            out.rect_a(mark, BUTTON_FILL, 3.0);
            out.icon(mark, if row.open { Icon::ChevronUp } else { Icon::ChevronDown }, 12.0, ICON);
            out.hit(mark, Hit::LayerFolder(row.id));
        }
    }
    if scrolls {
        out.unclip();
    }
    // the paper: a white sheet in a rim, cut at 45 degrees from its foot's left, a page mark in the cut
    let paper = R::new(x, view.bottom(), LAYER_BOX, PAPER_H);
    out.round(paper, PAPER_RIM, 6.0);
    out.round(paper.inset(2.0), 0x000000, 4.8);
    // (hidden, or a canvas without one: the canvas shows through, as a layer's clear parts)
    let sheet = e.document().paper;
    if sheet.present && sheet.visible {
        out.round(paper.inset(2.8), sheet.colour.rgb_hex(), 4.0);
    } else {
        out.checker(paper.inset(2.8), 4.0, 0xFFFFFF, 0xCCCCCC);
    }
    let inner = paper.inset(2.0);
    let c = paper.x + paper.bottom() - 2.4;
    half_square(out, inner, c, true, PAPER_RIM);
    out.clip(inner);
    out.line(inner.x - 4.0, c - inner.x + 4.0, inner.right() + 4.0, c - inner.right() - 4.0, 0x000000, 0.8);
    out.unclip();
    out.icon(R::new(paper.x + 4.0, paper.y + 4.0, 7.2, 7.2), Icon::Paper, 7.0, 0xD6D6D6);
    // (its colour can be changed there: the official help; GUESS: by one press, as nothing else can be
    // done with it)
    if sheet.present && !sheet.locked {
        out.hit(paper, Hit::Act(Action::PaperColour));
    }
    if ui.simple_phone() {
        // (measured: the phone's doesn't fold, the bar's button puts it away)
        return;
    }
    let chevron = R::new(x, paper.bottom(), LAYER_BOX, CHEVRON_H);
    out.icon(chevron, if ui.simple_layers_folded { Icon::ChevronDown } else { Icon::ChevronUp }, 16.0, 0x757575);
    out.hit(chevron, Hit::Act(Action::SimpleFoldLayers));
}

/// Fills the part of `r` on one side of the 45 degree line x + y = `c` (the side towards the top
/// left when `upper`) with `rgb`: a stroke as wide as `r` is round along the line, cut to `r`.
fn half_square(out: &mut Out, r: R, c: f32, upper: bool, rgb: u32) {
    let w = r.w + r.h;
    let k = (if upper { -w } else { w }) / 2.0 / std::f32::consts::SQRT_2;
    let (x0, x1) = (r.x - r.h - 1.0, r.right() + r.h + 1.0);
    out.clip(r);
    out.line(x0 + k, c - x0 + k, x1 + k, c - x1 + k, rgb, w);
    out.unclip();
}

/// The two sliders, each on its track and with its value box; `reach` is how tall a press finds them.
fn sliders(out: &mut Out, e: &Editor, at: [(R, R); 2], reach: f32, px: f32, light: bool) {
    let size = e.tool_size();
    let opacity = e.settings().ink.opacity / 100.0;
    for ((t, b), (id, at, text)) in at.into_iter().zip([
        (SliderId::SimpleSize, size_position(size), format!("{size:.1}")),
        (SliderId::SimpleOpacity, opacity, format!("{}", (opacity * 100.0).round())),
    ]) {
        let cy = t.y + t.h / 2.0;
        if id == SliderId::SimpleSize {
            size_wedge(out, t, cy, px);
        } else if light {
            light_opacity(out, t, cy);
        } else {
            let bar = R::new(t.x, cy - 5.0, t.w, 10.0);
            let r = bar.inset(-RIM_W);
            let (width, colour) = (RIM_W, LIGHT_RIM);
            out.shapes.push(Shape::Outline { x: r.x, y: r.y, w: r.w, h: r.h, colour, width, radius: 0.0 });
            out.clip(bar);
            out.checker(bar, 5.0, 0x969696, 0x737373);
            out.unclip();
        }
        let kx = t.x + t.w * at.clamp(0.0, 1.0);
        out.disc(kx, cy, KNOB / 2.0, 0xFFFFFF);
        out.shapes.push(Shape::Ring { x: kx, y: cy, r: (KNOB + RIM_W) / 2.0, colour: LIGHT_RIM, width: RIM_W });
        out.hit(R::new(t.x, cy - reach / 2.0, t.w, reach), Hit::Slider(id));
        out.round(b, BOX, b.h / 2.0);
        out.text(b, text, 11.0, 0xFFFFFF, Align::Centre);
    }
}

/// The opacity's track in the light interface (measured on a phone, 2.056 px a unit): round at both ends, a
/// checker darkening to the right.
fn light_opacity(out: &mut Out, t: R, cy: f32) {
    let (h, steps) = (11.0, 40);
    let bar = R::new(t.x, cy - h / 2.0, t.w, h);
    let r = bar.inset(-RIM_W / 2.0);
    out.shapes.push(Shape::Outline {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
        colour: LIGHT_RIM,
        width: RIM_W,
        radius: r.h / 2.0,
    });
    out.round(R::new(bar.x, bar.y, h, h), 0xE6E6E6, h / 2.0);
    out.round(R::new(bar.right() - h, bar.y, h, h), 0x8C8C8D, h / 2.0);
    let inside = R::new(bar.x + h / 2.0, bar.y, (bar.w - h).max(0.0), h);
    out.clip(inside);
    out.checker(inside, h / 2.0, 0xE6E6E6, 0xD4D4D4);
    let w = inside.w / steps as f32;
    for k in 0..steps {
        let a = 0x60 * k as u32 / steps as u32;
        out.rect_a(R::new(inside.x + w * k as f32, inside.y, w, h), a << 24, 0.0);
    }
    out.unclip();
}

/// The size slider's wedge (measured on the tablet, 2.5 px a unit): from 5 to 25 px tall, round at
/// its right end, white at 60 % (it reads `#ABABAB` over the surround and white over a white canvas),
/// with a soft shadow round it outside (about 12 % black at its edge, gone 7 px out) and, ours, a
/// thin rim ([`LIGHT_RIM`]). Its steps meet on whole pixels (`px` units), so no seam shows between them.
fn size_wedge(out: &mut Out, t: R, cy: f32, px: f32) {
    let (h0, h1) = WEDGE;
    let end = t.right() - h1 / 2.0;
    let height = |x: f32| h0 + (h1 - h0) * ((x - t.x) / (end - t.x).max(1.0)).clamp(0.0, 1.0);
    let snap = |x: f32| (x / px).round() * px;
    let steps = 60;
    let mut x0 = snap(t.x);
    for k in 1..=steps {
        let x1 = snap(t.x + (end - t.x) * k as f32 / steps as f32);
        let h = height((x0 + x1) / 2.0);
        out.rect_a(R::new(x0, cy - h / 2.0, x1 - x0, h), WEDGE_FILL, 0.0);
        x0 = x1;
    }
    // the round end: a disc's right half
    let cap = R::new(x0, cy - h1, h1, 2.0 * h1);
    out.clip(cap);
    out.rect_a(R::new(x0 - h1 / 2.0, cy - h1 / 2.0, h1, h1), WEDGE_FILL, h1 / 2.0);
    out.unclip();
    // the shadow and the rim, outside the wedge only: bands along its top and foot and round its end
    for (off, w, argb) in WEDGE_SHADOW.into_iter().chain([(RIM_W / 2.0, RIM_W, LIGHT_RIM)]) {
        for s in [-1.0f32, 1.0] {
            out.line_a(t.x, cy + s * (h0 / 2.0 + off), x0, cy + s * (h1 / 2.0 + off), argb, w);
        }
        out.clip(cap);
        out.shapes.push(Shape::Ring { x: x0, y: cy, r: h1 / 2.0 + off, colour: argb, width: w });
        out.unclip();
    }
}

/// The size wedge's heights at its ends, its fill, and its shadow's bands (from the wedge's edge
/// to the band's middle, the band's width, its colour).
pub(crate) const WEDGE: (f32, f32) = (2.0, 10.0);
pub(crate) const WEDGE_FILL: u32 = 0x99FF_FFFF;
/// The rim round the sliders' tracks and knobs (ours: white on white they can't be made out over a
/// white canvas; half black it stands out there and is hardly seen over the dark surround).
pub(crate) const LIGHT_RIM: u32 = 0x8000_0000;
pub(crate) const RIM_W: f32 = 1.0;
const WEDGE_SHADOW: [(f32, f32, u32); 3] = [(0.4, 0.8, 0x1C00_0000), (1.2, 0.8, 0x0E00_0000), (2.2, 1.2, 0x0400_0000)];

fn card_rect(a: R, h: f32) -> R {
    let w = CARD.1 - CARD.0;
    // on a screen too narrow for it beside the tool bar it moves over the bar (ours)
    let x = (a.x + CARD.0).min(a.right() - w).max(a.x);
    R::new(x, a.y + CARD.2, w, h)
}

/// The brush list's card: as measured, or as narrow and as short as a smaller window asks for.
pub fn brush_card_rect(a: R) -> R {
    let w = (CARD.1 - CARD.0).min(a.w - CARD.0 - CARD_SIDE).max(CATEGORY_W * 2.0);
    R::new(a.x + CARD.0, a.y + CARD.2, w, CARD_H.min(a.h - CARD.2 - CARD_BELOW).max(SUB_STEP))
}

/// The brush list's category `i` in `card`: the measured places from `first` down, closer together where the card is
/// too short for them.
fn category_rect(card: R, i: usize, first: f32) -> R {
    let (first, step) = if card.h >= first + CATEGORY_STEP * CATEGORIES.len() as f32 {
        (first, CATEGORY_STEP)
    } else {
        (6.0, (card.h - 12.0) / CATEGORIES.len() as f32)
    };
    R::new(card.x, card.y + first + step * i as f32, CATEGORY_W, step)
}

fn brush_card(out: &mut Out, ui: &mut Ui, e: &Editor, a: R) {
    // a press on the canvas closes it
    out.hit(a, Hit::Act(Action::SimpleCloseCard));
    let card = brush_card_rect(a);
    out.rect_a(card, CARD_FILL, 12.0);
    out.hit(card, Hit::Block);
    categories(out, ui, card, CATEGORY_FIRST - 37.0);
    sub_list(out, ui, e, card, CATEGORY_W, 10.0);
}

/// The brush list's categories down the left of `card`, the first's top `first` under the card's.
fn categories(out: &mut Out, ui: &Ui, card: R, first: f32) {
    for (i, (name, slot)) in CATEGORIES.iter().enumerate() {
        let r = category_rect(card, i, first);
        let mid = r.y + r.h / 2.0;
        let s = palettes::SLOTS.get(usize::from(*slot));
        let built = s.is_some_and(|s| s.tool.is_some());
        let rgb = if ui.slot == *slot {
            BLUE
        } else if built {
            ICON
        } else {
            0x6A6A6A
        };
        if let Some(s) = s {
            out.icon(R::new(r.x, mid - 29.5, r.w, 36.0), s.icon, 24.0, rgb);
        }
        out.text(R::new(r.x, mid + 6.5, r.w, 16.0), *name, 10.0, rgb, Align::Centre);
        if built {
            out.hit(r, Hit::Act(Action::SimpleCategory(*slot)));
        }
    }
}

/// One of the sub tools the brush list shows: its name, its stroke's picture or (a tool that lays no
/// strokes) its icon, what a press on it does, whether it is the one in hand.
pub(crate) struct SubRow<'a> {
    pub name: String,
    /// The sub tool whose stroke is shown.
    pub stroke: Option<&'a SubTool>,
    pub icon: Icon,
    pub hit: Hit,
    pub chosen: bool,
}

/// The sub tools of the tool in hand, those of all its groups one after the other: a group has no
/// name or button in Simple Mode (seen on the phone: the sketch tools' one list holds what Studio Mode
/// keeps in two groups).
pub(crate) fn sub_rows<'a>(ui: &Ui, e: &'a Editor) -> Vec<SubRow<'a>> {
    let mode = palettes::slot_mode(ui.slot);
    if mode != ToolMode::Draw {
        let row = |(i, (name, icon)): (usize, (String, Icon))| {
            let chosen = i == usize::from(ui.mode_sub);
            SubRow { name, stroke: None, icon, hit: Hit::SubTool(i as u16), chosen }
        };
        return palettes::mode_subs(ui, mode).into_iter().enumerate().map(row).collect();
    }
    let icon = palettes::SLOTS.get(usize::from(ui.slot)).map_or(Icon::ToolBrush, |s| s.icon);
    let Some(tool) = e.tools().tool() else { return Vec::new() };
    let mut rows = Vec::new();
    for (g, group) in tool.groups.iter().enumerate() {
        let own = g == tool.selected;
        for (i, sub) in group.sub_tools.iter().enumerate() {
            rows.push(SubRow {
                name: sub.name.clone(),
                stroke: palettes::draws_strokes(sub).then_some(sub),
                icon: palettes::sub_tool_icon(sub.op.as_ref(), icon),
                // (the group in hand's as in Studio Mode: held they are dragged to another place in it)
                hit: if own { Hit::SubTool(i as u16) } else { Hit::Act(Action::SimpleSub(g as u16, i as u16)) },
                chosen: own && i == group.selected,
            });
        }
    }
    rows
}

/// Where the brush list opens: at its top, or with the sub tool in hand under two others when it is
/// further down.
pub(crate) fn scroll_to_chosen(ui: &Ui, e: &Editor) -> f32 {
    let at = sub_rows(ui, e).iter().position(|r| r.chosen).unwrap_or(0);
    SUB_STEP * at.saturating_sub(2) as f32
}

/// The sub tools' boxes right of the categories in `card`, `left` from its left and `side` from its right.
fn sub_list(out: &mut Out, ui: &mut Ui, e: &Editor, card: R, left: f32, side: f32) {
    let rows = sub_rows(ui, e);
    let x = card.x + left;
    let w = card.right() - side - x;
    // the boxes scroll under the card's edges when they don't all fit
    let id = ScrollId::SimpleBrushes;
    let content = SUB_FIRST + SUB_STEP * rows.len() as f32 + SUB_FOOT - (SUB_STEP - SUB_H);
    ui.extents.insert(id, (content, card.h));
    let off = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, (content - card.h).max(0.0));
    ui.scroll.insert(id, off);
    let list = R::new(x, card.y, card.right() - x, card.h);
    out.hit(list, Hit::Scroll(id));
    out.clip(list);
    for (i, row) in rows.into_iter().enumerate() {
        let r = R::new(x, card.y - off + SUB_FIRST + SUB_STEP * i as f32, w, SUB_H);
        let shown = R::new(r.x, r.y.max(list.y), r.w, r.bottom().min(list.bottom()) - r.y.max(list.y));
        if shown.h <= 0.0 {
            continue;
        }
        out.round(r, CARD_ROW, 8.0);
        // the stroke it draws, under its name
        if let Some(sub) = row.stroke {
            let area = images::ROW_AREA;
            let k = ((r.w - 4.0) / area.0).min(SUB_STROKE.1 / area.1);
            let p = R::new(r.x + (r.w - area.0 * k) / 2.0, r.y + SUB_STROKE.0, area.0 * k, area.1 * k);
            // (its stroke dark on the light interface's white box)
            let dark = if ui.theme() == super::theme::ThemeKind::Light { images::ROW_DARK } else { 0 };
            if sub.settings.tip.is_missing() {
                out.text(images::unread_words(p), images::UNREAD_TIP, 11.0, ICON, Align::Left);
            } else {
                let id = images::sub_tool_picture(images::PREVIEW, sub);
                let v = ui.images.want_stroke(id, p.w, p.h, ui.density, sub, ui.density * k, dark);
                out.image(p, id, v);
            }
        } else {
            out.icon(R::new(r.x, r.y + SUB_STROKE.0, r.w, SUB_STROKE.1), row.icon, 24.0, ICON);
        }
        if row.chosen {
            out.outline(r, BLUE, 2.0, 8.0);
        }
        out.text(R::new(r.x + 8.0, r.y + 4.0, r.w - 16.0, 16.0), row.name, 11.0, ICON, Align::Left);
        out.hit(shown, row.hit);
    }
    out.unclip();
}

/// Where the selection launcher and the other small bars over the canvas `w` units wide may stand
/// in Simple Mode: between the tool bar and the layer strip, the top row and the sliders; where that
/// is too narrow for them, between the tool bar's foot and the sliders (ours).
pub(crate) fn launcher_room(ui: &Ui, w: f32, h: f32) -> R {
    let a = ui.area;
    if ui.simple_phone() {
        return phone::launcher_room(ui, w, h);
    }
    let foot = a.bottom() - sliders_up(a) - KNOB;
    let (left, right) = (a.x + BAR_X + BAR_W + CARD_SIDE, a.right() - LAYERS_W - CARD_SIDE);
    if right - left >= w {
        let top = a.y + TOP + BUTTON + CARD_SIDE;
        return R::new(left, top, right - left, (foot - top).max(h));
    }
    let top = (bar_rect(a).bottom() + 4.0).min(foot - h).max(a.y);
    R::new(a.x, top, a.w, h)
}

/// The colour card's place: under the top row, beside the tool bar.
pub fn colour_card_rect(a: R) -> R {
    card_rect(a, COLOUR_CARD_H.min(a.h - CARD.2 - CARD_BELOW))
}

/// The colour card's ring and its square, from the card's place.
pub fn ring_rect(card: R) -> R {
    let (cx, cy) = (card.x + RING_MID.0, card.y + RING_MID.1);
    R::new(cx - RING_OUTER, cy - RING_OUTER, RING_OUTER * 2.0, RING_OUTER * 2.0)
}
pub fn square_rect(card: R) -> R {
    ring_rect(card).centred(SV_SIDE, SV_SIDE)
}

/// Where the hue marker sits for `hue`: on the band's middle line, round the ring's middle.
pub fn hue_marker(card: R, hue: f32) -> (f32, f32) {
    let ring = ring_rect(card);
    let a = images::hue_angle(hue).to_radians();
    let mid = RING_OUTER - RING_BAND / 2.0;
    (ring.x + RING_OUTER + mid * a.cos(), ring.y + RING_OUTER + mid * a.sin())
}

/// Where the colour marker sits in the square: saturation across, value up.
pub fn colour_marker(card: R, s: f32, v: f32) -> (f32, f32) {
    let sq = square_rect(card);
    (sq.x + s.clamp(0.0, 1.0) * sq.w, sq.y + (1.0 - v.clamp(0.0, 1.0)) * sq.h)
}

fn marker(out: &mut Out, (x, y): (f32, f32), rgb: u32) {
    out.disc(x, y, MARKER, 0xFFFFFF);
    out.disc(x, y, MARKER - MARKER_RIM, rgb);
}

fn colour_card(out: &mut Out, ui: &mut Ui, e: &Editor, a: R) {
    out.hit(a, Hit::Act(Action::SimpleCloseCard));
    let card = colour_card_rect(a);
    out.rect_a(card, CARD_FILL, 12.0);
    out.hit(card, Hit::Block);
    // the point at the card's left, at the colour it sets
    let py = colour_mid(a, usize::from(ui.sub_active)).1;
    for k in 0..9 {
        let x = card.x - 9.0 + k as f32 + 0.5;
        out.vline(x, py - k as f32, py + k as f32, 0x202020);
    }
    let c = e.colour();
    let now = c.rgb_hex();
    let hex = R::new(card.x + HEX.0, card.y + HEX.1 - 10.0, 64.0, 20.0);
    out.text(hex, format!("#{now:06X}"), 13.0, ICON, Align::Left);
    let pencil = R::new(hex.right(), hex.y, 20.0, 20.0);
    out.icon(pencil, Icon::PenEdit, 14.0, ICON);
    colour_parts(out, ui, e, card, (card.x + TABS_LEFT, TAB_W * 2.0));
}

/// The colour card's ring and square, and under them its tabs, colour set and sliders, `wide` (their
/// left and width; the measured ones on a tablet) across.
fn colour_parts(out: &mut Out, ui: &mut Ui, e: &Editor, card: R, wide: (f32, f32)) {
    let (left, across) = wide;
    let tab_w = across / 2.0;
    let c = e.colour();
    let now = c.rgb_hex();
    // the ring round the square (the hue rising clockwise, red at the upper left)
    let ring = ring_rect(card);
    let v = ui.images.want(images::RING, ring.w, ring.h, ui.density, 1, RING_BAND / RING_OUTER);
    out.image(ring, images::RING, v);
    out.hit(ring, Hit::ColourRing);
    let square = square_rect(card);
    let hue = ui.hue;
    let v = ui.images.want(images::SQUARE, square.w, square.h, ui.density, (hue * 10.0) as u64, hue);
    out.image(square, images::SQUARE, v);
    out.hit(square, Hit::ColourSquare);
    let (_, sat, val) = c.to_hsv();
    marker(out, hue_marker(card, hue), Rgba::from_hsv(hue, 1.0, 1.0, 1.0).rgb_hex());
    marker(out, colour_marker(card, sat, val), now);
    // the tabs: the colour set, or the sliders
    let line = card.y + TABS_LINE;
    out.hline(left, left + across, line, RIM);
    for (i, name) in COLOUR_TABS.iter().enumerate() {
        let x = left + tab_w * i as f32;
        let on = usize::from(ui.simple_colour_tab) == i;
        let label = R::new(x, card.y + TABS_MID - 10.0, tab_w, 20.0);
        out.text(label, *name, 12.0, if on { BLUE } else { ICON }, Align::Centre);
        if on {
            out.rect(R::new(x, line - 1.0, tab_w - TAB_BLUE_LESS, 2.0), BLUE);
        }
        out.hit(R::new(x, label.y - 8.0, tab_w, line - label.y + 8.0), Hit::Act(Action::SimpleColourTab(i as u8)));
    }
    if ui.simple_colour_tab == 1 {
        colour_sliders(out, ui, e, card, wide);
        return;
    }
    let foot = TILES_BOTTOM.min(card.h - TILES_TO_FOOT);
    let body = R::new(left, card.y + SET_HEAD.0, across, foot + 2.0 - SET_HEAD.0);
    // the colour set: its header, then its tiles eight to a row (they scroll under the header)
    let colours = e.colours();
    let Some(set) = colours.sets.get(colours.current) else { return };
    out.round(body, SET_FILL, 8.0);
    out.outline(body, RIM, 1.0, 8.0);
    let head = R::new(body.x, body.y, body.w, SET_HEAD.1);
    out.icon(R::new(left + SET_HEAD.2 - TABS_LEFT - 10.0, head.y, 20.0, head.h), Icon::Menu, 16.0, ICON);
    let words = left + SET_HEAD.3 - TABS_LEFT;
    out.text(R::new(words, head.y, 200.0, head.h), set.name.clone(), 12.0, ICON, Align::Left);
    let tile = (across - 2.0) / 8.0;
    let view = R::new(left + 1.0, card.y + TILES_TOP, tile * 8.0, (foot - TILES_TOP).max(0.0));
    let id = ScrollId::SimpleTiles;
    let content = TILE.1 * set.colours.len().div_ceil(8) as f32;
    ui.extents.insert(id, (content, view.h));
    let off = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, (content - view.h).max(0.0));
    ui.scroll.insert(id, off);
    out.hit(view, Hit::Scroll(id));
    out.clip(view);
    for (i, c) in set.colours.iter().enumerate() {
        let (col, row) = ((i % 8) as f32, (i / 8) as f32);
        let r = R::new(view.x + col * tile, view.y + row * TILE.1 - off, tile, TILE.1);
        if r.bottom() <= view.y {
            continue;
        }
        if r.y >= view.bottom() {
            break;
        }
        out.rect(r, *c);
        out.hit(r.intersect(&view), Hit::Swatch(i as u16));
    }
    out.unclip();
}

/// The colour card's slider tab (from the card's top left; measured with the hue's row showing,
/// the rows under it a slider bar's height and padding apart): the HSV / RGB toggle's pills (the
/// first's left, their top, width, height and the gap between); each row's name (left, middle
/// line), track (left, right, middle line, height, its rim), knob (size, and how far in from the
/// track's ends its middle stops) and value box (left, width, height, middle line), each row this
/// far under the one before; colours.
pub const TOGGLE: (f32, f32, f32, f32, f32) = (9.0, 322.4, 171.0, 28.0, 8.0);
const ROW_NAME: (f32, f32) = (20.2, 390.6);
pub const ROW_TRACK: (f32, f32, f32) = (9.4, 287.0, 410.0);
const ROW_TRACK_H: f32 = 7.2;
const ROW_TRACK_RIM: f32 = 1.2;
pub const ROW_KNOB: (f32, f32) = (16.8, 8.4);
pub const ROW_BOX: (f32, f32, f32, f32) = (306.0, 52.0, 28.0, 405.1);
pub const ROW_STEP: f32 = 56.0;
const TOGGLE_OFF: u32 = 0x525252;
const TOGGLE_OFF_WORDS: u32 = 0xD6D6D6;
const TOGGLE_ON_FILL: u32 = 0x212121;
const TRACK_RIM: u32 = 0xE0E0E0;

/// One row of the colour card's slider tab: its name, its track's picture, its slider, where its
/// knob sits (0 to 1), the knob's colour and the number shown.
pub type SliderRow = (&'static str, u64, SliderId, f32, u32, f32);

/// The slider tab's rows for colour `c` (with the hue `hue` kept while it is grey): red, green and
/// blue (0 to 255), or hue (0 to 360), saturation and value (0 to 100).
pub fn slider_rows(rgb: bool, c: Rgba, hue: f32) -> [SliderRow; 3] {
    let now = c.rgb_hex();
    if rgb {
        let row = |name, id, s, v: f32| (name, id, s, v, now, (v * 255.0).round());
        return [
            row("Red", images::RED_TRACK, SliderId::Red, c.r),
            row("Green", images::GREEN_TRACK, SliderId::Green, c.g),
            row("Blue", images::BLUE_TRACK, SliderId::Blue, c.b),
        ];
    }
    let (_, s, v) = c.to_hsv();
    let pure = Rgba::from_hsv(hue, 1.0, 1.0, 1.0).rgb_hex();
    [
        ("Hue", images::HUE_TRACK, SliderId::Hue, hue / 360.0, pure, hue.round() % 360.0),
        ("Saturation", images::SATURATION_TRACK, SliderId::Saturation, s, now, (s * 100.0).round()),
        ("Value", images::VALUE_TRACK, SliderId::Value, v, now, (v * 100.0).round()),
    ]
}

/// The slider tab's room under the tabs' line in `card` (it scrolls when the card is too short
/// for it) and how tall what is in it is.
pub fn sliders_view(card: R) -> (R, f32) {
    let top = TABS_LINE + 1.0;
    let view = R::new(card.x, card.y + top, card.w, (card.h - top - TILES_TO_FOOT).max(0.0));
    let last = ROW_BOX.3 + ROW_STEP * 2.0 + ROW_BOX.2 / 2.0;
    (view, last + TILES_TO_FOOT - top)
}

/// The colour card's slider tab: the HSV / RGB toggle, then a row for each slider.
fn colour_sliders(out: &mut Out, ui: &mut Ui, e: &Editor, card: R, (left, across): (f32, f32)) {
    // the measured places count from the card's left; what stands at their right moves with the width
    let from = left - TABS_LEFT;
    let wider = across - TAB_W * 2.0;
    let (view, content) = sliders_view(card);
    let id = ScrollId::SimpleSliders;
    ui.extents.insert(id, (content, view.h));
    let off = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, (content - view.h).max(0.0));
    ui.scroll.insert(id, off);
    out.hit(view, Hit::Scroll(id));
    out.clip(view);
    let top = card.y - off;
    // the toggle: the chosen kind outlined in blue, the other grey
    let (x0, ty, tw, th, gap) = TOGGLE;
    for (i, (name, rgb)) in [("HSV", false), ("RGB", true)].into_iter().enumerate() {
        let tw = tw + wider / 2.0;
        let r = R::new(from + x0 + (tw + gap) * i as f32, top + ty, tw, th);
        let on = ui.simple_rgb == rgb;
        if on {
            out.round(r, TOGGLE_ON_FILL, th / 2.0);
            out.outline(r, BLUE, 2.0, th / 2.0);
        } else {
            out.round(r, TOGGLE_OFF, th / 2.0);
        }
        out.text(r, name, 12.0, if on { BLUE } else { TOGGLE_OFF_WORDS }, Align::Centre);
        out.hit(r, Hit::Act(Action::SimpleRgb(rgb)));
    }
    // the rows: a name over a rimmed track, its knob, its number in a box at the right
    let c = e.colour();
    let key = (u64::from(c.rgb_hex()) << 16) | (ui.hue as u64);
    let (tl, tr, tm) = ROW_TRACK;
    let (knob, stop) = ROW_KNOB;
    let (bx, bw, bh, bm) = ROW_BOX;
    for (i, (name, picture, slider, at, fill, shown)) in slider_rows(ui.simple_rgb, c, ui.hue).into_iter().enumerate() {
        let y = top + ROW_STEP * i as f32;
        out.text(R::new(from + ROW_NAME.0, y + ROW_NAME.1 - 10.0, 200.0, 20.0), name, 14.0, 0xFFFFFF, Align::Left);
        let cy = y + tm;
        let track = R::new(from + tl, cy - ROW_TRACK_H / 2.0, tr + wider - tl, ROW_TRACK_H);
        out.round(track, TRACK_RIM, ROW_TRACK_H / 2.0);
        let inner = track.inset(ROW_TRACK_RIM);
        let v = ui.images.want(picture, inner.w, inner.h, ui.density, key, 0.0);
        out.image(inner, picture, v);
        let span = R::new(track.x + stop, cy - bh / 2.0, track.w - stop * 2.0, bh);
        let kx = span.x + span.w * at.clamp(0.0, 1.0);
        out.disc(kx, cy, knob / 2.0, TRACK_RIM);
        out.disc(kx, cy, knob / 2.0 - 1.0, fill);
        out.hit(span, Hit::Slider(slider));
        let b = R::new(from + bx + wider, y + bm - bh / 2.0, bw, bh);
        out.round(b, TOGGLE_OFF, bh / 2.0);
        out.text(b, format!("{shown:.0}"), 15.0, 0xFFFFFF, Align::Centre);
    }
    out.unclip();
}

/// The start sheet (from its top left; it sits in the window's middle): its size and fill; the
/// title's left and middle line, the close mark's middle; the tabs' first left, width and labels'
/// middle line, the blue line under the chosen one (top, inset); the tiles' left, top, side and
/// step, the strip's right end; the preview's box, the labels' and sizes' middle lines; "Continue
/// drawing"'s middle line and its two buttons' left and right ends and height; the recent
/// drawings' first top and step.
pub const SHEET: (f32, f32) = (576.0, 440.4);
const SHEET_FILL: u32 = 0x212121;
const SHEET_TITLE: (f32, f32) = (19.0, 29.4);
const SHEET_CLOSE: (f32, f32) = (542.0, 29.4);
pub const SHEET_TABS: (f32, f32, f32) = (15.0, 91.0, 65.4);
const SHEET_TAB_LINE: (f32, f32) = (82.4, 3.0);
pub const SHEET_TILES: (f32, f32, f32, f32) = (18.0, 96.0, 102.0, 122.0);
const SHEET_TILES_END: f32 = 558.0;
const SHEET_TILE_FILL: u32 = 0x525252;
pub const SHEET_PREVIEW: f32 = 74.8;
const SHEET_LABEL: f32 = 209.8;
const SHEET_SIZE: f32 = 226.2;
const SHEET_CONTINUE: f32 = 273.8;
pub const SHEET_BUTTONS: [(f32, f32); 2] = [(312.0, 428.0), (442.0, 558.0)];
const SHEET_BUTTON_H: f32 = 27.6;
const SHEET_RECENT: (f32, f32) = (300.0, 28.0);

/// The start sheet's tabs.
pub const START_TABS: [&str; 6] = ["Illustration", "Webtoon", "Comic", "Animation", "My presets", "History"];

/// A tile of the start sheet's strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartTile {
    /// A new canvas from a picture.
    FromImage,
    /// The new canvas dialog, to set any size.
    Custom,
    /// A new canvas this many pixels across and down.
    Size { name: String, width: u32, height: u32 },
}

/// The tiles of start sheet tab `tab` for a screen `screen` pixels across and down, the size
/// last made (`last`): Illustration's from the screen (its size, a square and 4:3 on its short
/// side, as measured); the history's the size last made; the other tabs' presets aren't noted yet.
pub fn start_tiles(tab: u8, screen: (f32, f32), last: Option<(u32, u32)>) -> Vec<StartTile> {
    let (w, h) = (screen.0.round().max(1.0) as u32, screen.1.round().max(1.0) as u32);
    let short = w.min(h);
    let mut out = vec![StartTile::FromImage, StartTile::Custom];
    match tab {
        0 => {
            out.push(StartTile::Size { name: "Screen size".into(), width: w, height: h });
            out.push(StartTile::Size { name: "Square".into(), width: short, height: short });
            out.push(StartTile::Size { name: "4:3".into(), width: short, height: short * 3 / 4 });
        }
        5 => {
            out.retain(|t| *t != StartTile::FromImage);
            if let Some((width, height)) = last {
                out.push(StartTile::Size { name: "Last".into(), width, height });
            }
        }
        _ => {}
    }
    out
}

/// The start sheet's place: in the window's middle.
pub fn sheet_rect(a: R) -> R {
    a.centred(SHEET.0, SHEET.1)
}

/// A size's preview in a tile: as wide and tall as the size's shape allows in the preview box.
pub fn preview_size(width: u32, height: u32) -> (f32, f32) {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let k = SHEET_PREVIEW / w.max(h);
    (w * k, h * k)
}

fn start_sheet(out: &mut Out, ui: &Ui, a: R) {
    // a press outside leaves it open (it is closed by its mark)
    out.hit(a, Hit::Block);
    let sheet = sheet_rect(a);
    out.round(sheet, SHEET_FILL, 12.0);
    let title = R::new(sheet.x + SHEET_TITLE.0, sheet.y + SHEET_TITLE.1 - 14.0, 300.0, 28.0);
    out.text(title, "New canvas", 20.0, 0xFFFFFF, Align::Left);
    let close = R::new(sheet.x + SHEET_CLOSE.0 - 16.0, sheet.y + SHEET_CLOSE.1 - 16.0, 32.0, 32.0);
    out.icon(close, Icon::Close, 18.0, 0xFFFFFF);
    out.hit(close, Hit::Act(Action::SimpleCloseCard));
    let (tx, tw, ty) = SHEET_TABS;
    for (i, name) in START_TABS.iter().enumerate() {
        let r = R::new(sheet.x + tx + tw * i as f32, sheet.y + ty - 14.0, tw, 28.0);
        let on = usize::from(ui.simple_start_tab) == i;
        out.text(r, *name, 12.0, if on { BLUE } else { 0xFFFFFF }, Align::Centre);
        if on {
            let (top, inset) = SHEET_TAB_LINE;
            out.rect(R::new(r.x + inset, sheet.y + top, tw - inset * 2.0, 2.0), BLUE);
        }
        out.hit(
            R::new(r.x, r.y, r.w, sheet.y + SHEET_TAB_LINE.0 + 2.0 - r.y),
            Hit::Act(Action::SimpleStartTab(i as u8)),
        );
    }
    let tiles = start_tiles(ui.simple_start_tab, ui.window, ui.last_new.as_ref().map(|n| (n.width, n.height)));
    let (lx, top, side, step) = SHEET_TILES;
    out.clip(R::new(sheet.x + lx, sheet.y + top, SHEET_TILES_END - lx, SHEET_SIZE + 10.0 - top));
    for (i, tile) in tiles.iter().enumerate() {
        let r = R::new(sheet.x + lx + step * i as f32, sheet.y + top, side, side);
        out.round(r, SHEET_TILE_FILL, 6.0);
        let (label, size) = match tile {
            StartTile::FromImage => {
                out.icon(r, Icon::Open, 40.0, 0xE0E0E0);
                ("Create from image".to_owned(), None)
            }
            StartTile::Custom => {
                out.icon(r, Icon::New, 40.0, 0xE0E0E0);
                ("Custom size".to_owned(), None)
            }
            StartTile::Size { name, width, height } => {
                let (pw, ph) = preview_size(*width, *height);
                out.rect(r.centred(pw, ph), 0xFFFFFF);
                (name.clone(), Some(format!("{width} x {height}px")))
            }
        };
        let mid = |y: f32, h: f32| R::new(r.x - step / 2.0 + side / 2.0, sheet.y + y - h / 2.0, step, h);
        out.text(mid(SHEET_LABEL, 16.0), label, 11.0, 0xFFFFFF, Align::Centre);
        if let Some(size) = size {
            out.text(mid(SHEET_SIZE, 14.0), size, 9.0, 0xFFFFFF, Align::Centre);
        }
        if r.x < sheet.x + SHEET_TILES_END {
            out.hit(
                r.intersect(&R::new(r.x, r.y, sheet.x + SHEET_TILES_END - r.x, r.h)),
                Hit::Act(Action::SimpleTile(i as u8)),
            );
        }
    }
    out.unclip();
    // another drawing: a file, or one of the recent ones under the buttons
    let cy = sheet.y + SHEET_CONTINUE;
    out.text(R::new(sheet.x + SHEET_TITLE.0, cy - 14.0, 280.0, 28.0), "Continue drawing", 17.0, 0xFFFFFF, Align::Left);
    for ((l, r), (name, icon)) in SHEET_BUTTONS.iter().zip([("Import", Icon::Open), ("Projects", Icon::Folder)]) {
        let b = R::new(sheet.x + l, cy - SHEET_BUTTON_H / 2.0, r - l, SHEET_BUTTON_H);
        out.outline(b, 0xE0E0E0, 1.2, b.h / 2.0);
        out.icon(R::new(b.x + 14.0, b.y, 16.0, b.h), icon, 13.0, 0xE0E0E0);
        out.text(R::new(b.x + 30.0, b.y, b.w - 36.0, b.h), name, 12.0, 0xFFFFFF, Align::Centre);
        out.hit(b, Hit::Act(Action::Open));
    }
    let (first, row) = SHEET_RECENT;
    for (i, recent) in ui.recent.iter().enumerate() {
        let r = R::new(sheet.x + SHEET_TITLE.0, sheet.y + first + row * i as f32, SHEET.0 - SHEET_TITLE.0 * 2.0, row);
        if r.bottom() > sheet.bottom() - 8.0 {
            break;
        }
        out.text(r, recent.stem().to_owned(), 12.0, ICON, Align::Left);
        out.hit(r, Hit::Act(Action::OpenRecent(i as u8)));
    }
}

/// The layer settings card (left of the layer strip, centred on the chosen layer's thumbnail and
/// pointing at it; measured in a landscape window, from its top left): its width, its gap to the
/// strip, its height (the most: what doesn't fit scrolls), its corners, the point's reach, the
/// room kept to the window's edges; the name's middle line, its size, the pencil's gap and size;
/// the blending mode's pill (left, top, width, height) and its corners; the opacity slider's
/// middle line, its track (left, right, height: the knob's middle stops half the height in from
/// the ends) and its value box (left, width, height); the action rows' first middle line and
/// step, their icons' middle and words' left; the room under the last row.
pub const LAYER_CARD_W: f32 = 353.6;
const LAYER_CARD_GAP: f32 = 11.6;
pub const LAYER_CARD_H: f32 = 315.2;
const LAYER_CARD_RADIUS: f32 = 8.0;
pub const LAYER_CARD_POINT: f32 = 9.6;
const LAYER_CARD_MARGIN: f32 = 8.0;
const LAYER_NAME: (f32, f32, f32, f32) = (38.6, 17.0, 8.0, 14.0);
pub const LAYER_PILL: (f32, f32, f32, f32) = (39.2, 74.0, 275.8, 25.0);
const LAYER_PILL_RADIUS: f32 = 9.0;
pub const LAYER_SLIDER: f32 = 125.0;
pub const LAYER_TRACK: (f32, f32, f32) = (48.0, 248.0, 10.0);
pub const LAYER_VALUE: (f32, f32, f32) = (261.8, 53.2, 16.8);
pub const LAYER_ROW: (f32, f32) = (175.0, 36.3);
const LAYER_ROW_X: (f32, f32) = (55.2, 74.2);
const LAYER_CARD_FOOT: f32 = 12.0;
/// Its colours: the card, the pill and value box, the pencil; the opacity track's checker (8 by 5
/// cells) and the grey it fades into from none at the left to full at the right; a greyed row.
const LAYER_CARD_FILL: u32 = 0x212121;
const LAYER_GREY: u32 = 0x525252;
const PENCIL: u32 = 0xE0E0E0;
const FADE_CELLS: (f32, f32, u32, u32) = (8.0, 5.0, 0xFAFAFA, 0xDCDCDC);
const FADE_INTO: u32 = 0x717171;
const ROW_GREYED: u32 = 0x6A6A6A;

/// One of the layer settings card's action rows: its icon, its words, what a press on it does
/// (none: greyed) and whether what it sets is on (shown blue).
#[derive(Clone, Debug, PartialEq)]
pub struct CardRow {
    pub icon: Icon,
    pub words: &'static str,
    pub hit: Option<Hit>,
    pub on: bool,
}

/// The layer settings card's action rows for the chosen layer, top to bottom: shown or hidden,
/// cleared, deleted (greyed where the layer can't go), clipped to the layer below, its
/// transparent pixels locked, merged into the layer below (measured: the first four, more under them).
pub fn layer_rows(e: &Editor) -> Vec<CardRow> {
    let id = e.layer();
    let Some(layer) = e.document().layer(id) else { return Vec::new() };
    let deletable = layers::layer_panel(e).buttons.iter().any(|b| b.action == LayerAction::Delete && b.enabled);
    let row = |icon, words, hit: Hit, on| CardRow { icon, words, hit: Some(hit), on };
    vec![
        row(Icon::Eye, if layer.visible { "Hide Layer" } else { "Show Layer" }, Hit::LayerEye(id), false),
        row(Icon::Clear, "Clear Layer", Hit::Act(Action::Clear), false),
        CardRow {
            hit: deletable.then_some(Hit::Act(Action::Layer(LayerAction::Delete))),
            ..row(Icon::Delete, "Delete Layer", Hit::Block, false)
        },
        row(Icon::Clip, "Clip to Layer Below", Hit::Act(Action::Layer(LayerAction::Clip)), layer.clip),
        row(
            Icon::LockAlpha,
            "Lock Transparent Pixels",
            Hit::Act(Action::Layer(LayerAction::LockAlpha)),
            layer.lock_alpha,
        ),
        // (GUESS: its place, under the captured rows)
        CardRow {
            hit: e.can_merge_down().then_some(Hit::Act(Action::Layer(LayerAction::MergeDown))),
            ..row(Icon::MergeDown, "Merge with Layer Below", Hit::Block, false)
        },
    ]
}

/// The layer settings card's place, for the chosen layer's thumbnail `thumb` in window `a`: left
/// of the strip, centred on the thumbnail's middle (kept inside the window), as tall as the
/// window lets it be up to the measured height.
pub fn layer_card_rect(a: R, thumb: R) -> R {
    let h = LAYER_CARD_H.min(a.h - LAYER_CARD_MARGIN * 2.0).max(0.0);
    // (narrower on a phone: ours)
    let w = LAYER_CARD_W.min(a.w - LAYERS_W - LAYER_CARD_GAP - LAYER_CARD_MARGIN);
    let x = a.right() - LAYERS_W - LAYER_CARD_GAP - w;
    let mid = thumb.y + thumb.h / 2.0;
    let y = (mid - h / 2.0).min(a.bottom() - LAYER_CARD_MARGIN - h).max(a.y + LAYER_CARD_MARGIN);
    R::new(x, y, w, h)
}

/// How tall the layer settings card's content is with `rows` action rows (it scrolls past the
/// card's height).
pub fn layer_card_content(rows: usize) -> f32 {
    LAYER_ROW.0 + LAYER_ROW.1 * (rows as f32 - 0.5) + LAYER_CARD_FOOT
}

/// Where the layer settings card's opacity knob's middle sits for an opacity of `t` (0 to 1), from
/// the card's left, the card `narrower` than the measured one by that much.
pub fn layer_knob(t: f32, narrower: f32) -> f32 {
    let (l, r, h) = LAYER_TRACK;
    let r = r - narrower;
    l + h / 2.0 + (r - l - h) * t.clamp(0.0, 1.0)
}

/// Layer `id`'s thumbnail in the strip (the strip's top while it is folded or the layer is in a
/// closed folder).
pub fn thumb_rect(ui: &Ui, e: &Editor, a: R, id: u64) -> R {
    let rows = if ui.simple_layers_folded { Vec::new() } else { layers::layer_panel(e).rows };
    let strip = strip_rect(ui, a, rows.len());
    let view = thumbs_view(ui, strip);
    let off = thumbs_scrolled(ui, view, rows.len());
    let y = match rows.iter().position(|r| r.id == id) {
        Some(i) => {
            let y = view.y + THUMB_STEP * i as f32 - off;
            y.min(view.bottom() - LAYER_BOX).max(view.y)
        }
        None => strip.y + PLUS_TOP,
    };
    R::new(strip.x + LAYERS_PAD, y, LAYER_BOX, LAYER_BOX)
}

fn layer_card(out: &mut Out, ui: &mut Ui, e: &Editor, a: R) {
    let chosen = e.layer();
    let Some(layer) = e.document().layer(chosen) else { return };
    out.hit(a, Hit::Act(Action::SimpleCloseCard));
    let thumb = thumb_rect(ui, e, a, chosen);
    let card = layer_card_rect(a, thumb);
    // a soft shadow, the card and its point at the thumbnail
    for k in 1..=4 {
        let k = k as f32 * 1.2;
        out.rect_a(card.inset(-k), 0x0E00_0000, LAYER_CARD_RADIUS + k);
    }
    out.round(card, LAYER_CARD_FILL, LAYER_CARD_RADIUS);
    // (a card too low for its corners and the point has it at its middle)
    let from = card.y + (LAYER_CARD_RADIUS + LAYER_CARD_POINT).min(card.h / 2.0);
    let to = (card.bottom() - LAYER_CARD_RADIUS - LAYER_CARD_POINT).max(from);
    let py = (thumb.y + thumb.h / 2.0).clamp(from, to);
    let steps = (LAYER_CARD_POINT * 2.0).ceil() as usize;
    for k in 0..steps {
        let dx = k as f32 * 0.5;
        out.vline(card.right() - 0.5 + dx, py - (LAYER_CARD_POINT - dx), py + (LAYER_CARD_POINT - dx), LAYER_CARD_FILL);
    }
    out.hit(card, Hit::Block);
    // what is in it scrolls under its edges
    let rows = layer_rows(e);
    let content = layer_card_content(rows.len());
    let id = ScrollId::SimpleLayer;
    ui.extents.insert(id, (content, card.h));
    let off = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, (content - card.h).max(0.0));
    ui.scroll.insert(id, off);
    out.hit(card, Hit::Scroll(id));
    out.clip(card);
    let top = card.y - off;
    // the name and its pencil, centred: pressed, the name can be typed afresh
    let (mid, size, gap, pencil) = LAYER_NAME;
    let words = super::build::text_width(&layer.name, size).min(card.w - 80.0);
    let left = card.x + (card.w - words - gap - pencil) / 2.0;
    out.text(R::new(left, top + mid - 14.0, words + 2.0, 28.0), layer.name.clone(), size, 0xFFFFFF, Align::Left);
    out.icon(R::new(left + words + gap, top + mid - pencil / 2.0, pencil, pencil), Icon::PenEdit, pencil, PENCIL);
    out.hit(R::new(card.x, top + mid - 18.0, card.w, 36.0), Hit::Act(Action::LayerName));
    // the blending mode: its list
    let panel = layers::layer_panel(e);
    let narrower = LAYER_CARD_W - card.w;
    let (px, py, pw, ph) = LAYER_PILL;
    let pw = pw - narrower;
    let pill = R::new(card.x + px, top + py, pw, ph);
    out.round(pill, LAYER_GREY, LAYER_PILL_RADIUS);
    let mode = panel.modes.get(panel.mode as usize).cloned().unwrap_or_default();
    out.text(pill, mode, 14.0, 0xFFFFFF, Align::Centre);
    out.hit(pill, Hit::Choice(super::hits::ChoiceId::LayerBlend));
    // the opacity: a checker fading into grey, the knob, the number
    let cy = top + LAYER_SLIDER;
    let (tl, tr, th) = LAYER_TRACK;
    let tr = tr - narrower;
    let track = R::new(card.x + tl, cy - th / 2.0, tr - tl, th);
    fade_track(out, track);
    let t = (panel.opacity / 100.0).clamp(0.0, 1.0);
    out.disc(card.x + layer_knob(t, narrower), cy, KNOB / 2.0, 0xFFFFFF);
    out.hit(R::new(track.x + th / 2.0, cy - KNOB / 2.0, track.w - th, KNOB), Hit::Slider(SliderId::LayerOpacity));
    let (vx, vw, vh) = LAYER_VALUE;
    let b = R::new(card.x + vx - narrower, cy - vh / 2.0, vw, vh);
    out.round(b, LAYER_GREY, vh / 2.0);
    out.text(b, format!("{:.0}", panel.opacity), 15.0, 0xFFFFFF, Align::Centre);
    // the action rows: an icon, then words
    let (first, step) = LAYER_ROW;
    let (icon_x, words_x) = LAYER_ROW_X;
    for (i, row) in rows.into_iter().enumerate() {
        let mid = top + first + step * i as f32;
        let rgb = match (&row.hit, row.on) {
            (None, _) => ROW_GREYED,
            (_, true) => BLUE,
            _ => 0xFFFFFF,
        };
        out.icon(R::new(card.x + icon_x - 10.0, mid - 10.0, 20.0, 20.0), row.icon, 15.0, rgb);
        out.text(
            R::new(card.x + words_x, mid - 12.0, card.w - words_x - 12.0, 24.0),
            row.words,
            14.0,
            rgb,
            Align::Left,
        );
        if let Some(hit) = row.hit {
            out.hit(R::new(card.x, mid - step / 2.0, card.w, step), hit);
        }
    }
    out.unclip();
}

/// The layer opacity's track: a checker of 8 by 5 cells under a grey that runs from none where the
/// knob's middle stops at the left to full where it stops at the right (the cells and the grey
/// both start there), its ends round (measured).
fn fade_track(out: &mut Out, track: R) {
    let (cw, ch, light, dark) = FADE_CELLS;
    let r = track.h / 2.0;
    let inner = R::new(track.x + r, track.y, (track.w - track.h).max(0.0), track.h);
    let mix = |cell: u32, t: f32| {
        let c = |s: u32| {
            let (a, b) = (((cell >> s) & 0xFF) as f32, ((FADE_INTO >> s) & 0xFF) as f32);
            ((a + (b - a) * t.clamp(0.0, 1.0)).round() as u32) << s
        };
        c(16) | c(8) | c(0)
    };
    // the round ends: the cells' mean there
    let mean = |t: f32| {
        let (l, d) = (mix(light, t), mix(dark, t));
        let c = |s: u32| ((((l >> s) & 0xFF) + ((d >> s) & 0xFF)) / 2) << s;
        c(16) | c(8) | c(0)
    };
    out.disc(track.x + r, track.y + r, r, mean(0.0));
    out.disc(track.right() - r, track.y + r, r, mean(1.0));
    // the cells, in slices half a cell wide so the grey runs smoothly
    let slice = cw / 2.0;
    let slices = (inner.w / slice).ceil() as usize;
    let rows = (track.h / ch).round().max(1.0) as usize;
    for k in 0..slices {
        let x = inner.x + slice * k as f32;
        let w = slice.min(inner.right() - x);
        let t = if inner.w > 0.0 { (x + w / 2.0 - inner.x) / inner.w } else { 0.0 };
        let col = k / 2;
        for j in 0..rows {
            let cell = if (col + j).is_multiple_of(2) { light } else { dark };
            out.rect(R::new(x, track.y + ch * j as f32, w, ch), mix(cell, t));
        }
    }
}

/// The question before Studio Mode (from its top left; it stands in the window's middle over a
/// dimmed screen): its size, corners and fill, the dimming; the words' left; the title's lines'
/// middle lines, their size; the close mark's middle (in from the right) and size; the words'
/// first middle line, their step and size; the two buttons' tops, their size and words' size;
/// the "do not show again" row (in from each side, its middle line), its switch (size, the
/// knob's size and its room inside the switch).
pub const ASK: (f32, f32) = (360.0, 317.2);
const ASK_RADIUS: f32 = 20.0;
const ASK_FILL: u32 = 0x212121;
const ASK_DIM: u32 = 0x6000_0000;
const ASK_LEFT: f32 = 30.0;
const ASK_TITLE: (f32, f32, f32) = (32.2, 18.8, 18.0);
const ASK_CLOSE: (f32, f32, f32) = (38.2, 42.4, 12.8);
const ASK_WORDS: (f32, f32, f32) = (87.5, 15.6, 13.0);
pub const ASK_BUTTONS: (f32, f32, f32, f32) = (147.2, 207.6, 300.0, 46.0);
const ASK_BUTTON_WORDS: f32 = 17.0;
const ASK_BUTTON_GREY: u32 = 0x757575;
pub const ASK_ROW: (f32, f32) = (40.0, 281.0);
const ASK_SWITCH: (f32, f32, f32, f32) = (48.0, 23.6, 17.6, 3.2);
const ASK_SWITCH_OFF: u32 = 0x9F9F9F;

/// The question's title and words (ours), line by line.
const ASK_TITLE_LINES: [&str; 2] = ["Would you like to change", "to Studio Mode?"];
const ASK_LINES: [&str; 3] = [
    "Studio Mode offers the full set of tools and",
    "settings, and lets you edit layers whose",
    "features Simple Mode leaves out.",
];

/// The question's place: in the window's middle.
pub fn ask_rect(a: R) -> R {
    a.centred(ASK.0, ASK.1)
}

fn switch_ask(out: &mut Out, ui: &Ui, a: R) {
    // the screen dims; a press outside leaves the question up
    out.rect_a(a, ASK_DIM, 0.0);
    out.hit(a, Hit::Block);
    let r = if ui.simple_phone() { phone::ask_rect(a) } else { ask_rect(a) };
    out.round(r, ASK_FILL, ASK_RADIUS);
    let (first, step, size) = ASK_TITLE;
    for (i, line) in ASK_TITLE_LINES.iter().enumerate() {
        let y = r.y + first + step * i as f32;
        out.text(
            R::new(r.x + ASK_LEFT, y - 14.0, r.w - ASK_LEFT * 2.0 - 30.0, 28.0),
            *line,
            size,
            0xFFFFFF,
            Align::Left,
        );
    }
    let (inset, mid, cross) = ASK_CLOSE;
    let close = R::new(r.right() - inset - 16.0, r.y + mid - 16.0, 32.0, 32.0);
    out.icon(close, Icon::Close, cross, 0xE0E0E0);
    out.hit(close, Hit::Act(Action::SimpleCloseCard));
    let (first, step, size) = ASK_WORDS;
    for (i, line) in ASK_LINES.iter().enumerate() {
        let y = r.y + first + step * i as f32;
        out.text(R::new(r.x + ASK_LEFT, y - 10.0, r.w - ASK_LEFT * 2.0, 20.0), *line, size, 0xFFFFFF, Align::Left);
    }
    let (switch_top, close_top, bw, bh) = ASK_BUTTONS;
    let bw = bw.min(r.w - ASK_LEFT * 2.0);
    for (top, fill, words, act) in [
        (switch_top, BLUE, "Switch to Studio Mode", Action::SimpleMode(false)),
        (close_top, ASK_BUTTON_GREY, "Close", Action::SimpleCloseCard),
    ] {
        let b = R::new(r.x + ASK_LEFT, r.y + top, bw, bh);
        out.round(b, fill, bh / 2.0);
        out.text(b, words, ASK_BUTTON_WORDS, 0xFFFFFF, Align::Centre);
        out.hit(b, Hit::Act(act));
    }
    // do not show again: a switch at the row's right
    let (side, mid) = ASK_ROW;
    let row = R::new(r.x + side, r.y + mid - 18.0, r.w - side * 2.0, 36.0);
    out.text(R::new(row.x, row.y, row.w - 60.0, row.h), "Do not show again", 14.0, 0xFFFFFF, Align::Left);
    let (sw, sh, knob, room) = ASK_SWITCH;
    let s = R::new(row.right() - sw, r.y + mid - sh / 2.0, sw, sh);
    let on = ui.simple_never_ask;
    out.round(s, if on { BLUE } else { ASK_SWITCH_OFF }, sh / 2.0);
    let kx = if on { s.right() - room - knob / 2.0 } else { s.x + room + knob / 2.0 };
    out.disc(kx, r.y + mid, knob / 2.0, if on { 0xFFFFFF } else { ASK_FILL });
    out.hit(row, Hit::Act(Action::SimpleNeverAsk));
}
