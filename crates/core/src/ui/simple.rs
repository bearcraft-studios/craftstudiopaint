//! Simple Mode: the touch interface over the same document and tools. The canvas fills the window
//! under floating controls: a row of round buttons at the top, the tool bar with the colours at the
//! left, the layer strip at the right, the size and opacity sliders and the mode switch button at
//! the bottom (measured on a 640 x 1024 unit tablet in portrait, the status bar's 40 units above
//! the window; the numbers here count from the window's own edges).

use super::draw::{Align, Out, R};
use super::hits::{Action, Hit, SliderId};
use super::icons::Icon;
use super::{Editor, Ui, images, palettes};
use crate::commands::Command;
use crate::layers::{self, LayerAction};

/// The top row's round buttons: their size, their top, the outer ones' distance from the
/// window's sides and the distance between neighbours' middles.
pub const BUTTON: f32 = 40.0;
pub const TOP: f32 = 8.0;
pub const EDGE: f32 = 18.0;
pub const STEP: f32 = 56.0;
/// The undo and redo pill: its width and its icons' distance apart.
pub const PILL: f32 = 84.0;
const PILL_ICONS: f32 = 42.0;
/// The tool bar: its left, width, top and height; its tools' first middle (from its top) and
/// their step; the separator, the main, sub and clear colours' middles (from its top).
pub const BAR_X: f32 = 18.0;
pub const BAR_W: f32 = 40.0;
pub const BAR_TOP: f32 = 75.0;
pub const BAR_H: f32 = 533.0;
pub const TOOL_FIRST: f32 = 27.0;
pub const TOOL_STEP: f32 = 44.0;
const SEPARATOR: f32 = 407.0;
const MAIN: f32 = 439.0;
const SUB: f32 = 463.0;
const CLEAR: f32 = 499.0;
/// The colours' discs, the blue ring round the one drawn with.
const DISC: f32 = 25.0;
const RING: f32 = 2.0;
/// The layer strip: its width (to the window's right edge), its inner padding and boxes' width,
/// the + box's and the list button's heights and tops, the thumbnails' step and the paper row.
pub const LAYERS_W: f32 = 74.0;
const LAYERS_PAD: f32 = 7.0;
pub const LAYER_BOX: f32 = 54.0;
const PLUS_TOP: f32 = 10.0;
const PLUS_H: f32 = 55.0;
const DOTS_TOP: f32 = 70.0;
const DOTS_H: f32 = 28.0;
const THUMBS_TOP: f32 = 103.0;
const THUMB_STEP: f32 = 60.0;
const PAPER_H: f32 = 30.0;
const THUMB_FRAME: f32 = 2.4;
/// The bottom row: the sliders' middle line above the window's bottom, their tracks' and value
/// boxes' left and right, the knob, the box's height.
pub const SLIDERS_UP: f32 = 58.0;
pub const SIZE_TRACK: (f32, f32) = (49.0, 236.0);
pub const SIZE_BOX: (f32, f32) = (253.0, 310.0);
pub const OPACITY_TRACK: (f32, f32) = (347.0, 535.0);
pub const OPACITY_BOX: (f32, f32) = (553.0, 610.0);
const KNOB: f32 = 22.0;
const BOX_H: f32 = 16.0;
/// The mode switch button: a disc this wide, its middle this far from the left and bottom edges.
pub const SWITCH: f32 = 50.0;
pub const SWITCH_IN: f32 = 37.0;
/// The room a new canvas leaves at each side when fitted.
pub const FIT_MARGIN: f32 = 4.4;
/// The brush list and colour cards: left, right and top.
const CARD: (f32, f32, f32) = (75.0, 443.0, 82.0);
const CARD_H: f32 = 818.0;
const CATEGORY_W: f32 = 90.0;
const CATEGORY_FIRST: f32 = 83.0;
const CATEGORY_STEP: f32 = 75.0;
const SUB_FIRST: f32 = 50.0;
const SUB_H: f32 = 60.0;
const SUB_STEP: f32 = 69.0;

/// Measured colours (dark: switching to Simple Mode turns the dark interface on).
pub const SURROUND: u32 = 0x2D2D2D;
pub const BUTTON_FILL: u32 = 0x232323;
const BAR_FILL: u32 = 0xF2202020;
const ICON: u32 = 0xE0E0E0;
pub const BLUE: u32 = 0x2196F3;
const RIM: u32 = 0x525252;
const PLUS_RIM: u32 = 0x454545;
const DOTS_RIM: u32 = 0x494949;
const PAPER_RIM: u32 = 0x424242;
const TRACK: u32 = 0xB0B0B0;
const BOX: u32 = 0x212121;
const SWITCH_FILL: u32 = 0x3B3B3B;
const SWITCH_RIM: u32 = 0xCACACA;
const CARD_FILL: u32 = 0x2A2A2A;
const CARD_ROW: u32 = 0x3A3A3A;

/// The tool bar, top to bottom: its icon and the tool palette slot it takes (none: the filters'
/// list). The brush button takes the brush category chosen last.
pub const TOOLS: [(Icon, Option<u8>); 9] = [
    (Icon::ToolPen, Some(1)),
    (Icon::ToolEraser, Some(4)),
    (Icon::ToolOperation, Some(13)),
    (Icon::ToolSelection, Some(9)),
    (Icon::ToolFill, Some(11)),
    (Icon::ToolRuler, Some(16)),
    (Icon::ToolFigure, Some(14)),
    (Icon::ToolEyedropper, Some(20)),
    (Icon::Tone, None),
];

/// The brush list's categories, top to bottom: the name and the tool palette slot (the first,
/// downloads, isn't built: greyed).
pub const CATEGORIES: [(&str, u8); 8] = [
    ("Download", 0),
    ("Pen", 1),
    ("Sketch", 2),
    ("Brush", 3),
    ("Spray", 5),
    ("Blend", 7),
    ("Decoration", 6),
    ("Eraser", 4),
];

/// The menu's lines, in the measured order and groups (a separator before each group's first).
pub fn menu() -> Vec<(&'static str, Option<Action>, bool)> {
    vec![
        ("New canvas", Some(Action::New), false),
        ("Open another canvas", Some(Action::Open), false),
        ("Save Duplicate", Some(Action::SaveAs), false),
        ("Export image", Some(Action::ExportPng), true),
        ("Export timelapse", None, false),
        ("Flip Horizontal View", Some(Action::Cmd(Command::FlipHorizontal)), true),
        ("See reference images", None, false),
        ("Create animation", None, true),
        ("Canvas setting", None, true),
        ("Preferences", Some(Action::Preferences), false),
        ("Switch to Studio Mode", Some(Action::SimpleMode(false)), false),
        ("Help", None, true),
    ]
}

/// The layer list button's lines (a separator after the first).
pub fn layer_menu() -> Vec<(&'static str, Option<Action>, bool)> {
    vec![
        ("Add folder", Some(Action::Layer(LayerAction::NewFolder)), false),
        ("Add from images", None, true),
        ("Take photo and add", None, false),
        ("Add merged layer", None, false),
    ]
}

/// What is open over the canvas in Simple Mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Card {
    #[default]
    None,
    /// The brush (or eraser) list of the tool bar's button pressed again.
    Brushes,
    /// The colour card of the main or sub colour pressed again.
    Colour,
}

/// Where the tool bar's `i`th tool's button is.
pub fn tool_rect(area: R, i: usize) -> R {
    let y = area.y + BAR_TOP + TOOL_FIRST + TOOL_STEP * i as f32;
    R::new(area.x + BAR_X, y - TOOL_STEP / 2.0, BAR_W, TOOL_STEP)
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

/// The mode switch button.
pub fn switch_rect(area: R) -> R {
    R::new(area.x + SWITCH_IN - SWITCH / 2.0, area.bottom() - SWITCH_IN - SWITCH / 2.0, SWITCH, SWITCH)
}

/// A slider's track (taking the pointer a knob's height tall) and its value box.
pub fn track(area: R, span: (f32, f32)) -> R {
    let y = area.bottom() - SLIDERS_UP;
    R::new(area.x + span.0, y - KNOB / 2.0, span.1 - span.0, KNOB)
}
pub fn value_box(area: R, span: (f32, f32)) -> R {
    R::new(area.x + span.0, area.bottom() - SLIDERS_UP - BOX_H / 2.0, span.1 - span.0, BOX_H)
}

/// The layer strip, as tall as its rows.
pub fn layers_rect(area: R, rows: usize) -> R {
    let h = THUMBS_TOP + THUMB_STEP * rows as f32 + PAPER_H + 29.0;
    R::new(area.right() - LAYERS_W, area.y + BAR_TOP, LAYERS_W, h)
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
    out.round(r, BUTTON_FILL, r.h / 2.0);
    out.icon(r, icon, 22.0, rgb);
}

/// Draws Simple Mode's controls (the canvas shows through everywhere else).
pub fn draw(out: &mut Out, ui: &mut Ui, e: &Editor) {
    let a = ui.area;
    // the top row: logo, save, tips; undo and redo; materials, menu
    let logo = top_left(a, 0);
    round_button(out, logo, Icon::AppLaunch, ICON);
    out.hit(logo, Hit::Act(Action::New));
    let save = top_left(a, 1);
    round_button(out, save, Icon::Save, ICON);
    out.hit(save, Hit::Act(Action::Save));
    round_button(out, top_left(a, 2), Icon::Question, 0x6A6A6A);
    let p = pill(a);
    out.round(p, BUTTON_FILL, p.h / 2.0);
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
    round_button(out, menu, Icon::Menu, ICON);
    out.hit(menu, Hit::Act(Action::SimpleMenu));

    tool_bar(out, ui, e, a);
    layer_strip(out, ui, e, a);
    sliders(out, e, a);

    let s = switch_rect(a);
    out.round(s, SWITCH_RIM, s.h / 2.0);
    out.round(s.inset(1.6), SWITCH_FILL, s.h / 2.0 - 1.6);
    out.icon(s, Icon::Swap, 24.0, SWITCH_RIM);
    out.hit(s, Hit::Act(Action::SimpleMode(false)));

    match ui.card {
        Card::None => {}
        Card::Brushes => brush_card(out, ui, e, a),
        Card::Colour => colour_card(out, e, a),
    }
}

fn tool_bar(out: &mut Out, ui: &Ui, e: &Editor, a: R) {
    let bar = R::new(a.x + BAR_X, a.y + BAR_TOP, BAR_W, BAR_H);
    out.rect_a(bar, BAR_FILL, BAR_W / 2.0);
    out.hit(bar, Hit::Block);
    for (i, (icon, slot)) in TOOLS.iter().enumerate() {
        let r = tool_rect(a, i);
        let chosen = slot.is_some() && ui.simple_tool == i as u8;
        out.icon(r, *icon, 22.0, if chosen { BLUE } else { ICON });
        out.hit(r, Hit::Act(Action::SimpleTool(i as u8)));
    }
    let y = bar.y + SEPARATOR;
    out.hline(bar.x + 8.0, bar.right() - 8.0, y, 0x555555);
    let cx = bar.x + BAR_W / 2.0;
    let clear = e.clear_colour();
    let lit = if clear {
        2
    } else if ui.sub_active {
        1
    } else {
        0
    };
    // the sub colour under the main one, then the clear one
    for (i, rgb, y) in [(1, e.sub_colour(), SUB), (0, e.colour(), MAIN)] {
        let (cy, r) = (bar.y + y, DISC / 2.0);
        if lit == i {
            out.disc(cx, cy, r + RING + 1.0, BLUE);
        }
        out.disc(cx, cy, r + 1.0, 0x2C2C2C);
        out.disc(cx, cy, r, rgb.rgb_hex());
        out.hit(R::new(cx - r, cy - r, DISC, DISC), Hit::Act(Action::SimpleColour(i)));
    }
    let cy = bar.y + CLEAR;
    let r = R::new(cx - DISC / 2.0 - 2.0, cy - DISC / 2.0 - 2.0, DISC + 4.0, DISC + 4.0);
    if lit == 2 {
        out.disc(cx, cy, r.w / 2.0 + RING, BLUE);
    }
    out.disc(cx, cy, r.w / 2.0, RIM);
    out.clip(R::new(cx - DISC / 2.0, cy - DISC / 2.0, DISC, DISC));
    out.checker(R::new(cx - DISC / 2.0, cy - DISC / 2.0, DISC, DISC), 3.2, 0xFFFFFF, 0xD2D2D2);
    out.unclip();
    out.hit(r, Hit::Act(Action::SimpleColour(2)));
}

fn layer_strip(out: &mut Out, ui: &mut Ui, e: &Editor, a: R) {
    let panel = layers::layer_panel(e);
    let rows: Vec<_> = if ui.simple_layers_folded { Vec::new() } else { panel.rows.iter().collect() };
    let strip = layers_rect(a, rows.len());
    out.rect_a(R::new(strip.x, strip.y, strip.w + 20.0, strip.h), BAR_FILL, 12.0);
    out.hit(strip, Hit::Block);
    let x = strip.x + LAYERS_PAD;
    let plus = R::new(x, strip.y + PLUS_TOP, LAYER_BOX, PLUS_H);
    out.outline(plus, PLUS_RIM, 2.0, 8.0);
    out.icon(plus, Icon::New, 24.0, ICON);
    out.hit(plus, Hit::Act(Action::Layer(LayerAction::NewLayer)));
    let dots = R::new(x, strip.y + DOTS_TOP, LAYER_BOX, DOTS_H);
    out.outline(dots, DOTS_RIM, 2.0, 8.0);
    out.icon(dots, Icon::Menu, 18.0, ICON);
    out.hit(dots, Hit::Act(Action::SimpleLayerMenu));
    let mut y = strip.y + THUMBS_TOP;
    for row in rows {
        let thumb = R::new(x, y, LAYER_BOX, LAYER_BOX);
        if row.selected {
            out.round(thumb, BLUE, 6.0);
        }
        let pic = thumb.inset(THUMB_FRAME);
        out.checker(pic, 4.0, 0xFFFFFF, 0xCCCCCC);
        let id = images::THUMBNAIL + row.id;
        let v = ui.images.want(id, pic.w, pic.h, ui.density, e.revision(), 0.0);
        out.image(pic, id, v);
        out.hit(thumb, Hit::LayerRow(row.id));
        y += THUMB_STEP;
    }
    let paper = R::new(x, y, LAYER_BOX, PAPER_H);
    out.round(paper, PAPER_RIM, 6.0);
    out.round(paper.inset(1.6), 0xFFFFFF, 5.0);
    let chevron = R::new(x, paper.bottom(), LAYER_BOX, 29.0);
    out.icon(chevron, if ui.simple_layers_folded { Icon::ChevronDown } else { Icon::ChevronUp }, 16.0, 0x757575);
    out.hit(chevron, Hit::Act(Action::SimpleFoldLayers));
}

fn sliders(out: &mut Out, e: &Editor, a: R) {
    let size = e.settings().size_px();
    let opacity = e.settings().ink.opacity / 100.0;
    for (span, boxed, id, at, text) in [
        (SIZE_TRACK, SIZE_BOX, SliderId::SimpleSize, size_position(size), format!("{size:.1}")),
        (OPACITY_TRACK, OPACITY_BOX, SliderId::SimpleOpacity, opacity, format!("{}", (opacity * 100.0).round())),
    ] {
        let t = track(a, span);
        let cy = t.y + t.h / 2.0;
        if id == SliderId::SimpleSize {
            // a wedge, thin at the left
            for k in 0..24 {
                let f = k as f32 / 24.0;
                let h = 2.0 + 8.0 * f;
                out.round(R::new(t.x + t.w * f, cy - h / 2.0, t.w / 24.0 + 0.5, h), TRACK, 0.0);
            }
        } else {
            let bar = R::new(t.x, cy - 5.0, t.w, 10.0);
            out.clip(bar);
            out.checker(bar, 5.0, 0x969696, 0x737373);
            out.unclip();
        }
        let kx = t.x + t.w * at.clamp(0.0, 1.0);
        out.disc(kx, cy, KNOB / 2.0, 0xFFFFFF);
        out.hit(t, Hit::Slider(id));
        let b = value_box(a, boxed);
        out.round(b, BOX, b.h / 2.0);
        out.text(b, text, 11.0, 0xFFFFFF, Align::Centre);
    }
}

fn card_rect(a: R, h: f32) -> R {
    R::new(a.x + CARD.0, a.y + CARD.2, CARD.1 - CARD.0, h)
}

fn brush_card(out: &mut Out, ui: &Ui, e: &Editor, a: R) {
    // a press on the canvas closes it
    out.hit(a, Hit::Act(Action::SimpleCloseCard));
    let card = card_rect(a, CARD_H);
    out.round(card, CARD_FILL, 12.0);
    out.hit(card, Hit::Block);
    for (i, (name, slot)) in CATEGORIES.iter().enumerate() {
        let r = R::new(card.x, card.y + CATEGORY_FIRST + CATEGORY_STEP * i as f32 - 37.0, CATEGORY_W, CATEGORY_STEP);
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
            out.icon(R::new(r.x, r.y + 8.0, r.w, 36.0), s.icon, 24.0, rgb);
        }
        out.text(R::new(r.x, r.y + 44.0, r.w, 16.0), *name, 10.0, rgb, Align::Centre);
        if built {
            out.hit(r, Hit::Act(Action::SimpleCategory(*slot)));
        }
    }
    let Some(group) = e.tools().group() else { return };
    let x = card.x + CATEGORY_W;
    let w = card.right() - 10.0 - x;
    for (i, sub) in group.sub_tools.iter().enumerate() {
        let r = R::new(x, card.y + SUB_FIRST + SUB_STEP * i as f32, w, SUB_H);
        if r.bottom() > card.bottom() {
            break;
        }
        out.round(r, CARD_ROW, 8.0);
        if i == group.selected {
            out.outline(r, BLUE, 2.0, 8.0);
        }
        out.text(R::new(r.x + 8.0, r.y + 4.0, r.w - 16.0, 16.0), sub.name.clone(), 11.0, ICON, Align::Left);
        out.hit(r, Hit::SubTool(i as u8));
    }
}

fn colour_card(out: &mut Out, e: &Editor, a: R) {
    out.hit(a, Hit::Act(Action::SimpleCloseCard));
    let card = card_rect(a, 564.0);
    out.round(card, CARD_FILL, 12.0);
    out.hit(card, Hit::Block);
    let colours = e.colours();
    let now = e.colour().rgb_hex();
    out.text(R::new(card.x + 12.0, card.y + 20.0, 120.0, 20.0), format!("#{now:06X}"), 12.0, ICON, Align::Left);
    // the colour set's tiles, eight to a row
    let Some(set) = colours.sets.get(colours.current) else { return };
    let (top, tw, th) = (card.y + 362.0, (card.w - 20.0) / 8.0, 40.0);
    out.text(R::new(card.x + 60.0, top - 30.0, 200.0, 20.0), set.name.clone(), 11.0, ICON, Align::Left);
    for (i, c) in set.colours.iter().enumerate() {
        let (col, row) = ((i % 8) as f32, (i / 8) as f32);
        let r = R::new(card.x + 10.0 + col * tw, top + row * th, tw, th);
        if r.bottom() > card.bottom() - 10.0 {
            break;
        }
        out.rect(r, *c);
        out.hit(r, Hit::Swatch(i as u16));
    }
}
