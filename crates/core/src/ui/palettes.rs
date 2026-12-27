//! Each palette's inside, laid out as measured: the tool palette, the tool group, tool settings
//! and brush size palettes, the colour wheel, sliders and set, the tool slider strip, the
//! navigator, the layer palette and the layer properties.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::optools::{GradientTool, OpSettings, SelectShape};
use craftstudiopaint_engine::subtool::{MAX_SIZE, MIN_SIZE};
use craftstudiopaint_engine::tools::SubTool;

use super::Ui;
use super::build::text_width;
use super::dialog::TABLET_TEXT;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, ScrollId, SliderId, ToggleId};
use super::icons::Icon;
use super::images;
use super::layout::{ICON, Palette, SMALL_ICON, TEXT, ThumbSize};
use super::theme::{Theme, ThemeKind, with_alpha};
use crate::commands::{Command, SIZE_STEPS};
use crate::editor::Editor;
use crate::layers::{self, LayerAction};
use crate::panels::{self, Control, scene_item};
use crate::touch::{ToolMode, Touches};

/// A slot of the tool palette: its icon, its name, the tool it holds (none: not built yet) and
/// what the pointer does with it; whether a separator follows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub icon: Icon,
    pub name: &'static str,
    pub tool: Option<&'static str>,
    pub mode: ToolMode,
    pub group_end: bool,
}

const fn slot(icon: Icon, name: &'static str, tool: Option<&'static str>, mode: ToolMode, group_end: bool) -> Slot {
    Slot { icon, name, tool, mode, group_end }
}

/// The tool palette, top to bottom, as measured (the first slot, downloads, isn't built: greyed).
pub const SLOTS: [Slot; 21] = [
    slot(Icon::ToolDownloads, "Downloads", None, ToolMode::Draw, true),
    slot(Icon::ToolPen, "Pen", Some("Pen"), ToolMode::Draw, false),
    slot(Icon::ToolPencil, "Sketch", Some("Sketch"), ToolMode::Draw, false),
    slot(Icon::ToolBrush, "Brush", Some("Brush"), ToolMode::Draw, false),
    slot(Icon::ToolEraser, "Eraser", Some("Eraser"), ToolMode::Draw, false),
    slot(Icon::ToolAirbrush, "Airbrush", Some("Airbrush"), ToolMode::Draw, false),
    slot(Icon::ToolDecoration, "Decoration", Some("Decoration"), ToolMode::Draw, false),
    slot(Icon::ToolBlend, "Blend", Some("Blend"), ToolMode::Draw, false),
    slot(Icon::ToolLiquify, "Liquify", None, ToolMode::Liquify, true),
    slot(Icon::ToolSelection, "Selection area", Some("Selection area"), ToolMode::Draw, false),
    slot(Icon::ToolAutoSelect, "Auto select", Some("Auto select"), ToolMode::Draw, false),
    slot(Icon::ToolFill, "Fill", Some("Fill"), ToolMode::Draw, false),
    slot(Icon::ToolGradient, "Gradient", Some("Gradient"), ToolMode::Draw, true),
    slot(Icon::ToolOperation, "Operation", None, ToolMode::Operation(0), false),
    slot(Icon::ToolFigure, "Figure", None, ToolMode::Figure(0), false),
    slot(Icon::ToolText, "Text", Some("Text"), ToolMode::Draw, false),
    slot(Icon::ToolBalloon, "Comic", None, ToolMode::Balloon(0), false),
    slot(Icon::ToolRuler, "Ruler", None, ToolMode::Ruler(0), false),
    slot(Icon::ToolCorrectLine, "Correct line", None, ToolMode::Correct(0), false),
    slot(Icon::ToolMove, "Move", None, ToolMode::Hand, false),
    slot(Icon::ToolEyedropper, "Eyedropper", None, ToolMode::Eyedropper, false),
];

/// The line inside the chosen tool's square (measured `#222222`; in the light interface `#AAAFB4`).
const CHOSEN_LINE: [u32; 2] = [0x222222, 0xAAAFB4];

/// The view tools' and the eyedropper's sub tools.
const MOVE_SUBS: [(&str, ToolMode, Icon); 3] = [
    ("Hand", ToolMode::Hand, Icon::ToolMove),
    ("Rotate", ToolMode::Rotate, Icon::RotateRight),
    ("Zoom", ToolMode::Zoom, Icon::ZoomIn),
];
/// The operation tool's sub tools (built: object and select layer).
pub const OPERATION_SUBS: [(&str, Icon); 2] = [("Object", Icon::ToolOperation), ("Select layer", Icon::ToolOperation)];
/// The correct line tool's sub tools, in the measured order.
pub const CORRECT_SUBS: [(&str, Icon); 7] = [
    ("Control point", Icon::ToolCorrectLine),
    ("Pinch vector line", Icon::ToolCorrectLine),
    ("Simplify vector line", Icon::ToolCorrectLine),
    ("Connect vector lines", Icon::ToolCorrectLine),
    ("Adjust line width", Icon::ToolCorrectLine),
    ("Redraw vector line", Icon::ToolCorrectLine),
    ("Redraw vector line width", Icon::ToolCorrectLine),
];
const EYEDROPPER_SUBS: [(&str, ToolMode, Icon); 1] =
    [("Obtain display color", ToolMode::Eyedropper, Icon::ToolEyedropper)];

/// The slot holding tool `name` (the pencil's when there is none).
pub fn slot_of_tool(name: &str) -> u8 {
    SLOTS
        .iter()
        .position(|s| s.tool == Some(name))
        .or_else(|| SLOTS.iter().position(|s| s.tool == Some("Sketch")))
        .unwrap_or(0) as u8
}

/// What the pointer does with slot `i`.
pub fn slot_mode(i: u8) -> ToolMode {
    SLOTS.get(i as usize).map_or(ToolMode::Draw, |s| s.mode)
}

/// What the pointer does with slot `i`'s sub tool `sub`.
pub fn slot_sub_mode(i: u8, sub: u8) -> ToolMode {
    match slot_mode(i) {
        ToolMode::Draw => ToolMode::Draw,
        ToolMode::Eyedropper => ToolMode::Eyedropper,
        ToolMode::Liquify => ToolMode::Liquify,
        ToolMode::Ruler(_) => ToolMode::Ruler(sub.min(7)),
        ToolMode::Figure(_) => ToolMode::Figure(sub.min(crate::editor::figures::FIGURE_SUBS.len() as u8 - 1)),
        ToolMode::Operation(_) => ToolMode::Operation(sub.min(OPERATION_SUBS.len() as u8 - 1)),
        ToolMode::Correct(_) => ToolMode::Correct(sub.min(CORRECT_SUBS.len() as u8 - 1)),
        ToolMode::Frame(_) | ToolMode::Balloon(_) | ToolMode::Stream(_) => {
            comic_mode(crate::editor::comic::BALLOON, sub)
        }
        _ => MOVE_SUBS.get(sub as usize).map_or(ToolMode::Hand, |s| s.1),
    }
}

/// Whether `mode` is one of the comic tool's (balloons, frame borders, flashes, focus and speed
/// lines).
pub fn is_comic(mode: ToolMode) -> bool {
    matches!(mode, ToolMode::Frame(_) | ToolMode::Balloon(_) | ToolMode::Stream(_))
}

/// What the pointer does with the comic tool's group `group`, sub tool `sub`.
pub fn comic_mode(group: u8, sub: u8) -> ToolMode {
    use crate::editor::comic;
    let last = |n: usize| sub.min(n.saturating_sub(1) as u8);
    match group {
        comic::BALLOON => ToolMode::Balloon(last(comic::BALLOON_SUBS.len())),
        comic::FRAME_BORDER => ToolMode::Frame(last(crate::editor::frames::FRAME_SUBS.len())),
        g => {
            let n = comic::group_subs(g).len();
            ToolMode::Stream(comic::stream_index(g, last(n)).unwrap_or(0))
        }
    }
}

/// The icon of the comic tool's group `group` (on its button).
pub(super) fn comic_group_icon(group: u8) -> Icon {
    use crate::editor::comic;
    match group {
        comic::BALLOON => Icon::ToolBalloon,
        comic::FRAME_BORDER => Icon::FramePanels,
        comic::FLASH => Icon::Flash,
        comic::FOCUS => Icon::FocusLines,
        _ => Icon::SpeedLines,
    }
}

/// A default tool group's own icon (as the reference's groups have theirs; our own drawings),
/// else its tool's.
pub(super) fn group_icon(name: &str, tool: Icon) -> Icon {
    match name {
        "Thick paint" => Icon::GroupThickPaint,
        "Effect" => Icon::ToolDecoration,
        "Background" => Icon::GroupBackground,
        "Hatching and sand pattern" => Icon::GroupHatching,
        "Ruled line" => Icon::GroupRuledLine,
        _ => tool,
    }
}

/// The icon of the comic tool's group `group`, sub tool `k`.
fn comic_icon(group: u8, k: usize) -> Icon {
    use crate::editor::comic;
    match group {
        comic::BALLOON if k == usize::from(comic::TAIL) => Icon::BalloonTail,
        comic::BALLOON if k == usize::from(comic::THOUGHT_TAIL) => Icon::ThoughtTail,
        comic::BALLOON => Icon::ToolBalloon,
        comic::FRAME_BORDER if k >= usize::from(crate::editor::frames::DIVIDE) => Icon::FrameDivide,
        comic::FRAME_BORDER => Icon::FramePanels,
        comic::FLASH => Icon::Flash,
        comic::FOCUS => Icon::FocusLines,
        _ => Icon::SpeedLines,
    }
}

/// A palette's tab icon.
pub fn tab_icon(p: Palette) -> Icon {
    match p {
        Palette::Tool => Icon::ToolPen,
        Palette::ToolGroup => Icon::TabToolGroup,
        Palette::ToolSettings => Icon::TabToolSettings,
        Palette::BrushSize => Icon::TabBrushSize,
        Palette::ColourWheel => Icon::TabColourWheel,
        Palette::ColourSlider => Icon::TabColourSlider,
        Palette::ColourSet => Icon::TabColourSet,
        Palette::ColourHistory => Icon::TabColourHistory,
        Palette::ToolSlider => Icon::TabToolSliders,
        Palette::Navigator => Icon::TabNavigator,
        Palette::SubView => Icon::TabSubView,
        Palette::Layer => Icon::TabLayer,
        Palette::LayerProperty => Icon::TabLayerProperty,
        Palette::History => Icon::TabHistory,
        Palette::IntermediateColour => Icon::TabIntermediate,
        Palette::ApproximateColour => Icon::TabApproximate,
        Palette::Information => Icon::TabInformation,
        Palette::Material(k) => super::materials::icon(k),
        Palette::QuickAccess => Icon::QuickAccess,
        Palette::AutoAction => Icon::TabAutoAction,
        Palette::AlignDistribute => Icon::TabAlign,
        Palette::LayerSearch => Icon::TabLayerSearch,
        Palette::LayerComps => Icon::TabLayerComps,
        Palette::Timeline => Icon::Timeline,
    }
}

/// Draws palette `p` in `r`.
pub fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, t: &Touches, p: Palette, r: R, th: &Theme) {
    if r.w <= 0.0 || r.h <= 0.0 {
        return;
    }
    out.hit(r, Hit::Block);
    out.clip(r);
    // a work's page manager shown: no canvas, so the document's palettes stand empty (measured: the
    // Navigator's picture and the Layer palette's rows gone, their controls greyed; ours: the palette
    // left blank, its presses taken; Layer Property's as the Layer palette's: GUESS)
    if matches!(ui.story.shown, super::story::TabKind::Manager { .. })
        && matches!(
            p,
            Palette::Navigator | Palette::Layer | Palette::LayerProperty | Palette::LayerSearch | Palette::LayerComps
        )
    {
        out.rect(r, th.bar);
        out.unclip();
        return;
    }
    match p {
        Palette::Tool => tool_palette(out, ui, e, r, th),
        Palette::ToolGroup => tool_group(out, ui, e, r, th),
        Palette::ToolSettings => tool_settings(out, ui, e, r, th),
        Palette::BrushSize => brush_sizes(out, ui, e, r, th),
        Palette::ColourWheel => colour_wheel(out, ui, e, r, th),
        Palette::ColourSlider => colour_slider(out, ui, e, r, th),
        Palette::ColourSet => colour_set(out, ui, e, r, th),
        Palette::ColourHistory => colour_history(out, ui, e, r, th),
        Palette::ToolSlider => tool_slider(out, ui, e, r, th),
        Palette::Navigator => navigator(out, ui, e, r, th),
        Palette::SubView => sub_view(out, ui, r, th),
        Palette::Layer => {
            layer_palette(out, ui, e, r, th);
            greyed_for_lines(out, ui, r, th);
        }
        // (GUESS: greyed with it, as they show and choose the same layers)
        Palette::LayerSearch => {
            super::layer_search::draw(out, ui, e, r, th);
            greyed_for_lines(out, ui, r, th);
        }
        Palette::LayerComps => {
            super::layer_comps::draw(out, ui, e, r, th);
            greyed_for_lines(out, ui, r, th);
        }
        Palette::LayerProperty => layer_property(out, ui, e, r, th),
        Palette::History => history(out, ui, e, r, th),
        Palette::IntermediateColour => intermediate_colour(out, ui, e, r, th),
        Palette::ApproximateColour => approximate_colour(out, ui, e, r, th),
        Palette::Information => information(out, ui, e, r, th),
        Palette::Material(k) => super::materials::draw(out, ui, e, k, r, th),
        Palette::QuickAccess => super::quick_access::draw(out, ui, e, r, th),
        Palette::AutoAction => super::auto_action::draw(out, ui, e, r, th),
        Palette::AlignDistribute => super::align::draw(out, ui, e, r, th),
        Palette::Timeline => super::timeline::draw_room(out, ui, e, r, th),
    }
    let _ = t;
    out.unclip();
}

/// A list scrolled in `view` (content `content` tall): records its extent, draws its scroll bar
/// at the right (when it scrolls) and takes drags; returns the offset.
pub(super) fn scroll_list(out: &mut Out, ui: &mut Ui, id: ScrollId, view: R, content: f32, th: &Theme) -> f32 {
    scroll_list_by(out, ui, id, view, content, None, th)
}

/// [`scroll_list`] with the thumb's share of its track given (`share`, else the view's share of the
/// content).
fn scroll_list_by(
    out: &mut Out,
    ui: &mut Ui,
    id: ScrollId,
    view: R,
    content: f32,
    share: Option<f32>,
    th: &Theme,
) -> f32 {
    ui.extents.insert(id, (content, view.h));
    let max = (content - view.h).max(0.0);
    let offset = ui.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, max);
    ui.scroll.insert(id, offset);
    out.hit(view, Hit::Scroll(id));
    if max > 0.0 {
        // measured at 150 %: a 12 px track 1 px in from the right, its thumb 10 px wide
        if ui.mobile_shown() {
            // the phone's: a thin bar over the list, no track (measured)
            let [w, from_right, ends] = PHONE_BAR;
            let room = (view.h - 2.0 * ends).max(0.0);
            let h = (room * share.unwrap_or(view.h / content).min(1.0)).min(room);
            let y = view.y + ends + (room - h) * offset / max;
            ui.late_bars.push(R::new(view.right() - from_right - w, y, w, h));
            return offset;
        }
        let bar = scroll_track(ui, view);
        out.rect(bar, th.scroll_track);
        // the tablet app's thumb a pill a device pixel inside its track all round (measured: 11 px
        // wide in a 13 px track, from a pixel under the track's top)
        let (inset, thumb, ends) = if ui.work.app {
            (TABLET_THUMB_INSET, bar.w - 2.0 * TABLET_THUMB_INSET, TABLET_THUMB_INSET)
        } else {
            (2.0 / 3.0, 20.0 / 3.0, 0.0)
        };
        let room = bar.h - 2.0 * ends;
        let share = share.unwrap_or(view.h / content).min(1.0);
        let h = (room * share).max(if ui.work.app { TABLET_THUMB_LEAST } else { 16.0 });
        let y = bar.y + ends + (room - h) * offset / max;
        let round = if ui.work.app { thumb / 2.0 } else { 2.0 };
        out.round(R::new(bar.x + inset, y, thumb, h), th.scroll_thumb, round);
        out.hit(bar, Hit::Slider(SliderId::List(id)));
    }
    offset
}

/// Where a list's scroll track stands (measured: 12 px wide, 1 px in from the list's right; the
/// tablet app's 13 px at the list's right, 2.5 px a unit).
fn scroll_track(ui: &Ui, view: R) -> R {
    if ui.work.app {
        let w = track_space(ui);
        return R::new(view.right() - w, view.y, w, view.h);
    }
    R::new(view.right() - SCROLL_TRACK_SPACE, view.y, 8.0, view.h)
}

/// The width a list's scroll track keeps at its right, units.
pub(super) fn track_space(ui: &Ui) -> f32 {
    if ui.mobile_shown() {
        // the phone's palettes keep none (measured)
        0.0
    } else if ui.work.app {
        TABLET_TRACK
    } else {
        SCROLL_TRACK_SPACE
    }
}
/// The phone's scroll bar over a list (measured, 2.57 px a unit: 5 px wide, 4 px in from the list's
/// right, 3 px in from its top and foot, black at 59 %).
const PHONE_BAR: [f32; 3] = [5.0 / 2.57, 4.0 / 2.57, 3.0 / 2.57];
pub(crate) const PHONE_BAR_INK: u32 = 0x9600_0000;
/// The desktop's.
const SCROLL_TRACK_SPACE: f32 = 26.0 / 3.0;
/// The tablet app's scroll tracks (measured on the tablet, 2.5 px a unit: the tool palette's, the
/// layer list's, the Preferences page's): 13 px wide at the list's right, the thumb 11 px, a pixel
/// in from each side.
pub(crate) const TABLET_TRACK: f32 = 13.0 / 2.5;
const TABLET_THUMB_INSET: f32 = 1.0 / 2.5;
/// The tablet app's shortest thumb (measured: 10 px in Tool Settings' 39 px track in landscape,
/// where its share would be 3).
pub(crate) const TABLET_THUMB_LEAST: f32 = 10.0 / 2.5;

/// How a palette draws the main and sub colours' discs and the clear colour's chip, px at 150 %.
struct ColourIcons {
    /// The main disc's radius; the sub disc's middle right of and under the main one's, its radius.
    main: f32,
    sub: [f32; 3],
    /// Each ring's outside from its disc's edge, the ring of the colour in use and the other's.
    ring: f32,
    focus: f32,
    other: f32,
    /// The chip's outline: its middle right of and under the main disc's, its width and height, the
    /// line's width.
    chip: [f32; 5],
    /// The checker's pill inside it (width, height) and the checker's width: six cells across and two
    /// down, centred on the chip, cut to the pill (0: square checks of [`TOOL_PILL_CHECK`]).
    pill: [f32; 3],
}

/// The tool palette's (measured at 150 %: the main colour's disc 19.75 px in radius, the sub colour's
/// 14.5 px with its middle 18 px right of and 15 px under the main one's; a ring round each 5.5 px out
/// from its disc, 4 px of the focus colour for the colour in use, 1.5 px of grey for the other; the
/// chip a pill 54 x 23 px outlined in grey, its middle 6 px right of and 47.5 px under the main disc's,
/// holding a white and grey checker 45 x 13 px, six cells across and two down).
const TOOL_ICONS: ColourIcons = ColourIcons {
    main: 19.75,
    sub: [18.0, 15.0, 14.5],
    ring: 5.5,
    focus: 4.0,
    other: 1.5,
    chip: [6.0, 47.5, 54.4, 23.0, 1.3],
    pill: [45.0, 13.0, 45.0],
};

/// The colour wheel's (measured at 150 % over two captures, within a tenth of a pixel: the main disc
/// 17.14 px in radius in a ring 22.5 px out, 3.82 px of the focus colour; the sub disc 12.32 px with
/// its middle 15.76 px right of and 12.74 px under the main one's, its grey ring 1.54 px, as far out;
/// the chip's outline 49 x 21 px, 1.5 px of grey, its middle 5 px right of and 42 px under the main
/// disc's; the checker's pill 37.8 x 10.4 px inside it, its cells 7.5 px across as the tool
/// palette's, the checker 45 px across cut to the pill).
const WHEEL_ICONS: ColourIcons = ColourIcons {
    main: 17.14,
    sub: [15.76, 12.74, 12.32],
    ring: 5.36,
    focus: 3.82,
    other: 1.54,
    chip: [5.0, 42.0, 49.0, 21.0, 1.5],
    pill: [37.8, 10.4, 45.0],
};

/// The main and sub colour icons, the main one's middle at (x, y); the clear colour's chip under
/// them, as `look` has them; `scale` makes all but the rings' widths smaller.
fn colour_icons(out: &mut Out, ui: &Ui, e: &Editor, (x, y): (f32, f32), look: &ColourIcons, scale: f32, th: &Theme) {
    let (main, sub) = ui.shown_colours(e);
    let ring_px = 1.0 / 1.5;
    let px = ring_px * scale;
    let [sdx, sdy, sub_r] = look.sub;
    let (mr, sr) = (look.main * px, sub_r * px);
    let (sx, sy) = (x + sdx * px, y + sdy * px);
    let draw_disc = |out: &mut Out, cx: f32, cy: f32, r: f32, c: Rgba, active: bool| {
        let px = ring_px;
        let outer = r + look.ring * px;
        let (ring, width) = if active { (th.focus, look.focus * px) } else { (other_ring(th), look.other * px) };
        out.disc(cx, cy, outer, ring);
        out.disc(cx, cy, outer - width, th.bar);
        out.disc(cx, cy, r, c.rgb_hex());
    };
    // the one in use in front; neither ringed in the focus colour while the clear colour is in use
    let clear = e.clear_colour();
    if ui.sub_active {
        draw_disc(out, x, y, mr, main, false);
        draw_disc(out, sx, sy, sr, sub, !clear);
    } else {
        draw_disc(out, sx, sy, sr, sub, false);
        draw_disc(out, x, y, mr, main, !clear);
    }
    out.hit(R::new(x - mr, y - mr, 2.0 * mr, 2.0 * mr), Hit::MainColour);
    // the sub colour's part showing below and right of the main one's
    out.hit(R::new(sx - sr * 0.2, sy - sr * 0.2, sr * 1.2, sr * 1.2), Hit::SubColour);
    let [cdx, cdy, cw, ch, line] = look.chip;
    let (cx, cy) = (x + cdx * px, y + cdy * px);
    let chip = R::new(cx - cw / 2.0 * px, cy - ch / 2.0 * px, cw * px, ch * px);
    if clear {
        // in use: the focus colour as the discs' ring (ours: the chip's isn't measured)
        out.outline(chip, th.focus, look.focus * ring_px, chip.h / 2.0);
    } else {
        out.outline(chip, other_ring(th), line * ring_px, chip.h / 2.0);
    }
    out.hit(chip, Hit::ClearColour);
    let [pw, ph, checker] = look.pill;
    let inner = R::new(cx - pw / 2.0 * px, cy - ph / 2.0 * px, pw * px, ph * px);
    if checker <= 0.0 {
        round_checker(out, inner, TOOL_PILL_CHECK);
        return;
    }
    out.round(inner, 0xFFFFFF, inner.h / 2.0);
    let (cell_w, cell_h) = (checker * px / 6.0, inner.h / 2.0);
    let left = cx - checker * px / 2.0;
    for row in 0..2u8 {
        for col in 0..6u8 {
            if (row + col) % 2 == 1 {
                // a grey cell: the pill's own shape cut to the cell, so the ends stay round
                out.clip(R::new(left + f32::from(col) * cell_w, inner.y + f32::from(row) * cell_h, cell_w, cell_h));
                out.round(inner, CHIP_GREY, inner.h / 2.0);
                out.unclip();
            }
        }
    }
}

/// A palette coloured row's marks (the official help's pictures: `#4D4D4D` on the colour).
const PALETTE_MARK: u32 = 0x4D4D4D;

/// The tool palette's separator lines, the other colour's ring and the chip's outline (measured
/// `#727272`).
const TOOL_LINE: u32 = 0x727272;
/// The ring of the colour not in use, and the lines (measured on the phone and the iPad in the light
/// interface: `#BDBDBD`).
fn other_ring(th: &Theme) -> u32 {
    shade(th, TOOL_LINE, 0xBDBDBD)
}
fn chosen_line(th: &Theme) -> u32 {
    let [dark, light] = CHOSEN_LINE;
    shade(th, dark, light)
}
/// The clear colour chip's grey cells (measured `#7F7F7F`).
const CHIP_GREY: u32 = 0x7F7F7F;

/// One slot of the tool palette: `cell` takes the press, `square` is lit while its tool is in hand (a
/// line `line` inside its edge), its icon in the middle.
fn tool_slot(out: &mut Out, ui: &mut Ui, e: &Editor, i: u8, s: &Slot, (cell, square, line): (R, R, f32), th: &Theme) {
    let available = s.tool.is_some() || s.mode != ToolMode::Draw;
    let hit = Hit::Tool(i);
    if ui.slot == i {
        // measured: the chosen colour with a dark line 1 px inside its edge
        out.rect(square, th.chosen_row);
        out.outline(square.inset(line), chosen_line(th), line, 0.0);
    } else if available && ui.hover == Some(hit) {
        out.rect(square, th.hover);
    }
    // a sub tool's own icon colour: a tile of it behind the icon, the icon dark (measured)
    let tile = s.tool.and_then(|name| icon_colour_of(e, name));
    if let Some(c) = tile {
        let t = square.centred(square.w * 31.0 / 37.0, square.w * 31.0 / 37.0);
        out.rect(t, c);
    }
    let ink = match (tile, available) {
        (Some(_), _) => 0x4D4D4D,
        (None, true) => th.icon,
        (None, false) => th.icon_disabled,
    };
    let side = square.w * 31.0 / 37.0;
    let own = s.tool.and_then(|name| e.tools().tools.iter().position(|t| t.name == name));
    if !own.is_some_and(|t| own_icon(out, ui, e, t, square.centred(side, side))) {
        out.icon(square, s.icon, ICON.min(square.w - 6.0), ink);
    }
    if available {
        out.hit(cell, hit);
    }
}

/// A tool palette wide enough for several tools side by side (measured on the iPad in two widths, 58
/// and 168 units: 2 and 6 across): slots at least [`TOOL_SLOT`] wide share the width less 3 units at
/// either side.
pub(crate) const TOOL_SLOT: f32 = 26.0;
const TOOL_GRID_IN: f32 = 3.0;
/// Each group starts a row of its own and is so tall a row; the rows [`TOOL_SLOT`] apart, the first
/// square 2 units under the group's top and 25 across.
pub(crate) const TOOL_GRID_ROW: f32 = 27.0;
const TOOL_GRID_DOWN: f32 = 2.0;
const TOOL_GRID_SQUARE: f32 = 25.0;
/// The line inside the lit square: a unit wide, a unit in (measured).
const TOOL_GRID_EDGE: f32 = 1.0;
/// The line between two groups: from its left, to its right, its height.
const TOOL_GRID_LINE: [f32; 3] = [4.0, 3.0, 1.0];

/// How many tools stand side by side in a tool palette `w` wide (1: the narrow column's own look).
/// (Between and beyond the two measured widths: GUESS, as many as fit.)
pub(crate) fn tools_across(w: f32) -> usize {
    let n = ((w - 2.0 * TOOL_GRID_IN) / TOOL_SLOT + 1e-3).floor();
    if n >= 2.0 { n as usize } else { 1 }
}

/// How the colours stand under the tools of a palette `w` wide and several tools across: the round
/// ones, or three pills in a row from the width where the small ones are as wide as they are tall
/// (measured: round at 58, pills at 168; between them GUESS).
pub(crate) fn tool_colour_pills(w: f32) -> bool {
    (w - TOOL_PILL_GAPS) / 4.0 >= TOOL_PILL
}

/// The pills' height, the gaps between the three together, how far in from its pill's edge each colour
/// stands (measured).
const TOOL_PILL: f32 = 30.0;
const TOOL_PILL_GAPS: f32 = 7.0;
const TOOL_PILL_IN: f32 = 3.5;
/// The colours' rims: the one in use, the others; the clear colour's checks' side (measured).
const TOOL_PILL_RIMS: [f32; 2] = [2.25, 1.0];
const TOOL_PILL_CHECK: f32 = 5.0;

/// The round colours under several tools a row (measured on the iPad, 2 px a unit; here px at 150 % as
/// [`TOOL_ICONS`]): the main disc 78 px across in a ring 94 px across, its middle 46.2 px in and 46
/// px under the tools' foot; the sub one 60 px across, 32.6 px right of and 28.5 px under it; the
/// clear colour's pill 106 x 40 px, its middle 10.8 px right and 88 px down.
const WIDE_TOOL_ICONS: ColourIcons = ColourIcons {
    main: 29.25,
    sub: [24.45, 21.4, 22.5],
    ring: 5.6,
    focus: 3.4,
    other: 1.5,
    chip: [8.1, 66.0, 79.5, 30.0, 1.5],
    pill: [69.0, 19.5, 0.0],
};
const WIDE_TOOL_MAIN: [f32; 2] = [23.1, 23.0];
const WIDE_TOOL_COLOURS: f32 = 77.5;

/// The tool palette with `across` tools side by side: each group's from a new row on, left to right, a
/// line between the groups; the colours under them.
fn tool_grid(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, across: usize, th: &Theme) {
    let pills = tool_colour_pills(r.w);
    let foot = if pills { TOOL_PILL } else { WIDE_TOOL_COLOURS };
    let [line_left, line_right, line_h] = TOOL_GRID_LINE;
    let groups: Vec<usize> = SLOTS.split_inclusive(|s| s.group_end).map(<[Slot]>::len).collect();
    let rows: usize = groups.iter().map(|n| n.div_ceil(across)).sum();
    let tools = rows as f32 * TOOL_GRID_ROW + groups.len().saturating_sub(1) as f32 * line_h;
    // (too low for them all: the colours keep the foot and the tools scroll, as in the narrow column)
    let pinned = tools + foot > r.h;
    let view = if pinned { R::new(r.x, r.y, r.w, (r.h - foot).max(0.0)) } else { r };
    let track = if pinned { track_space(ui) } else { 0.0 };
    let offset = scroll_list(out, ui, ScrollId::Tools, view, tools, th);
    if pinned {
        out.clip(view);
    }
    let pitch = (r.w - track - 2.0 * TOOL_GRID_IN) / across as f32;
    let side = TOOL_GRID_SQUARE.min(pitch - 1.0);
    let mut y = r.y - offset;
    let mut first = 0;
    for (g, n) in groups.iter().enumerate() {
        if g > 0 {
            out.rect(R::new(r.x + line_left, y, r.w - track - line_left - line_right, line_h), other_ring(th));
            y += line_h;
        }
        for (k, s) in SLOTS.iter().enumerate().skip(first).take(*n) {
            let (col, row) = ((k - first) % across, (k - first) / across);
            let x = r.x + TOOL_GRID_IN + col as f32 * pitch;
            let top = y + TOOL_GRID_DOWN + row as f32 * TOOL_SLOT;
            // (measured: the squares from their slots' left)
            let square = R::new(x, top, side, side);
            let cell = R::new(x, top - TOOL_GRID_DOWN / 2.0, pitch, TOOL_SLOT);
            tool_slot(out, ui, e, k as u8, s, (cell, square, TOOL_GRID_EDGE), th);
        }
        first += n;
        y += n.div_ceil(across) as f32 * TOOL_GRID_ROW;
    }
    if pinned {
        out.unclip();
        y = view.bottom();
    }
    out.rect(R::new(r.x, y, r.w, (r.bottom() - y).max(0.0) + 400.0), th.bar);
    if pills {
        tool_pills(out, ui, e, R::new(r.x, y, r.w, TOOL_PILL), th);
    } else {
        let [x, down] = WIDE_TOOL_MAIN;
        colour_icons(out, ui, e, (r.x + x, y + down), &WIDE_TOOL_ICONS, 1.0, th);
    }
}

/// The main, sub and clear colours as pills in the row `r`, the main one twice as wide as the others.
fn tool_pills(out: &mut Out, ui: &Ui, e: &Editor, r: R, th: &Theme) {
    let (main, sub) = ui.shown_colours(e);
    let clear = e.clear_colour();
    let small = (r.w - TOOL_PILL_GAPS) / 4.0;
    let gap = TOOL_PILL_GAPS / 2.0;
    let boxes = [
        (R::new(r.x, r.y, 2.0 * small, r.h), Some(main), Hit::MainColour, !clear && !ui.sub_active),
        (R::new(r.x + 2.0 * small + gap, r.y, small, r.h), Some(sub), Hit::SubColour, !clear && ui.sub_active),
        (R::new(r.x + 3.0 * small + 2.0 * gap, r.y, small, r.h), None, Hit::ClearColour, clear),
    ];
    let [focus, other] = TOOL_PILL_RIMS;
    for (b, colour, hit, active) in boxes {
        let (rim, width) = if active { (th.focus, focus) } else { (other_ring(th), other) };
        out.round(b, rim, b.h / 2.0);
        out.round(b.inset(width), th.bar, b.h / 2.0 - width);
        let inner = b.inset(TOOL_PILL_IN);
        match colour {
            Some(c) => out.round(inner, c.rgb_hex(), inner.h / 2.0),
            None => round_checker(out, inner, TOOL_PILL_CHECK),
        }
        out.hit(b, hit);
    }
}

/// The pill `b` of white and grey checks `side` across, two corners meeting in its middle, the one
/// under and right of it white (measured).
fn round_checker(out: &mut Out, b: R, side: f32) {
    out.round(b, 0xFFFFFF, b.h / 2.0);
    let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    let half = |room: f32| (room / 2.0 / side).ceil() as i32;
    let (across, down) = (half(b.w), half(b.h));
    for j in -down..down {
        for i in (-across..across).filter(|i| (i + j) % 2 != 0) {
            // the pill's own shape cut to the check, so the ends stay round
            out.clip(R::new(cx + i as f32 * side, cy + j as f32 * side, side, side));
            out.round(b, CHIP_GREY, b.h / 2.0);
            out.unclip();
        }
    }
}

fn tool_palette(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.list);
    let across = tools_across(r.w);
    if across > 1 && !ui.mobile_shown() {
        tool_grid(out, ui, e, r, across, th);
        return;
    }
    let m = ui.work.metrics();
    let tablet = ui.work.app;
    let gaps = m.slot_gaps;
    let tools_at = |slot_h: f32| {
        SLOTS.iter().map(|s| slot_h + if s.group_end { m.slot_separator } else { 0.0 }).sum::<f32>()
            + gaps.iter().sum::<f32>()
    };
    let content = tools_at(m.slot) + 60.0;
    // the tablet app's: where the tools and the colours don't fit, the colours keep the palette's
    // foot and the tools scroll above them (measured in landscape)
    let pinned = tablet && content > r.h;
    // and while they scroll their slots give the scroll track its room (measured in landscape: 82.3
    // px apart against 93.3 upright, the chosen square 81 px against 92, the separator lines 70 px
    // against 83, centred in what the track leaves; the icons keep their size)
    let shrink = if pinned { TABLET_SCROLL_SLOT_SHRINK } else { 0.0 };
    let (slot_h, square_s) = (m.slot - shrink, m.slot_square - shrink);
    let slot_line = m.slot_line - if pinned { TABLET_TRACK } else { 0.0 };
    let tools = tools_at(slot_h);
    let view = if pinned { R::new(r.x, r.y, r.w, (r.h - TOOL_FOOT).max(0.0)) } else { r };
    // the track a device pixel inside the palette at its right and top (measured: x 87-99 px in a
    // palette from 1 to 100, from 275 px under its top at 274 to the foot's top at 1466), kept even
    // where the smaller slots would fit
    let track_view = if pinned {
        let l = super::layout::DEVICE_LINE;
        R::new(view.x, view.y + l, view.w - l, (view.h - l).max(0.0))
    } else {
        view
    };
    if pinned {
        out.rect(scroll_track(ui, track_view), th.scroll_track);
    }
    let offset = scroll_list(out, ui, ScrollId::Tools, track_view, if pinned { tools } else { content }, th);
    if pinned {
        out.clip(view);
    }
    let mut y = r.y - offset;
    let track = match (content > r.h, tablet) {
        (false, _) => 0.0,
        (true, true) => TABLET_TRACK,
        (true, false) => 8.0,
    };
    let cx = r.x + (r.w - track) / 2.0;
    // measured at 150 %: the chosen square 1 px under its slot's top, half a pixel right of the
    // middle, its dark line 1 px inside its edge; the tablet app's (2.5 px a unit) at the slot's top
    // and in the middle (upright 5-96 px in a palette from 1 to 100, from 464 px for a slot from
    // 463.7), its line a device pixel in
    let px = 1.0 / 1.5;
    let (nudge, drop, line) =
        if tablet { (0.0, 0.0, super::layout::DEVICE_LINE) } else { (0.5 * px, (slot_h - square_s).min(px), px) };
    let mut separators = 0;
    for (i, s) in SLOTS.iter().enumerate() {
        let cell = R::new(r.x, y, r.w, slot_h);
        let square = R::new(cx + nudge - square_s / 2.0, y + drop, square_s, square_s);
        tool_slot(out, ui, e, i as u8, s, (cell, square, line), th);
        y += slot_h;
        if s.group_end {
            y += gaps.get(separators).copied().unwrap_or(0.0);
            separators += 1;
            // measured: 2 px tall, from 7 px in; on the tablet from 10 px, half a pixel right of
            // the middle
            let nudge = if ui.desktop { px } else { 0.2 };
            let x0 = cx + nudge - slot_line / 2.0;
            out.rect(R::new(x0, y, slot_line, m.slot_separator), other_ring(th));
            y += m.slot_separator;
        }
    }
    y += gaps.get(3).copied().unwrap_or(0.0);
    if pinned {
        out.unclip();
        y = view.bottom();
    }
    // the colours at the foot (measured: the main colour's middle 25.5 px in and 24.5 px under the
    // foot's top; the tablet app's a little smaller, as far under it)
    out.rect(R::new(r.x, y, r.w, (r.bottom() - y).max(0.0) + 400.0), th.bar);
    let s = if tablet { TABLET_COLOUR_ICONS } else { 1.0 };
    colour_icons(out, ui, e, (r.x + 25.5 * px * s, y + 24.5 * px), &TOOL_ICONS, s, th);
    let _ = e;
}

/// The tablet app's tool palette's colour icons against the touch size's (measured upright, 2.5 px
/// a unit: the main colour's disc 63 px across in a ring 80 px across, its middle 40 px from the
/// palette's left; the sub colour's disc 47 px across, its middle 28 px right of and 22 px under
/// the main one's; the clear colour chip's outline 86 x 37 px, its middle 9 px right of and 74 px
/// under the main one's; the rings' widths as they are).
pub(crate) const TABLET_COLOUR_ICONS: f32 = 0.945;

/// The tablet app's tool palette's foot holding the colours where it is pinned to the palette's
/// foot (measured in landscape, 2.5 px a unit: 133 px from the tools' end to the palette's line,
/// the main colour's middle 39.5 px under its top).
pub(crate) const TOOL_FOOT: f32 = 53.2;

/// How much shorter and narrower the tablet app's tool slots and their chosen square are while the
/// tools scroll (measured in landscape, 2.5 px a unit: 11 px).
pub(crate) const TABLET_SCROLL_SLOT_SHRINK: f32 = 11.0 / 2.5;

/// The tool in hand: the tool palette's slot, a drawing tool's tool, group and sub tool, and the
/// view tools' sub tool with the comic tool's group.
pub(crate) fn tool_in_hand(ui: &Ui, e: &Editor) -> [usize; 5] {
    let set = e.tools();
    [
        usize::from(ui.slot),
        set.current(),
        set.tool().map_or(0, |t| t.selected),
        set.group().map_or(0, |g| g.selected),
        usize::from(ui.mode_sub) | (usize::from(ui.comic_group) << 8),
    ]
}

/// The tablet app's tool group foot's select button: its square's left in from the foot's (measured:
/// its ink's middle 34.5 px in, 2.5 px a unit; the desktop's 4).
pub(crate) const TABLET_FOOT_SELECT: f32 = 1.8;
/// Its picture drawn half a pixel up and to the left of its place (measured: the front box's edges on
/// whole pixels, 120 and 147 px across from 1362 down; ours stood half a pixel right and lower).
pub(crate) const TABLET_FOOT_SELECT_NUDGE: f32 = 0.5 / 2.5;
/// Select with checkbox on: the tablet app's select button's square from the foot's left, 70 px
/// across (measured), in the lit menu line's blue, or this darker one while the foot is greyed
/// (measured before a tool was chosen).
pub(crate) const TABLET_FOOT_SELECT_ON: f32 = 70.0 / 2.5;
pub(crate) const TABLET_FOOT_SELECT_GREYED: u32 = 0x545C6E;
/// The select button's icon over that greyed square (measured: `#717683`, the lit icon's grey at
/// the greyed icons' 31 % over the square, as the greyed `#6D6D6D` is over the foot's `#4E4E4E`).
pub(crate) const TABLET_FOOT_SELECT_GREYED_ICON: u32 = 0x717683;
pub(crate) const TABLET_FOOT_SELECT_CORNER: f32 = 2.0 / 2.5;

/// Select with checkbox's box on each sub tool row, in units (measured on the tablet, 2.5 px a unit,
/// upright and in landscape alike): 40 px square, 5 px in from the row's left and top, over the
/// stroke's picture (which stays where it is); rimmed `#888888` round `#585858` as the dialogs'
/// check boxes, rounded as they are.
pub(crate) const SUB_CHECK: [f32; 2] = [5.0 / 2.5, 40.0 / 2.5];
pub(crate) const SUB_CHECK_RIM: u32 = 0x888888;
pub(crate) const SUB_CHECK_FILL: u32 = 0x585858;
/// A ticked row's tick (the New dialog's check boxes' too), from the box's top left in px: two
/// strokes 5 px wide with round ends and join, from (10, 21.88) down to (16.88, 30) and up to
/// (30, 10) (a raster fit to the reference's pixels, within 0.12 of their coverage), `#DADADA`.
pub(crate) const SUB_TICK: [f32; 7] = [10.0, 21.88, 16.88, 30.0, 30.0, 10.0, 5.0];
pub(crate) const SUB_TICK_INK: u32 = 0xDADADA;
/// The sub tool in hand's box: no rim, a `#B2B2B2` square 2.5 px inside it rounded 2.5 px, the tick
/// cut out of it in the box's grey, a little wider (fitted: (10.04, 21.32), (17.51, 29.98),
/// (29.97, 10.05), 5.5 px).
pub(crate) const SUB_CHECK_HAND: [f32; 2] = [2.5, 2.5];
pub(crate) const SUB_CHECK_HAND_FILL: u32 = 0xB2B2B2;
pub(crate) const SUB_TICK_HAND: [f32; 7] = [10.04, 21.32, 17.51, 29.98, 29.97, 10.05, 5.5];

/// A tick in box `b` (`SUB_TICK`'s numbers, px from its top left, on the tablet's 2.5 px a unit).
pub(crate) fn sub_tick(out: &mut Out, b: R, tick: [f32; 7], colour: u32) {
    let [ax, ay, vx, vy, bx, by, w] = tick.map(|v| v / 2.5);
    let at = |x: f32, y: f32| (b.x + x, b.y + y);
    let (a, v, e) = (at(ax, ay), at(vx, vy), at(bx, by));
    out.line(a.0, a.1, v.0, v.1, colour, w);
    out.line(v.0, v.1, e.0, e.1, colour, w);
    for (x, y) in [a, v, e] {
        out.disc(x, y, w / 2.0, colour);
    }
}

/// The boxes' fill (measured in the light interface on the iPad: `#F5F5F5` in a `#818181` rim, the
/// one in hand's `#4E4E4E` with a light tick).
fn check_fill(th: &Theme) -> u32 {
    shade(th, SUB_CHECK_FILL, 0xF5F5F5)
}

/// Select with checkbox's box on a sub tool's row (see [`SUB_CHECK`]): the sub tool in hand's
/// (`hand`) light with its tick cut out, a ticked one's rimmed with a light tick, the rest empty.
fn sub_check(out: &mut Out, row: R, hand: bool, ticked: bool, th: &Theme) {
    use super::layout::{TABLET_CORNER, TABLET_CORNER_IN};
    let [inset, size] = SUB_CHECK;
    let b = R::new(row.x + inset, row.y + inset, size, size);
    if hand {
        let [d, radius] = SUB_CHECK_HAND.map(|v| v / 2.5);
        out.round(b, check_fill(th), TABLET_CORNER);
        out.round(b.inset(d), shade(th, SUB_CHECK_HAND_FILL, th.icon), radius);
        sub_tick(out, b, SUB_TICK_HAND, check_fill(th));
    } else {
        let rim = shade(th, SUB_CHECK_RIM, 0x818181);
        out.rimmed(b, rim, check_fill(th), super::layout::DEVICE_LINE, TABLET_CORNER, TABLET_CORNER_IN);
        if ticked {
            sub_tick(out, b, SUB_TICK, shade(th, SUB_TICK_INK, th.icon));
        }
    }
}

/// The tablet app's "Add from downloads" row, in px (measured upright, 2.5 px a unit): its disc's
/// radius (30 px across) and its middle under the row's top, its plus cut out on whole pixels (arms
/// 20 px long and 5 thick); the gap from the disc to the words' box (the box's middle on the disc's:
/// half a pixel over it our capitals' ink was 943-962, half a pixel under it 945-964, theirs
/// 944-963); the disc, gap and words' advance centred across the list (its track too), then
/// shifted right (our words' advance runs about 6.7 px past their ink, theirs centred by their ink:
/// so the disc's middle 138.5 px left of the list's, the words' ink 243-509 for theirs 245-507, the
/// same middle).
pub(crate) const TABLET_DOWNLOADS: [f32; 4] = [15.0, 72.0, 12.5, 4.6];
/// Its plus: arms' length and thickness, px.
pub(crate) const TABLET_DOWNLOADS_PLUS: [f32; 2] = [20.0, 5.0];
/// Its disc's grey (lit, measured).
pub(crate) const TABLET_DOWNLOADS_DISC: u32 = 0xBFBFBF;

/// The icon colour of tool `name`'s sub tool in hand, if it has one.
fn icon_colour_of(e: &Editor, name: &str) -> Option<u32> {
    let t = e.tools().tools.iter().find(|t| t.name == name)?;
    t.group()?.sub_tool()?.icon_colour
}

/// Draws the icon of its own tool `tool`'s sub tool in hand has (a file brought in may give it one) in `r`.
/// False when it has none.
fn own_icon(out: &mut Out, ui: &mut Ui, e: &Editor, tool: usize, r: R) -> bool {
    let place = || {
        let t = e.tools().tools.get(tool)?;
        let g = t.group()?;
        let sub = g.sub_tool()?;
        Some((images::sub_tool_picture(images::SUB_TOOL_ICON, sub), sub.icon_picture.as_ref()?))
    };
    let Some((id, picture)) = place() else { return false };
    // (another picture for the same sub tool is another version)
    let version = picture.iter().fold(7u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    let v = ui.images.want(id, r.w, r.h, ui.density, version, 0.0);
    out.image(r, id, v);
    true
}

fn tool_group(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.list);
    let tablet = ui.work.app;
    // the phone's Select tool: the sub tools in cells side by side, the words its pages' size
    let cells = ui.tool_cells();
    let sub_words = match (cells, tablet) {
        (true, _) => super::mobile::form::WORDS,
        (_, true) => super::layout::SUB_TOOL_TEXT,
        _ => super::layout::sub_tool_text(),
    };
    let l = super::layout::DEVICE_LINE;
    // the tablet app's foot as Tool Settings' (measured: 1350-1408 px under the list's last pixel)
    let (foot, list_r) = r.split_bottom(if tablet { TABLET_SETTINGS_FOOT } else { 24.0 });
    out.rect(foot, th.bar);
    let slot = ui.slot;
    let mode = slot_mode(slot);
    // the foot (measured): select with checkbox at the left, then add from downloads (not built),
    // make a copy, delete; the tablet app's four greyed from the start until a tool is chosen, then
    // lit (downloads still taking no press). Select with checkbox on: its button's square in the lit
    // menu line's blue (greyed: darker), the icon as it is (measured: 103-172 x 1350-1408 px upright,
    // the foot's whole height)
    // (the phone's tool page has them lit at once: measured)
    let live = mode == ToolMode::Draw && (!tablet || ui.tool_chosen || ui.mobile_shown());
    let checks = e.prefs().sub_tool_checks;
    let lit = |on: bool| if on { th.icon } else { th.icon_disabled };
    let select_x = if tablet { TABLET_FOOT_SELECT } else { 4.0 };
    let select = if tablet {
        R::new(foot.x, foot.y, TABLET_FOOT_SELECT_ON, foot.h)
    } else {
        R::new(foot.x + select_x, foot.y, 24.0, foot.h)
    };
    if checks {
        let fill = if live { th.chosen } else { shade(th, TABLET_FOOT_SELECT_GREYED, 0xD8E3ED) };
        if tablet {
            // its top corners rounded about 2 px, its foot square (measured: the corner pixels
            // #595E69 at the top, #667085 at the foot)
            out.round(select, fill, TABLET_FOOT_SELECT_CORNER);
            out.rect(R::new(select.x, select.y + select.h / 2.0, select.w, select.h / 2.0), fill);
        } else {
            out.rect(select, fill);
        }
    }
    let select_ink =
        if tablet && checks && !live { shade(th, TABLET_FOOT_SELECT_GREYED_ICON, th.icon_disabled) } else { lit(live) };
    let nudge = if tablet { TABLET_FOOT_SELECT_NUDGE } else { 0.0 };
    out.icon(
        R::new(foot.x + select_x - nudge, foot.y - nudge, 24.0, foot.h),
        Icon::SelectCheck,
        SMALL_ICON,
        select_ink,
    );
    if live {
        out.hit(select, Hit::Act(Action::SubToolChecks));
    }
    // the tablet's foot draws its own heavier pictures (measured: lines about 2.5 px, the command
    // bar's 2 px), the arrow's head open
    let [tray_icon, copy_icon, delete_icon] = if tablet {
        [Icon::FootDownload, Icon::FootDuplicate, Icon::FootDelete]
    } else {
        [Icon::DownloadTray, Icon::Duplicate, Icon::Delete]
    };
    let tray = R::new(foot.right() - 82.0, foot.y, 24.0, foot.h);
    out.icon(tray, tray_icon, SMALL_ICON, lit(tablet && live));
    let copy = R::new(foot.right() - 54.0, foot.y, 24.0, foot.h);
    let delete = R::new(foot.right() - 26.0, foot.y, 24.0, foot.h);
    let can_delete = live && ui.can_delete_sub_tools(e);
    out.icon(copy, copy_icon, SMALL_ICON, lit(live));
    out.icon(delete, delete_icon, SMALL_ICON, lit(can_delete));
    if live {
        out.hit(copy, Hit::Act(Action::DuplicateSubTool));
    }
    if can_delete {
        out.hit(delete, Hit::Act(Action::AskDelete));
    }
    // the group buttons: the tool's groups (a view tool's one group)
    let comic = is_comic(mode);
    let (groups, chosen_group): (Vec<String>, usize) = match mode {
        ToolMode::Draw => e
            .tools()
            .tool()
            .map_or((Vec::new(), 0), |tool| (tool.groups.iter().map(|g| g.name.clone()).collect(), tool.selected)),
        _ if comic => {
            (crate::editor::comic::COMIC_GROUPS.iter().map(|g| (*g).to_owned()).collect(), usize::from(ui.comic_group))
        }
        _ => (vec![SLOTS.get(slot as usize).map_or("", |s| s.name).to_owned()], 0),
    };
    let icon = SLOTS.get(slot as usize).map_or(Icon::ToolPen, |s| s.icon);
    // the group row's height: its buttons wrap into rows (the comic tool's three a row, their
    // names cut short: measured)
    // the room before the first button and between two (the tablet app's a device pixel)
    let gap = if tablet { l } else { 2.0 };
    // the room before a row's first button and after its last: the tablet app's a device pixel; the
    // desktop's (measured at 150 %, the head's lines at 66 and 378 px) the line before the first rim,
    // and a pixel of the bar and the line after the last
    let (lead, tail) = if tablet { (gap, gap) } else { (4.0 / 3.0, 2.0) };
    let widths: Vec<f32> = if comic || groups.len() > 1 {
        // measured: two groups share a row, three or more go three a row
        let per_row = groups.len().clamp(1, 3);
        if tablet {
            groups.iter().map(|_| ((r.w - 4.0 * gap) / per_row as f32 - gap).max(40.0)).collect()
        } else {
            // the row's room shared out in whole pixels, the odd ones to the first (measured at 150 %:
            // 153 and 152 px of fill, 68-220 and 224-375)
            let px = 2.0 / 3.0;
            let room = ((r.w - lead - tail - (per_row - 1) as f32 * gap) / px + 0.01).floor().max(0.0) as usize;
            let (each, odd) = (room / per_row, room % per_row);
            (0..groups.len()).map(|i| ((each + usize::from(i % per_row < odd)) as f32 * px).max(40.0)).collect()
        }
    } else if tablet {
        groups
            .iter()
            .map(|n| {
                (TABLET_GROUP_WORDS + text_width(n, super::layout::SUB_TOOL_TEXT) + TABLET_GROUP_AFTER)
                    .max(TABLET_GROUP_BUTTON.0)
                    .min(r.w - 2.0 * gap)
            })
            .collect()
    } else {
        groups.iter().map(|n| (text_width(n, TEXT) + 40.0).max(148.0).min(r.w - lead - tail)).collect()
    };
    // a button wraps when it would pass the room after the row (a hair's slack for the sums)
    let wraps = |x: f32, w: f32| x + w > r.right() - tail + 0.01 && x > r.x + lead;
    let mut rows = 1.0;
    let mut x = r.x + lead;
    for w in &widths {
        if wraps(x, *w) {
            x = r.x + lead;
            rows += 1.0;
        }
        x += w + gap;
    }
    let head = if tablet {
        // measured on the tablet (2.5 px a unit): a line at the top and down its left (after the
        // column's two), the buttons from under it, 64 px tall, a pixel of the bar under them, then
        // the line over the list
        let pitch = TABLET_GROUP_BUTTON.1 + l;
        let head = l + rows * pitch + l;
        out.rect(R::new(r.x, r.y, r.w, head), th.bar);
        out.rect(R::new(r.x, r.y, r.w, l), th.splitter);
        out.rect(R::new(r.x, r.y + head - l, r.w, l), th.splitter);
        out.rect(R::new(r.x, r.y, l, head), th.splitter);
        head
    } else {
        // measured at 150 % (round 94's captures, the tab row from 67): a 1 px line along the top
        // (106), the buttons 36 px tall from 2 px under it (108-143), rows 39 px apart, a pixel of
        // the bar under the last row's rims and a 1 px line across (146), the list from 147; a 1 px
        // line down each side too (round 112's captures: 66 and 378 px, the column 66-378)
        let (button_h, pitch, hair, top) = (24.0, 26.0, 2.0 / 3.0, 4.0 / 3.0);
        let head = top + button_h + 3.0 * hair + (rows - 1.0) * pitch;
        out.rect(R::new(r.x, r.y, r.w, head), th.bar);
        out.rect(R::new(r.x, r.y, r.w, hair), th.splitter);
        out.rect(R::new(r.x, r.y + head - hair, r.w, hair), th.splitter);
        out.rect(R::new(r.x, r.y, hair, head), th.splitter);
        out.rect(R::new(r.right() - hair, r.y, hair, head), th.splitter);
        head
    };
    let (button_h, pitch, top) =
        if tablet { (TABLET_GROUP_BUTTON.1, TABLET_GROUP_BUTTON.1 + l, l) } else { (24.0, 26.0, 4.0 / 3.0) };
    // under the pointer (measured on the desktop, dark): the chosen one lighter, the others the
    // hovered tab's colour; the tablet app's as its other buttons'
    let (hover, chosen_hover) = if tablet { (th.hover, th.chosen) } else { (th.group_hover, th.group_chosen_hover) };
    let mut x = r.x + lead;
    let mut y = r.y + top;
    for (i, (name, w)) in groups.iter().zip(widths).enumerate() {
        if wraps(x, w) {
            x = r.x + lead;
            y += pitch;
        }
        let b = R::new(x, y, w, button_h);
        let hit = Hit::Group(i as u16);
        let fill = match (i == chosen_group, ui.hover == Some(hit)) {
            (true, false) => th.chosen,
            (true, true) => chosen_hover,
            (false, true) => hover,
            (false, false) => th.bar,
        };
        if tablet {
            // a one-pixel rim of the lines' colour, its corner pixels left out (measured)
            notched(out, b, th.splitter);
            notched(out, b.inset(l), fill);
        } else {
            // each in a 1 px rim of the lines' colour, chosen or not, the rim's corner pixels the bar's
            // and the fill's the rim's (measured at 150 %, round 112's captures: the rim at 143 and 180
            // round the fill's 144-179, row 143's rim 68-220 with 67 and 221 the bar's, row 144's fill
            // 69-219 with 68 and 220 the rim's; the unchosen one's alike)
            let px = 2.0 / 3.0;
            notched_by(out, b.inset(-px), th.splitter, px);
            notched_by(out, b, fill, px);
        }
        let tile = (i == chosen_group && mode == ToolMode::Draw)
            .then(|| e.tools().group().and_then(|g| g.sub_tool()).and_then(|sub| sub.icon_colour))
            .flatten();
        if let Some(c) = tile {
            out.rect(R::new(b.x + 2.0, b.y + 2.0, 21.0, b.h - 4.0), c);
        }
        let group_icon = if comic { comic_group_icon(i as u8) } else { group_icon(name, icon) };
        // measured: the group's icon 22 px and its name 11 units at 150 %
        let at = R::new(b.x + 3.0, b.y, 20.0, b.h);
        let in_hand = i == chosen_group && mode == ToolMode::Draw;
        if !(in_hand && own_icon(out, ui, e, e.tools().current(), at.centred(16.0, 16.0))) {
            out.icon(at, group_icon, 15.0, if tile.is_some() { 0x4D4D4D } else { th.icon });
        }
        let words = if tablet { TABLET_GROUP_WORDS } else { 26.0 };
        let text = R::new(b.x + words, b.y, b.w - words - 2.0, b.h);
        out.clip(text);
        out.text(text, name.clone(), sub_words, th.text, Align::Left);
        out.unclip();
        out.hit(b, hit);
        x += w + gap;
    }
    let view = R::new(list_r.x, list_r.y + head, list_r.w, (list_r.h - head).max(0.0));
    // the tablet app's rows and track from a pixel inside the list at its left, top and foot
    // (measured: the list from 103 x 341 px, its rows from 104 x 342, the track 342-1348 over the
    // list's last pixel)
    // the desktop's from a pixel under the list's top, the track too (measured at 150 %: the list's
    // grey at 147, the rows and the track from 148)
    let rows_view = if tablet {
        R::new(view.x + l, view.y + l, (view.w - l).max(0.0), (view.h - 2.0 * l).max(0.0))
    } else {
        R::new(view.x, view.y + 2.0 / 3.0, view.w, (view.h - 2.0 / 3.0).max(0.0))
    };
    let mut gradients: Vec<Option<Vec<u32>>> = Vec::new();
    // the locked sub tools' rows (a padlock by the name, the official guide)
    let mut locks: Vec<bool> = Vec::new();
    let names: Vec<(String, Option<&SubTool>, Icon)> = match mode {
        ToolMode::Draw => {
            let set = e.tools();
            set.group().map_or(Vec::new(), |grp| {
                grp.sub_tools
                    .iter()
                    .map(|sub| {
                        gradients.push(match &sub.op {
                            Some(OpSettings::Gradient(gt)) => Some(gradient_colours(gt, e, true)),
                            _ => None,
                        });
                        locks.push(sub.is_locked());
                        (sub.name.clone(), draws_strokes(sub).then_some(sub), sub_tool_icon(sub.op.as_ref(), icon))
                    })
                    .collect()
            })
        }
        _ => mode_subs(ui, mode).into_iter().map(|(name, icon)| (name, None, icon)).collect(),
    };
    let chosen = match mode {
        ToolMode::Draw => e.tools().group().map_or(0, |g| g.selected),
        _ => ui.mode_sub as usize,
    };
    // the tablet app's rows while its list hasn't room for a whole one (measured in landscape, the
    // list 72 px tall): as tall as the stroke's picture, the name and its box as far over the row's
    // foot as on a whole row; whole rows once the list holds them all (`sub_row_pitch`)
    let full_row = ui.work.metrics().sub_row;
    // a drawing tool's list ends with "Add from downloads" (measured; ours takes no press: no
    // downloads)
    let downloads = mode == ToolMode::Draw;
    let across = if cells { super::mobile::tool_page::cells_across(r.w) } else { 1 };
    let lines = names.len().div_ceil(across);
    let count = lines + usize::from(downloads);
    // (the phone's rows whole, as measured there)
    let needed = if ui.mobile_shown() { 1 } else { count };
    let row_h = sub_row_pitch(full_row, tablet, rows_view.h, needed);
    let raise = full_row - row_h;
    let view = rows_view;
    out.clip(view);
    // measured: the list keeps its scroll track at the right even when everything fits
    let fits = count as f32 * row_h <= view.h;
    if fits && !cells {
        out.rect(scroll_track(ui, view), th.scroll_track);
    }
    // the tablet app's thumb the share of the rows shown whole (measured in landscape: 10 px of the
    // 70 px track, seven rows of which one shows whole; their pixels' share would be 12 px)
    let share = tablet.then(|| (view.h / row_h).floor().max(1.0) / count.max(1) as f32);
    let (group, number) = match mode {
        ToolMode::Draw => (e.tools().tool().map_or(0, |t| t.selected), e.tools().sub_tool().id.number()),
        _ => (usize::from(ui.comic_group), 0),
    };
    let hand = [u64::from(ui.slot), group as u64, chosen as u64, number];
    show_chosen(ui, hand, (chosen / across) as f32 * row_h, row_h, view.h);
    let offset = scroll_list_by(out, ui, ScrollId::SubTools, view, count as f32 * row_h, share, th);
    // (the phone's cells reach the panel's right, no track while they fit: measured)
    let room = if cells && fits { view.w } else { view.w - track_space(ui) };
    let w = room / across as f32;
    // the line under each row and at its right (the tablet app's a device pixel, measured)
    let line = if tablet { l } else { 2.0 / 3.0 };
    if downloads {
        // measured at 150 %: a filled 18 px disc with a plus and the words 10 px after it, the
        // two centred across the list (its scroll track too) and 43.5 px under the last row's top
        let row = R::new(view.x, view.y + lines as f32 * row_h - offset, w, row_h - 1.0);
        let label = "Add from downloads";
        let size = sub_words;
        let text_w = text_width(label, size);
        if tablet {
            // measured on the tablet (see `TABLET_DOWNLOADS`): lit, the plus on whole pixels
            let [radius, down, gap, shift] = TABLET_DOWNLOADS.map(|v| v * l);
            let left = view.x + (view.w - 2.0 * radius - gap - text_w) / 2.0 + shift;
            let (cx, cy) = (left + radius, row.y + down - raise);
            out.disc(cx, cy, radius, shade(th, TABLET_DOWNLOADS_DISC, th.list_disc));
            let [long, thick] = TABLET_DOWNLOADS_PLUS.map(|v| v * l);
            // the plus's middle on the nearest pixel corner, its arms from the whole pixels at or
            // before their ends (its 5 px arms half a pixel up and left of the disc's middle)
            let whole = |v: f32| (v / l + 1e-3).floor() * l;
            let (px_, py_) = ((cx / l + 0.5).floor() * l, (cy / l + 0.5).floor() * l);
            out.rect(R::new(whole(px_ - long / 2.0), whole(py_ - thick / 2.0), long, thick), th.list);
            out.rect(R::new(whole(px_ - thick / 2.0), whole(py_ - long / 2.0), thick, long), th.list);
            let text = R::new(cx + radius + gap, cy - 8.5, text_w + 4.0, 17.0);
            out.text(text, label, size, th.text, Align::Left);
        } else {
            let (disc_r, gap) = (6.0, 20.0 / 3.0);
            let left = view.x + (view.w - 2.0 * disc_r - gap - text_w) / 2.0;
            let (cx, cy) = (left + disc_r, row.y + 29.0);
            // (lit, though it takes no press, as measured in both themes; the plus 12 px long and 3
            // thick, half a pixel up and left of the disc's middle)
            out.disc(cx, cy, disc_r, th.list_disc);
            let px = 1.0 / 1.5;
            out.rect(R::new(cx - 6.0 * px, cy - 2.0 * px, 12.0 * px, 3.0 * px), th.list);
            out.rect(R::new(cx - 2.0 * px, cy - 6.0 * px, 3.0 * px, 12.0 * px), th.list);
            let text = R::new(cx + disc_r + gap, cy - 8.5, text_w + 4.0, 17.0);
            out.text(text, label, size, th.text, Align::Left);
        }
    }
    let mut dragged = None;
    // Select with checkbox (a drawing tool's rows): a box on each row, the ticked rows other than
    // the one in hand in the selected rows' blue with the chosen name's box (measured: #4F545F)
    let checks = checks && mode == ToolMode::Draw;
    let ticked = if checks { ui.ticked_sub_tools(e) } else { Vec::new() };
    for (i, (name, preview, icon)) in names.into_iter().enumerate() {
        // measured: 53 px of row and a 1 px line under it at 150 % (the tablet's 89 px and 1 px), the
        // desktop's from a pixel in (the list's grey at the column's first pixel)
        let inset = if tablet { 0.0 } else { 1.0 / 1.5 };
        let (left, down) = (view.x + (i % across) as f32 * w, view.y + (i / across) as f32 * row_h - offset);
        let row = R::new(left + inset, down, w - inset, row_h - line);
        if row.bottom() < view.y || row.y > view.bottom() {
            continue;
        }
        let hit = Hit::SubTool(i as u16);
        let tick = ticked.contains(&i);
        if i == chosen {
            out.rect(row, th.chosen_row);
        } else if tick {
            out.rect(row, th.selected_row);
        } else if ui.hover == Some(hit) {
            out.rect(row, th.hover);
        }
        out.rect(R::new(row.x, row.bottom(), row.w, line), th.divider);
        // measured: a 1 px line closes the row at its right, before the scroll track
        out.rect(R::new(row.right() - line, row.y, line, row.h + if tablet { l } else { 1.0 }), th.divider);
        match (preview, gradients.get(i).cloned().flatten()) {
            (_, Some(colours)) => {
                // as tall on a short row as on a whole one (as the stroke pictures stay)
                let bar = R::new(row.x + 1.0, row.y + 1.0, (row.w * 0.63).min(128.0), (full_row - line) * 0.64);
                gradient_bar(out, bar, &colours, th);
            }
            (Some(sub), None) => {
                // measured: the preview's area 191 × 35 units from the row's corner, drawn in
                // screen pixels (the name over it)
                let p = R::new(row.x, row.y, row.w.min(images::ROW_AREA.0), row.h.min(images::ROW_AREA.1));
                let dark = if ui.theme == ThemeKind::Light { images::ROW_DARK } else { 0 };
                if sub.settings.tip.is_missing() {
                    out.text(images::unread_words(p), images::UNREAD_TIP, sub_words, th.text, Align::Left);
                } else {
                    let id = images::sub_tool_picture(images::PREVIEW, sub);
                    let v = ui.images.want_stroke(id, p.w, p.h, ui.density, sub, ui.density, dark);
                    out.image(p, id, v);
                }
            }
            (None, None) => out.icon(R::new(row.x + 4.0, row.y + 2.0, 20.0, 20.0), icon, 16.0, th.icon),
        }
        // the tablet's names a little narrower than ours at the desktop's size (see
        // `TABLET_SUB_NAME_FIT`)
        let name_size = if tablet && !cells { sub_words * TABLET_SUB_NAME_FIT } else { sub_words };
        let tw = text_width(&name, name_size);
        if tablet {
            // measured on the tablet (2.5 px a unit): the words' ink ends 8 px short of the row's
            // right (ours: their advance 2.5 px short, as the desktop's) and their capitals' middle
            // 69 px under its top; on the chosen row a 36 px box from 4 px before their ink (1.5 px
            // before our words' advance: our face's first letters start about 2.5 px into it) to
            // 3 px short of the right, 51 px under the top, #3E3E3E at half over the row
            let [before, after, down, tall, end] = TABLET_SUB_NAME;
            let tx = row.right() - end - tw;
            let chip = R::new(tx - before, row.y + down - raise, row.right() - after - (tx - before), tall);
            if i == chosen || tick {
                // (the light interface's: the list's grey, measured on the phone: #CED8E2 over #B8CADE)
                let over = if ui.theme == ThemeKind::Light { th.list } else { TABLET_SUB_CHIP };
                out.rect_a(chip, with_alpha(over, 0.5), 0.0);
            }
            out.text(R::new(tx, chip.y, tw, chip.h), name.clone(), name_size, th.text, Align::Left);
            if locks.get(i) == Some(&true) {
                lock_mark(out, chip.x, chip.y + chip.h / 2.0, th);
            }
        } else {
            // measured (`d115_dark_full`, both themes): on the chosen row the name's box in the
            // selected rows' colour, rounded, 24 px tall from 27 px under the row's top, ending 3 px
            // short of the row's right; the name's ink 2 px short of the box's end
            let label = R::new(row.right() - tw - 4.0 - 2.0 / 1.5, row.y + 18.0, tw + 4.0 - 1.0 / 1.5, 17.0);
            if i == chosen || tick {
                name_box(out, R::new(label.x, label.y, label.w, 16.0), th.selected_row);
            }
            // (set from its right end, 4 px short of the row's: measured, every name's)
            let end = R::new(label.x + 5.0 / 3.0, label.y, tw + 1.0, label.h);
            out.text(end, name.clone(), name_size, th.text, Align::Right);
            if locks.get(i) == Some(&true) {
                lock_mark(out, label.x, label.y + 8.0, th);
            }
        }
        out.hit(row, hit);
        if checks {
            sub_check(out, row, i == chosen, tick, th);
            let [inset, size] = SUB_CHECK;
            out.hit(R::new(row.x + inset, row.y + inset, size, size), Hit::SubToolCheck(i as u16));
        }
        if let Some((from, x, y)) = ui.reorder
            && from == i
        {
            dragged = Some((row, x, y, name));
        }
    }
    // a sub tool dragged along the list: a red line where it will land, its copy at the pointer
    if let Some((row, x, y, name)) = dragged {
        let slot = ui.drop_slot(x, y);
        if cells {
            // (between cells side by side: upright, the copy's middle at the pointer; ours)
            let (left, top) = (view.x + (slot % across) as f32 * w, view.y + (slot / across) as f32 * row_h - offset);
            out.rect(R::new((left - 1.0).max(view.x), top, 2.0, row_h), DROP_LINE);
        } else {
            let line_y = view.y + slot as f32 * row_h - offset - 1.0;
            out.rect(R::new(view.x, line_y - 1.0, w, 2.0), DROP_LINE);
        }
        let ghost_x = if cells { x - row.w / 2.0 } else { row.x };
        let ghost = R::new(ghost_x, y - row.h / 2.0, row.w, row.h);
        out.rect_a(ghost, 0x80808080, 0.0);
        out.text(R::new(ghost.x, ghost.y + 16.0, ghost.w - 8.0, 17.0), name, TEXT, th.text, Align::Right);
    }
    out.unclip();
}

/// Another sub tool in hand than when the Tool Group palette's list was last drawn (`hand`: its tool, group,
/// place and number), however it was taken (a press, a key, Quick Access, a file brought in, the last
/// run's): the list `view` tall goes no further than it takes to show its whole row, `row` tall at `top`.
/// After that the list stays where it is scrolled to.
fn show_chosen(ui: &mut Ui, hand: [u64; 4], top: f32, row: f32, view: f32) {
    if view < 1.0 || ui.list_hand.replace(hand) == Some(hand) {
        return;
    }
    let at = ui.scroll.get(&ScrollId::SubTools).copied().unwrap_or(0.0);
    ui.scroll.insert(ScrollId::SubTools, at.max(top + row - view).min(top));
}

/// GUESS (not measured): a locked sub tool's padlock, its box's size and the room after it before
/// the name's box.
pub(crate) const SUB_LOCK_MARK: (f32, f32) = (12.0, 3.0);

/// A locked sub tool row's padlock, ending before `x` (the name's box), its middle at `y`.
fn lock_mark(out: &mut Out, x: f32, y: f32, th: &Theme) {
    let (size, gap) = SUB_LOCK_MARK;
    let b = R::new(x - gap - size, y - size / 2.0, size, size);
    out.icon(b, Icon::LockMark, size / (super::draw::GLYPH_SCALE * LOCK_MARK_INK), th.icon);
}

/// The sub tools (their names and icons) of a tool that isn't kept with the drawing tools: what the
/// pointer does in `mode`.
pub(crate) fn mode_subs(ui: &Ui, mode: ToolMode) -> Vec<(String, Icon)> {
    subs_of(mode, ui.comic_group)
}

/// The groups of the tool at `slot` when it isn't a drawing one, each its name and its sub tools (the
/// comic tool's five, any other's one, named as the tool: as the Tool Group palette shows them).
pub(crate) fn slot_groups(slot: u8) -> Vec<(&'static str, Vec<(String, Icon)>)> {
    let mode = slot_mode(slot);
    if mode == ToolMode::Draw {
        return Vec::new();
    }
    if is_comic(mode) {
        let groups = crate::editor::comic::COMIC_GROUPS.iter().enumerate();
        return groups.map(|(g, name)| (*name, subs_of(mode, g as u8))).collect();
    }
    vec![(SLOTS.get(usize::from(slot)).map_or("", |s| s.name), subs_of(mode, 0))]
}

/// The sub tools of `mode`'s tool (the comic tool's those of its group `comic_group`).
fn subs_of(mode: ToolMode, comic_group: u8) -> Vec<(String, Icon)> {
    match mode {
        ToolMode::Eyedropper => EYEDROPPER_SUBS.iter().map(|(n, _, i)| ((*n).to_owned(), *i)).collect(),
        ToolMode::Ruler(_) => {
            crate::editor::rulers::RULER_KINDS.iter().map(|n| ((*n).to_owned(), Icon::ToolRuler)).collect()
        }
        ToolMode::Figure(_) => {
            crate::editor::figures::FIGURE_SUBS.iter().map(|n| ((*n).to_owned(), Icon::ToolFigure)).collect()
        }
        ToolMode::Operation(_) => OPERATION_SUBS.iter().map(|(n, i)| ((*n).to_owned(), *i)).collect(),
        ToolMode::Correct(_) => CORRECT_SUBS.iter().map(|(n, i)| ((*n).to_owned(), *i)).collect(),
        ToolMode::Liquify => vec![("Liquify".to_owned(), Icon::ToolLiquify)],
        _ if is_comic(mode) => crate::editor::comic::group_subs(comic_group)
            .iter()
            .enumerate()
            .map(|(k, n)| ((*n).to_owned(), comic_icon(comic_group, k)))
            .collect(),
        _ => MOVE_SUBS.iter().map(|(n, _, i)| ((*n).to_owned(), *i)).collect(),
    }
}

/// Whether `sub` shows a stroke it draws; a tool that lays no strokes shows its icon (the selection pens
/// their stroke, as measured).
pub(crate) fn draws_strokes(sub: &SubTool) -> bool {
    match &sub.op {
        None => true,
        Some(OpSettings::Select(st)) => st.shape == SelectShape::Pen,
        Some(_) => false,
    }
}

/// Whether the tool in hand lays paint with a brush (its size and opacity its own).
pub(crate) fn paints(e: &Editor) -> bool {
    e.tools().group().and_then(|g| g.sub_tool()).is_some_and(draws_strokes)
}

/// Whether `sub` is the plain lasso.
pub(crate) fn is_lasso(sub: &SubTool) -> bool {
    matches!(&sub.op, Some(OpSettings::Select(s)) if s.shape == SelectShape::Lasso && !s.magnetic)
}

/// The icon a sub tool's row shows (a tool that lays no strokes), else `tool`'s.
pub(crate) fn sub_tool_icon(op: Option<&OpSettings>, tool: Icon) -> Icon {
    match op {
        Some(OpSettings::Select(s)) => match s.shape {
            SelectShape::Lasso => Icon::LassoSingle,
            SelectShape::Rectangle => Icon::SelectRectangle,
            SelectShape::Ellipse => Icon::GradEllipse,
            SelectShape::Polyline => Icon::ToolCorrectLine,
            SelectShape::Pen => Icon::PenEdit,
            SelectShape::Shrink => Icon::LassoSingle,
        },
        Some(OpSettings::Fill(f)) => match f.kind {
            craftstudiopaint_engine::optools::FillKind::Enclose => Icon::LassoSingle,
            craftstudiopaint_engine::optools::FillKind::Leftover => Icon::PenEdit,
            craftstudiopaint_engine::optools::FillKind::Press => Icon::ToolFill,
            craftstudiopaint_engine::optools::FillKind::Select => Icon::ToolAutoSelect,
            craftstudiopaint_engine::optools::FillKind::Freeform => Icon::ToolGradient,
        },
        Some(OpSettings::LassoFill(_)) => Icon::LassoSingle,
        Some(OpSettings::Gradient(_)) => Icon::ToolGradient,
        Some(OpSettings::Text(_)) => Icon::ToolText,
        None => tool,
    }
}

/// A gradient sub tool's colours along it, `0xAARRGGBB`: in the drawing colours, or (`listed`)
/// as the list pictures them, the main colour red and the sub colour white (measured).
fn gradient_colours(g: &GradientTool, e: &Editor, listed: bool) -> Vec<u32> {
    let (main, sub) = if listed { (Rgba::new(1.0, 0.0, 0.0, 1.0), Rgba::WHITE) } else { (e.colour(), e.sub_colour()) };
    let grad = g.gradient(main, sub, (0.0, 0.0), (1.0, 0.0));
    (0..24)
        .map(|i| {
            let c = grad.colour_at(i as f32 / 23.0);
            ((c.a.clamp(0.0, 1.0) * 255.0).round() as u32) << 24 | c.rgb_hex()
        })
        .collect()
}

/// How far past its ends the gradient bar takes presses (a node there is picked within it).
pub(crate) const GRADIENT_INSET: f32 = 6.0;
/// How far under the bar's hit a node is dragged to take it away.
pub(crate) const GRADIENT_OFF: f32 = 24.0;
/// The gradient bar's row with its separator, and how much taller its (+) makes it (measured at
/// 150 %, the touch size: the row 82 px; two 36 px buttons 41 px apart, 82 px in all).
pub(crate) const GRADIENT_ROW: f32 = 82.0 / 1.5;
pub(crate) const GRADIENT_OPEN: f32 = 82.0 / 1.5;
/// The bar in its row (measured at 150 %): 41 px in from the palette's left, 19 px short of its
/// right, 21 px under the row's top and 37 px tall with its rim.
pub(crate) const GRADIENT_BAR: (f32, f32, f32, f32) = (41.0 / 1.5, 21.0 / 1.5, 19.0 / 1.5, 37.0 / 1.5);

/// A gradient drawn across `r` in slices over a checkerboard (its clear parts showing it).
pub(super) fn gradient_bar(out: &mut Out, r: R, colours: &[u32], th: &Theme) {
    out.clip(r);
    out.checker(r, 5.0, th.checker_a, th.checker_b);
    let n = colours.len().max(1) as f32;
    for (i, c) in colours.iter().enumerate() {
        let x = r.x + r.w * i as f32 / n;
        out.rect_a(R::new(x, r.y, r.w / n + 0.6, r.h), *c, 0.0);
    }
    out.unclip();
}

/// A row of `icons` as segmented buttons ending in its list arrow, right-aligned at `right`;
/// `on(i)` lights button `i`. Each takes the row item's press.
#[allow(clippy::too_many_arguments)]
fn segments(
    out: &mut Out,
    right: f32,
    y: f32,
    icons: &[Icon],
    on: impl Fn(usize) -> bool,
    item: u32,
    enabled: bool,
    th: &Theme,
) {
    // measured: buttons 31 px, the arrow 21 px, the group 36 px tall at 150 %
    let (bw, arrow, h) = (31.0 / 1.5, 14.0, 24.0);
    let w = icons.len() as f32 * bw + arrow;
    let g = R::new(right - w, y, w, h);
    out.rect(g, th.segment);
    out.outline(g, th.segment_rim, 1.0, 0.0);
    for (i, icon) in icons.iter().enumerate() {
        let b = R::new(g.x + i as f32 * bw, g.y, bw, h);
        if on(i) {
            out.rect(b, th.segment_chosen);
            out.outline(b, th.segment_chosen_rim, 1.0, 0.0);
        }
        out.icon(b.inset(2.0), *icon, 15.0, if enabled { th.icon } else { th.icon_disabled });
        if enabled {
            out.hit(b, Hit::PropButton(item, i as u8));
        }
    }
    out.icon(R::new(g.right() - arrow, g.y, arrow, h), Icon::ChevronDown, 11.0, th.icon_disabled);
}

fn tool_settings(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    let m = ui.work.metrics();
    // (the tablet app's foot 59 px, measured: 1350-1408 px under the list's last pixel at 1349)
    let (foot, list_r) = r.split_bottom(if ui.work.app { TABLET_SETTINGS_FOOT } else { 24.0 });
    // the foot: reset to default, then the advanced settings (measured)
    let drawing = slot_mode(ui.slot) == ToolMode::Draw;
    let reset = R::new(foot.right() - 54.0, foot.y, 24.0, foot.h);
    out.icon(reset, Icon::ResetRotation, SMALL_ICON, if drawing { th.icon } else { th.icon_disabled });
    let wrench = R::new(foot.right() - 26.0, foot.y, 24.0, foot.h);
    out.icon(wrench, Icon::Wrench, SMALL_ICON, if drawing { th.icon } else { th.icon_disabled });
    if drawing {
        out.hit(reset, Hit::Act(Action::AskReset));
        out.hit(wrench, Hit::Act(Action::Advanced));
    }
    let op = e.tools().op().cloned();
    let tablet = ui.work.app;
    let l = super::layout::DEVICE_LINE;
    // the tablet app's (measured, 2.5 px a unit): a third device pixel of the splitter's colour
    // beside the preview after the column's two, a line over and under the preview, which is 98 px
    // tall
    // the sub tool's name over its stroke (a tool laying no strokes: over a plain band, the lock
    // at its right)
    let (head, body) = list_r.split_top(if tablet { TABLET_PREVIEW_ROOM } else { 38.0 });
    let pv = if tablet {
        out.rect(R::new(head.x, head.y, head.w, l), th.splitter);
        out.rect(R::new(head.x, head.y, l, head.h), th.splitter);
        R::new(head.x + l, head.y + l, head.w - l, head.h - 2.0 * l)
    } else {
        R::new(head.x, head.y, head.w, head.h - 1.0)
    };
    // the tablet app's rows end on a whole pixel (measured: the track 590-602 px, the buttons'
    // rims crisp)
    let body = if tablet {
        let right = (body.right() / l + 1e-3).floor() * l;
        R::new(body.x, body.y, (right - body.x).max(0.0), body.h)
    } else {
        body
    };
    let band = R::new(pv.x, pv.y, pv.w - 26.0, pv.h);
    let phone = ui.mobile_shown();
    match (drawing, &op) {
        (true, None) => {
            // measured: a black stroke over the band's light left half and its dark right half,
            // the band running under the lock
            let full = pv;
            out.rect(full, th.bar);
            out.rect(R::new(full.x, full.y, full.w / 2.0, full.h), 0xB4B4B4);
            // (the phone's wave runs over most of the band: measured)
            let id = if phone { images::PHONE_PREVIEW } else { images::SETTINGS_PREVIEW };
            let v = ui.images.want_stroke(id, full.w, full.h, ui.density, e.tools().sub_tool(), ui.density, 0);
            out.image(full, id, v);
        }
        (true, Some(OpSettings::Gradient(g))) => {
            out.rect(band, th.bar);
            let bar = R::new(band.x, band.y + 18.0, band.w * 0.55, band.h - 18.0);
            gradient_bar(out, bar, &gradient_colours(g, e, false), th);
        }
        (true, Some(_)) => out.rect(band, th.bar),
        // the ruler and correct line tools: a plain band (measured), the others a light one
        (false, _)
            if matches!(
                slot_mode(ui.slot),
                ToolMode::Ruler(_)
                    | ToolMode::Correct(_)
                    | ToolMode::Frame(_)
                    | ToolMode::Balloon(_)
                    | ToolMode::Stream(_)
                    | ToolMode::Figure(_)
            ) =>
        {
            out.rect(band, th.bar)
        }
        (false, _) => out.rect(band, 0xE6E6E6),
    }
    if tablet {
        out.rect(R::new(list_r.x, head.bottom() - l, list_r.w, l), th.splitter);
    } else {
        out.hline(list_r.x, list_r.right(), head.bottom() - 0.5, th.splitter);
    }
    // the padlock: the sub tool in hand locked or not; a press locks or unlocks it (the guide)
    let padlock = R::new(head.right() - 22.0, head.bottom() - 20.0, 18.0, 18.0);
    let locked = drawing && e.tools().sub_tool().is_locked();
    out.icon(padlock, if locked { Icon::Lock } else { Icon::Unlocked }, 13.0, th.icon);
    if drawing {
        out.hit(padlock, Hit::Act(Action::LockSubTool));
    }
    // the sub tool in hand (measured: "Curve ruler", "Figure ruler")
    let name = match ui.sub_mode(ui.mode_sub) {
        _ if drawing => e.tools().sub_tool().name.clone(),
        // the object tool with a line picked: the layer's name (measured), else the sub tool's
        ToolMode::Operation(sub) => match e.picked().and_then(|p| e.document().layer(p.layer)) {
            Some(l) if sub == 0 => l.name.clone(),
            // a frame folder chosen: its name (measured)
            _ if sub == 0 && e.chosen_frame().is_some() => {
                e.document().layer(e.layer()).map_or(String::new(), |l| l.name.clone())
            }
            _ => OPERATION_SUBS.get(usize::from(sub)).map_or("", |s| s.0).to_owned(),
        },
        ToolMode::Correct(sub) => CORRECT_SUBS.get(usize::from(sub)).map_or("", |s| s.0).to_owned(),
        ToolMode::Liquify => "Liquify".to_owned(),
        ToolMode::Frame(sub) => {
            crate::editor::frames::FRAME_SUBS.get(usize::from(sub)).copied().unwrap_or("").to_owned()
        }
        ToolMode::Balloon(sub) => crate::editor::comic::ComicTool::Balloon(sub).name().to_owned(),
        ToolMode::Stream(sub) => crate::editor::comic::ComicTool::Stream(sub).name().to_owned(),
        ToolMode::Ruler(kind) => {
            crate::editor::rulers::RULER_KINDS.get(usize::from(kind)).copied().unwrap_or("Ruler").to_owned()
        }
        ToolMode::Figure(sub) => {
            crate::editor::figures::FIGURE_SUBS.get(usize::from(sub)).copied().unwrap_or("").to_owned()
        }
        _ => SLOTS.get(ui.slot as usize).map_or(String::new(), |s| s.name.to_owned()),
    };
    // what is being worked on, under the name (measured: "[Editing Vector]" with vector lines
    // picked, "[Editing Text]" while a text is typed)
    let editing = match ui.sub_mode(ui.mode_sub) {
        ToolMode::Operation(0) if e.picked().is_some() => Some("[Editing Vector]"),
        ToolMode::Operation(0)
            if matches!(e.comic_pick(), Some(crate::editor::comic_edit::ComicPick::Balloon { .. })) =>
        {
            Some("[Editing Balloon]")
        }
        ToolMode::Operation(0)
            if matches!(e.comic_pick(), Some(crate::editor::comic_edit::ComicPick::Streams { .. })) =>
        {
            let speed = e
                .document()
                .layer(e.layer())
                .and_then(|l| l.streams.as_ref())
                .is_some_and(|s| s.kind == craftstudiopaint_engine::comic::StreamKind::Speed);
            Some(if speed { "[Editing Speed lines]" } else { "[Editing Focus lines]" })
        }
        ToolMode::Operation(0) if e.chosen_frame().is_some() => Some("[Editing Frame Border]"),
        // (the official help's picture)
        ToolMode::Operation(0) if e.keyframes_on() && !e.key_editing() => Some("[Editing Animation]"),
        ToolMode::Operation(0) if e.image_material().is_some() => Some("[Editing Image settings]"),
        _ if drawing && e.editing_text().is_some() => Some("[Editing Text]"),
        _ => None,
    };
    let plain_band = op.is_some()
        || matches!(
            slot_mode(ui.slot),
            ToolMode::Ruler(_)
                | ToolMode::Correct(_)
                | ToolMode::Frame(_)
                | ToolMode::Balloon(_)
                | ToolMode::Stream(_)
                | ToolMode::Figure(_)
        );
    if plain_band && editing.is_none() {
        out.text(R::new(head.x + 2.0, head.y + 1.0, head.w - 30.0, 17.0), name, TEXT, th.text, Align::Left);
    } else if tablet && editing.is_none() {
        // measured: #808080 a pixel in from the preview's corner, 36 px tall, the name 3 px in
        // (capitals 20 px)
        let px = |v: f32| v / 2.5;
        let chip = R::new(
            pv.x + l,
            pv.y + l,
            text_width(&name, TABLET_TEXT) * words_k(ui) + px(10.0),
            px(if phone { 28.2 } else { 36.0 }),
        );
        out.rect(chip, shade(th, TABLET_NAME_CHIP, 0xD2D2D2));
        out.text(R::new(chip.x + px(3.0), chip.y, chip.w, chip.h), name, TABLET_TEXT, th.text, Align::Left);
    } else {
        let chip = R::new(head.x + 1.0, head.y + 1.0, text_width(&name, TEXT) + 8.0, 16.0);
        out.rect(chip, th.bar);
        out.text(chip, name, TEXT, th.text, Align::Centre);
    }
    if let Some(what) = editing {
        out.text(R::new(head.x, head.y + 18.0, head.w - 26.0, 18.0), what, TEXT, 0x000000, Align::Centre);
    }
    let rows = match ui.sub_mode(ui.mode_sub) {
        ToolMode::Ruler(_) => panels::ruler_rows(e, ui.mode_sub),
        ToolMode::Operation(_) => panels::operation_rows(e, ui.mode_sub),
        ToolMode::Correct(sub) => panels::correct_rows(e, sub),
        ToolMode::Liquify => panels::liquify_rows(e),
        ToolMode::Frame(sub) => panels::frame_rows(e, sub),
        ToolMode::Balloon(sub) => panels::balloon_rows(e, sub),
        ToolMode::Stream(sub) => panels::stream_rows(e, sub),
        ToolMode::Figure(_) => panels::figure_rows(e, ui.mode_sub),
        _ if !drawing => return,
        _ => panels::property_rows(e),
    };
    let open = if ui.bar_open { GRADIENT_OPEN } else { 0.0 };
    let height = |row: &panels::PropertyRow| match &row.control {
        Control::Slider { .. } => m.settings_slider_row,
        Control::Gradient { .. } => GRADIENT_ROW + open,
        Control::Radio { options, .. } => options.len() as f32 * RADIO_PITCH + 8.0,
        Control::Ball { .. } => BALL_ROW,
        _ => m.settings_row,
    };
    // "Show category": each run of rows of one category under its name (measured)
    let headings: Vec<Option<&str>> = {
        let mut last = None;
        rows.iter()
            .map(|r| {
                let h = crate::detail::heading_of(e, r.item);
                let c = h.map(|h| h.0);
                let head = (ui.show_category && c.is_some() && c != last).then(|| h.map_or("", |h| h.1));
                last = c.or(last);
                head
            })
            .collect()
    };
    const HEADING: f32 = 18.0;
    // the tablet app's first row from 6 px over the list's top (measured: its own line hidden, its
    // name 15 px under where the line would be)
    let first = if tablet { -TABLET_FIRST_ROW_UP } else { 2.0 };
    // the tablet app's rows each with a line at their top but a texture's density under its
    // texture and a row under a "+" (measured; ours: a row named after the row above it)
    let lines: Vec<bool> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let above = i.checked_sub(1).and_then(|k| rows.get(k));
            r.under.is_none() && above.is_none_or(|a| a.label.is_empty() || !r.label.starts_with(a.label.as_str()))
        })
        .collect();
    // and a slider row 8 px shorter with the next row joined to it (measured: the texture density
    // 68 px while its "+" is open, 76 shut)
    let heights: Vec<f32> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let joined = matches!(r.control, Control::Slider { .. }) && lines.get(i + 1) == Some(&false);
            if tablet && joined { m.settings_row } else { height(r) }
        })
        .collect();
    let content: f32 = heights.iter().sum::<f32>() + headings.iter().flatten().count() as f32 * HEADING + first + 2.0;
    out.rect(body, th.list);
    if tablet {
        // the tablet app's track always shows, a pixel inside the list at its top and foot
        // (measured: 375 px under the preview's line at 373, to 1348 over the list's last pixel)
        out.rect(scroll_track(ui, R::new(body.x, body.y + l, body.w, (body.h - 2.0 * l).max(0.0))), th.scroll_track);
    }
    out.clip(body);
    // the tablet app's track a pixel inside the list at its ends while it scrolls too (measured in
    // landscape: 375-413 px under the list's 374-414)
    let scrolled = if tablet { R::new(body.x, body.y + l, body.w, (body.h - 2.0 * l).max(0.0)) } else { body };
    let offset = scroll_list(out, ui, ScrollId::Settings, scrolled, content, th);
    let w = body.w - 8.0;
    let mut y = body.y + first - offset;
    for (((row, head), row_h), line) in rows.into_iter().zip(headings).zip(heights).zip(lines) {
        if let Some(name) = head {
            out.text(R::new(body.x + 8.0, y, w - 12.0, HEADING), name, TEXT, th.text, Align::Left);
            out.hline(
                body.x + 8.0 + super::build::text_width(name, TEXT) + 4.0,
                body.x + w - 4.0,
                y + HEADING / 2.0,
                th.separator,
            );
            y += HEADING;
        }
        let top = y;
        y += row_h;
        if top + row_h < body.y || top > body.bottom() {
            continue;
        }
        // a keyed layer's rows leave room at their right for the key buttons
        let keys_w = if panels::is_key_row(row.item) { KEY_BUTTONS } else { 0.0 };
        if let Some(mark) = row.key {
            let right = if tablet { body.right() - track_space(ui) } else { body.x + w };
            key_buttons(out, &row, mark, R::new(right - keys_w, top, keys_w, row_h), th);
        }
        if tablet {
            let body = R { w: body.w - keys_w, ..body };
            tablet_setting_row(out, ui, e, &row, body, top, row_h, line, th);
            continue;
        }
        // the separator under each row
        out.hline(body.x + 10.0, body.x + w - 4.0, top + row_h - 0.5, th.separator);
        let dynamic = crate::detail::effector(e.settings(), row.item).is_some() && e.tools().op().is_none();
        let dyn_w = if dynamic { super::advanced::DYN_BUTTON + 2.0 } else { 0.0 };
        let named = panels::PropertyRow { label: palette_label(&row.label), ..row.clone() };
        setting_row(out, ui, &named, body.x, top, w - dyn_w - keys_w, row_h, th);
        if dynamic {
            let b = R::new(body.x + w - dyn_w, top + (row_h - 22.7) / 2.0, super::advanced::DYN_BUTTON, 22.7);
            super::advanced::dynamics_button(out, e, row.item, b, row.enabled, th);
        }
    }
    out.unclip();
}

/// The room of a keyed setting's buttons (the official help's picture at 100 %: the box 23 px across,
/// an arrow either side).
const KEY_BUTTONS: f32 = 45.0;

/// A keyed setting's buttons in `r`: the key before, the box showing the key at the frame shown (a
/// press sets it or takes it away), the key after.
fn key_buttons(out: &mut Out, row: &panels::PropertyRow, mark: panels::KeyMark, r: R, th: &Theme) {
    let arrow = (r.w - 23.0) / 2.0;
    let side = 22.0f32.min(r.h - 2.0);
    let b = R::new(r.x + arrow, r.y + (r.h - side) / 2.0, 23.0, side);
    out.rect(b, th.segment);
    out.outline(b, th.segment_rim, 1.0, 0.0);
    if mark.whole || mark.part {
        out.icon(b, if mark.whole { Icon::KeyWhole } else { Icon::KeyPart }, super::timeline::KEY_MARK, mark.colour);
    }
    out.hit(b, Hit::PropButton(row.item, 1));
    for (at, icon, live, k) in
        [(r.x, Icon::ChevronLeft, mark.before, 0), (b.right(), Icon::ChevronRight, mark.after, 2)]
    {
        let a = R::new(at, b.y, arrow, b.h);
        out.icon(a, icon, 8.0, if live { th.icon } else { th.icon_disabled });
        if live {
            out.hit(a, Hit::PropButton(row.item, k));
        }
    }
}

/// The tablet app's Tool Settings sizes and colours (measured on the tablet, 2.5 px a unit): the
/// preview's room (a line, 98 px, a line), the first row's offset over the list, the name's chip,
/// the sliders' rim and fill, a list's words.
const TABLET_PREVIEW_ROOM: f32 = 100.0 / 2.5;
const TABLET_SETTINGS_FOOT: f32 = 59.0 / 2.5;
/// The tablet app's tool group (measured on the tablet, 2.5 px a unit): a group's button 374 x 64 px
/// (at least: a longer name widens it by the room after its words, ours), its words 64 px in; a
/// sub tool's name in its row: the room before its words and after the chosen row's box, the box's
/// top and height, the room after the words (see `tool_group`), and the box's colour (at half).
const TABLET_GROUP_BUTTON: (f32, f32) = (374.0 / 2.5, 64.0 / 2.5);
const TABLET_GROUP_WORDS: f32 = 64.0 / 2.5;
const TABLET_GROUP_AFTER: f32 = 40.0 / 2.5;
const TABLET_SUB_NAME: [f32; 5] = [1.5 / 2.5, 3.0 / 2.5, 51.0 / 2.5, 36.0 / 2.5, 1.0];
/// The tablet app's short sub tool rows, with their line (measured in landscape: rows 342-400 px,
/// the line at 401, the next row from 402; the stroke's picture where it is on a whole row, 358-384,
/// the name's box 363-398, 30 px higher than on a whole row).
pub(crate) const TABLET_SUB_ROW_SHORT: f32 = 60.0 / 2.5;

/// A sub tool row's pitch in a list `list_h` tall of `rows` rows: the tablet app's rows short while
/// they don't all fit whole (measured: the landscape workspace's 72 px list shows 59 px rows, the
/// upright one's 1007 px list of few whole 89 px rows, the iPad's lists of many rows 24 units apart,
/// the View submenu's "Stroke" ticked in all), else whole. GUESS: that it changes just there.
pub(crate) fn sub_row_pitch(full: f32, tablet: bool, list_h: f32, rows: usize) -> f32 {
    if tablet && list_h < full * rows.max(1) as f32 { TABLET_SUB_ROW_SHORT } else { full }
}

/// How much smaller than the desktop's size the tablet sets a sub tool's name, so the words take the
/// tablet's room in our face (measured ink, px: the tablet's "Pencil" 67, "Mechanical pencil" 214,
/// "Charcoal" 104, "Crayon" 86, "Pastel" 69, "Chalk" 68; ours at the desktop's size 72, 227, 109,
/// 87, 71, 70: 608 px for our 636).
pub(crate) const TABLET_SUB_NAME_FIT: f32 = 608.0 / 636.0;
const TABLET_SUB_CHIP: u32 = 0x3E3E3E;

/// `b` filled but for its four corner device pixels (the tablet app's buttons' rims, measured).
fn notched(out: &mut Out, b: R, colour: u32) {
    notched_by(out, b, colour, super::layout::DEVICE_LINE);
}

/// `b` filled but for its four corner squares of `l` units (a device pixel's: the desktop's group
/// buttons, measured).
fn notched_by(out: &mut Out, b: R, colour: u32, l: f32) {
    out.rect(R::new(b.x + l, b.y, (b.w - 2.0 * l).max(0.0), b.h), colour);
    out.rect(R::new(b.x, b.y + l, b.w, (b.h - 2.0 * l).max(0.0)), colour);
}
const TABLET_FIRST_ROW_UP: f32 = 6.0 / 2.5;
const TABLET_NAME_CHIP: u32 = 0x808080;
const TABLET_SLIDER_RIM: u32 = 0x888888;
const TABLET_SLIDER_FILL: u32 = 0x585858;
const TABLET_CHOICE_WORDS: u32 = 0xD8D8D8;

/// A colour measured in the dark interface, or the light one's in its place.
fn shade(th: &Theme, dark: u32, light: u32) -> u32 {
    th.pick(dark, light)
}
/// The settings' boxes' rim and fill (measured in the light interface on the phone: `#808080`,
/// `#F5F5F5`), and a list's arrow (the light one's the icons').
fn slider_rim(th: &Theme) -> u32 {
    shade(th, TABLET_SLIDER_RIM, 0x808080)
}
fn slider_fill(th: &Theme) -> u32 {
    shade(th, TABLET_SLIDER_FILL, 0xF5F5F5)
}
fn list_ink(th: &Theme) -> u32 {
    shade(th, SPIN_INK, th.icon)
}
fn greyed_list_ink(th: &Theme) -> u32 {
    shade(th, TABLET_ARROW_GREYED, th.icon_disabled)
}
/// A field's rim (measured in the light interface on the phone: `#8A8A8A`).
fn field_rim(th: &Theme) -> u32 {
    shade(th, TABLET_FIELD_RIM, 0x8A8A8A)
}

/// How much smaller than laid out a palette's words are drawn (on the phone:
/// [`super::mobile::small_words`]), for what stands after them.
fn words_k(ui: &Ui) -> f32 {
    if ui.mobile_shown() { super::mobile::PALETTE_WORDS / TABLET_TEXT } else { 1.0 }
}

/// The phone's Tool Settings rows where they differ from the tablet's (measured, 2.57 px a unit): a
/// slider's name's middle (px at 2.5 a unit, 3 px over the tablet's); the slider ending 140 px
/// short of the palette's right, the figures 46 px short; a list's box 23 px after its name.
const PHONE_NAME_MID: f32 = 22.5;
const PHONE_SLIDER_SHORT: f32 = 140.0 / 2.57;
const PHONE_FIGURES_SHORT: f32 = 46.0 / 2.57;
const PHONE_CHOICE_AFTER: f32 = 23.0 / 2.57;

/// The tablet app's "+" box before a texture's density (measured on the tablet, 2.5 px a unit: 28 px
/// square, a one-px `#888888` rim with its corners softened round `#585858`, a "+" of one-px
/// `#DADADA` lines 24 px long through its middle pixel; 7 px in from the list's left, 25 px under
/// the row's top); open, a minus (the "+" without its upright).
const TABLET_PLUS_INK: u32 = 0xDADADA;
/// The tree line from an open "+" to the rows under it (measured: one px `#222222`, 11 px in from
/// the box's left, from under the box down to 39 px under the last row's top, then across to 2 px
/// short of the box's right).
const TABLET_TREE: u32 = 0x222222;
const TABLET_TREE_IN: f32 = 11.0 / 2.5;
const TABLET_TREE_DOWN: f32 = 39.0 / 2.5;

fn tablet_plus_box(out: &mut Out, b: R, open: bool, th: &Theme) {
    let l = super::layout::DEVICE_LINE;
    let ink = shade(th, TABLET_PLUS_INK, 0x333333);
    super::dialog::tablet_rimmed(out, b, slider_rim(th), slider_fill(th));
    let mid = |v: f32, w: f32| v + (w / l / 2.0).floor() * l;
    out.rect(R::new(b.x + 2.0 * l, mid(b.y, b.h), b.w - 4.0 * l, l), ink);
    if !open {
        out.rect(R::new(mid(b.x, b.w), b.y + 2.0 * l, l, b.h - 4.0 * l), ink);
    }
}

/// The tablet app's "+" box on a row at `top` in a list from `x` (7 px in, 25 px down, 28 px).
fn tablet_plus_place(x: f32, top: f32) -> R {
    R::new(x + 7.0 / 2.5, top + 25.0 / 2.5, 28.0 / 2.5, 28.0 / 2.5)
}

/// The tablet's Tool Settings slider: the filled part's right rim ends this many whole pixels after
/// its left one at the far right (measured: floor(208 t) px for every slider, the track 209 px).
pub(super) const TABLET_FILL_CELLS: f32 = 208.0;
/// The filled part's top corner pixels' share of the rim (measured: `#717171` between the rim's
/// `#888888` and the list's `#3F3F3F`, 68 %, their neighbours the rim's own), as an alpha; its foot's
/// corner pixels the line under it.
pub(super) const TABLET_FILL_CORNER: u32 = 0xAF;
/// The line under the slider, px from the filled part's left: from 0.14 to 208.58 (measured: its
/// end pixels 86 % and 58 % lit, `#7E7E7E` and `#696969`).
pub(super) const TABLET_FOOT_LINE: (f32, f32) = (0.14, 208.58);
/// The tablet's slider figures' box middle, px under the row's top (measured: capitals 28-47 px down,
/// 396-415 px on the screen for Brush Size).
pub(super) const TABLET_FIGURES_MID: f32 = 38.5;
/// The tablet's spin arrows, px (measured, the up arrow's ink 29-39 px under the row's top and the
/// down arrow's 46-56, 19 px across, fitted pixel for pixel): their middle 60.5 px short of the
/// track and 42.5 down, the strokes' tips 12.5 px from it and their feet 3 px, 9.25 px either side,
/// 2.1 px wide, each running on 0.5 px past the tip.
pub(super) const TABLET_SPIN: [f32; 7] = [60.5, 42.5, 12.5, 3.0, 9.25, 2.1, 0.5];
/// The down arrow a pixel lower than the up one's mirror image (measured in every row: its ink 17-27 px
/// under the up one's top, 702-712 against 685-695, where ours came 701-711).
pub(super) const TABLET_SPIN_DOWN: f32 = 1.0;

/// A setting's name as the Tool Settings palette writes it (measured on the tablet and the
/// desktop: "Brush Size", "2-Texture", "2-Texture density").
fn palette_label(label: &str) -> String {
    let l = label.replace("2 - ", "2-");
    if l == "Brush size" { "Brush Size".to_owned() } else { l }
}

/// The tablet app's Tool Settings row in `body` at `top` (measured on the tablet, 2.5 px a unit,
/// from the row's top; the scroll track's 13 px kept at the list's right): a one-px `#727272` line
/// at its top from 11 px in to 4 px short of the track (none on a texture's density: `line`); the
/// name from 37.5 px in (its ink from 142-143 px on the screen), its capitals 15 px down; a
/// slider's filled part a box 22 px tall 45 px down with a one-px `#888888` rim round `#585858`,
/// from 91 px in, its empty part only the line at its foot, 209 px in all; the figures 20 px tall,
/// 28 px down, ending 78 px short of the track; the spin arrows 19 px wide, their middle 60.5 px short
/// of the track, tips 29 and 56 px down; the pressure button 38 x 60 px, 9 px down, 4 px short of
/// the track, rimmed as the slider; a list's button 60 px tall from 176 px in to 72 px short of the
/// track (279-517 px on the screen), rimmed at its top and sides, its words `#D8D8D8` centred, its
/// name centred on it; a paper's trash after it. Slider rows 76 px apart, the others 68.
#[allow(clippy::too_many_arguments)]
fn tablet_setting_row(
    out: &mut Out,
    ui: &Ui,
    e: &Editor,
    row: &panels::PropertyRow,
    body: R,
    top: f32,
    row_h: f32,
    line: bool,
    th: &Theme,
) {
    let px = |v: f32| v / 2.5;
    let l = super::layout::DEVICE_LINE;
    let track_x = body.right() - track_space(ui);
    let (rim_c, fill_c, tree_c) = (slider_rim(th), slider_fill(th), shade(th, TABLET_TREE, 0x808080));
    let phone = ui.mobile_shown();
    let k = words_k(ui);
    if line {
        let x0 = body.x + px(11.0);
        out.rect(R::new(x0, top, (track_x - px(4.0) - x0).max(0.0), l), th.separator);
    }
    // a slider's "+" and the tree line to the sliders under it (measured); other rows' as the desktop's
    let slider = matches!(row.control, Control::Slider { .. });
    if let Some(open) = row.plus.filter(|_| slider) {
        let b = tablet_plus_place(body.x, top);
        tablet_plus_box(out, b, open, th);
        if open {
            out.rect(R::new(b.x + TABLET_TREE_IN, b.bottom(), l, (top + row_h - b.bottom()).max(0.0)), tree_c);
        }
        out.hit(b.inset(-px(6.0)), Hit::Toggle(ToggleId::Plus(row.item)));
    }
    if let Some(last) = row.under.filter(|_| slider) {
        let b = tablet_plus_place(body.x, top);
        let x = b.x + TABLET_TREE_IN;
        out.rect(R::new(x, top, l, if last { TABLET_TREE_DOWN + l } else { row_h }), tree_c);
        out.rect(R::new(x, top + TABLET_TREE_DOWN, b.right() - 2.0 * l - x, l), tree_c);
    }
    let text_c = if row.enabled || row.check.is_some() { th.text } else { th.text_disabled };
    let label_x = body.x + px(37.5);
    let label = palette_label(&row.label);
    let dynamic = crate::detail::effector(e.settings(), row.item).is_some() && e.tools().op().is_none();
    // a row with a checkbox, or a list on a "+" row's tree, keeps the desktop's drawing (not
    // measured); a slider's "+" and the sliders under it are measured
    let plain = row.check.is_none() && (slider || (row.plus.is_none() && row.under.is_none()));
    match &row.control {
        Control::Slider { min, max, step, value, log, .. } if plain => {
            let mid = top + px(if phone { PHONE_NAME_MID } else { 25.5 });
            out.text(R::new(label_x, mid - 7.5, track_x - label_x, 15.0), label, TABLET_TEXT, text_c, Align::Left);
            // (the phone's as wide as the palette allows: measured)
            let sx = body.x + px(91.0);
            let sw = if phone { (track_x - PHONE_SLIDER_SHORT - sx).max(px(40.0)) } else { px(209.0) };
            let cells = if phone { (sw / l).floor() - 1.0 } else { TABLET_FILL_CELLS };
            if row.enabled {
                let t = panels::slider_position(*min, *max, *log, *value).clamp(0.0, 1.0);
                // the filled part ends on a whole pixel (measured: its right rim floor(208 t) px
                // after its left one, 30 of a log 1..1000 at 296 px, 10 of 0.1..2000 at 290); its
                // rim's top corners softened, its foot the line under the slider (measured)
                let end = (cells * t + 1e-4).floor();
                let rim = R::new(sx, top + px(45.0), (end + 1.0) * l, px(22.0));
                if rim.w >= 2.0 * l {
                    notched(out, rim, rim_c);
                    for x in [rim.x, rim.right() - l] {
                        out.rect_a(R::new(x, rim.y, l, l), (TABLET_FILL_CORNER << 24) | rim_c, 0.0);
                    }
                    out.rect(rim.inset(l), fill_c);
                }
                out.hit(R::new(sx, top + px(30.0), sw, px(46.0)), Hit::Slider(SliderId::Prop(row.item)));
            }
            let (from, to) = if phone { (0.0, sw * 2.5) } else { TABLET_FOOT_LINE };
            out.rect(R::new(sx + px(from), top + px(66.0), px(to - from), l), rim_c);
            if phone {
                // its end turned up a little (measured: 3 px)
                out.rect(R::new(sx + sw - l, top + px(66.0) - 2.0 * l, l, 3.0 * l), rim_c);
            }
            let shown = if *step < 1.0 { format!("{value:.1}") } else { format!("{value:.0}") };
            let value_c = if row.enabled { th.text } else { th.text_disabled };
            let fig = top + px(TABLET_FIGURES_MID);
            out.text(
                R::new(
                    label_x,
                    fig - 8.0,
                    track_x - if phone { PHONE_FIGURES_SHORT } else { px(78.0) } - label_x,
                    16.0,
                ),
                shown,
                TABLET_TEXT,
                value_c,
                Align::Right,
            );
            // (the phone shows no spin arrows: measured)
            if row.enabled && !phone {
                let [short, down, tip_off, foot_off, half, width, past] = TABLET_SPIN;
                let (cx, mid) = (track_x - px(short), top + px(down));
                // each stroke runs on a little past the tip, so the two meet in a fuller corner (the
                // tip's row one lit pixel between two half lit, as measured)
                let over = px(past) * std::f32::consts::FRAC_1_SQRT_2;
                for (sign, up) in [(-1.0f32, true), (1.0, false)] {
                    let lower = if up { 0.0 } else { px(TABLET_SPIN_DOWN) };
                    let (tip, foot) = (mid + sign * px(tip_off) + lower, mid + sign * px(foot_off) + lower);
                    out.line(cx - px(half), foot, cx + over, tip + sign * over, list_ink(th), px(width));
                    out.line(cx - over, tip + sign * over, cx + px(half), foot, list_ink(th), px(width));
                    let hit = if up {
                        R::new(cx - px(12.0), top, px(24.0), mid - top)
                    } else {
                        R::new(cx - px(12.0), mid, px(24.0), (top + row_h - mid).max(0.0))
                    };
                    out.hit(hit, Hit::Spin(SliderId::Prop(row.item), up));
                }
            }
        }
        Control::Choice { options, selected } if plain => {
            let mid = top + px(39.0);
            // a name longer than the room before the button pushes the button on (ours: the
            // measured rows' names fit)
            let after = label_x + text_width(&label, TABLET_TEXT) * k;
            // (the phone's right after its name: measured on the texture's row)
            let bx = if phone { after + PHONE_CHOICE_AFTER } else { (body.x + px(176.0)).max(after + px(8.0)) };
            let b = R::new(bx, top + px(9.0), (track_x - px(72.0) - bx).max(px(40.0)), px(60.0));
            out.text(R::new(label_x, mid - 7.5, bx - label_x, 15.0), label, TABLET_TEXT, text_c, Align::Left);
            // rimmed and rounded at its top and sides, its foot cut off a pixel above the rim's
            // (measured: the rounded corners' second row its last)
            out.clip(b);
            super::dialog::tablet_rimmed(out, R::new(b.x, b.y, b.w, b.h + l), rim_c, fill_c);
            out.unclip();
            let shown = options.get(*selected as usize).cloned().unwrap_or_default();
            let words = if row.enabled { shade(th, TABLET_CHOICE_WORDS, th.text) } else { th.text_disabled };
            // (the reference's own words fit where measured; longer ones end with "…": ours)
            let shown = super::build::words_within(&shown, TABLET_TEXT, (b.w - px(12.0)) / k);
            out.text(R::new(b.x + px(6.0), b.y, b.w - px(12.0), b.h), shown, TABLET_TEXT, words, Align::Centre);
            if row.enabled {
                out.hit(b, Hit::Choice(ChoiceId::Prop(row.item)));
            }
            // a paper set: a trash after the button takes it off (measured: ink 31 x 35 px, its
            // middle 38 px short of the track, level with the button's)
            if panels::is_paper_choice(row.item) && *selected != 0 {
                let t = R::new(track_x - px(38.0 + 18.0), b.y + b.h / 2.0 - px(18.0), px(36.0), px(36.0));
                out.icon(t, Icon::Delete, px(36.0), if row.enabled { th.icon } else { th.icon_disabled });
                if row.enabled {
                    out.hit(t, Hit::PropButton(row.item, 0));
                }
            }
        }
        _ => {
            let shown = panels::PropertyRow { label, ..row.clone() };
            let room = track_x - px(4.0) - body.x - if dynamic { px(42.0) } else { 0.0 };
            setting_row(out, ui, &shown, body.x, top, room, row_h, th);
        }
    }
    if dynamic {
        let b = R::new(track_x - px(41.0), top + px(9.0), px(38.0), px(60.0));
        if let Some(f) = crate::detail::effector(e.settings(), row.item) {
            super::dialog::tablet_rimmed(out, b, rim_c, fill_c);
            let ink = if row.enabled { th.icon } else { th.icon_disabled };
            let mid = b.y + b.h / 2.0;
            if f.is_on() {
                out.icon(R::new(b.x, mid - px(17.0), b.w, px(20.0)), Icon::ChevronDown, 12.0, ink);
                out.icon(R::new(b.x, mid - px(3.0), b.w, px(20.0)), Icon::ChevronDown, 12.0, ink);
            } else {
                let c = b.centred(px(22.0), px(22.0));
                out.outline(c, ink, l * 2.0, 0.0);
                out.line(c.x, c.bottom(), c.right(), c.y, ink, l * 2.0);
            }
            if row.enabled {
                out.hit(b, Hit::DynamicsButton(row.item));
            }
        }
    }
}

/// One setting's row: its separator, checkbox, label and control, `row_h` tall at `top`, `w`
/// wide from `x` (the tool settings palette's and the advanced settings' rows).
#[allow(clippy::too_many_arguments)]
pub(super) fn setting_row(
    out: &mut Out,
    ui: &Ui,
    row: &panels::PropertyRow,
    x: f32,
    top: f32,
    w: f32,
    row_h: f32,
    th: &Theme,
) {
    let row = row.clone();
    // a row with a checkbox keeps its label lit; only its control greys while off
    let text_c = if row.enabled || row.check.is_some() { th.text } else { th.text_disabled };
    // the label keeps clear of the control at the right
    let label_w = |control_x: f32, from: f32| (control_x - from - 4.0).max(10.0);
    // a "+" before the row (measured: a small box left of the checkbox, a minus while open, and
    // the tree line from it down to the rows under it)
    let mark_y = if row.has_slider() { top + 14.3 } else { top + row_h / 2.0 };
    if let Some(open) = row.plus {
        let b = R::new(x + 1.0, mark_y - 5.35, 10.7, 10.7);
        out.rect(b, th.segment);
        out.outline(b, th.segment_rim, 1.0, 0.0);
        out.rect(R::new(b.x + 2.5, mark_y - 0.5, b.w - 5.0, 1.0), th.text);
        if open {
            out.rect(R::new(b.x + b.w / 2.0 - 0.5, b.bottom(), 1.0, top + row_h - b.bottom()), th.text_disabled);
        } else {
            out.rect(R::new(b.x + b.w / 2.0 - 0.5, b.y + 2.5, 1.0, b.h - 5.0), th.text);
        }
        out.hit(b.inset(-3.0), Hit::Toggle(ToggleId::Plus(row.item)));
    }
    if let Some(last) = row.under {
        let lx = x + 1.0 + 10.7 / 2.0 - 0.5;
        out.rect(R::new(lx, top, 1.0, if last { mark_y - top } else { row_h }), th.text_disabled);
        out.rect(R::new(lx, mark_y - 0.5, 12.0, 1.0), th.text_disabled);
    }
    // a checkbox turning the setting on, before its label
    let label_x = match row.check {
        Some(on) => {
            let b = R::new(x + 14.0, top + 8.0, 15.0, 15.0);
            out.rect(b, th.segment);
            out.outline(b, th.segment_rim, 1.0, 0.0);
            if on {
                out.icon(b, Icon::Check, 13.0, th.text);
            }
            out.hit(R::new(x + 10.0, top, 24.0, row_h.min(32.0)), Hit::Toggle(ToggleId::Check(row.item)));
            x + 34.0
        }
        None if row.under.is_some() => x + 34.0,
        None => x + 16.0,
    };
    let label_y = if row.has_slider() { top + 1.0 } else { top };
    let label_h = if row.has_slider() { 17.0 } else { row_h };
    match row.control {
        Control::Slider { min, max, step, value, unit, log } => {
            out.text(R::new(label_x, label_y, w * 0.6, label_h), row.label.clone(), TEXT, text_c, Align::Left);
            let track = R::new(label_x, top + 21.0, w * 0.48 - (label_x - x - 16.0), 5.0);
            out.rect(track, th.track);
            let t = panels::slider_position(min, max, log, value);
            if row.enabled {
                out.rect(R::new(track.x, track.y, track.w * t, track.h), th.icon);
                out.hit(R::new(track.x, top + 14.0, track.w, 19.0), Hit::Slider(SliderId::Prop(row.item)));
            }
            let shown = if step < 1.0 { format!("{value:.1}") } else { format!("{value:.0}") };
            let _ = unit;
            let value_c = if row.enabled { th.text } else { th.text_disabled };
            // beside its name, or under a name that reaches it in a narrow palette (the official
            // help's picture of a keyed layer's rows; ours elsewhere)
            let reaches = label_x + text_width(&row.label, TEXT) + 4.0 > x + w - 30.0 - text_width(&shown, TEXT);
            let down = if reaches { label_h } else { 0.0 };
            out.text(R::new(x, top + down, w - 30.0, row_h - down), shown, TEXT, value_c, Align::Right);
            if row.enabled {
                let up = R::new(x + w - 28.0, top + 5.0, 14.0, 11.0);
                let down = R::new(x + w - 28.0, top + 17.0, 14.0, 11.0);
                out.icon(up, Icon::ChevronUp, 10.0, th.icon);
                out.icon(down, Icon::ChevronDown, 10.0, th.icon);
                out.hit(up, Hit::Spin(SliderId::Prop(row.item), true));
                out.hit(down, Hit::Spin(SliderId::Prop(row.item), false));
            }
        }
        Control::Toggle { on } => {
            // under a "+" the box stands clear of the tree line (ours, not measured)
            let bx = if row.under.is_some() { x + 20.0 } else { x + 16.0 };
            let b = R::new(bx, top + (row_h - 15.0) / 2.0, 15.0, 15.0);
            out.rect(b, th.segment);
            out.outline(b, th.segment_rim, 1.0, 0.0);
            if on {
                out.icon(b, Icon::Check, 13.0, text_c);
            }
            let lx = bx + 21.0;
            out.text(R::new(lx, top, w - (lx - x) - 3.0, row_h), row.label.clone(), TEXT, text_c, Align::Left);
            if row.enabled {
                out.hit(R::new(x, top, w, row_h), Hit::Toggle(ToggleId::Prop(row.item)));
            }
        }
        Control::Choice { options, selected } => {
            // a list with no label of its own spans the row (a folded section's head)
            let field = if row.label.is_empty() {
                R::new(x + w * 0.1, top + (row_h - 23.0) / 2.0, w * 0.9 - 6.0, 23.0)
            } else {
                R::new(x + w * 0.45, top + (row_h - 23.0) / 2.0, w * 0.55 - 6.0, 23.0)
            };
            let lw = label_w(field.x, label_x);
            out.text(R::new(label_x, top, lw, row_h), row.label.clone(), TEXT, text_c, Align::Left);
            out.round(field, th.field, 2.0);
            let shown = options.get(selected as usize).cloned().unwrap_or_default();
            let shown = super::build::words_within(&shown, TEXT, field.w - 22.0);
            out.text(R::new(field.x + 4.0, field.y, field.w - 22.0, field.h), shown, TEXT, text_c, Align::Centre);
            out.icon(R::new(field.right() - 18.0, field.y, 16.0, field.h), Icon::ChevronDown, 12.0, th.icon);
            // a folded section's head opens or closes it (ours, not measured)
            if row.plus.is_some() {
                out.hit(R::new(field.x, top, field.w, row_h), Hit::Toggle(ToggleId::Plus(row.item)));
            } else if row.enabled {
                out.hit(field, Hit::Choice(ChoiceId::Prop(row.item)));
            }
        }
        // a button that only does its work (ours): no arrow, none of them chosen
        Control::Buttons { icons, selected: u32::MAX } if icons.len() == 1 => {
            let b = R::new(x + w - 4.0 - PUSH.0, top + (row_h - PUSH.1) / 2.0, PUSH.0, PUSH.1);
            out.text(R::new(label_x, top, label_w(b.x, label_x), row_h), row.label.clone(), TEXT, text_c, Align::Left);
            out.rect(b, th.segment);
            out.outline(b, th.segment_rim, 1.0, 0.0);
            if let Some(icon) = icons.first() {
                out.icon(b.inset(2.0), *icon, 15.0, if row.enabled { th.icon } else { th.icon_disabled });
            }
            if row.enabled {
                out.hit(R::new(b.x, top, x + w - b.x, row_h), Hit::PropButton(row.item, 0));
            }
        }
        // a 3D layer's object list: its eye, its lock, its picture and name, and at the right whether
        // the canvas picks it (ours: the places)
        Control::Entry { icon, picked, shown, locked, selectable } => {
            let r = R::new(label_x - 6.0, top, x + w - 4.0 - (label_x - 6.0), row_h - 1.0);
            if picked {
                out.rect(r, th.chosen);
            }
            let ink = if row.enabled { th.icon } else { th.icon_disabled };
            let cell = |k: f32| R::new(r.x + k * ENTRY_CELL, r.y, ENTRY_CELL, r.h);
            let end = r.right() - if selectable.is_some() { ENTRY_CELL } else { 0.0 };
            // (the name first: the buttons over it)
            out.hit(r, Hit::PropButton(row.item, scene_item::CHOOSE));
            if let Some(on) = shown {
                let c = cell(0.0);
                if on {
                    out.icon(c, Icon::Eye, 13.0, ink);
                }
                out.hit(c, Hit::PropButton(row.item, scene_item::EYE));
            }
            let c = cell(1.0);
            out.icon(
                c,
                if locked { Icon::Lock } else { Icon::Unlocked },
                12.0,
                if locked { ink } else { th.icon_disabled },
            );
            out.hit(c, Hit::PropButton(row.item, scene_item::LOCK));
            out.icon(cell(2.0), icon, 14.0, ink);
            let from = cell(3.0).x + 2.0;
            let words = if shown == Some(false) { th.text_disabled } else { text_c };
            out.text(R::new(from, r.y, (end - from).max(10.0), r.h), row.label.clone(), TEXT, words, Align::Left);
            if let Some(on) = selectable {
                let c = R::new(end, r.y, ENTRY_CELL, r.h);
                out.icon(
                    c,
                    if on { Icon::Pickable3d } else { Icon::Unpickable3d },
                    12.0,
                    if on { th.icon_disabled } else { ink },
                );
                out.hit(c, Hit::PropButton(row.item, scene_item::SELECTABLE));
            }
        }
        // a light's ball, lit where the light comes from, and the button moving it behind (ours)
        Control::Ball { x: lx, y: ly, front } => {
            let ball = R::new(x + w - 8.0 - BALL, top + (row_h - BALL) / 2.0, BALL, BALL);
            out.text(
                R::new(label_x, top, label_w(ball.x - ENTRY_CELL, label_x), row_h),
                row.label.clone(),
                TEXT,
                text_c,
                Align::Left,
            );
            let (cx, cy, r) = (ball.x + BALL / 2.0, ball.y + BALL / 2.0, BALL / 2.0);
            out.disc(cx, cy, r, th.segment_rim);
            out.disc(cx, cy, r - 1.0, if row.enabled { th.field } else { th.segment });
            let (px, py) = (cx + lx * (r - 5.0), cy - ly * (r - 5.0));
            let ink = if row.enabled { th.text } else { th.text_disabled };
            if front {
                out.disc(px, py, 5.0, ink);
            } else {
                out.ring(px, py, 4.0, ink, 1.5);
            }
            if row.enabled {
                out.hit(ball, Hit::Slider(SliderId::LightWay));
                let b = R::new(ball.x - ENTRY_CELL - 4.0, ball.bottom() - ENTRY_CELL, ENTRY_CELL, ENTRY_CELL);
                out.icon(b, Icon::LightSide3d, 14.0, th.icon);
                out.hit(b, Hit::PropButton(row.item, 0));
            }
        }
        Control::Buttons { icons, selected } => {
            let group_x = x + w - 4.0 - (icons.len() as f32 * 31.0 / 1.5 + 14.0);
            let lw = label_w(group_x, label_x);
            out.text(R::new(label_x, top, lw, row_h), row.label.clone(), TEXT, text_c, Align::Left);
            let gy = top + (row_h - 24.0) / 2.0;
            segments(out, x + w - 4.0, gy, &icons, |i| i == selected as usize, row.item, row.enabled, th);
        }
        Control::Flags { icons, on } => {
            let group_x = x + w - 4.0 - (icons.len() as f32 * 31.0 / 1.5 + 14.0);
            let lw = label_w(group_x, label_x);
            out.text(R::new(label_x, top, lw, row_h), row.label.clone(), TEXT, text_c, Align::Left);
            let gy = top + (row_h - 24.0) / 2.0;
            let lit = |i: usize| on.get(i).copied().unwrap_or(false);
            segments(out, x + w - 4.0, gy, &icons, lit, row.item, row.enabled, th);
        }
        Control::Levels { cells, lit, value } => {
            // measured: five cells of 28 px, then the arrow opening the number
            let (cw, ch) = (28.0 / 1.5, 24.0);
            let more = R::new(x + w - 4.0 - 16.0, top + (row_h - ch) / 2.0, 16.0, ch);
            let x0 = more.x - 1.0 - cells as f32 * cw;
            let lw = label_w(x0, label_x);
            out.text(R::new(label_x, top, lw, row_h), row.label.clone(), TEXT, text_c, Align::Left);
            for i in 0..cells {
                let c = R::new(x0 + i as f32 * cw, more.y, cw - 1.0, ch);
                out.rect(c, if i < lit && row.enabled { th.segment_chosen } else { th.segment });
                out.outline(c, th.segment_rim, 1.0, 0.0);
                if row.enabled {
                    out.hit(c, Hit::PropButton(row.item, i as u8));
                }
            }
            out.rect(more, th.segment);
            out.outline(more, th.segment_rim, 1.0, 0.0);
            out.icon(more, Icon::ChevronRight, 11.0, th.icon);
            if row.enabled {
                out.hit(more, Hit::Field(FieldId::Prop(row.item)));
            }
            if ui.field.as_ref().is_some_and(|f| f.0 == FieldId::Prop(row.item)) {
                let _ = value;
            }
        }
        Control::Label => {
            out.text(
                R::new(label_x, top, w - (label_x - x) - 4.0, row_h),
                row.label.clone(),
                TEXT,
                text_c,
                Align::Left,
            );
            // the freeform gradient's Output Settings: a button opening its graph (ours)
            if row.item == craftstudiopaint_engine::optools::item::BLEND_GRAPH && row.enabled {
                let b = R::new(x + w - 28.0, top + (row_h - 20.0) / 2.0, 24.0, 20.0);
                out.rect(b, th.segment);
                out.outline(b, th.segment_rim, 1.0, 0.0);
                out.icon(b, Icon::ChevronRight, 11.0, th.icon);
                out.hit(b, Hit::Act(Action::OutputCurve));
            }
        }
        Control::Radio { options, selected, off } => {
            // measured: a radio button and its name a line each, 31 px apart at 150 %
            // under a "+" the buttons stand in under the box before them (ours, not measured)
            let rx = if row.under.is_some() { x + 41.0 } else { x + 16.0 };
            for (i, name) in options.iter().enumerate() {
                let line = R::new(rx, top + 4.0 + i as f32 * RADIO_PITCH, w - (rx - x) - 4.0, RADIO_PITCH);
                let dot = R::new(line.x, line.y + (line.h - 13.0) / 2.0, 13.0, 13.0);
                out.round(dot, th.segment, 6.5);
                out.outline(dot, th.segment_rim, 1.0, 6.5);
                if i == selected as usize {
                    out.round(dot.centred(5.0, 5.0), th.text, 2.5);
                }
                let greyed = off.contains(&(i as u32));
                let colour = if greyed { th.text_disabled } else { text_c };
                out.text(R::new(line.x + 18.0, line.y, line.w - 18.0, line.h), name.clone(), TEXT, colour, Align::Left);
                if row.enabled && !greyed {
                    out.hit(line, Hit::PropButton(row.item, i as u8));
                }
            }
        }
        Control::Gradient { colours, places, node_colours, chosen } => {
            let (left, down, right, tall) = GRADIENT_BAR;
            let bar = R::new(x + left, top + down, w - left - right, tall);
            gradient_bar(out, bar, &colours, th);
            // measured at 150 %: the (+) a 17 px box 6 px in, its sign 13 px across; pressed, a
            // (-) with Flip and Advanced Settings... under the bar (the first 2 px over the row's
            // foot), a bracket from the box down to the second button's middle
            let u = |px: f32| px / 1.5;
            let mid = bar.y + bar.h / 2.0;
            let plus = R::new(x + u(6.0), mid - u(8.5), u(17.0), u(17.0));
            out.round(plus, th.segment, u(2.0));
            out.outline(plus, th.segment_rim, u(1.0), u(2.0));
            out.rect(R::new(plus.x + u(2.0), mid - u(0.5), u(13.0), u(1.0)), th.text);
            if !ui.bar_open {
                out.rect(R::new(plus.x + u(8.0), mid - u(6.5), u(1.0), u(13.0)), th.text);
            }
            if row.enabled {
                out.hit(plus, Hit::Act(Action::GradientOpen));
            }
            if ui.bar_open {
                let bx = x + u(25.0);
                let b =
                    |i: f32| R::new(bx, top + GRADIENT_ROW - u(2.0) + i * u(41.0), x + w - 4.0 + u(1.0) - bx, u(36.0));
                let (flip, edit) = (b(0.0), b(1.0));
                let line = x + u(12.0);
                let foot = edit.y + edit.h / 2.0;
                out.rect(R::new(line, plus.bottom(), u(1.0), foot - plus.bottom() + u(1.0)), th.divider);
                out.rect(R::new(line, foot, u(10.0), u(1.0)), th.divider);
                for (r, label, a) in
                    [(flip, "Flip", Action::GradientFlip), (edit, "Advanced Settings...", Action::GradientEdit)]
                {
                    out.rect(r, th.segment_rim);
                    out.rect(r.inset(u(1.0)), th.segment);
                    out.text(r, label, TEXT, text_c, Align::Centre);
                    if row.enabled {
                        out.hit(r, Hit::Act(a));
                    }
                }
            }
            out.outline(bar, th.segment_rim, 1.0, 0.0);
            // measured at 150 %: each node's colour in a 14 px square sitting on the bar, a ^ 14
            // px across and 10 px tall under it (the chosen one lit)
            for (i, (at, c)) in places.iter().zip(&node_colours).enumerate() {
                let i = u32::try_from(i).unwrap_or(u32::MAX);
                let cx = bar.x + bar.w * at.clamp(0.0, 1.0);
                let sq = R::new(cx - u(7.0), bar.y - u(14.0), u(14.0), u(14.0));
                out.checker(sq, 2.0, th.checker_a, th.checker_b);
                out.rect_a(sq, *c, 0.0);
                let mark = shade(th, 0xFFFFFF, 0x1E1E1E);
                out.outline(sq, if i == chosen { mark } else { th.segment_rim }, 1.0, 0.0);
                let lit = if i == chosen { mark } else { shade(th, th.icon, th.icon_dim) };
                let (tip, foot) = (bar.bottom() + u(1.0), bar.bottom() + u(10.0));
                out.line(cx - u(6.5), foot, cx, tip, lit, u(2.0));
                out.line(cx, tip, cx + u(6.5), foot, lit, u(2.0));
            }
            if row.enabled {
                let hit = R::new(bar.x - GRADIENT_INSET, bar.y, bar.w + 2.0 * GRADIENT_INSET, GRADIENT_ROW - down);
                out.hit(hit, Hit::Slider(SliderId::GradientBar));
            }
        }
        Control::Swatches { colours, selected } => {
            out.text(R::new(label_x, top, w * 0.42, row_h), row.label.clone(), TEXT, text_c, Align::Left);
            let bw = 31.0;
            let gw = colours.len() as f32 * bw + 14.0;
            let g = R::new(x + w - 4.0 - gw, top + (row_h - 24.0) / 2.0, gw, 24.0);
            out.rect(g, th.segment);
            for (i, c) in colours.iter().enumerate() {
                let b = R::new(g.x + i as f32 * bw, g.y, bw, g.h);
                if i == selected as usize {
                    out.rect(b, th.segment_chosen);
                }
                out.rect(b.centred(14.0, 14.0), *c);
                out.outline(b.centred(14.0, 14.0), th.segment_rim, 1.0, 0.0);
                if row.enabled {
                    out.hit(b, Hit::PropButton(row.item, i as u8));
                }
            }
            out.icon(R::new(g.right() - 14.0, g.y, 14.0, g.h), Icon::ChevronDown, 11.0, th.icon_disabled);
        }
    }
}

/// The brush size palette's grid (measured on the iPad, 2 px a unit): cells 40 units tall, six across
/// what the scroll track leaves, each with a line of the rows' grey a unit wide at its right and
/// foot; the dot 0.95 units across a pixel of size and never more than 24, its middle 15 units under
/// the cell's top; from 21 units under it down the ground at half strength over the dot, for the
/// number, its middle 30.5 units under the top.
pub(crate) const SIZE_CELL: f32 = 40.0;
pub(crate) const SIZE_DOT: [f32; 3] = [0.95, 24.0, 15.0];
pub(crate) const SIZE_VEIL: f32 = 21.0;
const SIZE_NUMBER: f32 = 30.5;
const SIZE_LINE: f32 = 1.0;

/// How wide size `px`'s dot is drawn.
pub(crate) fn size_dot(px: f32) -> f32 {
    let [k, most, _] = SIZE_DOT;
    (px * k).clamp(0.7, most)
}

fn brush_sizes(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.list);
    let cols = 6usize;
    let rows = SIZE_STEPS.len().div_ceil(cols);
    let content = rows as f32 * SIZE_CELL;
    let offset = scroll_list(out, ui, ScrollId::BrushSizes, r, content, th);
    let w = (r.w - if content > r.h { track_space(ui) } else { 0.0 }) / cols as f32;
    let now = e.tool_size();
    let [_, _, middle] = SIZE_DOT;
    let dot = shade(th, 0xFFFFFF, 0x000000);
    for (i, size) in SIZE_STEPS.iter().enumerate() {
        let (c, row) = (i % cols, i / cols);
        let cell = R::new(r.x + c as f32 * w, r.y + row as f32 * SIZE_CELL - offset, w, SIZE_CELL);
        if cell.bottom() < r.y || cell.y > r.bottom() {
            continue;
        }
        let hit = Hit::BrushPreset(i as u8);
        let chosen = (size - now).abs() < 1e-3;
        let ground = if chosen {
            th.chosen_row
        } else if ui.hover == Some(hit) {
            th.hover
        } else {
            th.list
        };
        out.rect(cell, ground);
        let d = size_dot(*size);
        out.disc(cell.x + (w - SIZE_LINE) / 2.0, cell.y + middle, d / 2.0, dot);
        let veil = R::new(cell.x, cell.y + SIZE_VEIL, w, SIZE_CELL - SIZE_VEIL);
        if middle + d / 2.0 > SIZE_VEIL {
            out.rect_a(veil, 0x8000_0000 | (ground & 0xFF_FFFF), 0.0);
        }
        out.rect(R::new(cell.right() - SIZE_LINE, cell.y, SIZE_LINE, cell.h), th.divider);
        out.rect(R::new(cell.x, cell.bottom() - SIZE_LINE, w, SIZE_LINE), th.divider);
        let label = if size.fract() == 0.0 { format!("{size:.0}") } else { format!("{size}") };
        let words = R::new(cell.x, cell.y + SIZE_NUMBER - 7.0, w - SIZE_LINE, 14.0);
        out.text(words, label, TEXT, th.text, Align::Centre);
        out.hit(cell, hit);
    }
}

fn colour_wheel(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    // measured from the booth's line: everything 3 px lower than the palette's top and foot give
    let r = R::new(r.x, r.y + 2.0, r.w, r.h);
    // measured at the default layout: the ring 275 px across (183 units), its middle 136 px under
    // the palette's tabs; smaller only when the palette can't hold it
    // (the phone's as large as its palette holds: measured, 678 px across from a pixel under the
    // palette's top, 40 px of its height left)
    let phone = ui.mobile_shown();
    let size = if phone {
        let across = (r.h - PHONE_RING_LEAVES).min(r.w - 10.0).max(40.0);
        across * 183.0 / (2.0 * RING_OUTER)
    } else {
        183.0f32.min(r.w - 10.0).min(r.h - 12.0).max(40.0)
    };
    let top = if phone {
        PHONE_RING_TOP - 2.0 - (size / 2.0 - size / 183.0 * RING_OUTER)
    } else {
        (183.0 - size).max(0.0) / 2.0
    };
    let ring = R::new(r.x + (r.w - size) / 2.0, r.y + top, size, size);
    // the hues between the ring's two outlines (measured), all of it a share of the ring's size
    let k = size / 183.0;
    let (cx, cy) = (ring.x + size / 2.0, ring.y + size / 2.0);
    let (outer, inner) = (RING_OUTER * k, RING_INNER * k);
    let band = R::new(cx - outer, cy - outer, 2.0 * outer, 2.0 * outer);
    let v = ui.images.want(images::RING, band.w, band.h, ui.density, 1, 1.0 - inner / outer);
    out.image(band, images::RING, v);
    out.ring(cx, cy, outer, th.splitter, RING_LINE);
    out.ring(cx, cy, inner, th.splitter, RING_LINE);
    out.hit(ring, Hit::ColourRing);
    let side = size * 100.0 / 183.0;
    let square = ring.centred(side, side);
    let hue = ui.hue;
    if ui.wheel_hls {
        // the triangle (measured): as far round as the square's corners, its point at the right, the
        // greys down its left side, in the ring's line
        let (cx, cy, rad) = (square.x + side / 2.0, square.y + side / 2.0, side / std::f32::consts::SQRT_2);
        let tri = R::new(cx - rad / 2.0, cy - rad * 0.866_025_4, rad * 1.5, rad * 1.732_050_8);
        let v = ui.images.want(images::TRIANGLE, tri.w, tri.h, ui.density, (hue * 10.0) as u64, hue);
        out.image(tri, images::TRIANGLE, v);
        let corners = [(tri.x, tri.y), (tri.right(), tri.y + tri.h / 2.0), (tri.x, tri.bottom())];
        for (p, q) in corners.iter().zip(corners.iter().cycle().skip(1)) {
            out.line(p.0, p.1, q.0, q.1, th.splitter, RING_LINE);
        }
        out.hit(tri, Hit::ColourSquare);
        let (_, l, s) = crate::spaces::to_hls(e.colour());
        let (mx, my) = (tri.x + s * (1.0 - (2.0 * l - 1.0).abs()) * tri.w, tri.y + (1.0 - l) * tri.h);
        colour_mark(out, mx, my);
    } else {
        let v = ui.images.want(images::SQUARE, square.w, square.h, ui.density, (hue * 10.0) as u64, hue);
        out.image(square, images::SQUARE, v);
        out.outline(square, th.splitter, RING_LINE, 0.0);
        out.hit(square, Hit::ColourSquare);
    }
    // the markers: the hue across the ring, the colour in the square
    let (_, s, val) = e.colour().to_hsv();
    let a = images::hue_angle(hue).to_radians();
    let [mid, hl, hw, black, white] = HUE_BOX.map(|v| v / 1.5 * k);
    let (u, v) = (Vec2::new(a.cos(), a.sin()), Vec2::new(-a.sin(), a.cos()));
    let c = Vec2::new(cx, cy) + u * mid;
    box_rim(out, c, (u, v), (hl, hw), black, 0x000000);
    box_rim(out, c, (u, v), ((hl - black).max(0.0), (hw - black).max(0.0)), white, 0xFFFFFF);
    if !ui.wheel_hls {
        colour_mark(out, square.x + square_place(s, square.w), square.y + square_place(1.0 - val, square.h));
    }
    let ([main_in, main_up], icons) =
        if phone { (PHONE_WHEEL_MAIN, &PHONE_WHEEL_ICONS) } else { (WHEEL_MAIN, &WHEEL_ICONS) };
    colour_icons(out, ui, e, (r.x + main_in, r.bottom() - main_up), icons, 1.0, th);
    // the colour space switch at the bottom right (measured): a triangle in its ring while the square
    // shows, a square while the triangle does
    let [inset, ring_r, ring_w, glyph_w] = WHEEL_SWITCH;
    let (tx, ty) = (r.right() - inset, r.bottom() - inset);
    let switch = R::new(tx - 11.0, ty - 11.0, 22.0, 22.0);
    out.ring(tx, ty, ring_r, th.icon, ring_w);
    if ui.wheel_hls {
        let half = WHEEL_SWITCH_SQUARE / 2.0;
        out.outline(R::new(tx - half, ty - half, 2.0 * half, 2.0 * half), th.icon, glyph_w, 0.0);
    } else {
        let [left, up, tip] = WHEEL_SWITCH_TRIANGLE;
        let corners = [(tx + left, ty - up), (tx + tip, ty), (tx + left, ty + up)];
        for (p, q) in corners.iter().zip(corners.iter().cycle().skip(1)) {
            out.line(p.0, p.1, q.0, q.1, th.icon, glyph_w);
        }
    }
    out.hit(switch, Hit::Act(Action::WheelSpace));
    // H, S and V under the wheel (H, L and S with the triangle; measured)
    let shown = ui.shown_colours(e).0;
    let (h, s, v) = shown.to_hsv();
    let (_, hl, hs) = crate::spaces::to_hls(shown);
    let numbers = if ui.wheel_hls {
        [("H", h.round()), ("L", (hl * 100.0).round()), ("S", (hs * 100.0).round())]
    } else {
        [("H", h.round()), ("S", (s * 100.0).round()), ("V", (v * 100.0).round())]
    };
    // measured at 150 %: the letters' boxes 12 px square, 48 px apart from 118 px in; each number ending
    // 38 px after its box's left, 2.5 px further a digit more
    let px = 1.0 / 1.5;
    // (the phone's at the right, before the switch: measured, the first 332 px short of the right)
    let mut x = if phone { r.right() - PHONE_HSV_FROM } else { r.x + 118.0 * px };
    let y = r.bottom() - 16.0;
    for (letter, value) in numbers {
        hsv_tag(out, R::new(x, y + HSV_TAG_DOWN, 12.0 * px, 12.0 * px), letter, th);
        let text = format!("{value:.0}");
        let end = x + (38.0 + 2.5 * text.len().saturating_sub(1) as f32) * px;
        out.text(R::new(end - 30.0, y - 3.0, 30.0, 12.0 * px + 6.0), text, TEXT, th.text, Align::Right);
        x += 48.0 * px;
    }
}

/// The colour wheel's ring (measured at 150 % over two captures, within a tenth of a pixel, the ring
/// laid out 183 units across): its outer and inner outlines' middles 138.03 and 114.70 px from its
/// middle, each line 1.35 px of the splitters' grey (`#313131`, `#B8B8B8` in the light theme), the
/// hues filling the band between them. The square's edge and the triangle's sides take the same line.
pub(crate) const RING_OUTER: f32 = 138.03 / 1.5;
pub(crate) const RING_INNER: f32 = 114.70 / 1.5;
pub(crate) const RING_LINE: f32 = 1.35 / 1.5;

/// The hue marker (measured at 150 % at hues 0 and 345, px): a box across the ring, its middle 126.56
/// px from the ring's, 24.5 px along the radius and 14.8 px across it, 1.32 px of black round 2.24
/// px of white, the ring showing through inside.
pub(crate) const HUE_BOX: [f32; 5] = [126.56, 12.26, 7.42, 1.32, 2.24];

/// The colour's marker in the square and the triangle (measured at 150 % over two captures, px): 7.95
/// px out to its edge, 1.42 px of black round 1.65 px of white, the colour showing through inside.
pub(crate) const COLOUR_MARK: [f32; 3] = [7.95, 1.42, 1.65];

/// The phone's colour wheel (measured, 2.57 px a unit): its ring's top a pixel under the palette's and
/// 40 px of the palette's height left; the main colour's disc 61 px in radius, its middle 70 px in
/// from the left and 168 px up from the foot (`r` 2 units lower); the first of its numbers.
const PHONE_RING_TOP: f32 = 2.0 / 2.57;
const PHONE_RING_LEAVES: f32 = 40.0 / 2.57;
const PHONE_WHEEL_MAIN: [f32; 2] = [70.0 / 2.57, 168.0 / 2.57 + 2.0];
const PHONE_HSV_FROM: f32 = 332.0 / 2.57;
/// Its discs and chip, px at 150 % as [`WHEEL_ICONS`]: the sub disc 47 px in radius, 49 px right of
/// and 44 px under the main one's middle; the chip 158 x 64 px, its middle 17 px right and 132 px
/// down; the rings as wide as the tablet's.
const PHONE_WHEEL_ICONS: ColourIcons = ColourIcons {
    main: 35.6,
    sub: [28.6, 25.7, 27.4],
    ring: 5.36,
    focus: 3.97,
    other: 1.75,
    chip: [9.9, 76.9, 92.2, 37.4, 1.75],
    pill: [83.5, 26.3, 83.5],
};

/// Where the colour's marker stands in the square (measured at 150 %, saturation 0 and 0.8, value 0
/// and 1, the square 150 px): its middle 0.27 px in from the square's edge at none and 1.33 px short
/// of the far edge at full, units.
pub(crate) const SQUARE_MARK: [f32; 2] = [0.27 / 1.5, 1.33 / 1.5];

/// The colour wheel's main colour's middle (measured at 150 % over two captures): 22.49 px from the
/// palette's left, 0.47 px under where 39.3 units over its foot put it; units.
const WHEEL_MAIN: [f32; 2] = [22.49 / 1.5, 39.3 - 0.47 / 1.5];

/// The colour space switch (measured at 150 % in both its looks): its middle 24.5 px in from the
/// palette's right and over the foot its numbers stand by (21.5 px over the booth's line); its ring's
/// middle 10.13 px out, 2.3 px of the icons' grey; the glyph's lines 1.5 px; units.
const WHEEL_SWITCH: [f32; 4] = [24.5 / 1.5, 10.13 / 1.5, 2.3 / 1.5, 1.0];
/// Its triangle with the square shown: its left side 3.75 px left of the middle, its corners 7.4 px
/// over and under it, its point 7.55 px right of it; units.
const WHEEL_SWITCH_TRIANGLE: [f32; 3] = [-3.75 / 1.5, 7.4 / 1.5, 7.55 / 1.5];
/// Its square with the triangle shown: 12 px across its outside, square-cornered; units.
const WHEEL_SWITCH_SQUARE: f32 = 12.0 / 1.5;

/// The H, S and V tags under the wheel (measured at 150 %): a pixel lower than ours stood, their
/// corners rounded 1.5 px, the letters 9 px tall with 2 px stems (ours the interface's face, 8.4
/// units, twice 0.6 px apart).
const HSV_TAG_DOWN: f32 = 1.0 / 1.5;
const HSV_TAG_ROUND: f32 = 1.0;
const HSV_TAG_TEXT: f32 = 8.4;
const HSV_TAG_BOLD: f32 = 0.6 / 1.5;

/// A marker's place along the square `side` units across at `t` (0 to 1) of its way, units from the
/// square's edge.
pub(crate) fn square_place(t: f32, side: f32) -> f32 {
    let [from, short] = SQUARE_MARK;
    from + t.clamp(0.0, 1.0) * (side - from - short).max(0.0)
}

/// The share of the square's way a press `d` units from its edge stands at (the marker's place
/// turned back).
pub(crate) fn square_share(d: f32, side: f32) -> f32 {
    let [from, short] = SQUARE_MARK;
    let room = side - from - short;
    if room > 0.0 { ((d - from) / room).clamp(0.0, 1.0) } else { 0.0 }
}

/// The colour's marker at (x, y).
fn colour_mark(out: &mut Out, x: f32, y: f32) {
    let [outside, black, white] = COLOUR_MARK.map(|v| v / 1.5);
    out.ring(x, y, outside - black / 2.0, 0x000000, black);
    out.ring(x, y, outside - black - white / 2.0, 0xFFFFFF, white);
}

/// A box's rim `width` thick inside its edge, the box `hl` along `u` and `hw` along `v` from its
/// middle `c` (both ways): four lines, each across the whole side it runs along, so the corners are
/// square.
fn box_rim(out: &mut Out, c: Vec2, (u, v): (Vec2, Vec2), (hl, hw): (f32, f32), width: f32, rgb: u32) {
    let (l, w) = ((hl - width / 2.0).max(0.0), (hw - width / 2.0).max(0.0));
    for (p, q) in [
        (c - u * hl - v * w, c + u * hl - v * w),
        (c - u * hl + v * w, c + u * hl + v * w),
        (c - u * l - v * hw, c - u * l + v * hw),
        (c + u * l - v * hw, c + u * l + v * hw),
    ] {
        out.line(p.x, p.y, q.x, q.y, rgb, width);
    }
}

/// A letter's tag under the colour wheel: the icons' grey with the letter in the palette's, bold.
fn hsv_tag(out: &mut Out, b: R, letter: &str, th: &Theme) {
    out.round(b, th.icon, HSV_TAG_ROUND);
    for dx in [-HSV_TAG_BOLD / 2.0, HSV_TAG_BOLD / 2.0] {
        out.text(R::new(b.x + dx, b.y, b.w, b.h), letter, HSV_TAG_TEXT, th.bar, Align::Centre);
    }
}

/// The colour pills under the colour sliders (measured at 150 %, 36 px tall): the main colour's twice
/// as wide as the sub colour's and the clear colour's (151, 75 and 75 px across a 313 px palette, 5 and
/// 7 px between); each colour 5.36 px in from its pill's edge, the one in use in a 3.82 px rim of the
/// focus colour, the others in a 1.54 px grey rim, as the colour wheel's discs; the clear colour a
/// checker of 7 px squares, white and `#7F7F7F`.
fn colour_pills(out: &mut Out, ui: &Ui, e: &Editor, r: R, th: &Theme) {
    let px = 1.0 / 1.5;
    let (main, sub) = ui.shown_colours(e);
    let small = ((r.w - 12.0 * px) / 4.0).max(6.0);
    let wide = small * 2.0;
    let boxes = [
        R::new(r.x, r.y, wide, r.h),
        R::new(r.x + wide + 5.0 * px, r.y, small, r.h),
        R::new(r.x + wide + small + 12.0 * px, r.y, small, r.h),
    ];
    let rim = |out: &mut Out, p: R, active: bool| {
        let look = &WHEEL_ICONS;
        let width = px * if active { look.focus } else { look.other };
        let gap = look.ring * px - width;
        out.round(p, if active { th.focus } else { th.separator }, r.h / 2.0);
        out.round(p.inset(width), th.bar, r.h / 2.0 - width);
        p.inset(width + gap)
    };
    let pills = [(main, Hit::MainColour, !ui.sub_active), (sub, Hit::SubColour, ui.sub_active)];
    for ((c, hit, active), p) in pills.into_iter().zip(boxes) {
        let inner = rim(out, p, active);
        out.round(inner, c.rgb_hex(), inner.h / 2.0);
        out.hit(p, hit);
    }
    let [_, _, clear] = boxes;
    let inner = rim(out, clear, false);
    out.clip(inner);
    out.checker(inner, 7.0 * px, 0xFFFFFF, 0x7F7F7F);
    out.unclip();
}

/// The colour slider palette (measured at 150 %): its pages' strip down the left (the two pages it
/// holds, 37 px each from the top, the shown one lit) and the menu arrow under it (the other pages);
/// RGB, HSV and L*a*b* in three rows 37 px apart, the first track 15.5 px under the top, CMYK in four
/// 30 px apart from 9 px; each row its letter, a track 14 px tall with a wedge under it at the
/// number, the number (S, V and the inks with a % after it) and its spin arrows; the L*a*b* tracks 9
/// px shorter; the colours' pills from 126 px down.
fn colour_slider(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    use super::hits::SliderPage;
    out.rect(r, th.bar);
    let pitch = 74.0 / 3.0;
    let px = 1.0 / 1.5;
    let page = ui.slider_page;
    // the rows' panel framed by a line (measured: its left side 26 px in, open beside the page shown)
    let panel = R::new(r.x + 26.0 * px, r.y + 2.0 * px, r.w - 29.0 * px, 123.0 * px);
    out.rect(R::new(panel.x, panel.y, panel.w, px), th.splitter);
    out.rect(R::new(panel.x, panel.bottom(), panel.w, px), th.splitter);
    out.rect(R::new(panel.right(), panel.y, px, panel.h + px), th.splitter);
    // the strip's two tabs, each as long as its name needs, the page shown in full and the other cut
    // to the room left (measured: RGB 48 px, HSV 46, CMYK 58, Lab 39; the other at most 39 and the
    // two within 88), joined by a pixel; the menu arrow's box under them
    let full = |p: SliderPage| {
        px * match p {
            SliderPage::Rgb => 48.0,
            SliderPage::Hsv => 46.0,
            SliderPage::Cmyk => 58.0,
            SliderPage::Lab => 39.0,
        }
    };
    let [a, b, ..] = ui.slider_order;
    let cut = |other: SliderPage, shown: SliderPage| full(other).min(87.0 * px - full(shown)).min(39.0 * px);
    let (la, lb) = if a == page { (full(a), cut(b, a)) } else { (cut(a, b), full(b)) };
    let t0 = R::new(r.x + 2.0 * px, panel.y + 3.0 * px, 24.0 * px, la);
    let t1 = R::new(t0.x, t0.bottom() + px, t0.w, lb);
    let mut left_open = (panel.y + 3.0 * px, panel.y + 3.0 * px);
    for (tab, p) in [(t0, a), (t1, b)] {
        let shown = p == page;
        // its left side a line, rounded at both ends
        out.rect(R::new(tab.x, tab.y + px, px, tab.h - 2.0 * px), th.splitter);
        out.rect(R::new(tab.x + px, tab.y, px, px), th.splitter);
        out.rect(R::new(tab.x + px, tab.bottom() - px, px, px), th.splitter);
        out.rect(R::new(tab.x, tab.y, px, px), th.list);
        out.rect(R::new(tab.x, tab.bottom() - px, px, px), th.list);
        out.clip(tab);
        out.text_up(tab, p.name(), TEXT, if shown { th.text } else { th.text_disabled });
        out.unclip();
        if shown {
            left_open = (tab.y - px, tab.bottom());
        }
        out.hit(tab, Hit::Act(Action::SliderPage(p)));
    }
    // the panel's left side, but beside the page shown
    out.rect(R::new(panel.x, panel.y, px, (left_open.0 - panel.y).max(0.0)), th.splitter);
    out.rect(R::new(panel.x, left_open.1, px, (panel.bottom() - left_open.1).max(0.0)), th.splitter);
    let menu = R::new(t0.x, t1.bottom(), 24.0 * px, 26.0 * px);
    out.round(menu, shade(th, SLIDER_MENU_RIM, th.button_rim), 2.0 * px);
    out.round(menu.inset(1.5 * px), shade(th, SLIDER_MENU_FILL, th.field), 1.5 * px);
    out.icon(menu, Icon::ChevronDown, 11.0, th.text);
    out.hit(menu, Hit::Choice(ChoiceId::SliderPage));
    let c = e.colour();
    let hex = c.rgb_hex() & 0xFF_FFFF;
    let (_, s, v) = c.to_hsv();
    let (l, la, lb) = crate::spaces::lab(hex);
    let inks = ui.slider_inks(e);
    let pct = |x: f32| (x * 100.0).round();
    // each row: where its marker sits, its letter, its track, its slider, the number and its unit
    type Row = (f32, &'static str, u64, SliderId, f32, bool);
    let rows: Vec<Row> = match page {
        SliderPage::Rgb => vec![
            (c.r, "R", images::RED_TRACK, SliderId::Red, (c.r * 255.0).round(), false),
            (c.g, "G", images::GREEN_TRACK, SliderId::Green, (c.g * 255.0).round(), false),
            (c.b, "B", images::BLUE_TRACK, SliderId::Blue, (c.b * 255.0).round(), false),
        ],
        SliderPage::Hsv => vec![
            (ui.hue / 360.0, "H", images::HUE_TRACK, SliderId::Hue, ui.hue.round() % 360.0, false),
            (s, "S", images::SATURATION_TRACK, SliderId::Saturation, pct(s), true),
            (v, "V", images::VALUE_TRACK, SliderId::Value, pct(v), true),
        ],
        SliderPage::Cmyk => vec![
            (inks[0], "C", images::CYAN_TRACK, SliderId::Cyan, pct(inks[0]), true),
            (inks[1], "M", images::MAGENTA_TRACK, SliderId::Magenta, pct(inks[1]), true),
            (inks[2], "Y", images::YELLOW_TRACK, SliderId::Yellow, pct(inks[2]), true),
            (inks[3], "K", images::BLACK_TRACK, SliderId::Black, pct(inks[3]), true),
        ],
        SliderPage::Lab => vec![
            (l / 100.0, "L", images::LAB_L_TRACK, SliderId::LabL, l.round(), false),
            ((la + 128.0) / 255.0, "a", images::LAB_A_TRACK, SliderId::LabA, la.round(), false),
            ((lb + 128.0) / 255.0, "b", images::LAB_B_TRACK, SliderId::LabB, lb.round(), false),
        ],
    };
    // measured from the panel's top line: the first track 17 px under it (CMYK 10), 37 px apart (CMYK 30)
    let (row_pitch, first_track) =
        if page == SliderPage::Cmyk { (30.0 * px, panel.y + 10.0 * px) } else { (pitch, panel.y + 17.0 * px) };
    let shorter = if page == SliderPage::Lab { 9.0 * px } else { 0.0 };
    ui.images.set_inks(inks);
    let ink_key = inks.iter().fold(0u64, |k, v| k.wrapping_mul(131).wrapping_add((v * 1000.0).round() as u64));
    // measured at 150 %: the letters 31 px in, the tracks from 55 px in to 81 px short of the right,
    // the numbers' right edge 42.5 px short of it, the spin arrows' middle 14.5 px short of it
    let left = r.x + 31.0 * px;
    for (i, (t, letter, id, slider, shown, percent)) in rows.into_iter().enumerate() {
        let y = first_track - 7.0 + i as f32 * row_pitch;
        out.text(R::new(left, y, 14.0, 22.0), letter, TEXT, th.text, Align::Left);
        let track_x = r.x + 55.0 * px;
        let track_w = (r.right() - 81.0 * px - track_x - shorter).max(10.0);
        let track = R::new(track_x, y + 7.0, track_w, 28.0 / 3.0);
        let key = if page == SliderPage::Cmyk { ink_key } else { (u64::from(c.rgb_hex()) << 16) | (ui.hue as u64) };
        let ver = ui.images.want(id, track.w, track.h, ui.density, key, 0.0);
        out.image(track, id, ver);
        // its rim a pixel of the value boxes' see-through grey over the colours (measured)
        super::build::value_rim(out, track, px, th);
        // the marker: a caret under the track at the value (measured: `#8F8F8F`, its arms 1.7 px
        // thick at a right angle, their middles meeting half a pixel under the track, cut level 7.14
        // px under it)
        let mx = track.x + track.w * t.clamp(0.0, 1.0);
        let [down, thick, cut] = SLIDER_CARET.map(|v| v * px);
        let apex = track.bottom() + down;
        out.clip(R::new(mx - 12.0 * px, track.bottom(), 24.0 * px, cut));
        for sign in [-1.0f32, 1.0] {
            // from a half thickness past the meeting point, so its outer corner is square
            let back = thick / 2.0 * std::f32::consts::FRAC_1_SQRT_2;
            let reach = cut + thick;
            out.line(mx - sign * back, apex - back, mx + sign * reach, apex + reach, SLIDER_CARET_INK, thick);
        }
        out.unclip();
        out.hit(R::new(track.x, y, track.w, 22.0), Hit::Slider(slider));
        let number = R::new(r.right() - 42.5 * px - 30.0, y, 30.0, 22.0);
        out.text(number, format!("{shown:.0}"), TEXT, th.text, Align::Right);
        if percent {
            out.text(R::new(number.right() + 2.0 * px, y, 10.0, 22.0), "%", TEXT, th.text, Align::Left);
        }
        // the spin arrows (measured): chevrons 12 px wide and 6 tall at a right angle, their tips'
        // middles 8.63 px either side of the track's middle, 1.35 px of `#BFBFBF`
        let (cx, cy) = (r.right() - 14.5 * px, track.y + track.h / 2.0);
        for (sign, up) in [(-1.0f32, true), (1.0, false)] {
            let (tip, foot) = (cy + sign * 8.63 * px, cy + sign * 2.63 * px);
            out.line(cx - 6.0 * px, foot, cx, tip, list_ink(th), 1.35 * px);
            out.line(cx, tip, cx + 6.0 * px, foot, list_ink(th), 1.35 * px);
            let hit = R::new(cx - 9.0 * px, if up { cy - 12.0 * px } else { cy }, 18.0 * px, 12.0 * px);
            out.hit(hit, Hit::Spin(slider, up));
        }
    }
    colour_pills(out, ui, e, R::new(r.x, panel.y + 126.0 * px, r.w, 36.0 * px), th);
}

/// The colour slider's spin arrows (measured `#BFBFBF`).
const SPIN_INK: u32 = 0xBFBFBF;

/// The colour slider's caret under each track (measured at 150 %, px): its arms' middles meeting 0.5
/// px under the track, 1.7 px thick, cut level 7.14 px under the track.
const SLIDER_CARET: [f32; 3] = [0.5, 1.7, 7.14];
/// Its grey (measured in the dark theme; the light theme's not measured: the same).
const SLIDER_CARET_INK: u32 = 0x8F8F8F;

/// The colour slider's menu arrow box (measured at 150 %: 24 x 26 px, its rim `#979797`, its fill
/// `#676767`).
const SLIDER_MENU_RIM: u32 = 0x979797;
const SLIDER_MENU_FILL: u32 = 0x676767;

/// The colour set palette (measured): the set's list, the wrench (the Edit color sets dialog) and
/// the add-set button (downloads: not built; greyed, lit on the tablet as measured, taking no press
/// there either); the tiles, the chosen one framed red, white and grey; the foot with the R G B of
/// the tile under the pointer and Replace, Add and Delete color.
fn colour_set(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    // measured at 150 %: the set's field 36 px tall at the palette's top-left with a 1 px light
    // rim, ending 85 px short of the palette's right; the tiles' grid from just under it
    let (head, rest) = r.split_top(24.0);
    let tablet = ui.work.app;
    let (foot, body) = rest.split_bottom(if tablet { TABLET_SETTINGS_FOOT } else { COLOUR_FOOT });
    let colours = e.colours();
    // the tablet app's field (measured, 2.5 px a unit): 103-463 x 2051-2110 px, ending 139 px short
    // of the palette's right, its rim a device pixel
    let field = if tablet {
        R::new(head.x, head.y, (head.w - TABLET_SET_FIELD_SHORT).max(44.0), 24.0)
    } else {
        R::new(head.x, head.y, (head.w - 56.0).clamp(44.0, 164.0), 24.0)
    };
    out.rect(field, th.field);
    if tablet {
        out.outline(field, field_rim(th), super::layout::DEVICE_LINE, 0.0);
    } else {
        out.outline(field, LAYER_CHIP_RIM, 2.0 / 3.0, 0.0);
    }
    let name = colours.set().map_or(String::new(), |s| s.name.clone());
    // the tablet app's name centred left of the field's last 35 px (measured: its middle at 266 in
    // the field 103-463)
    let (words, size) = if tablet { (TABLET_SET_NAME_SHORT, TABLET_SET_NAME_TEXT) } else { (18.0, TEXT) };
    out.text(R::new(field.x, field.y, field.w - words, field.h), name, size, th.text, Align::Centre);
    if tablet {
        // the tablet's thin V (measured; see `TABLET_SET_ARROW`)
        let [wide, from_right, down] = TABLET_SET_ARROW;
        let size = wide / FIELD_CHEVRON_ACROSS / 2.5 / super::draw::GLYPH_SCALE;
        let (cx, cy) = (field.right() - from_right / 2.5, field.y + down / 2.5);
        out.icon(
            R::new(cx - 8.0, cy - 8.0, 16.0, 16.0),
            Icon::FieldChevronDown,
            size,
            shade(th, TABLET_SET_ARROW_INK, th.icon),
        );
    } else {
        out.icon(R::new(field.right() - 18.0, field.y, 16.0, field.h), Icon::ChevronDown, 12.0, th.icon);
    }
    out.hit(field, Hit::Choice(ChoiceId::ColourSet));
    let wrench = R::new(field.right() + 4.0, field.y, 24.0, field.h);
    out.icon(wrench, Icon::Wrench, SMALL_ICON, th.icon);
    out.hit(wrench, Hit::Act(Action::ColourSetsDialog));
    let add_set = if tablet { th.icon } else { th.icon_disabled };
    out.icon(R::new(wrench.right() + 2.0, field.y, 24.0, field.h), Icon::DownloadTray, SMALL_ICON, add_set);
    let tiles: Vec<u32> = colours.set().map_or(Vec::new(), |s| s.colours.clone());
    swatches(out, ui, body, &tiles, colours.chosen, ScrollId::ColourSet, Hit::Swatch, th);
    // the foot
    out.rect(foot, th.bar);
    let chosen = colours.chosen.and_then(|i| tiles.get(i)).copied();
    let under = match ui.hover {
        Some(Hit::Swatch(i)) => tiles.get(usize::from(i)).copied(),
        _ => None,
    };
    rgb_readout(out, foot, under.filter(|c| *c != crate::colours::CLEAR), th);
    let has = chosen.is_some();
    for (i, (icon, action, on)) in [
        (Icon::ColourReplace, Action::ColourReplace, has),
        (Icon::ColourAdd, Action::ColourAdd, true),
        (Icon::Delete, Action::ColourDelete, has),
    ]
    .into_iter()
    .enumerate()
    {
        let b = R::new(foot.right() - 3.0 * 28.0 + i as f32 * 28.0, foot.y, 26.0, foot.h);
        out.icon(b, icon, SMALL_ICON, if on { th.icon } else { th.icon_disabled });
        if on {
            out.hit(b, Hit::Act(action));
        }
    }
}

/// The colour history palette (measured): the colours drawn with, newest first, as the set's
/// tiles; the foot's R G B of the tile under the pointer (ours, as the colour set's).
fn colour_history(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.list);
    let (foot, body) = r.split_bottom(if ui.work.app { TABLET_SETTINGS_FOOT } else { COLOUR_FOOT });
    let tiles = e.colours().history_tiles();
    let chosen = (!e.colours().history.is_empty()).then_some(0);
    swatches(out, ui, body, &tiles, chosen, ScrollId::ColourHistory, Hit::HistorySwatch, th);
    out.rect(foot, th.bar);
    let under = match ui.hover {
        Some(Hit::HistorySwatch(i)) => tiles.get(usize::from(i)).copied(),
        _ => None,
    };
    rgb_readout(out, foot, under.filter(|c| *c != crate::colours::CLEAR), th);
}

/// The Intermediate Color palette (measured at 150 %, px, on a 313 x 312 px palette): on the palette's
/// grey its four corner tiles in a 1 px `#606060` line, 6 px in from its sides, the top two 14 px under
/// its top and the bottom two 24 px over its foot; the grid's room between, from 21 px in at the left
/// and 31 under the top to 22 px short of the right and 41 over the foot (270 x 240 px). The tiles stand
/// on whole pixels: a division's as many pixels apart as share the room whole (10 x 10: 27 x 24 px, 20 x
/// 20: 13 x 12, 30 x 30: 9 x 8), a tile size's that many pixels apart (7, 10 or 15 pt: 7, 10 or 15 px)
/// as many as fit, the grid centred in the room by whole pixels (20 x 20 from 26 px in, 7 pt tiles 23 px
/// in and 32 down). A 1 px `#606060` line at each tile's left and top and one closing the grid on its
/// last column and row (the last tile a pixel narrower); Show grid off keeps the grid's frame, the
/// tiles touching inside it. A corner tile reaches a third of a tile into the grid, at least 20 px
/// (10 x 10: 24 x 25 px, 20 x 20: 24 x 21, 30 x 30 and the tile sizes 20 x 20, 15 pt 20 x 22). The
/// tile last taken framed 1 px red, white and grey as the colour set's chosen tile is, from its line
/// in; under the pointer, a tile's (or corner's) red, green and blue numbers at the foot as the colour
/// set's, its squares 4 px further in. A tile pressed takes its colour; a corner pressed takes the
/// colour in use and the grid follows (measured).
fn intermediate_colour(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    let px = 1.0 / 1.5;
    out.rect(r, th.bar);
    // measured from the palette's grey, which begins in the band at the foot of the tab row
    let band = super::build::tab_band(ui);
    let pal = R::new(r.x, r.y - band, r.w, r.h + band);
    let b = e.colours().blend.clone();
    let [gl, gt, gr, gb] = BLEND_GRID.map(|v| v * px);
    let room = R::new(pal.x + gl, pal.y + gt, (pal.w - gl - gr).max(0.0), (pal.h - gt - gb).max(0.0));
    // a point one screen pixel on the desktop (measured); the tablet app's 4/3 of a unit (ours)
    let d = if ui.density > 0.0 { ui.density } else { 1.0 };
    let pt = if ui.work.app { 4.0 / 3.0 } else { 1.0 / d };
    let (cols, rows) = b.grid.cells(room.w, room.h, pt);
    ui.blend_cells = (rows, cols);
    let tiles = crate::colours::blend_tiles(b.corners, rows, cols);
    let ((pw, ox), (ph, oy)) = (b.grid.spacing(room.w, cols, pt, d), b.grid.spacing(room.h, rows, pt, d));
    let grid = R::new(room.x + ox, room.y + oy, pw * cols as f32, ph * rows as f32);
    // the corner tiles a third of a tile into the grid, at least 20 px (in the measured pixels)
    let [side, top, bottom] = BLEND_CORNER.map(|v| v * px);
    let reach = |into: f32, pitch: f32| ((into + pitch / 3.0) / px + 1e-3).floor().max(BLEND_CORNER_LEAST) * px;
    let (cw, ch) = (reach(grid.x - (pal.x + side), pw), reach(grid.y - (pal.y + top), ph));
    let corners = [
        R::new(pal.x + side, pal.y + top, cw, ch),
        R::new(pal.right() - side - cw, pal.y + top, cw, ch),
        R::new(pal.x + side, pal.bottom() - bottom - ch, cw, ch),
        R::new(pal.right() - side - cw, pal.bottom() - bottom - ch, cw, ch),
    ];
    tile_grid(out, grid, (pw, ph), cols, &tiles, b.lines, 1.0 / d, b.chosen, None, Hit::BlendCell);
    for (k, (tile, colour)) in corners.iter().zip(b.corners).enumerate() {
        out.rect(*tile, BLEND_LINE);
        out.rect(tile.inset(px), colour);
        out.hit(*tile, Hit::BlendCorner(k as u8));
    }
    let under = match ui.hover {
        Some(Hit::BlendCell(i)) => tiles.get(usize::from(i)).copied(),
        Some(Hit::BlendCorner(k)) => b.corners.get(usize::from(k)).copied(),
        _ => None,
    };
    let foot = R::new(r.x, r.bottom() - COLOUR_FOOT, r.w, COLOUR_FOOT);
    rgb_readout_from(out, foot, 7.0 * px, under, th);
}

/// A grid of colour tiles from `grid`'s corner, `pw` x `ph` apart, `cols` to a row (the Intermediate
/// and Approximate palettes', measured at 150 %): the grid's frame in a 1 px `#606060` line (`one` a
/// device pixel), with Show grid a line at each tile's left and top too, the last column and row
/// inside the closing line (without, the tiles touch inside the frame); the `chosen` tile framed 1 px
/// red, white and grey from its line in, the `hover`ed one 2 px `#5E677B` (the Approximate palette's,
/// measured); each tile's press `hit(k)`.
fn tile_grid(
    out: &mut Out,
    grid: R,
    (pw, ph): (f32, f32),
    cols: usize,
    tiles: &[u32],
    lines: bool,
    one: f32,
    chosen: Option<(usize, usize)>,
    hover: Option<usize>,
    hit: fn(u16) -> Hit,
) {
    let px = 1.0 / 1.5;
    let cols = cols.max(1);
    let rows = tiles.len().div_ceil(cols);
    if grid.w > 0.0 && grid.h > 0.0 {
        out.rect(grid, BLEND_LINE);
    }
    for (k, colour) in tiles.iter().enumerate() {
        let (i, j) = (k / cols, k % cols);
        let (x0, y0) = (grid.x + pw * j as f32, grid.y + ph * i as f32);
        let (x1, y1) = (x0 + pw, y0 + ph);
        // each tile inside its line at its left and top (without the grid's lines, only the frame's),
        // the last column and row also inside the grid's closing line
        let (left, up) =
            if lines { (one, one) } else { (if j == 0 { one } else { 0.0 }, if i == 0 { one } else { 0.0 }) };
        let right = if j + 1 == cols { x1 - one } else { x1 };
        let foot = if i + 1 == rows { y1 - one } else { y1 };
        out.rect(R::new(x0 + left, y0 + up, (right - x0 - left).max(0.0), (foot - y0 - up).max(0.0)), *colour);
        let cell = R::new(x0, y0, right - x0, foot - y0);
        if chosen == Some((i, j)) {
            out.outline(cell, 0xFF0000, px, 0.0);
            out.outline(cell.inset(px), 0xFFFFFF, px, 0.0);
            out.outline(cell.inset(2.0 * px), 0x7F7F7F, px, 0.0);
        }
        if hover == Some(k) {
            out.outline(cell, APPROX_HOVER, 2.0 * px, 0.0);
        }
        out.hit(R::new(x0, y0, x1 - x0, y1 - y0), hit(k.min(u16::MAX as usize) as u16));
    }
}

/// The Approximate Color palette (measured at 150 %, px from the palette's left and from where its grey
/// begins in the band under the tabs, the colour in use `#CC8080`). Across the top the V slider: a 165
/// x 15 px bar 50 px in and 26 down, a 1 px `#979797` frame round a ramp from `#646464` at the left to
/// `#DBDBDB` at the right, its knob a 10 x 15 px frame 2 px of white with its middle at the spread's
/// share of the bar, "V  40 %" (two spaces) from 226 px in beside it. Down the left the S slider: a 15 x
/// 133 px bar 18 px in and 58 down, framed and ramped the same way from its top, its knob 15 x 10 px,
/// "S  40 %" written up under it a character to every 9 px (a fixed pitch, spaces too), the first
/// beginning 77 px below the bar, its ink from the bar's left. The grid from 57 px in and 65 down
/// (ours: its room to 14 px short of the right and 27 over the foot, 242 x 220 px on the measured
/// palette, shared as the Intermediate grid's), one tile more each way than the division so one is
/// the middle (11 x 11 tiles 22 x 20 px under 10-by-10), with that grid's lines; the middle the colour the grid was made from,
/// framed as chosen until a tile is taken. Under the pointer a tile gets a 2 px `#5E677B` frame from
/// its line in and its numbers show at the foot as the Intermediate palette's. A tile pressed takes
/// its colour, the grid staying as it was.
fn approximate_colour(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    let px = 1.0 / 1.5;
    out.rect(r, th.bar);
    let band = super::build::tab_band(ui);
    let pal = R::new(r.x, r.y - band, r.w, r.h + band);
    let a = e.colours().approx.clone();
    let d = if ui.density > 0.0 { ui.density } else { 1.0 };
    let one = 1.0 / d;
    let whole = |v: f32| (v * d).round() / d;
    let at = |[x, y, w, h]: [f32; 4]| R::new(pal.x + x * px, pal.y + y * px, w * px, h * px);
    let (vbar, sbar) = (at(APPROX_V_BAR), at(APPROX_S_BAR));
    for (bar, across, spread, id) in
        [(vbar, true, a.v_range, SliderId::ApproxV), (sbar, false, a.s_range, SliderId::ApproxS)]
    {
        out.rect(bar, APPROX_BAR_RIM);
        // the ramp a device pixel a step
        let inner = bar.inset(one);
        let steps = ((if across { inner.w } else { inner.h }) * d).round().max(1.0) as usize;
        for k in 0..steps {
            let t = if steps > 1 { k as f32 / (steps - 1) as f32 } else { 0.0 };
            let lo = (APPROX_RAMP.0 & 0xFF) as f32;
            let hi = (APPROX_RAMP.1 & 0xFF) as f32;
            let level = (lo + (hi - lo) * t).round() as u32;
            let grey = (level << 16) | (level << 8) | level;
            let step = if across {
                R::new(inner.x + k as f32 * one, inner.y, one, inner.h)
            } else {
                R::new(inner.x, inner.y + k as f32 * one, inner.w, one)
            };
            out.rect(step, grey);
        }
        let t = spread.clamp(0.0, 1.0) as f32;
        let knob = if across {
            R::new(whole(bar.x + t * bar.w) - 5.0 * px, bar.y, 10.0 * px, bar.h)
        } else {
            R::new(bar.x, whole(bar.y + t * bar.h) - 5.0 * px, bar.w, 10.0 * px)
        };
        out.outline(knob, 0xFFFFFF, 2.0 * px, 0.0);
        out.hit(bar, Hit::Slider(id));
    }
    let percent = |v: f64| format!("{:.0} %", (v * 100.0).round());
    out.text(
        R::new(pal.x + APPROX_V_WORDS * px, vbar.y, (pal.right() - pal.x - APPROX_V_WORDS * px).max(0.0), vbar.h),
        format!("V  {}", percent(a.v_range)),
        TEXT,
        th.text,
        Align::Left,
    );
    // each character centred in its own step up from the start (a box three steps long so none is cut)
    let start = sbar.bottom() + APPROX_S_WORDS * px;
    let pitch = APPROX_S_PITCH * px;
    for (k, c) in format!("S  {}", percent(a.s_range)).chars().enumerate() {
        if c != ' ' {
            let mid = start - (k as f32 + 0.5) * pitch;
            let cell = R::new(sbar.x - APPROX_S_IN * px, mid - 1.5 * pitch, sbar.w, 3.0 * pitch);
            out.text_up(cell, c.to_string(), TEXT, th.text);
        }
    }
    // the grid
    let [gl, gt, gr, gb] = APPROX_GRID.map(|v| v * px);
    let room = R::new(pal.x + gl, pal.y + gt, (pal.w - gl - gr).max(0.0), (pal.h - gt - gb).max(0.0));
    let pt = if ui.work.app { 4.0 / 3.0 } else { 1.0 / d };
    let (cols, rows) = a.grid.odd_cells(room.w, room.h, pt);
    ui.approx_cells = (rows, cols);
    let (base, chosen) = a.view(e.colour().clamped().rgb_hex(), rows, cols);
    let tiles = crate::colours::approx_tiles(base, rows, cols, a.v_range, a.s_range);
    let ((pw, ox), (ph, oy)) = (a.grid.spacing(room.w, cols, pt, d), a.grid.spacing(room.h, rows, pt, d));
    let grid = R::new(room.x + ox, room.y + oy, pw * cols as f32, ph * rows as f32);
    let hover = match ui.hover {
        Some(Hit::ApproxCell(k)) => Some(usize::from(k)),
        _ => None,
    };
    tile_grid(out, grid, (pw, ph), cols, &tiles, a.lines, one, chosen, hover, Hit::ApproxCell);
    let under = hover.and_then(|k| tiles.get(k).copied());
    let foot = R::new(r.x, r.bottom() - COLOUR_FOOT, r.w, COLOUR_FOOT);
    rgb_readout_from(out, foot, 7.0 * px, under, th);
}

/// The Approximate Color palette's sliders' bars (measured at 150 %, px from the palette's left and
/// its grey's top: in, down, across, tall), their frame and the ramp's ends, where the V words begin,
/// how far under the S bar its words begin (the first character's foot), their pitch and how far left
/// of the bar their box stands (ours: the ink then from the bar's left as measured), the grid's room
/// (in from the left, under the top, short of the right, over the foot; the last two ours), and the
/// hovered tile's frame.
const APPROX_V_BAR: [f32; 4] = [50.0, 26.0, 165.0, 15.0];
const APPROX_S_BAR: [f32; 4] = [18.0, 58.0, 15.0, 133.0];
const APPROX_BAR_RIM: u32 = 0x979797;
const APPROX_RAMP: (u32, u32) = (0x646464, 0xDBDBDB);
const APPROX_V_WORDS: f32 = 226.0;
const APPROX_S_WORDS: f32 = 77.0;
const APPROX_S_PITCH: f32 = 9.0;
const APPROX_S_IN: f32 = 3.0;
const APPROX_GRID: [f32; 4] = [57.0, 65.0, 14.0, 27.0];
const APPROX_HOVER: u32 = 0x5E677B;

/// The Information palette (measured at 150 %, px from the palette's left and from where its grey begins
/// in the band under the tabs; the words' capitals 13 px tall, placed by their middles). The memory use,
/// "System: 50% Application:  3%" (each number right-aligned in two places), its capitals 14-26 px
/// down, "System:" from 3 px in (squeezed sideways) and "Application:" from 101, the numbers' "%" ending at 95 and 229; under
/// it a 1 px `#727272` line 35 px down from 3 px in to 3 px short of the right. Three rows 24 px apart
/// (capitals 45-57, 69-81, 93-105): on the left a 23 px picture from 1 px in, "X" and "Y:" from 25 and
/// the pointer's canvas pixel from 45 (empty off the canvas); on the right the picture from 126, "H:",
/// "V:" and "L:" from 150, their lengths empty (ours: the measuring isn't built). "Work time:" from 0 px
/// in and the hours and minutes the shown document has been open from 121, capitals 120-132. A part
/// unticked in its menu goes and those under it move up (ours: not measured).
fn information(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    let px = 1.0 / 1.5;
    out.rect(r, th.bar);
    let band = super::build::tab_band(ui);
    let pal = R::new(r.x, r.y - band, r.w, r.h + band);
    let [memory, coords, lengths, work] = ui.info_shows;
    // words' box from `x` px in (to `x` with `Align::Right`), their capitals' middle `mid` px down
    let place = |x: f32, mid: f32, align: Align| {
        let y = pal.y + (mid - INFO_RAISE - INFO_BOX / 2.0) * px;
        match align {
            Align::Right => R::new(pal.x, y, x * px, INFO_BOX * px),
            _ => R::new(pal.x + x * px, y, (pal.w - x * px).max(0.0), INFO_BOX * px),
        }
    };
    let words = |out: &mut Out, x: f32, mid: f32, s: String, align: Align| {
        out.text(place(x, mid, align), s, TEXT, th.text, align);
    };
    let mut top = 0.0;
    if memory {
        let [mid, system, system_to, app, app_to] = INFO_MEMORY;
        let b = place(system, mid, Align::Left);
        out.text_fitted(b, "System:", TEXT, th.text, Align::Left, INFO_SYSTEM_ROOM * px);
        words(out, app, mid, "Application:".into(), Align::Left);
        if let Some((s, a)) = ui.memory {
            let [gap, past] = INFO_PERCENT;
            for (to, n) in [(system_to, s), (app_to, a)] {
                // the digits set right a little short of the "%", the "%" a little past the edge
                let digits = to - super::build::text_width("%", TEXT) / px - gap;
                words(out, digits, mid, n.to_string(), Align::Right);
                words(out, to + past, mid, "%".into(), Align::Right);
            }
        }
        let [down, inset] = INFO_LINE;
        out.rect(R::new(pal.x + inset * px, pal.y + down * px, (pal.w - 2.0 * inset * px).max(0.0), px), INFO_LINE_INK);
        top += INFO_MEMORY_PART;
    }
    if coords || lengths {
        let at = e.pointer_pixel();
        let column = |out: &mut Out, [icon, label, value]: [f32; 3], lines: &[(Icon, &'static str, Option<u32>)]| {
            for (k, (pic, name, v)) in lines.iter().enumerate() {
                let mid = top + INFO_FIRST + INFO_PITCH * k as f32;
                let cell =
                    R::new(pal.x + icon * px, pal.y + (mid - INFO_ICON / 2.0) * px, INFO_ICON * px, INFO_ICON * px);
                // measured: the pictures in the icons' grey (#B2B2B2), the words in the text's
                out.icon(cell, *pic, INFO_ICON * px, th.icon);
                words(out, label, mid, (*name).to_owned(), Align::Left);
                if let Some(v) = v {
                    words(out, value, mid, v.to_string(), Align::Left);
                }
            }
        };
        if coords {
            let lines = [(Icon::InfoX, "X", at.map(|p| p.0)), (Icon::InfoY, "Y:", at.map(|p| p.1))];
            column(out, INFO_LEFT, &lines);
        }
        if lengths {
            column(out, INFO_RIGHT, &[(Icon::InfoH, "H:", None), (Icon::InfoV, "V:", None), (Icon::InfoL, "L:", None)]);
        }
        top += INFO_ROWS_PART;
    }
    if work {
        let [from, time] = INFO_WORK;
        words(out, from, top + INFO_FIRST, "Work time:".into(), Align::Left);
        words(out, time, top + INFO_FIRST, work_time(ui.work_seconds()), Align::Left);
    }
}

/// A work time in whole hours and minutes, "0 h 02 m" (measured).
pub(crate) fn work_time(seconds: f64) -> String {
    let minutes = if seconds.is_finite() { (seconds.max(0.0) / 60.0).floor() as u64 } else { 0 };
    format!("{} h {:02} m", minutes / 60, minutes % 60)
}

/// The Information palette's places (measured at 150 %, px; see [`information`]): the memory line's
/// capitals' middle, where "System:" begins and its number ends, where "Application:" begins and its
/// number ends (our "%" ends a pixel short of its box); the line under it (down, in from each side) and
/// its grey; the room the memory part takes; the rows' first capitals' middle under the top of their
/// part, their pitch and the room they take; the columns' picture, name and value; the work time's words
/// and its time; the pictures' size; our words' box and how far under its middle our capitals' middle
/// sits (measured on ours: a pixel and a half, the box's middle then on a whole pixel, so that every
/// line rounds the same way; at a half pixel the rows came out a pixel lower than the memory line).
/// "System:" begins at 2 (its S a pixel in) and the numbers end at 96 and 230 (measured by their ink).
const INFO_MEMORY: [f32; 5] = [20.5, 2.0, 96.0, 101.0, 230.0];
/// The room "System:" is squeezed sideways into (measured at 150 %, px: its ink 52 px across from the
/// S to the colon where ours, unsqueezed, took 59; its capitals as tall as the other words', which
/// aren't squeezed).
const INFO_SYSTEM_ROOM: f32 = 53.0;
/// A memory number's digits and its "%" set as two pieces (measured at 150 %, px): how much short of
/// the "%"'s box the digits end, and how far past the number's edge the "%"'s box ends. There the 3's
/// ink is 2339-2346 and the "%"'s 2349-2362; ours set as one piece put the 3 at 2340-2347 (the digits'
/// middles 0.5 to 0.7 px nearer the "%", "50%" and "3%" alike) and the "%" where it is there, but only
/// because our face draws a letter after others at a part pixel: set alone and ending at the edge the
/// "%" sat a pixel left, at 2348-2361.
const INFO_PERCENT: [f32; 2] = [1.0, 1.0];
const INFO_LINE: [f32; 2] = [35.0, 3.0];
const INFO_LINE_INK: u32 = 0x727272;
const INFO_MEMORY_PART: f32 = 37.0;
const INFO_FIRST: f32 = 14.5;
const INFO_PITCH: f32 = 24.0;
const INFO_ROWS_PART: f32 = 75.0;
const INFO_LEFT: [f32; 3] = [1.0, 25.0, 45.0];
const INFO_RIGHT: [f32; 3] = [126.0, 150.0, 170.0];
const INFO_WORK: [f32; 2] = [0.0, 121.0];
const INFO_ICON: f32 = 23.0;
const INFO_BOX: f32 = 20.0;
const INFO_RAISE: f32 = 1.5;

/// The Intermediate Color palette's corner tiles (measured at 150 %, px): in from the palette's sides,
/// under its top, over its foot; and the least they are across and down with their line.
const BLEND_CORNER: [f32; 3] = [6.0, 14.0, 24.0];
const BLEND_CORNER_LEAST: f32 = 20.0;
/// Its grid's room in the palette (measured at 150 %, px): in from the left, under the top, short of
/// the right, over the foot.
const BLEND_GRID: [f32; 4] = [21.0, 31.0, 22.0, 41.0];
/// Its tiles' and corners' lines (measured).
const BLEND_LINE: u32 = 0x606060;

/// The colour palettes' foot height (measured 24 lp; the tablet app's 59 px, as Tool Settings').
const COLOUR_FOOT: f32 = 24.0;
/// How far short of the colour set palette's right its set's field ends on the tablet (measured:
/// 139 px, 2.5 px a unit).
const TABLET_SET_FIELD_SHORT: f32 = 139.0 / 2.5;
/// How much of the set's field's right the set's name leaves out on the tablet (measured: 35 px).
const TABLET_SET_NAME_SHORT: f32 = 35.0 / 2.5;
/// The set's name's size on the tablet: smaller than the body text (measured: "Default color set"
/// 202 px of ink, its "D" 16 x 20 px, where ours at the body text's size came out 229 px, "D" 18 x 22).
const TABLET_SET_NAME_TEXT: f32 = TEXT * 202.0 / 229.0;
/// The tablet's set field's arrow (measured, px): a thin V of ink 25.9 px across between its round
/// ends' outer edges and 15 down (25 x 15 pixels over half covered), arms at 45 degrees in a 2.9 px
/// line meeting in a sharp point; its middle 22.5 px in from the field's right and 30.3 under its
/// top; `#BFBFBF`.
const TABLET_SET_ARROW: [f32; 3] = [25.9, 22.5, 30.3];
const TABLET_SET_ARROW_INK: u32 = 0xBFBFBF;
/// How much of its 24-unit grid `Icon::FieldChevronDown`'s ink spans across (2 to 22).
const FIELD_CHEVRON_ACROSS: f32 = 20.0 / 24.0;
/// The tablet app's colour tiles' rows (measured: 60 px apart, 2.5 px a unit).
const TABLET_SWATCH_PITCH: f32 = 60.0 / 2.5;

/// The chosen tile's frame round tile `b` (lines `px` wide): red on the grid's line round it, white
/// and grey inside it.
fn chosen_tile_frame(out: &mut Out, b: R, px: f32) {
    out.outline(b.inset(-px), 0xFF0000, px, 0.0);
    out.outline(b, 0xFFFFFF, px, 0.0);
    out.outline(b.inset(px), 0x7F7F7F, px, 0.0);
}

/// A grid of colour tiles, eight to a row, the chosen one framed (measured at 150 %: on the list's
/// grey, a 1 px grey line round every tile, the grid from 1 px in to 14 px short of the right
/// where the 12 px scroll track stands, shown though nothing scrolls; the column lines on whole
/// pixels as the tablet's, 67 + 0, 37, 74, 112 .. 298 px; rows 37 px apart; the chosen tile red on
/// the grey lines round it, then 1 px white and 1 px grey inside it, the colour set's and the
/// history's alike). The tablet app's on
/// whole pixels (measured, 2.5 px a unit): the list from 2111 px, its track 590-602 a pixel inside
/// its top and foot, the grid's lines a device pixel from 104 x 2112, a line at 104 + the floor of
/// k * 486 / 8 px for the k-th column and the last at 589 (the track's left less a pixel), rows
/// 60 px apart, so the tiles 59 or 60 px across and 59 down.
#[allow(clippy::too_many_arguments)]
fn swatches(
    out: &mut Out,
    ui: &mut Ui,
    body: R,
    tiles: &[u32],
    chosen: Option<usize>,
    scroll: ScrollId,
    hit: fn(u16) -> Hit,
    th: &Theme,
) {
    let tablet = ui.work.app;
    let px = if tablet { super::layout::DEVICE_LINE } else { 1.0 / 1.5 };
    let cell = if ui.mobile_shown() {
        // the phone's tiles as tall as wide (measured: 121 px either way in a 976 px palette)
        ((body.w - px) / 8.0 / px).floor() * px - px
    } else if tablet {
        TABLET_SWATCH_PITCH - px
    } else {
        ui.work.metrics().swatch
    };
    let pitch = cell + px;
    let rows = tiles.len().div_ceil(8).max(1);
    out.rect(body, th.list);
    let track = scroll_track(ui, body);
    let track = if tablet { R::new(track.x, track.y + px, track.w, (track.h - 2.0 * px).max(0.0)) } else { track };
    out.rect(track, th.scroll_track);
    // the tablet app's grid scrolls inside the list's first and last pixels
    let view = if tablet { R::new(body.x, body.y + px, body.w, (body.h - 2.0 * px).max(0.0)) } else { body };
    let content = rows as f32 * pitch + if tablet { px } else { 2.0 * px };
    let offset = scroll_list(out, ui, scroll, view, content, th);
    // on whole device pixels on the tablet
    let offset = if tablet { (offset / px).round() * px } else { offset };
    out.clip(R::new(view.x, view.y, (track.x - view.x).max(0.0), view.h));
    let (left, right) = (body.x + px, track.x - px);
    let across = ((right - left) / 8.0).max(px);
    // where each column's line stands, on whole pixels (the last closes the grid)
    let lines: [f32; 9] = std::array::from_fn(|k| match k {
        8 => right,
        _ => left + ((k as f32 * (track.x - left) / 8.0) / px + 1e-3).floor() * px,
    });
    let top = view.y + if tablet { 0.0 } else { px };
    // the grid's lines: a grey box round each row's tiles, a line between each two
    let shown = tiles.len();
    for row in 0..rows {
        let y = top + row as f32 * pitch - offset;
        let n = shown.saturating_sub(row * 8).min(8);
        if n > 0 {
            let end = lines.get(n).copied().unwrap_or(right);
            out.rect(R::new(left, y, end - left + px, pitch + px), SWATCH_LINE);
        }
    }
    let tile_at = |i: usize| {
        let c = i % 8;
        let (from, to) = (lines.get(c).copied().unwrap_or(left), lines.get(c + 1).copied().unwrap_or(right));
        R::new(from + px, top + px + (i / 8) as f32 * pitch - offset, to - from - px, cell)
    };
    for (i, c) in tiles.iter().enumerate() {
        let b = tile_at(i);
        if *c == crate::colours::CLEAR {
            // a clear tile: a checker
            out.rect(b, 0xFFFFFF);
            let q = cell / 2.0;
            out.rect(R::new(b.x + q, b.y, q, q), 0xCCCCCC);
            out.rect(R::new(b.x, b.y + q, q, q), 0xCCCCCC);
        } else {
            out.rect(b, *c);
        }
        if chosen == Some(i) {
            chosen_tile_frame(out, b, px);
        }
        out.hit(b, hit(i.min(u16::MAX as usize) as u16));
    }
    // a set's tile dragged within it: a red line where it will land, the tile at the pointer
    // (ours, as a set dragged along its list)
    let dragged = ui.tile_drag.filter(|_| scroll == ScrollId::ColourSet);
    if let Some((from, (x, y))) = dragged
        && let Some(c) = tiles.get(from)
    {
        let k = super::grid_slot(&out.hits, x, y, |h| if let Hit::Swatch(i) = h { Some(*i) } else { None });
        let off = |r: &R| if y < r.y { r.y - y } else { (y - r.bottom()).max(0.0) };
        let before = k.checked_sub(1).map(tile_at);
        let after = (k < tiles.len()).then(|| tile_at(k));
        let edge = match (before, after) {
            (Some(a), Some(b)) if off(&a) < off(&b) => Some((a.right() + px / 2.0, a)),
            (Some(a), None) => Some((a.right() + px / 2.0, a)),
            (_, Some(b)) => Some((b.x - px / 2.0, b)),
            _ => None,
        };
        if let Some((lx, t)) = edge {
            out.rect(R::new(lx - 1.0, t.y - px, 2.0, t.h + 2.0 * px), DROP_LINE);
        }
        out.unclip();
        let ghost = R::new(x - (across - px) / 2.0, y - cell / 2.0, across - px, cell);
        out.rect_a(ghost, 0x8000_0000 | (c & 0xFF_FFFF), 0.0);
        out.outline(ghost, SWATCH_LINE, px, 0.0);
        return;
    }
    out.unclip();
}

/// Where a dragged sub tool will land (measured), and a dragged row or tile (ours, the same red).
pub(super) const DROP_LINE: u32 = 0xDC5A5F;

/// The lines between colour tiles (measured `#7F7F7F`).
const SWATCH_LINE: u32 = 0x7F7F7F;

/// The colour palettes' readout (measured at 150 %): red, green and blue squares 10 px across and
/// 48 px apart, the first 3 px in, 5 px above the foot's bottom, each in a 1 px rim of the splitters'
/// colour rounded 2 px. `colour` is the tile under the
/// pointer: its numbers, three characters wide, start 15 px after their squares' left, level with
/// them; with the pointer elsewhere the squares stand alone.
fn rgb_readout(out: &mut Out, foot: R, colour: Option<u32>, th: &Theme) {
    rgb_readout_from(out, foot, 2.0, colour, th);
}

/// [`rgb_readout`] with its first square `inset` in from the foot's left.
fn rgb_readout_from(out: &mut Out, foot: R, inset: f32, colour: Option<u32>, th: &Theme) {
    let side = 10.0 / 1.5;
    let top = foot.bottom() - 5.0 / 1.5 - side;
    for (i, c) in [0xB50000u32, 0x00B500, 0x0000DC].into_iter().enumerate() {
        let x = foot.x + inset + 32.0 * i as f32;
        let px = 1.0 / 1.5;
        out.rimmed(R::new(x - px, top - px, side + 2.0 * px, side + 2.0 * px), th.splitter, c, px, 2.0 * px, 2.0 * px);
        if let Some(v) = colour {
            let n = (v >> (16 - 8 * i)) & 0xFF;
            let line = R::new(x + 10.0, top + side / 2.0 - 7.0, 22.0, 14.0);
            out.text(line, format!("{n:3}"), TEXT, th.text, Align::Left);
        }
    }
}

/// The tool slider strip's sizes in units: the desktop's (measured at 150 %) and the tablet app's
/// (measured on an Android tablet at 2.5 px a unit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SliderLook {
    /// The readout discs' radius (at most: a narrow strip narrows them).
    pub disc_r: f32,
    /// From the strip's top to the size's disc, from a disc to its track, from the size's track to
    /// the opacity's disc, and what is left under the opacity's track.
    pub top: f32,
    pub under_disc: f32,
    pub between: f32,
    pub bottom: f32,
    /// The tracks' width, and the size track's empty part's above its knob.
    pub track_w: f32,
    pub groove_w: f32,
    pub knob_r: f32,
    /// The readouts' text size, and the middles of their two lines (the number, its unit) from the
    /// disc's middle.
    pub text: f32,
    pub number_dy: f32,
    pub unit_dy: f32,
    /// The tablet's: the opacity's disc a dark checkerboard, its track round-ended over a
    /// stronger checker (the desktop's: a plain disc, a square-ended track).
    pub tablet: bool,
}

/// The desktop's strip (measured at 150 %, px): the readouts 43 across, 4 below the band under the
/// tabs (110-152 with the tab row from 67) and 30 below the size's track; each track 22 under its
/// readout and 8 wide (175-771 and 867-1463); 26 left under the opacity's, over the window's two foot
/// lines (28 to the window's foot).
pub(crate) const DESKTOP_SLIDERS: SliderLook = SliderLook {
    disc_r: 43.0 / 3.0,
    top: 8.0 / 3.0,
    under_disc: 44.0 / 3.0,
    between: 20.0,
    bottom: 26.0 / 1.5,
    track_w: 16.0 / 3.0,
    groove_w: 16.0 / 3.0,
    knob_r: 10.0,
    text: TEXT - 0.5,
    number_dy: -5.5,
    unit_dy: 6.5,
    tablet: false,
};

/// The tablet app's strip (measured, px at 2.5 a unit): the discs 75 across, the size's 5 under
/// the strip's top; each track 35 under its disc and 15 wide, the size's empty part a 10 px
/// groove; 48 from the size's track to the opacity's disc; 125 left under the opacity's track
/// (the two tracks 944 px each on a 2286 px strip); knobs 53 across; the number's digits 20 px
/// tall with their middle 18 px over the disc's, the unit's 16 px under it.
pub(crate) const TABLET_SLIDERS: SliderLook = SliderLook {
    disc_r: 15.0,
    top: 2.0,
    under_disc: 14.0,
    between: 19.2,
    bottom: 50.0,
    track_w: 6.0,
    groove_w: 4.0,
    knob_r: 10.6,
    text: 11.0,
    number_dy: -7.2,
    unit_dy: 6.4,
    tablet: true,
};

/// The strip's sizes for this app.
pub(crate) fn slider_look(ui: &Ui) -> SliderLook {
    if ui.desktop { DESKTOP_SLIDERS } else { TABLET_SLIDERS }
}

/// Whether the tool sliders' palette `w` wide holds the size's and the opacity's side by side
/// (measured on the iPad: one under the other at 58, side by side at 168; GUESS: from where the two
/// readouts stand clear of each other and the edges).
pub(crate) fn sliders_beside(w: f32) -> bool {
    w >= SLIDERS_BESIDE
}
const SLIDERS_BESIDE: f32 = 80.0;

fn tool_slider(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    let look = slider_look(ui);
    // side by side: their middles a quarter and three quarters across (measured), each as tall as the
    // palette lets it
    let beside = sliders_beside(r.w) && !ui.mobile_shown();
    let (halves, stacked) = if beside {
        let w = r.w / 2.0;
        ([R::new(r.x, r.y, w, r.h), R::new(r.x + w, r.y, w, r.h)], 1.0)
    } else {
        ([r, r], 2.0)
    };
    let [left, right] = halves;
    let middle = |b: R| b.x + b.w / 2.0;
    let disc_r = (r.w / 2.0 - 2.0).min(look.disc_r);
    // (the 125 px measured under the opacity's track take in the tablet app's line at the foot,
    // which the strip stops over)
    let bottom = look.bottom - if ui.work.app { super::layout::DEVICE_LINE } else { 0.0 };
    let between = if beside { 0.0 } else { look.between };
    let fixed = look.top + stacked * (2.0 * disc_r + look.under_disc) + between + bottom;
    let track_h = ((r.h - fixed) / stacked).max(10.0);
    let track_w = look.track_w;
    let readout = |out: &mut Out, cx: f32, y: f32, top: String, bottom: &str| {
        let line = |dy: f32| R::new(cx - disc_r, y + dy - 6.5, 2.0 * disc_r, 13.0);
        let size = if look.tablet { look.text } else { super::layout::words_text(look.text) };
        out.text(line(look.number_dy), top, size, th.readout_text, Align::Centre);
        out.text(line(look.unit_dy), bottom, size, th.readout_text, Align::Centre);
    };
    // the brush size: its readout and a slider (the top the biggest)
    let size = e.tool_size();
    let cx = middle(left);
    let y0 = r.y + look.top + disc_r;
    let label = if size < 100.0 { format!("{size:.1}") } else { format!("{size:.0}") };
    out.disc(cx, y0, disc_r, th.readout);
    readout(out, cx, y0, label, "px");
    let track = R::new(cx - track_w / 2.0, y0 + disc_r + look.under_disc, track_w, track_h);
    let t = panels::slider_position(MIN_SIZE, MAX_SIZE, true, size);
    let ky = track.bottom() - t * track.h;
    let groove = R::new(cx - look.groove_w / 2.0, track.y, look.groove_w, track.h);
    out.round(groove, th.track, look.groove_w / 2.0);
    out.round(R::new(track.x, ky, track.w, track.bottom() - ky), th.track_fill, track_w / 2.0);
    out.disc(cx, ky, look.knob_r, th.track_fill);
    out.hit(R::new(left.x, track.y, left.w, track.h), Hit::Slider(SliderId::BrushSize));
    // the opacity
    let opacity = e.settings().ink.opacity;
    let cx = middle(right);
    let y1 = if beside { y0 } else { track.bottom() + look.between + disc_r };
    if look.tablet {
        let disc = R::new(cx - disc_r, y1 - disc_r, 2.0 * disc_r, 2.0 * disc_r);
        let v = ui.images.want(images::CHECKER_DISC, disc.w, disc.h, ui.density, 0, 0.0);
        out.image(disc, images::CHECKER_DISC, v);
    } else {
        out.disc(cx, y1, disc_r, th.readout_opacity);
    }
    readout(out, cx, y1, format!("{opacity:.0}"), "%");
    let track = R::new(cx - track_w / 2.0, y1 + disc_r + look.under_disc, track_w, track_h);
    let id = if look.tablet { images::ROUND_OPACITY_TRACK } else { images::OPACITY_TRACK };
    let v = ui.images.want(id, track.w, track.h, ui.density, u64::from(e.colour().rgb_hex()), 0.0);
    out.image(track, id, v);
    let ky = track.bottom() - opacity / 100.0 * track.h;
    out.disc(cx, ky, look.knob_r, th.track_fill);
    out.hit(R::new(right.x, track.y, right.w, track.h), Hit::Slider(SliderId::Opacity));
}

/// A navigator row: its number, where its wedge stands, its slider, its buttons (icon, what it
/// does, whether it lights while the view is mirrored).
type NavRow<'a> = (String, f32, SliderId, &'a [(Icon, Action, bool)]);

fn navigator(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    let nav_row = ui.work.metrics().nav_row;
    let mouse = ui.work.size == super::layout::InterfaceSize::Mouse;
    let px = 1.0 / 1.5;
    // measured at 150 %: the controls 76 px from a line, the preview over them in a 1 px frame
    // (that line, the controls' first pixel, one at its top and one down each side), the canvas
    // fitted into it with no margin (the touch sizes)
    let (rows, preview) = r.split_bottom(if mouse { 2.0 * nav_row + 2.0 } else { 76.0 * px });
    let preview = if mouse { preview } else { R::new(preview.x, preview.y, preview.w, preview.h + px) };
    out.rect(preview, th.surround);
    let img = if mouse {
        preview.inset(3.0)
    } else {
        out.rect(R::new(preview.x, preview.y, preview.w, px), th.splitter);
        out.rect(R::new(preview.x, preview.bottom() - px, preview.w, px), th.splitter);
        R::new(preview.x + 2.0 * px, preview.y + px, (preview.w - 2.0 * px).max(1.0), (preview.h - 2.0 * px).max(1.0))
    };
    let v = ui.images.want(images::NAVIGATOR, img.w, img.h, ui.density, e.revision(), 0.0);
    out.image(img, images::NAVIGATOR, v);
    if !mouse {
        out.rect(R::new(preview.x, preview.y, px, preview.h), th.splitter);
        out.rect(R::new(preview.right() - px, preview.y, px, preview.h), th.splitter);
    }
    out.hit(img, Hit::NavPreview);
    // the part in view, framed in red
    let (cw, ch) = e.canvas_size();
    let (s, ox, oy) = images::fit(cw, ch, img.w, img.h);
    let c = ui.canvas_rect();
    let d = ui.density;
    if let Some(inv) = e.to_screen().inverse() {
        let corners = [(c.x, c.y), (c.right(), c.y), (c.right(), c.bottom()), (c.x, c.bottom())]
            .map(|(x, y)| inv.apply(Vec2::new(x * d, y * d)))
            .map(|p| (img.x + ox + p.x * s, img.y + oy + p.y * s));
        out.clip(img);
        // measured: a one-pixel red line
        let width = if mouse { 1.5 } else { px };
        for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
            out.line(a.0, a.1, b.0, b.1, 0xFF0000, width);
        }
        out.unclip();
    }
    // zoom and angle: a number, a wedge, buttons (measured at 150 %: the rows' middles 17.5 and
    // 53.5 px under the controls' top)
    let row = |i: f32| {
        if mouse {
            R::new(rows.x, rows.y + 2.0 + i * nav_row, rows.w, nav_row - 1.0)
        } else {
            R::new(rows.x, rows.y + (17.5 + 36.0 * i) * px - 12.0, rows.w, 24.0)
        }
    };
    let flipped = e.flipped();
    let lines: [NavRow<'_>; 2] = [
        (
            format!("{:.1}", e.zoom() * 100.0),
            super::build::zoom_position(e.zoom()),
            SliderId::Zoom,
            &[
                (Icon::ZoomOut, Action::Cmd(Command::ZoomOut), false),
                (Icon::ZoomIn, Action::Cmd(Command::ZoomIn), false),
                (Icon::ActualSize, Action::Cmd(Command::ActualSize), false),
                (Icon::FitNavigator, Action::FitNavigator, false),
                (Icon::Fit, Action::Cmd(Command::Fit), false),
            ],
        ),
        (
            format!("{:.1}", e.rotation_degrees()),
            (e.rotation_degrees() + 180.0) / 360.0,
            SliderId::Angle,
            &[
                (Icon::RotateLeft, Action::Cmd(Command::RotateLeft), false),
                (Icon::RotateRight, Action::Cmd(Command::RotateRight), false),
                (Icon::ResetRotation, Action::Cmd(Command::ResetRotation), false),
                (Icon::FlipHorizontal, Action::Cmd(Command::FlipHorizontal), true),
                (Icon::FlipVertical, Action::FlipVertical, false),
            ],
        ),
    ];
    for (i, (value, t, slider, buttons)) in lines.into_iter().enumerate() {
        let r = row(i as f32);
        if mouse {
            // the mouse sizes (measured at 150 %): the wedge first (135 px), the value with no
            // box, the buttons 30 px apart from the right with a line before the last two
            let wedge = R::new(r.x + 4.0, r.y + (r.h - 14.7) / 2.0, 90.0, 14.7);
            out.rect(wedge, th.button_rim);
            out.rect(wedge.inset(1.0 / 1.5), th.track);
            let kx = wedge.x + wedge.w * t.clamp(0.0, 1.0);
            out.rect(R::new(kx - 2.0, wedge.y - 1.0, 4.0, wedge.h + 2.0), th.field);
            out.hit(wedge, Hit::Slider(slider));
            let right = r.right();
            out.text(
                R::new(wedge.right() + 4.0, r.y, right - 102.0 - wedge.right() - 4.0, r.h),
                value,
                TEXT,
                th.text,
                Align::Right,
            );
            let lefts = [99.3, 78.7, 58.7, 36.7, 15.3];
            for ((icon, action, lights), from_right) in buttons.iter().zip(lefts) {
                let b = R::new(right - from_right, r.y, 15.3, r.h);
                let hit = Hit::Act(*action);
                if *lights && flipped {
                    out.rect(b, th.chosen);
                } else if ui.hover == Some(hit) {
                    out.rect(b, th.hover);
                }
                out.icon(b, *icon, 14.0, th.icon);
                out.hit(b, hit);
            }
            out.vline(right - 40.0, r.y + 3.0, r.bottom() - 3.0, th.separator);
            continue;
        }
        // measured at 150 %: one box 136 x 21 px with a light rim, the value inside at its left, a
        // dark shape (the zoom a ramp rising to the right, the angle a hump) and a handle standing
        // past the box's edges
        let wedge = R::new(r.x + 4.0, r.y + (r.h - 14.0) / 2.0, 90.7, 14.0);
        out.rect(wedge, th.bar);
        let cols = 60;
        for k in 0..cols {
            let u = (k as f32 + 0.5) / cols as f32;
            let fill = if i == 0 {
                0.15 + 0.7 * u
            } else {
                (0.8 * (std::f32::consts::PI * ((u - 0.18) / 0.82).clamp(0.0, 1.0)).sin()).max(0.06)
            };
            let h = (wedge.h - 2.0) * fill;
            let x = wedge.x + wedge.w * k as f32 / cols as f32;
            out.rect(R::new(x, wedge.bottom() - 1.0 - h, wedge.w / cols as f32 + 0.05, h), th.track);
        }
        out.outline(wedge, NAV_RIM, 1.0 / 1.5, 0.0);
        let size = super::layout::words_text(TEXT - 1.0);
        out.text(R::new(wedge.x + 3.0, wedge.y, wedge.w - 4.0, wedge.h), value, size, th.text, Align::Left);
        let kx = wedge.x + wedge.w * t.clamp(0.0, 1.0);
        let knob = R::new(kx - 2.0, wedge.y - 1.5, 4.0, wedge.h + 3.0);
        out.rect(knob, shade(th, NAV_KNOB, th.knob[1]));
        out.outline(knob, shade(th, NAV_KNOB_RIM, th.knob[0]), 1.0 / 1.5, 0.0);
        out.hit(wedge, Hit::Slider(slider));
        // measured: the buttons' middles 194.5, 152.5, 110.5, 64.5 and 22.5 px from the palette's
        // right, their icons 24 px across, a line 87 px from the right between the third and fourth
        for ((icon, action, lights), from_right) in buttons.iter().zip(NAV_BUTTONS) {
            let b = R::new(r.right() - from_right * px - 14.0, r.y, 28.0, r.h);
            let hit = Hit::Act(*action);
            if *lights && flipped {
                out.rect(b, th.chosen);
            } else if ui.hover == Some(hit) {
                out.rect(b, th.hover);
            }
            out.icon(b, *icon, 13.5, th.icon);
            out.hit(b, hit);
        }
        let mid = r.y + r.h / 2.0;
        out.rect(R::new(r.right() - 87.0 * px, mid - 15.5 * px, px, 31.0 * px), th.separator);
    }
}

/// The navigator's buttons' middles, screen pixels at 150 % from the palette's right (measured).
const NAV_BUTTONS: [f32; 5] = [194.5, 152.5, 110.5, 64.5, 22.5];

/// The Sub View palette (measured): the picture in its dark view with scroll bars round it, and
/// three rows of controls under it: the zoom slider with Zoom Out, Zoom In and Fit to Navigator;
/// the turn slider with Rotate Left, Rotate Right, Reset rotation, Flip Horizontal and Flip
/// Vertical; the eyedropper switch at the left, the pictures before and after, the image list,
/// Import, Open image on canvas and Clear at the right. Without a picture all but the eyedropper
/// and Import are greyed.
fn sub_view(out: &mut Out, ui: &mut Ui, r: R, th: &Theme) {
    out.rect(r, th.bar);
    let row_h = ui.work.metrics().nav_row;
    let (controls, view_r) = r.split_bottom(3.0 * row_h + 2.0);
    let has = ui.sub_view.picture().is_some();
    let d = ui.density;
    // the view, less its scroll bars while a picture shows (measured: 12 px at the right, 17 px
    // under it at 150 %)
    let (bar_w, bar_h) = if has { (8.0, 34.0 / 3.0) } else { (0.0, 0.0) };
    let view = R::new(view_r.x + 2.0, view_r.y, (view_r.w - 2.0 - bar_w).max(1.0), (view_r.h - 1.0 - bar_h).max(1.0));
    out.rect(R::new(view.x, view.y, view.w + bar_w, view.h + bar_h), th.surround);
    ui.sub_view.set_view(view.w * d, view.h * d, d);
    if has {
        let v = ui.images.want(images::SUB_VIEW, view.w, view.h, d, ui.sub_view.version, 0.0);
        if !ui.images.has(images::SUB_VIEW, v)
            && let Some((w, h)) = ui.images.wanted_size(images::SUB_VIEW)
        {
            let px = ui.sub_view.render(w, h);
            ui.images.provide(images::SUB_VIEW, v, px);
        }
        out.clip(view);
        out.image(view, images::SUB_VIEW, v);
        out.unclip();
        // the scroll bars: the part in view of the picture's turned box and the view together
        if let Some(p) = ui.sub_view.picture() {
            let sv = &ui.sub_view;
            let (pw, ph) = (p.width as f32 * sv.zoom / d, p.height as f32 * sv.zoom / d);
            let (cx, cy) = (view.w / 2.0 + sv.pan.0 / d, view.h / 2.0 + sv.pan.1 / d);
            let span = |lo: f32, hi: f32, len: f32| {
                let (a, b) = (lo.min(0.0), hi.max(len));
                let total = (b - a).max(1.0);
                ((0.0 - a) / total, len / total)
            };
            let (hx, hw) = span(cx - pw / 2.0, cx + pw / 2.0, view.w);
            let (vy, vh) = span(cy - ph / 2.0, cy + ph / 2.0, view.h);
            let hbar = R::new(view.x, view.bottom(), view.w, bar_h);
            out.rect(hbar, th.scroll_track);
            out.round(
                R::new(hbar.x + hbar.w * hx, hbar.y + 1.0, (hbar.w * hw).max(8.0), hbar.h - 2.0),
                th.scroll_thumb,
                2.0,
            );
            let vbar = R::new(view.right(), view.y, bar_w, view.h);
            out.rect(vbar, th.scroll_track);
            out.round(
                R::new(vbar.x + 1.0, vbar.y + vbar.h * vy, vbar.w - 2.0, (vbar.h * vh).max(8.0)),
                th.scroll_thumb,
                2.0,
            );
        }
    }
    out.hit(view, Hit::SubViewArea);
    out.hline(r.x, r.right(), controls.y - 0.5, th.splitter);
    // the rows: buttons from the right, 28 units apart, a line before the last group (measured)
    let row = |i: f32| R::new(controls.x, controls.y + 1.0 + i * row_h, controls.w, row_h - 1.0);
    let sv = &ui.sub_view;
    let rows: [(&[SubButton], Option<usize>); 3] = [
        (
            &[
                (Icon::ZoomOut, Action::SubZoomOut, has, false),
                (Icon::ZoomIn, Action::SubZoomIn, has, false),
                (Icon::FitNavigator, Action::SubFit, has, sv.fit),
            ],
            Some(2),
        ),
        (
            &[
                (Icon::RotateLeft, Action::SubRotateLeft, has, false),
                (Icon::RotateRight, Action::SubRotateRight, has, false),
                (Icon::ResetRotation, Action::SubResetRotation, has, false),
                (Icon::FlipHorizontal, Action::SubFlipHorizontal, has, sv.flip_h),
                (Icon::FlipVertical, Action::SubFlipVertical, has, sv.flip_v),
            ],
            Some(3),
        ),
        (
            &[
                (Icon::ChevronLeft, Action::SubPrevious, has && sv.current > 0, false),
                (Icon::ChevronRight, Action::SubNext, has && sv.current + 1 < sv.pictures.len(), false),
                (Icon::ImageList, Action::SubList, has, sv.list_open),
                (Icon::Open, Action::SubImport, true, false),
                (Icon::PenEdit, Action::SubOpen, has, false),
                (Icon::Delete, Action::SubClear, has, false),
            ],
            None,
        ),
    ];
    let mut hits = Vec::new();
    for (i, (buttons, line_before)) in rows.iter().enumerate() {
        let rr = row(i as f32);
        let n = buttons.len();
        let gap = if line_before.is_some() { 8.0 / 3.0 } else { 0.0 };
        let mut x = rr.right() - 15.3 - 14.0 - (n as f32 - 1.0) * 28.0 - gap;
        for (k, (icon, action, on, lit)) in buttons.iter().enumerate() {
            if Some(k) == *line_before {
                out.vline(x - 0.6, rr.y + 4.0, rr.bottom() - 4.0, th.separator);
                x += gap;
            }
            let b = R::new(x, rr.y, 28.0, rr.h);
            if *lit {
                out.rect(b.inset(1.0), th.chosen);
            } else if *on && ui.hover == Some(Hit::Act(*action)) {
                out.rect(b.inset(1.0), th.hover);
            }
            out.icon(b, *icon, 16.0, if *on { th.icon } else { th.icon_disabled });
            if *on {
                hits.push((b, Hit::Act(*action)));
            }
            x += 28.0;
        }
    }
    // the sliders (measured: the zoom's box 158 px with its number after it, the turn's 136 px
    // with its number inside), their shapes as the navigator's
    let zr = row(0.0);
    let zoom_box = R::new(zr.x + 4.0, zr.y + (zr.h - 14.0) / 2.0, 105.3, 14.0);
    nav_box(out, zoom_box, true, has.then_some(sv.zoom_position()), th);
    if has {
        out.text(R::new(zoom_box.right() + 2.0, zr.y, 26.0, zr.h), sv.zoom_text(), TEXT, th.text, Align::Right);
        hits.push((zoom_box, Hit::Slider(SliderId::SubZoom)));
    }
    let ar = row(1.0);
    let angle_box = R::new(ar.x + 4.0, ar.y + (ar.h - 14.0) / 2.0, 90.7, 14.0);
    nav_box(out, angle_box, false, has.then_some((sv.angle + 180.0) / 360.0), th);
    if has {
        let value = format!("{:.1}", sv.angle);
        let size = super::layout::words_text(TEXT - 1.0);
        out.text(R::new(angle_box.x + 3.0, angle_box.y, 40.0, angle_box.h), value, size, th.text, Align::Left);
        hits.push((angle_box, Hit::Slider(SliderId::SubAngle)));
    }
    // the eyedropper switch at the left of the last row; the image list hangs from this row
    let br = row(2.0);
    ui.sub_list_at = Some(br);
    let eye = R::new(br.x + 2.0, br.y, 28.0, br.h);
    if sv.eyedropper {
        out.rect(eye.inset(1.0), th.chosen);
    }
    out.icon(eye, Icon::ToolEyedropper, 16.0, th.icon);
    hits.push((eye, Hit::Act(Action::SubEyedropper)));
    for (b, h) in hits {
        out.hit(b, h);
    }
}

/// A Sub View button: its icon, what it does, whether it works now, whether it is lit.
type SubButton = (Icon, Action, bool, bool);

/// The image list's pop-up under the Sub View (measured: 694 × 226 px at 150 %): each picture's
/// middle square numbered in a dark tab, the shown one framed; its foot's checkbox switch and
/// Select all (greyed), Import, Clear.
pub(super) fn sub_view_list(out: &mut Out, ui: &mut Ui, anchor: R, th: &Theme) {
    let w = 694.0 / 1.5;
    let h = 226.0 / 1.5;
    let x = (anchor.right() - w).max(ui.area.x);
    let pop = R::new(x, anchor.bottom(), w, h);
    out.rect_a(R::new(pop.x + 3.0, pop.y + 3.0, pop.w, pop.h), 0x5000_0000, 2.0);
    out.rect(pop, th.list);
    out.hit(pop, Hit::Block);
    let foot_h = 28.0;
    let (foot, body) = pop.split_bottom(foot_h);
    out.rect(foot, th.bar);
    let side = 100.0;
    let d = ui.density;
    for (i, p) in ui.sub_view.pictures.clone().iter().enumerate() {
        let cell = R::new(body.x + 6.0 + i as f32 * (side + 6.0), body.y + 6.0, side, side);
        if cell.right() > body.right() {
            break;
        }
        if i == ui.sub_view.current {
            out.rect(cell.inset(-3.0), shade(th, 0x5A6480, th.chosen_row));
        }
        let id = images::SUB_VIEW_THUMB + i as u64;
        let v = ui.images.want(id, side, side, d, p.key.len() as u64 ^ crate::subview::key_number(&p.key), 0.0);
        if !ui.images.has(id, v)
            && let Some((tw, _)) = ui.images.wanted_size(id)
        {
            ui.images.provide(id, v, crate::subview::SubView::thumbnail(p, tw));
        }
        out.image(cell, id, v);
        out.hit(cell, Hit::SubThumb(i.min(255) as u8));
        if ui.sub_view.checking {
            // measured at 150 %: a 30 px box at the picture's top-left, `#585858` in a `#7B7B7B`
            // rim, its tick `#DADADA`
            let b = R::new(cell.x, cell.y, 20.0, 20.0);
            out.rect(b, shade(th, 0x585858, th.pref_box));
            out.outline(b, shade(th, 0x7B7B7B, th.pref_box_rim), 1.0 / 1.5, 0.0);
            if ui.sub_view.checked.get(i).copied().unwrap_or(false) {
                out.icon(b, Icon::Check, 14.0, shade(th, 0xDADADA, th.text));
            }
            out.hit(b, Hit::SubCheck(i.min(255) as u8));
        } else {
            let tab = R::new(cell.x, cell.y, 20.0, 15.0);
            out.rect_a(tab, with_alpha(0x000000, 0.55), 0.0);
            out.text(tab, format!("{:02}", i + 1), TEXT, 0xDADADA, Align::Centre);
        }
    }
    // the foot (measured): the checkboxes' switch (lit `#7A87A1` while on), Select all (with the
    // checkboxes), Import (without them), Clear
    let checking = ui.sub_view.checking;
    let icons = [
        (Icon::SelectCheck, Some(Action::SubChecking)),
        (Icon::Check, checking.then_some(Action::SubCheckAll)),
        (Icon::Open, (!checking).then_some(Action::SubImport)),
        (Icon::Delete, Some(Action::SubClear)),
    ];
    for (k, (icon, action)) in icons.into_iter().enumerate() {
        let b = R::new(foot.x + 4.0 + k as f32 * 26.0, foot.y, 24.0, foot.h);
        if k == 0 && checking {
            out.rect(R::new(b.x - 1.0, b.y, 25.3, b.h), shade(th, 0x7A87A1, th.chosen));
        }
        out.icon(b, icon, SMALL_ICON, if action.is_some() { th.icon } else { th.icon_disabled });
        if let Some(a) = action {
            out.hit(b, Hit::Act(a));
        }
    }
}

/// A navigator-style slider box: the dark shape (a ramp, or a hump), the rim, and the handle at
/// `t` (none: no picture, no handle).
fn nav_box(out: &mut Out, b: R, ramp: bool, t: Option<f32>, th: &Theme) {
    out.rect(b, th.bar);
    let cols = 60;
    for k in 0..cols {
        let u = (k as f32 + 0.5) / cols as f32;
        let fill = if ramp {
            0.15 + 0.7 * u
        } else {
            (0.8 * (std::f32::consts::PI * ((u - 0.18) / 0.82).clamp(0.0, 1.0)).sin()).max(0.06)
        };
        let h = (b.h - 2.0) * fill;
        let x = b.x + b.w * k as f32 / cols as f32;
        out.rect(R::new(x, b.bottom() - 1.0 - h, b.w / cols as f32 + 0.05, h), th.track);
    }
    out.outline(b, NAV_RIM, 1.0 / 1.5, 0.0);
    if let Some(t) = t {
        let kx = b.x + b.w * t.clamp(0.0, 1.0);
        let knob = R::new(kx - 2.0, b.y - 1.5, 4.0, b.h + 3.0);
        out.rect(knob, shade(th, NAV_KNOB, th.knob[1]));
        out.outline(knob, shade(th, NAV_KNOB_RIM, th.knob[0]), 1.0 / 1.5, 0.0);
    }
}

/// The navigator's sliders (measured in the dark interface): the box's rim, the handle and its rim.
/// The shape is the theme's track. GUESS: the light interface's shape, handle and rim are the ones
/// measured on the zoom and angle boxes under the canvas.
const NAV_RIM: u32 = 0x848484;
const NAV_KNOB: u32 = 0x676767;
const NAV_KNOB_RIM: u32 = 0x454545;

/// The rim of the layer palette's layer colour button (measured).
const LAYER_CHIP_RIM: u32 = 0x8A8A8A;

/// Whether Convert to lines and tones is open with its preview off (its result not made yet).
fn lines_tones_open(ui: &Ui) -> bool {
    matches!(&ui.dialog, Some(super::dialog::Dialog::LinesTones(d)) if !d.preview)
}

/// Measured: the Layer palette greyed while Convert to lines and tones is open, its presses taken.
fn greyed_for_lines(out: &mut Out, ui: &Ui, r: R, th: &Theme) {
    if lines_tones_open(ui) {
        out.rect_a(r, 0x9000_0000 | (th.bar & 0x00FF_FFFF), 0.0);
        out.hit(r, Hit::Block);
    }
}

fn layer_palette(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    let p = layers::layer_panel(e);
    let (list_top, list_foot) = if ui.work.app && ui.work.size != super::layout::InterfaceSize::Mouse {
        tablet_layer_head(out, ui, e, &p, r, th)
    } else {
        layer_head(out, ui, &p, r, th)
    };
    // measured at 150 %: the list straight under the rows above (no line), its first row 1 px down,
    // rows 49 px with a 2 px line under each, the 12 px scroll track always shown
    let cols = RowCols::of(ui, e.document().size());
    let l = super::layout::DEVICE_LINE;
    // the tablet app's (measured, 2.5 px a unit): a second device pixel of the splitter's colour down
    // the palette's left, the list after it; the list's track a device pixel in from its top, right
    // and foot
    let view = if cols.tablet {
        out.rect(R::new(r.x, r.y, l, r.h), th.splitter);
        R::new(r.x + l, list_top, r.w - l, (list_foot - list_top).max(0.0))
    } else {
        R::new(r.x, list_top, r.w, (list_foot - list_top).max(0.0))
    };
    out.rect(view, th.list);
    // split where the layer list's own button is: the tablet's and the mouse size's actions rows
    let button = cols.tablet || ui.work.size == super::layout::InterfaceSize::Mouse;
    match if button { ui.layer_split } else { None } {
        None => layer_list(out, ui, e, &p, view, ScrollId::Layers, true, th),
        Some(lower) => {
            // the list split (its list button on; measured on the tablet, 2.5 px a unit): a 10 px
            // #4E4E4E bar with a pixel of #313131 at either end and five 3 px #BFBFBF dots 10 px apart
            // in the list's middle, 4 px down it; under it the lower pane (its own pixel of gap, then
            // the rows) keeps its height, the upper pane takes the rest; closed, the bar at the foot
            // over a #313131 pixel
            let lower = on_device_pixels(lower.clamp(LAYER_SPLIT_BAR, view.h.max(LAYER_SPLIT_BAR)));
            let bar_y = view.bottom() - lower;
            let upper = R::new(view.x, view.y, view.w, (bar_y - view.y).max(0.0));
            if upper.h > 0.0 {
                layer_list(out, ui, e, &p, upper, ScrollId::Layers, true, th);
            }
            let pane = R::new(view.x, bar_y + LAYER_SPLIT_BAR, view.w, (lower - LAYER_SPLIT_BAR).max(0.0));
            if pane.h > l / 2.0 {
                layer_list(out, ui, e, &p, pane, ScrollId::LayersLower, false, th);
            }
            let bar = R::new(view.x, bar_y, view.w, LAYER_SPLIT_BAR);
            out.rect(bar, th.splitter);
            let closed = pane.h <= l / 2.0;
            out.rect(R::new(bar.x + l, bar.y, bar.w - 2.0 * l, bar.h - if closed { l } else { 0.0 }), th.bar);
            let first = ((bar.x + bar.w / 2.0) / l + 1e-3).floor() * l - 21.0 * l;
            for k in 0..5 {
                out.rect(
                    R::new(first + 10.0 * l * k as f32, bar.y + 4.0 * l, 3.0 * l, 3.0 * l),
                    shade(th, LAYER_SPLIT_DOT, th.icon_dim),
                );
            }
            // a finger's room to grab it (ours)
            out.hit(R::new(bar.x, bar.y - 2.0, bar.w, bar.h + 4.0), Hit::LayerSplitBar);
        }
    }
}

/// The split layer list's bar (measured: 10 px tall, its dots `#BFBFBF`).
pub(crate) const LAYER_SPLIT_BAR: f32 = 10.0 / 2.5;
const LAYER_SPLIT_DOT: u32 = 0xBFBFBF;

/// One pane of the layer list in `view`, scrolled by `scroll`: its rows and the paper's, with
/// the marks of a row dragged along it (`marks`). The Search Layer palette's (`ScrollId::LayerSearch`) are
/// the layers found alone: no paper, no folder to open, no order to change.
#[allow(clippy::too_many_arguments)]
pub(super) fn layer_list(
    out: &mut Out,
    ui: &mut Ui,
    e: &Editor,
    p: &layers::LayerPanel,
    view: R,
    scroll: ScrollId,
    marks: bool,
    th: &Theme,
) {
    let doc = e.document();
    // measured: while Convert to lines and tones is open, the result's empty row over the
    // source layer, the source unlit
    let pending = lines_tones_open(ui);
    let cols = RowCols::of(ui, doc.size());
    let l = super::layout::DEVICE_LINE;
    let track_view =
        if cols.tablet { R::new(view.x, view.y + l, view.w - l, (view.h - 2.0 * l).max(0.0)) } else { view };
    let track = scroll_track(ui, track_view);
    out.rect(track, th.scroll_track);
    // the tablet app's rows follow the canvas's shape (measured)
    let shape = cols.tablet.then(|| tablet_thumb(doc.size(), cols.thumb_box));
    let row_h =
        if cols.tablet { tablet_row_pitch(doc.size(), cols) } else { ui.work.metrics().layer_row + cols.taller() };
    // the rows and the paper's (none without paper: measured)
    let found = scroll == ScrollId::LayerSearch;
    let paper = doc.paper.present && !found;
    let n = p.rows.len() + usize::from(paper) + usize::from(pending);
    out.clip(view);
    let offset = scroll_list(out, ui, scroll, track_view, n as f32 * row_h + cols.line, th);
    let w = track.x - view.x;
    let rows_at = RowsAt::new(view.x, view.y + cols.top - offset, w, row_h, cols);
    let mut k = 0;
    for row in &p.rows {
        if pending && row.selected {
            pending_row(out, rows_at.row(k), row.depth as f32 * 12.0, cols, shape, th);
            k += 1;
        }
        let lit = row.selected && !pending;
        let rr = rows_at.row(k);
        k += 1;
        if rr.bottom() < view.y || rr.y > view.bottom() {
            continue;
        }
        let indent = row.depth as f32 * 12.0;
        let body = R::new(rr.x + cols.body(), rr.y, rr.w - cols.body(), rr.h);
        // the row's own press first: its thumbnails, link mark and arrow come over it
        let hit = if found { Hit::FoundRow(row.id) } else { Hit::LayerRow(row.id) };
        out.hit(R::new(body.x, rr.y, body.w, rr.h), hit);
        if lit {
            out.rect(body, th.chosen_row);
        }
        layer_row_lines(out, rr, cols, th);
        if !ui.desktop && !found {
            layer_handle(out, rr, th);
        }
        let eye = R::new(rr.x, rr.y, cols.eye, rr.h);
        let target = R::new(rr.x + cols.eye + cols.line, rr.y, cols.target, rr.h);
        // a palette colour fills the eye's and the editing mark's columns, their marks dark on it
        // (the official help's pictures)
        let mk = match row.palette {
            Some(c) => {
                out.rect(eye, c);
                out.rect(target, c);
                Theme { icon: PALETTE_MARK, icon_disabled: PALETTE_MARK, tick_box: PALETTE_MARK, ..*th }
            }
            None => *th,
        };
        if row.visible {
            // a cel the timeline doesn't show at the frame shown: its eye dimmed (measured)
            let hidden_cel = doc.layer(row.id).is_some_and(|l| l.cel_hidden);
            out.icon(eye, Icon::Eye, cols.eye_icon, if hidden_cel { mk.icon_disabled } else { mk.icon });
        }
        out.hit(eye, Hit::LayerEye(row.id));
        let with = !row.selected && e.is_selected(row.id);
        let reference = doc.layer(row.id).is_some_and(|l| l.reference);
        if lit {
            let icon = if e.on_mask() { Icon::Mask } else { Icon::PenEdit };
            if reference {
                // measured: the pen over a lighthouse
                out.icon(target, Icon::Reference, 17.0, mk.icon_disabled);
            }
            out.icon(target, icon, 15.0, mk.icon);
        } else if reference {
            out.icon(target, Icon::Reference, 15.0, mk.icon);
            out.hit(target, Hit::LayerTick(row.id));
        } else {
            // measured: the other layers selected with it show a tick, the rest an empty box; a
            // press there selects the layer with the others, or takes it out
            if with {
                out.icon(target, Icon::Check, 13.0, shade(th, LAYER_TICK, th.icon));
            } else {
                let b = R::new(
                    target.x + (target.w - TICK_BOX) / 2.0,
                    target.y + (target.h - TICK_BOX) / 2.0,
                    TICK_BOX,
                    TICK_BOX,
                );
                tick_box(out, b, mk.tick_box);
            }
            out.hit(target, Hit::LayerTick(row.id));
        }
        if with {
            out.rect(body, th.selected_row);
        }
        // (the desktop's chosen layer in the other rows' colour: measured in both themes)
        let text_colour = if lit && !ui.desktop { th.text_chosen } else { th.text };
        let mut x = body.x + 4.0 + indent;
        if row.folder {
            if !found {
                let arrow = R::new(x, rr.y, 14.0, rr.h);
                out.icon(arrow, if row.open { Icon::ChevronDown } else { Icon::ChevronRight }, 11.0, th.icon);
                out.hit(arrow, Hit::LayerFolder(row.id));
                x += 14.0;
            }
            let frame = doc.layer(row.id).filter(|l| l.frame.is_some());
            match frame.and_then(|l| l.mask.as_ref()) {
                // a frame folder (measured): its mark on white, the link and the frames' mask
                Some(m) => {
                    let tile = layer_thumb(x, rr, shape, cols);
                    out.rect(tile, 0xFFFFFF);
                    out.icon(tile, Icon::FramePanels, 18.0, 0x404040);
                    let mt = R::new(tile.right() + 8.0, tile.y, tile.w, tile.h);
                    let id = images::MASK_THUMBNAIL + row.id;
                    let v = ui.images.want(id, mt.w, mt.h, ui.density, e.revision(), 0.0);
                    out.rect(mt, th.divider);
                    out.image(mt, id, v);
                    if m.linked {
                        out.icon(
                            R::new(tile.right(), tile.y, 8.0, tile.h),
                            Icon::Check,
                            8.0,
                            shade(th, LAYER_TICK, th.icon),
                        );
                    }
                    out.hit(mt, Hit::LayerThumb(row.id, true));
                    x += mt.right() - tile.right();
                }
                None => out.icon(layer_thumb(x, rr, shape, cols), Icon::Folder, 20.0, th.icon),
            }
        } else {
            let thumb = layer_thumb(x, rr, shape, cols);
            // the tablet's thumbnail is wider and further in than the desktop's: the marks after it
            // move on with it
            let grow = thumb.right() - layer_thumb(x, rr, None, DESKTOP_COLS).right();
            let layer = doc.layer(row.id);
            let masked = layer.and_then(|l| l.mask.as_ref());
            if let Some(m) = masked {
                // the mask's own thumbnail after the layer's, a link mark between (the manual: white
                // shows, black hides; a mask turned off crossed out in red); a press on either
                // works on it
                let mt = R::new(thumb.right() + 8.0, thumb.y, thumb.w, thumb.h);
                let id = images::MASK_THUMBNAIL + row.id;
                let v = ui.images.want(id, mt.w, mt.h, ui.density, e.revision(), 0.0);
                out.rect(mt, th.divider);
                out.image(mt, id, v);
                if lit && e.on_mask() {
                    out.outline(
                        R::new(mt.x - 1.0, mt.y - 1.0, mt.w + 2.0, mt.h + 2.0),
                        shade(th, 0xFFFFFF, 0x1E1E1E),
                        1.0,
                        0.0,
                    );
                }
                // the link: a tick, or a gap when unlinked; a press there turns it (measured)
                let link = R::new(thumb.right(), thumb.y, 8.0, thumb.h);
                if m.linked {
                    out.icon(link, Icon::Check, 8.0, shade(th, LAYER_TICK, th.icon));
                }
                if !m.enabled {
                    out.line(mt.x, mt.y, mt.right(), mt.bottom(), 0xE03030, 1.5);
                    out.line(mt.right(), mt.y, mt.x, mt.bottom(), 0xE03030, 1.5);
                }
                out.hit(thumb, Hit::LayerThumb(row.id, false));
                out.hit(mt, Hit::LayerThumb(row.id, true));
                out.hit(link, Hit::LayerLink(row.id));
                x += mt.right() - thumb.right();
            }
            let correction =
                doc.layer(row.id).is_some_and(|l| l.kind == craftstudiopaint_engine::document::LayerKind::Correction);
            if correction {
                // a correction layer shows its mark on white (measured), not a picture
                out.rect(thumb, 0xFFFFFF);
                out.icon(thumb, Icon::Correction, thumb.h.min(thumb.w) - 2.0, 0x404040);
            } else if cols.thumbs == ThumbSize::None {
                // measured: Thumbnail size None, a white box in a 1 px dark rim with the layer's kind
                // drawn in it, framed when chosen as a picture is
                let px = 1.0 / 1.5;
                out.rect(thumb, LAYER_THUMB_RIM);
                out.rect(thumb.inset(px), 0xFFFFFF);
                no_thumb_sheet(out, thumb.inset(3.0 * px));
                if lit && !e.on_mask() {
                    thumb_frame(out, thumb, cols, th);
                }
            } else {
                // measured: the picture in a 2 px dark rim, the chosen layer's framed light grey
                // 2 px outside it (the tablet's: a 3 px rim, the frame 3 px wide 2 px outside it)
                let pic = thumb.inset(cols.rim);
                let id = images::THUMBNAIL + row.id;
                // the tablet app's picture fills its box over 10 px squares (measured, 4 units); the
                // desktop's is fitted in bands over 6 px squares (measured at 150 %, 4 units)
                let cell = if cols.tablet { TABLET_THUMB_CELL * ui.density } else { -DESKTOP_THUMB_CELL * ui.density };
                // the menu's Thumbnail display settings (read)
                let view = ui.layer_view;
                let flags = if view.area_only { images::THUMB_AREA } else { 0 }
                    | if view.transparent { 0 } else { images::THUMB_FLAT };
                let v = ui.images.want_thumb(id, pic.w, pic.h, ui.density, e.revision(), cell, flags);
                out.rect(thumb, thumb_rim(cols, th));
                out.image(pic, id, v);
                if lit && !e.on_mask() {
                    thumb_frame(out, thumb, cols, th);
                }
            }
            // measured: a vector, text, balloon, focus or speed lines or image layer's mark beside
            // its thumbnail; a selection layer's ours (the reference's not found)
            let mark = layer.and_then(|l| {
                use craftstudiopaint_engine::comic::StreamKind;
                use craftstudiopaint_engine::document::LayerKind;
                match l.kind {
                    LayerKind::Raster if l.selection => Some(Icon::ToSelectionLayer),
                    LayerKind::Vector => Some(Icon::NewVector),
                    LayerKind::Text => Some(Icon::ToolText),
                    LayerKind::Balloon => Some(Icon::ToolBalloon),
                    LayerKind::Streams if l.streams.as_ref().is_some_and(|s| s.kind == StreamKind::Speed) => {
                        Some(Icon::SpeedLines)
                    }
                    LayerKind::Streams => Some(Icon::FocusLines),
                    LayerKind::Image => Some(Icon::ImageMaterial),
                    _ => None,
                }
            });
            if let Some(mark) = mark {
                // the Quick Mask's in its own magenta (measured on the phone: #BC32A3)
                let quick = e.quick_mask_layer() == Some(row.id);
                let ink = if quick { QUICK_MASK_MARK } else { th.icon };
                out.icon(R::new(x + grow + 27.3, rr.y + 4.0, 14.0, 14.0), mark, 12.0, ink);
                x += 16.0;
            }
            // measured: the layer colour's mark after the thumbnail, the text moved on (a selection
            // layer's colour is its kind's: its own mark instead, ours)
            if layer.is_some_and(|l| l.colour.on && !l.selection) {
                out.icon(R::new(x + grow + 42.0, rr.y + 7.3, 18.0, 17.3), Icon::LayerColour, 16.0, th.icon);
                x += 28.7;
            }
            // measured: a 6 px bar between the editing column and the thumbnail, 5 px in from the
            // row's top and bottom: clipped red, draft light blue
            let bar = R::new(body.x + 2.0, rr.y + 10.0 / 3.0, 4.0, rr.h - 20.0 / 3.0);
            if layer.is_some_and(|l| l.clip) {
                // measured: grey on a correction layer, which clips nothing
                let works = doc
                    .clip_base(row.id)
                    .is_none_or(|b| b.kind != craftstudiopaint_engine::document::LayerKind::Correction);
                out.rect(bar, if works { LAYER_CLIP_BAR } else { LAYER_CLIP_BAR_IDLE });
            } else if layer.is_some_and(|l| l.draft) {
                out.rect(bar, LAYER_DRAFT_BAR);
            }
            // measured: the draft, lock and lock transparency marks at the row's right end, 20 px
            // from it, 27 px apart
            let marks: Vec<Icon> = layer.map_or(Vec::new(), |l| {
                // (measured: a layer its keyframes are on carries a pencil and a padlock there)
                [
                    (l.draft, Icon::Draft),
                    (l.locked, Icon::Lock),
                    (l.lock_alpha, Icon::LockAlpha),
                    (l.keyed, Icon::KeyLocked),
                ]
                .into_iter()
                .filter_map(|(on, i)| on.then_some(i))
                .collect()
            });
            // the tablet app's as the paper's lock (measured) and the desktop's apart
            for (k, icon) in marks.iter().rev().enumerate() {
                if cols.tablet {
                    let at = (rr.right() - TABLET_MARK_FROM - k as f32 * 18.0, rr.y + TABLET_MARK_DOWN);
                    tablet_mark(out, *icon, at, th);
                    continue;
                }
                let handle = if ui.desktop { 0.0 } else { LAYER_HANDLE_FROM };
                let (cx, cy) = (rr.right() - handle - 40.0 / 3.0 - k as f32 * 18.0, rr.y + 12.3);
                out.icon(R::new(cx - 7.0, cy - 7.0, 14.0, 14.0), *icon, 13.0, th.icon);
            }
        }
        // measured: the text 58 px after the row's own part begins (the tablet's: 22 px after the
        // thumbnail's rim, 2.5 px a unit, both lines' capitals 20 px; the tablet app's lines as
        // `text_lines`)
        let (tx, sizes) = if ui.desktop {
            let size = super::layout::sub_tool_text();
            (cols.text_from(x), (size, size))
        } else if let Some((sw, _)) = shape {
            // `x` is the thumbnail's start moved on by what came before it and after it
            (x + TABLET_THUMB_IN + sw + 2.0 * cols.rim + TABLET_TEXT_AFTER, (TABLET_TEXT, TABLET_TEXT))
        } else {
            (x + 28.4, (TABLET_TEXT, TABLET_TEXT))
        };
        // measured on the tablet and the desktop: its mode straight after the "%" ("100 %Normal"; at
        // 150 % on the desktop the mode's ink 52 px after the number's, a space's 5 px less than set whole)
        let summary = row.summary.replacen(" % ", " %", 1);
        let lines = text_lines(rr, cols);
        // (measured: no thumbnails, no opacity and mode line)
        if cols.tablet || cols.thumbs != ThumbSize::None {
            out.text(
                R::new(tx, lines[0].0, rr.right() - tx - 2.0, lines[0].1),
                summary,
                sizes.0,
                text_colour,
                Align::Left,
            );
        }
        out.text(
            R::new(tx, lines[1].0, rr.right() - tx - 2.0, lines[1].1),
            row.name.clone(),
            sizes.1,
            text_colour,
            Align::Left,
        );
        if row.folder && !found {
            out.hit(R::new(body.x + 4.0 + indent, rr.y, 14.0, rr.h), Hit::LayerFolder(row.id));
        }
    }
    // a row dragged along the list (measured): a red frame round a folder it goes into, a red
    // line where it lands between rows, its copy at the pointer
    if marks
        && let Some((id, py)) = ui.layer_drag
        && let Some((target, drop)) = ui.layer_drop(e, py)
        && let Some(i) = p.rows.iter().position(|r| r.id == target)
    {
        use craftstudiopaint_engine::document::Drop;
        let t = rows_at.row(i);
        match drop {
            Drop::Into => out.outline(t, LAYER_DROP, 2.0, 0.0),
            Drop::Above => out.rect(R::new(t.x, t.y - 2.0, t.w, 2.0), LAYER_DROP),
            Drop::Below => out.rect(R::new(t.x, t.bottom(), t.w, 2.0), LAYER_DROP),
        }
        // (each layer that goes along, as they stand in the list; the dragged one at the pointer)
        let along = e.dragged_layers(id);
        let rows: Vec<_> = p.rows.iter().filter(|r| along.contains(&r.id)).collect();
        let own = rows.iter().position(|r| r.id == id).unwrap_or(0);
        for (k, r) in rows.iter().enumerate() {
            let ghost = R::new(view.x, py + (k as f32 - own as f32 - 0.5) * row_h, w, row_h - cols.line);
            out.rect_a(ghost, 0x8000_0000 | th.chosen_row, 0.0);
            out.text(
                R::new(ghost.x + 84.0, ghost.y + 16.0, ghost.w - 88.0, 16.0),
                r.name.clone(),
                TEXT,
                th.text,
                Align::Left,
            );
        }
    }
    // the paper
    if !paper {
        out.unclip();
        return;
    }
    let rr = rows_at.row(k);
    // pressed, the paper is chosen: lit with the editing mark, as a layer's row (measured)
    let body = R::new(rr.x + cols.body(), rr.y, rr.w - cols.body(), rr.h);
    out.hit(body, Hit::PaperRow);
    if p.paper {
        out.rect(body, th.chosen_row);
    }
    layer_row_lines(out, rr, cols, th);
    if !ui.desktop {
        layer_handle(out, rr, th);
    }
    let eye = R::new(rr.x, rr.y, cols.eye, rr.h);
    if doc.paper.visible {
        out.icon(eye, Icon::Eye, cols.eye_icon, th.icon);
    }
    out.hit(eye, Hit::PaperEye);
    let target = R::new(rr.x + cols.eye + cols.line, rr.y, cols.target, rr.h);
    if p.paper {
        out.icon(target, Icon::PenEdit, 15.0, th.icon);
    } else {
        // its tick column's empty box (measured)
        let tick =
            R::new(target.x + (cols.target - TICK_BOX) / 2.0, rr.y + (rr.h - TICK_BOX) / 2.0, TICK_BOX, TICK_BOX);
        tick_box(out, tick, th.tick_box);
    }
    let thumb = layer_thumb(rr.x + cols.body() + 4.0, rr, shape, cols);
    out.rect(thumb, thumb_rim(cols, th));
    out.rect(thumb.inset(cols.rim), doc.paper.colour.rgb_hex());
    out.hit(thumb, Hit::PaperThumb);
    // chosen, framed as a chosen layer's (measured on the tablet)
    if p.paper {
        thumb_frame(out, thumb, cols, th);
    }
    if cols.tablet {
        // measured on the tablet: the mark a white square with a dark rim and page, the name on the
        // rows' second line
        let mark = R::new(
            thumb.right() + TABLET_PAPER_MARK_AFTER,
            rr.y + TABLET_PAPER_MARK_DOWN,
            TABLET_PAPER_MARK,
            TABLET_PAPER_MARK,
        );
        out.rect(mark, thumb_rim(cols, th));
        out.rect(mark.inset(super::layout::DEVICE_LINE), 0xFFFFFF);
        out.icon(mark, Icon::Paper, 14.0, TABLET_PAPER_INK);
        // (on the phone's taller rows under its mark, where the layers' names start: measured)
        let tx = if cols.phone() { thumb.right() + TABLET_TEXT_AFTER } else { mark.right() + TABLET_PAPER_TEXT_AFTER };
        let line = text_lines(rr, cols)[1];
        out.text(R::new(tx, line.0, rr.right() - tx - 2.0, line.1), "Paper", TABLET_TEXT, th.text, Align::Left);
        if doc.paper.locked {
            tablet_mark(out, Icon::Lock, (rr.right() - TABLET_MARK_FROM, rr.y + TABLET_MARK_DOWN), th);
        }
        out.unclip();
        return;
    }
    // measured at 150 %: the paper's mark the tablet's, a white 27 px square in a 1 px `#222222` rim
    // with the page `#4D4D4D`, 20 px after the thumbnail and 4 px under the row's top at every size; its
    // name 52 px after the thumbnail, low in the row; under the mark, where the layers' names start,
    // when the rows are taller than Small's (Large)
    let px = 1.0 / 1.5;
    let mark = R::new(thumb.right() + 20.0 * px, rr.y + 4.0 * px, TABLET_PAPER_MARK, TABLET_PAPER_MARK);
    out.rect(mark, LAYER_THUMB_RIM);
    out.rect(mark.inset(px), 0xFFFFFF);
    out.icon(mark, Icon::Paper, 14.0, TABLET_PAPER_INK);
    let down = text_lines(rr, cols)[1].0 - text_lines(rr, DESKTOP_COLS)[1].0;
    let tx = if cols.taller() > 0.0 { cols.text_from(rr.x + cols.body() + 4.0) } else { thumb.right() + 52.0 * px };
    let size = super::layout::sub_tool_text();
    out.text(R::new(tx, rr.y + 14.0 + down, 100.0, 18.0), "Paper", size, th.text, Align::Left);
    out.unclip();
}

/// Where the layer palette's bars stand in `r` (its menu's display options, read): the properties
/// bar's top (its rows: the mode and opacity, then the flags) and the command bar's (the actions),
/// each `pitch` a row; the command bar under the properties bar (at the top without it), or at the
/// palette's foot under the list when set so; the list's top and foot: the rest of the palette (from
/// its top with no bar over it, down to the command bar at the foot), a hidden bar's room the list's.
pub(crate) struct LayerBars {
    pub props: Option<f32>,
    pub command: Option<f32>,
    pub list: (f32, f32),
}

pub(crate) fn layer_bars(v: super::layout::LayerView, r: R, pitch: f32) -> LayerBars {
    let mut y = r.y;
    let props = v.property_bar.then(|| {
        y += 2.0 * pitch;
        r.y
    });
    let mut foot = r.bottom();
    let command = v.command_bar.then(|| {
        if v.command_below {
            foot -= pitch;
            foot
        } else {
            y += pitch;
            y - pitch
        }
    });
    LayerBars { props, command, list: (y, foot.max(y)) }
}

/// Which of the command bar's buttons a palette leaves out as it narrows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CommandFit {
    pub two_panes: bool,
    pub apply_mask: bool,
    pub new_vector: bool,
}

impl CommandFit {
    pub const ALL: CommandFit = CommandFit { two_panes: true, apply_mask: true, new_vector: true };

    /// Whether action `a`'s button shows.
    pub fn shows(self, a: LayerAction) -> bool {
        match a {
            LayerAction::ApplyMask => self.apply_mask,
            LayerAction::NewVector => self.new_vector,
            _ => true,
        }
    }
}

/// The command bar's buttons a palette `width` wide keeps with buttons `button` wide (read): with
/// the tablet's scaled buttons, n = the whole buttons across: 8 or fewer leaves out the two-pane
/// button, 7 or fewer Apply mask as well, 6 or fewer New vector as well; else only the two-pane
/// button goes, when a ninth of the width is under a button.
pub(crate) fn command_fit(width: f32, button: f32, scaled: bool) -> CommandFit {
    if !scaled {
        return CommandFit { two_panes: width / 9.0 >= button, ..CommandFit::ALL };
    }
    let n = (width / button.max(1.0) + 1e-4).floor();
    CommandFit { two_panes: n > 8.0, apply_mask: n > 7.0, new_vector: n > 6.0 }
}

/// The layer palette's rows over the list (the mode and opacity, the flags, the actions) at the
/// desktop's sizes, as its display options place them; returns the list's top and foot.
fn layer_head(out: &mut Out, ui: &Ui, p: &layers::LayerPanel, r: R, th: &Theme) -> (f32, f32) {
    let pitch = ui.work.metrics().layer_head_row + 1.0;
    let bars = layer_bars(ui.layer_view, r, pitch);
    // (measured with both bars over the list: 2 px down, then the rows `pitch` apart, the list 2 px
    // under the last)
    let list = (if bars.list.0 > r.y { bars.list.0 + 2.0 } else { r.y }, bars.list.1);
    if let Some(y) = bars.props {
        layer_props_row(out, p, R::new(r.x, y, r.w, r.h), th);
    }
    let rows = [bars.props.map(|y| y + 2.0 + pitch), bars.command.map(|y| y + 2.0)];
    layer_head_rows(out, ui, p, r, pitch, rows, th);
    list
}

/// The desktop layer palette's mode and opacity row from `r`'s top.
fn layer_props_row(out: &mut Out, p: &layers::LayerPanel, r: R, th: &Theme) {
    // the mode and the opacity
    let top = R::new(r.x, r.y + 2.0, r.w, 22.0);
    // measured at 150 %: both fields 36 px tall from the palette's top with a 1 px light rim, the
    // colour's 58 px wide from 2 px in (its square 22 px from 7 px in, its arrow's middle 13.5 px from
    // its right), the mode's 114 px 6 px on
    let colour_b = R::new(r.x + 4.0 / 3.0, r.y, 116.0 / 3.0, 24.0);
    // the chosen layer's palette colour: its square filled with it, empty without one
    out.rect(colour_b, th.field);
    out.outline(colour_b, LAYER_CHIP_RIM, 2.0 / 3.0, 0.0);
    let square = R::new(colour_b.x + 14.0 / 3.0, colour_b.y + 5.0, 44.0 / 3.0, 14.0);
    if let Some(c) = p.palette {
        out.rect(square, c);
    }
    out.outline(square, th.icon, 1.0, 0.0);
    out.icon(R::new(colour_b.right() - 15.0, colour_b.y, 12.0, colour_b.h), Icon::ChevronDown, 11.0, th.icon);
    out.hit(colour_b, Hit::Choice(ChoiceId::LayerPalette));
    let mode = R::new(colour_b.right() + 4.0, r.y, 76.0, 24.0);
    out.rect(mode, th.field);
    out.outline(mode, LAYER_CHIP_RIM, 2.0 / 3.0, 0.0);
    let mode_name = p.modes.get(p.mode as usize).cloned().unwrap_or_default();
    out.text(R::new(mode.x + 4.0, mode.y, mode.w - 20.0, mode.h), mode_name, TEXT, th.text, Align::Centre);
    out.icon(R::new(mode.right() - 17.0, mode.y, 16.0, mode.h), Icon::ChevronDown, 12.0, th.icon);
    // a selection layer has no modes: its box empty (measured on the Quick Mask)
    if !p.paper && !p.modes.is_empty() {
        out.hit(mode, Hit::Choice(ChoiceId::LayerBlend));
    }
    let value_w = 40.0;
    // measured: a bar 13 px tall at 150 %, its handle 29 px
    let slider =
        R::new(mode.right() + 20.0 / 3.0, top.y + 6.0, (top.right() - mode.right() - 12.0 - value_w).max(10.0), 8.7);
    // measured: the checks fading to white along the bar whatever the value, the handle a light
    // bar standing at the value
    out.checker(slider, 4.0, th.checker_a, th.checker_b);
    let steps = 32;
    for k in 0..steps {
        let u = (k as f32 + 0.5) / steps as f32;
        let x = slider.x + slider.w * k as f32 / steps as f32;
        out.rect_a(R::new(x, slider.y, slider.w / steps as f32 + 0.05, slider.h), with_alpha(0xF4F4F4, 0.5 * u), 0.0);
    }
    // the paper chosen: no opacity to show or change (as the tablet's, measured there)
    if !p.paper {
        let t = p.opacity / 100.0;
        let knob = R::new(slider.x + slider.w * t - 2.0, top.y + 1.0, 4.0, 19.0);
        out.rect(knob, shade(th, NAV_KNOB, th.knob[1]));
        out.outline(knob, shade(th, NAV_KNOB_RIM, th.knob[0]), 1.0 / 1.5, 0.0);
        out.hit(R::new(slider.x, top.y, slider.w, top.h), Hit::Slider(SliderId::LayerOpacity));
        // measured at 150 %: the number's figures from 7 px under the row's top, 5 px higher and
        // further right than the row's middle and our old box put them
        out.text(
            R::new(slider.right(), top.y - 10.0 / 3.0, value_w - 26.0 / 3.0, top.h),
            format!("{:.0}", p.opacity),
            TEXT,
            th.text,
            Align::Right,
        );
        let up = R::new(top.right() - 13.0, top.y, 12.0, 10.0);
        let down = R::new(top.right() - 13.0, top.y + 10.0, 12.0, 10.0);
        out.icon(up, Icon::ChevronUp, 9.0, th.icon);
        out.icon(down, Icon::ChevronDown, 9.0, th.icon);
        out.hit(up, Hit::Spin(SliderId::LayerOpacity, true));
        out.hit(down, Hit::Spin(SliderId::LayerOpacity, false));
    }
}

/// The desktop layer palette's flags' row and actions' row at the tops `rows` gives (none: not
/// shown), `pitch` a row.
fn layer_head_rows(
    out: &mut Out,
    ui: &Ui,
    p: &layers::LayerPanel,
    r: R,
    pitch: f32,
    rows: [Option<f32>; 2],
    th: &Theme,
) {
    // the flags, then the actions
    let button_of = |a: LayerAction| p.buttons.iter().find(|b| b.action == a);
    // as measured, left to right (none: a button whose job isn't built yet, shown greyed)
    let flags = [
        (Icon::Clip, Some(LayerAction::Clip)),
        (Icon::Reference, Some(LayerAction::Reference)),
        (Icon::Draft, Some(LayerAction::Draft)),
        (Icon::Lock, Some(LayerAction::Lock)),
        (Icon::LockAlpha, Some(LayerAction::LockAlpha)),
        (Icon::Mask, Some(LayerAction::MaskOnOff)),
        (Icon::ToolRuler, None),
        (Icon::LayerColour, Some(LayerAction::LayerColour)),
    ];
    let actions = [
        (Icon::NewRaster, Some(LayerAction::NewLayer)),
        (Icon::NewVector, Some(LayerAction::NewVector)),
        (Icon::NewFolder, Some(LayerAction::NewFolder)),
        (Icon::TransferDown, Some(LayerAction::TransferDown)),
        (Icon::MergeDown, Some(LayerAction::MergeDown)),
        (Icon::Mask, Some(LayerAction::Mask)),
        (Icon::ApplyMask, Some(LayerAction::ApplyMask)),
        (Icon::Delete, Some(LayerAction::Delete)),
    ];
    let mouse = ui.work.size == super::layout::InterfaceSize::Mouse;
    // the mouse sizes' buttons are packed against the right (measured): a narrow palette leaves out
    // the two-pane button (read)
    let fit = if mouse { command_fit(r.w - 8.0, 25.0, false) } else { CommandFit::ALL };
    let actions: Vec<_> = actions.into_iter().filter(|(_, a)| a.is_none_or(|a| fit.shows(a))).collect();
    for (y, list, right) in [(rows[0], &flags[..], false), (rows[1], &actions[..], true)] {
        let Some(y) = y else { continue };
        if right && mouse && fit.two_panes {
            // the mouse sizes' actions row starts with the layer list's own button (measured): Show
            // layer in 2 panes (read), lit while the list is split, as the tablet's
            let b = R::new(r.x + 4.0, y, 24.0, pitch - 2.0);
            if ui.layer_split.is_some() {
                out.rect(b, th.chosen);
            }
            out.icon(b, Icon::TabLayer, 16.0, th.icon);
            out.hit(b, Hit::Toggle(ToggleId::LayerSplit));
        }
        for (k, (icon, a)) in list.iter().enumerate() {
            let b = if mouse {
                let x0 = if right { r.right() - 4.0 - list.len() as f32 * 25.0 } else { r.x + 4.0 + 8.0 };
                R::new(x0 + k as f32 * 25.0, y, 24.0, pitch - 2.0)
            } else if right {
                // measured at 150 %: the actions' middles 49.5 px from the palette's left, 41.7 apart
                R::new(r.x + 33.0 + k as f32 * 27.8 - 12.0, y, 24.0, pitch - 2.0)
            } else if k < 5 {
                // the first five flags' middles 28.5 px from the left, 41.4 apart
                R::new(r.x + 19.0 + k as f32 * 27.6 - 12.0, y, 24.0, pitch - 2.0)
            } else {
                // then three buttons with a menu arrow, 48 px wide and 2 apart from 216 px
                let b = R::new(r.x + 144.0 + (k - 5) as f32 * (100.0 / 3.0), y, 32.0, pitch - 2.0);
                // measured: the first two a shade lighter than the palette, the layer colour's
                // a field with a light rim
                if k == 7 {
                    out.rect(b, th.field);
                    out.outline(b, LAYER_CHIP_RIM, 2.0 / 3.0, 0.0);
                } else {
                    out.rect_a(b, with_alpha(shade(th, 0xFFFFFF, 0x000000), 0.03), 0.0);
                }
                out.icon(R::new(b.right() - 12.0, y, 9.0, b.h), Icon::ChevronDown, 9.0, th.icon);
                R::new(b.x, y, 22.0, b.h)
            };
            let Some(a) = *a else {
                out.icon(b, *icon, 16.0, th.icon_disabled);
                continue;
            };
            let (on, enabled) = button_of(a).map_or((false, true), |b| (b.on && !right, b.enabled));
            let hit = Hit::Act(Action::Layer(a));
            if on {
                out.rect(b, th.chosen);
            } else if enabled && ui.hover == Some(hit) {
                out.rect(b, th.hover);
            }
            out.icon(b, *icon, 16.0, if enabled { th.icon } else { th.icon_disabled });
            if enabled {
                out.hit(b, hit);
            }
        }
    }
}

/// The tablet app's layer palette rows over the list (measured on the tablet, 2.5 px a unit, from
/// the palette's left, right and top): rows 63 px apart (the mode and opacity, the flags, the
/// actions, then the list from 189 px). The colour box 4 px in, 97 px wide; the mode's 251 px from
/// 109 px; both 60 px tall, `#676767` in a one-pixel `#979797` rim, their arrows 23 px from their
/// right. The opacity bar 23 px tall 13 px down, from 375 px to 99 px short of the right, in the
/// same rim; its handle 10 x 50 px from the palette's top; the value's figures 20 px tall ending 37
/// px from the right; the spin arrows 19 px from it. The flags and the actions in 70 px buttons set
/// against the palette's right: the last three flags lists 90 px wide, 3 px apart, from 275 px short
/// of the right (the layer colour's showing its two colours); the actions after the layer list's
/// button at the palette's left. Its display options place the bars (`layer_bars`); returns the
/// list's top and foot.
fn tablet_layer_head(out: &mut Out, ui: &Ui, e: &Editor, p: &layers::LayerPanel, r: R, th: &Theme) -> (f32, f32) {
    let bars = layer_bars(ui.layer_view, r, TABLET_LAYER_PITCH);
    if let Some(y) = bars.props {
        tablet_props_row(out, ui, p, R::new(r.x, y, r.w, r.h), th);
    }
    tablet_layer_flags(out, ui, e, p, r, (bars.props.map(|y| y + TABLET_LAYER_PITCH), bars.command), th);
    bars.list
}

/// The tablet head's first row from `r`'s top: the colour box, the mode and the opacity.
fn tablet_props_row(out: &mut Out, ui: &Ui, p: &layers::LayerPanel, r: R, th: &Theme) {
    let rim = super::layout::DEVICE_LINE;
    let field = |out: &mut Out, b: R| {
        out.rect(b, th.field);
        out.outline(b, field_rim(th), rim, 0.0);
    };
    // the colour box and the mode
    let colour_b = R::new(r.x + 1.6, r.y, 38.8, 24.0);
    field(out, colour_b);
    let square = R::new(colour_b.x + 4.0, colour_b.y + 4.8, 16.4, 14.4);
    if let Some(c) = p.palette {
        out.rect(square, c);
    }
    out.outline(square, th.icon, 0.6, 0.0);
    tablet_list_arrow(out, colour_b.right() - TABLET_ARROW_FROM, colour_b.y + colour_b.h / 2.0, list_ink(th));
    out.hit(colour_b, Hit::Choice(ChoiceId::LayerPalette));
    // (the phone's a little under half of what is left: measured, 377 px of 863)
    let phone = ui.mobile_shown();
    let mode_w = if phone { (r.w - 43.6) * PHONE_MODE_SHARE } else { 100.4 };
    let mode = R::new(r.x + 43.6, r.y, mode_w, 24.0);
    let bar_x = if phone { mode.right() + PHONE_OPACITY_AFTER } else { r.x + 150.0 };
    let words = TABLET_TEXT;
    if p.paper {
        // the paper chosen: the mode's box greyed and empty, the opacity's bar an empty frame, no
        // figure (measured)
        out.rect(mode, shade(th, TABLET_PAPER_MODE, th.tablet_greyed));
        tablet_list_arrow(out, mode.right() - TABLET_ARROW_FROM, mode.y + mode.h / 2.0, list_ink(th));
        let bar = R::new(bar_x, r.y + 5.2, (r.right() - 38.0 - bar_x).max(10.0), 9.2);
        out.outline(bar, field_rim(th), rim, 0.0);
    } else {
        field(out, mode);
        let mode_name = p.modes.get(p.mode as usize).cloned().unwrap_or_default();
        out.text(R::new(mode.x + 4.0, mode.y, mode.w - 23.2, mode.h), mode_name, words, th.text, Align::Centre);
        tablet_list_arrow(out, mode.right() - TABLET_ARROW_FROM, mode.y + mode.h / 2.0, list_ink(th));
        if !p.modes.is_empty() {
            out.hit(mode, Hit::Choice(ChoiceId::LayerBlend));
        }
        tablet_opacity(out, p, r, (bar_x, rim, phone), th);
    }
}

/// The phone's head (measured, 2.57 px a unit): the mode's share of the room after the colour's box, the
/// opacity's bar 15 px after it and 54 px short of the right, its figure 3 px short.
const PHONE_MODE_SHARE: f32 = 377.0 / 863.0;
const PHONE_OPACITY_AFTER: f32 = 15.0 / 2.57;
const PHONE_OPACITY_SHORT: f32 = 54.0 / 2.57;
const PHONE_OPACITY_FIGURES: f32 = 3.0 / 2.57;

/// The paper chosen: the mode's box (measured #535353, no rim).
const TABLET_PAPER_MODE: u32 = 0x535353;

/// The tablet head's opacity: the bar, its handle, the figure and the spin arrows.
fn tablet_opacity(out: &mut Out, p: &layers::LayerPanel, r: R, (bar_x, rim, phone): (f32, f32, bool), th: &Theme) {
    let words = TABLET_TEXT;
    // (the phone's nearer the right, without the spin arrows: measured)
    let (short, figures) = if phone { (PHONE_OPACITY_SHORT, PHONE_OPACITY_FIGURES) } else { (39.6, 14.8) };
    let bar = R::new(bar_x, r.y + 5.2, (r.right() - short - bar_x).max(10.0), 9.2);
    let inner = bar.inset(rim);
    out.checker(inner, 4.0, th.checker_a, th.checker_b);
    let steps = 32;
    for k in 0..steps {
        let u = (k as f32 + 0.5) / steps as f32;
        let x = inner.x + inner.w * k as f32 / steps as f32;
        out.rect_a(R::new(x, inner.y, inner.w / steps as f32 + 0.05, inner.h), with_alpha(0xF4F4F4, 0.5 * u), 0.0);
    }
    out.outline(bar, field_rim(th), rim, 0.0);
    let t = p.opacity / 100.0;
    let knob = R::new(bar.x + bar.w * t - rim, r.y, 4.0, 20.0);
    out.rect(knob, shade(th, NAV_KNOB, 0xFFFFFF));
    out.outline(knob, field_rim(th), rim, 0.0);
    out.hit(R::new(bar.x, r.y, bar.w, 24.0), Hit::Slider(SliderId::LayerOpacity));
    let mid = r.y + 9.8;
    out.text(
        R::new(bar.right() + 2.0, mid - 8.0, r.right() - figures - bar.right() - 2.0, 16.0),
        format!("{:.0}", p.opacity),
        words,
        th.text,
        Align::Right,
    );
    if phone {
        return;
    }
    let cx = r.right() - 7.6;
    for (sign, up) in [(-1.0f32, true), (1.0, false)] {
        let (tip, foot) = (mid + sign * 4.9, mid + sign * 1.9);
        out.line(cx - 3.6, foot, cx, tip, list_ink(th), 0.85);
        out.line(cx, tip, cx + 3.6, foot, list_ink(th), 0.85);
        let hit = R::new(cx - 6.0, if up { r.y } else { mid }, 12.0, if up { mid - r.y } else { 12.0 });
        out.hit(hit, Hit::Spin(SliderId::LayerOpacity, up));
    }
}

/// The tablet head's flags' and actions' rows at the tops `rows` gives (none: not shown).
fn tablet_layer_flags(
    out: &mut Out,
    ui: &Ui,
    e: &Editor,
    p: &layers::LayerPanel,
    r: R,
    rows: (Option<f32>, Option<f32>),
    th: &Theme,
) {
    let rim = super::layout::DEVICE_LINE;
    let field = |out: &mut Out, b: R| {
        out.rect(b, th.field);
        out.outline(b, field_rim(th), rim, 0.0);
    };
    // the flags: five buttons, then three lists
    let button_of = |a: LayerAction| p.buttons.iter().find(|b| b.action == a);
    let button = |out: &mut Out, b: R, icon: Icon, size: f32, a: Option<LayerAction>, flag: bool| {
        let Some(a) = a else {
            out.icon(b, icon, size, th.icon_disabled);
            return false;
        };
        let (on, enabled) = button_of(a).map_or((false, true), |b| (b.on && flag, b.enabled));
        let hit = Hit::Act(Action::Layer(a));
        if on {
            out.rect(b, th.chosen);
        } else if enabled && ui.hover == Some(hit) {
            out.rect(b, th.hover);
        }
        out.icon(b, icon, size, if enabled { th.icon } else { th.icon_disabled });
        if enabled {
            out.hit(b, hit);
        }
        enabled
    };
    if let Some(y) = rows.0 {
        // (measured: the lists 90 px wide from 1215 px in a palette ending at 1490, 3 px apart, the
        // layer colour's field 1401-1490, the flags' buttons ending at 1215)
        let lists_x = r.right() - 276.0 / 2.5;
        let plain = [
            (Icon::Clip, LayerAction::Clip),
            (Icon::Reference, LayerAction::Reference),
            (Icon::Draft, LayerAction::Draft),
            (Icon::Lock, LayerAction::Lock),
            (Icon::LockAlpha, LayerAction::LockAlpha),
        ];
        for (k, (icon, a)) in plain.into_iter().enumerate() {
            let b = R::new(lists_x - (5 - k) as f32 * TABLET_LAYER_BUTTON, y, TABLET_LAYER_BUTTON, 24.0);
            button(out, b, icon, TABLET_FLAG_ICON, Some(a), true);
        }
        let lists = [(Icon::Mask, Some(LayerAction::MaskOnOff)), (Icon::ToolRuler, None)];
        for (j, (icon, a)) in lists.into_iter().enumerate() {
            let b = R::new(lists_x + j as f32 * 37.2, y, 36.0, 24.0);
            // (#535353 over the palette's #4E4E4E, measured)
            out.rect_a(b, with_alpha(shade(th, 0xFFFFFF, 0x000000), 7.0 / 255.0), 0.0);
            let enabled = button(out, R::new(b.x + 4.0, y, 16.0, b.h), icon, TABLET_FLAG_ICON, a, true);
            let ink = if enabled { list_ink(th) } else { greyed_list_ink(th) };
            tablet_list_arrow(out, b.right() - TABLET_ARROW_FROM, y + b.h / 2.0, ink);
        }
        // the layer colour's list: the chosen layer's two colours, its main one in front
        let b = R::new(lists_x + 2.0 * 37.2, y, (r.right() - lists_x - 74.4).min(36.0), 24.0);
        // the paper locked: the field greyed, no rim (measured)
        let locked = p.paper && e.document().paper.locked;
        if locked {
            out.rect(b, shade(th, TABLET_PAPER_MODE, th.tablet_greyed));
        } else {
            field(out, b);
        }
        let (on, enabled) = button_of(LayerAction::LayerColour).map_or((false, true), |b| (b.on, b.enabled));
        if p.paper {
            // the paper chosen (measured): its colour in a 35 px square with the swatches' rim, in the
            // field's middle, no arrow; locked, the square greyed
            // (on whole pixels, the odd one after it: 1429-1463 x 350-384 px in the field 1401-1490 x
            // 337-396)
            let half = |room: f32| ((room - PAPER_SWATCH) / 2.0 / rim).ceil() * rim;
            let s = R::new(b.x + half(b.w), b.y + half(b.h), PAPER_SWATCH, PAPER_SWATCH);
            out.rect(s, if locked { shade(th, PAPER_SWATCH_RIM_LOCKED, 0xC4C4C4) } else { LAYER_SWATCH_RIM });
            out.rect(
                s.inset(rim),
                if locked { shade(th, PAPER_SWATCH_LOCKED, 0xD2D2D2) } else { e.document().paper.colour.rgb_hex() },
            );
            // (GUESS: a press on it changes the colour it shows, as the layer colour's swatch there)
            if !locked {
                out.hit(b, Hit::Act(Action::PaperColour));
            }
        } else {
            layer_colour_swatches(out, e, b, on, enabled, th);
        }
    }
    // the actions: the layer list's own button at the list's left (measured 772-841 px, lit while
    // the list is split), the rest at the right
    let Some(y) = rows.1 else { return };
    // a narrow palette leaves out the two-pane button, then Apply mask, then New vector (read)
    let fit = command_fit(r.w, TABLET_LAYER_BUTTON, true);
    if fit.two_panes {
        let list_b = R::new(r.x + rim, y, TABLET_LAYER_BUTTON, 24.0);
        if ui.layer_split.is_some() {
            out.rect(list_b, th.chosen);
        }
        // (the phone's measured: a list in two panes)
        let list_icon =
            if ui.work.kind == super::layout::LayoutKind::Mobile { Icon::SplitList } else { Icon::TabLayer };
        out.icon(list_b, list_icon, TABLET_FLAG_ICON, th.icon);
        out.hit(list_b, Hit::Toggle(ToggleId::LayerSplit));
    }
    let actions = [
        (Icon::NewRaster, LayerAction::NewLayer),
        (Icon::NewVector, LayerAction::NewVector),
        (Icon::NewFolder, LayerAction::NewFolder),
        (Icon::TransferDown, LayerAction::TransferDown),
        (Icon::MergeDown, LayerAction::MergeDown),
        (Icon::Mask, LayerAction::Mask),
        (Icon::ApplyMask, LayerAction::ApplyMask),
        (Icon::Delete, LayerAction::Delete),
    ];
    let actions: Vec<_> = actions.into_iter().filter(|(_, a)| fit.shows(*a)).collect();
    let n = actions.len() as f32;
    for (k, (icon, a)) in actions.into_iter().enumerate() {
        let b = R::new(r.right() - (n - k as f32) * TABLET_LAYER_BUTTON, y, TABLET_LAYER_BUTTON, 24.0);
        button(out, b, icon, 16.0, Some(a), false);
    }
}

/// The tablet app's layer colour list `b`: lit while on, the chosen layer's two colours (its main one
/// in front), its arrow.
fn layer_colour_swatches(out: &mut Out, e: &Editor, b: R, on: bool, enabled: bool, th: &Theme) {
    let rim = super::layout::DEVICE_LINE;
    if on {
        out.rect(b.inset(rim), th.chosen);
    }
    let colours = e.document().layer(e.layer()).map_or_else(Default::default, |l| l.colour);
    for (dx, dy, c) in [(8.0, 9.2, colours.sub), (4.0, 5.2, colours.main)] {
        let s = R::new(b.x + dx, b.y + dy, 10.0, 10.0);
        out.rect(s, LAYER_SWATCH_RIM);
        out.rect(s.inset(rim), c.rgb_hex());
    }
    tablet_list_arrow(
        out,
        b.right() - TABLET_ARROW_FROM,
        b.y + b.h / 2.0,
        if enabled { list_ink(th) } else { greyed_list_ink(th) },
    );
    if enabled {
        out.hit(
            R::new(b.x, b.y, b.w - 2.0 * TABLET_ARROW_FROM, b.h),
            Hit::Act(Action::Layer(LayerAction::LayerColour)),
        );
    }
}

/// The paper's colour square in the layer colour's field while the paper is chosen (measured on the
/// tablet: 35 px with its rim).
pub(crate) const PAPER_SWATCH: f32 = 35.0 / 2.5;

/// The tablet app's layer palette (measured, see `tablet_layer_head`): its rows' pitch, its buttons'
/// width, the flags' icons (ink 35 px against the actions' 40), the fields' rim, a list's arrow's
/// middle from its box's right, a greyed list's arrow, the layer colour swatches' rim.
pub(crate) const TABLET_LAYER_PITCH: f32 = 25.2;
pub(crate) const TABLET_LAYER_BUTTON: f32 = 28.0;
const TABLET_FLAG_ICON: f32 = 14.4;
const TABLET_FIELD_RIM: u32 = 0x979797;
const TABLET_ARROW_FROM: f32 = 9.2;
const TABLET_ARROW_GREYED: u32 = 0x989898;
const LAYER_SWATCH_RIM: u32 = 0xA0A4A8;
/// The locked paper's square in the layer colour field (measured: rim `#686869`, inside `#606060`).
const PAPER_SWATCH_RIM_LOCKED: u32 = 0x686869;
const PAPER_SWATCH_LOCKED: u32 = 0x606060;

/// A list's arrow on the tablet: two strokes about 2.5 px thick, its ink 27 x 15 px (measured),
/// centred on (cx, cy).
fn tablet_list_arrow(out: &mut Out, cx: f32, cy: f32, ink: u32) {
    let (a, b) = (4.7, 2.3);
    out.line(cx - a, cy - b, cx, cy + b, ink, 1.0);
    out.line(cx, cy + b, cx + a, cy - b, ink, 1.0);
}

/// The layer rows' columns (measured at 150 %): the eye's 37 px, a 2 px line, the editing column's
/// 33 px, a 2 px line, then the row's own part; a 2 px line under each row.
const LAYER_EYE: f32 = 37.0 / 1.5;
const LAYER_TARGET: f32 = 33.0 / 1.5;
const LIST_LINE: f32 = 2.0 / 1.5;

/// A layer row's columns: the eye's, the lines, the editing column's; the first row's offset under
/// the list's top; the thumbnail's rim and its eye icon. The desktop's as above; the tablet app's
/// measured on the tablet (2.5 px a unit): the eye's column 59 px, 3 px lines, the editing column
/// 55 px, the first row a device pixel under the list's top, a 3 px rim, the eye's ink 35 px across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowCols {
    pub eye: f32,
    pub line: f32,
    pub target: f32,
    pub top: f32,
    pub rim: f32,
    pub eye_icon: f32,
    pub tablet: bool,
    /// The desktop's thumbnails' size (the layer palette's menu; the tablet app's follow the canvas).
    pub thumbs: ThumbSize,
    /// The canvas's size in pixels (Largest's thumbnails follow its shape).
    pub canvas: (u32, u32),
    /// The tablet app's thumbnails' box: its side in the measured device's pixels and that device's
    /// pixels a unit (the tablet's 60 px at 2.5, the phone layout's 92 px at 2.57).
    pub thumb_box: (f32, f32),
}

const DESKTOP_COLS: RowCols = RowCols {
    eye: LAYER_EYE,
    line: LIST_LINE,
    target: LAYER_TARGET,
    top: LIST_LINE / 2.0,
    rim: THUMB_RIM,
    eye_icon: 16.0,
    tablet: false,
    thumbs: ThumbSize::Small,
    canvas: STARTUP_CANVAS,
    thumb_box: TABLET_THUMB_BOX,
};
pub(crate) const TABLET_COLS: RowCols = RowCols {
    eye: 59.0 / 2.5,
    line: 3.0 / 2.5,
    target: 55.0 / 2.5,
    top: super::layout::DEVICE_LINE,
    rim: 3.0 / 2.5,
    eye_icon: 14.0,
    tablet: true,
    thumbs: ThumbSize::Small,
    canvas: STARTUP_CANVAS,
    thumb_box: TABLET_THUMB_BOX,
};

/// The tablet app's thumbnails' box (see [`tablet_thumb`]) and the phone layout's (measured: a
/// 1080 x 2340 canvas's picture 44 x 92 px at 2.57 px a unit, its rows 116 px tall with a square
/// canvas too).
const TABLET_THUMB_BOX: (f32, f32) = (60.0, 2.5);
const PHONE_THUMB_BOX: (f32, f32) = (92.0, super::mobile::PX);

/// The canvas the app starts with (its size in pixels).
const STARTUP_CANVAS: (u32, u32) = (super::dialog::DEFAULT_CANVAS.0, super::dialog::DEFAULT_CANVAS.1);

impl RowCols {
    /// The rows' columns for the interface `ui` over a `canvas` of that size.
    pub(crate) fn of(ui: &Ui, canvas: (u32, u32)) -> RowCols {
        match (ui.work.app, ui.work.kind) {
            (_, super::layout::LayoutKind::Mobile) => RowCols { thumb_box: PHONE_THUMB_BOX, ..TABLET_COLS },
            (true, _) => TABLET_COLS,
            (false, _) => RowCols { thumbs: ui.thumbs, canvas, ..DESKTOP_COLS },
        }
    }

    /// The phone layout's rows.
    fn phone(self) -> bool {
        self.thumb_box == PHONE_THUMB_BOX
    }

    /// Where the row's own part begins.
    pub(crate) fn body(self) -> f32 {
        self.eye + self.line + self.target + self.line
    }

    /// The desktop's thumbnail box (with its rim) and how far down it stands, in px at 150 %.
    fn thumb_box_px(self) -> (f32, f32, f32) {
        self.thumbs.box_px(self.canvas)
    }

    /// How much taller the desktop's rows are than Small's, in units.
    fn taller(self) -> f32 {
        self.thumbs.taller_px(self.canvas) / 1.5
    }

    /// Where a row's text starts from `x`, the thumbnail's start (measured: 14 px after the thumbnail's
    /// rim at every size).
    fn text_from(self, x: f32) -> f32 {
        x + 34.7 + (self.thumb_box_px().0 - 34.0) / 1.5
    }
}

/// The tablet app's thumbnail picture (measured, 2.5 px a unit): the canvas fitted in 60 x 60 px
/// (a 1600 x 1200 canvas 60 x 44, a 1200 x 2000 one 36 x 60), in units. The short side is 60 px
/// over the sides' ratio (a single-precision ratio, divided in double), cut to whole pixels: that
/// gives both measured sizes (45 and 36 exactly would give 45 for the first).
/// In a box `side` px across at `px` px a unit (the phone layout's larger).
pub(crate) fn tablet_thumb(canvas: (u32, u32), (side, px): (f32, f32)) -> (f32, f32) {
    let (w, h) = (canvas.0.max(1) as f32, canvas.1.max(1) as f32);
    let short = |ratio: f32| (f64::from(side) / f64::from(ratio)).floor().max(1.0) as f32;
    let (pw, ph) = if w >= h { (side, short(w / h)) } else { (short(h / w), side) };
    (pw / px, ph / px)
}

/// The tablet app's layer rows' pitch (measured, 2.5 px a unit): a row is 76.5 px tall or its
/// thumbnail's rim box and 16.5 px, whichever is more, with a 3 px line under it (a 4:3 canvas: rows
/// 77 and 76 px, 79.5 px apart; an upright one whose thumbnail is 60 px tall: 83 and 82, 85.5 apart).
/// With the thumbnails' box of `cols` (the phone layout's: 92 + 6 + 16.5 px, a 116 px row, measured;
/// its least as the tablet's in units, GUESS).
pub(crate) fn tablet_row_pitch(canvas: (u32, u32), cols: RowCols) -> f32 {
    let (_, h) = tablet_thumb(canvas, cols.thumb_box);
    (h + 2.0 * cols.rim + 16.5 / 2.5).max(76.5 / 2.5) + cols.line
}

/// Where a layer list's rows stand: `pitch` apart from `top`, each a line short of the next. The
/// tablet app's on whole device pixels (measured: 79.5 px apart, rows 77 and 76 px tall, the half
/// pixel going to the row above), the list scrolled by whole pixels too.
#[derive(Clone, Copy, Debug)]
struct RowsAt {
    x: f32,
    top: f32,
    w: f32,
    pitch: f32,
    line: f32,
    snap: bool,
}

impl RowsAt {
    fn new(x: f32, top: f32, w: f32, pitch: f32, cols: RowCols) -> RowsAt {
        let l = super::layout::DEVICE_LINE;
        let top = if cols.tablet { (top / l).round() * l } else { top };
        RowsAt { x, top, w, pitch, line: cols.line, snap: cols.tablet }
    }

    fn edge(self, k: usize) -> f32 {
        let y = self.top + k as f32 * self.pitch;
        if self.snap { on_device_pixels(y) } else { y }
    }

    /// Row `k`; the desktop's line under it reaches a pixel into the next row (measured at 150 %: a 40 px
    /// fill, its 2 px line, the next row 41 px down).
    fn row(self, k: usize) -> R {
        let y = self.edge(k);
        let over = if self.snap { 0.0 } else { self.line / 2.0 };
        R::new(self.x, y, self.w, self.edge(k + 1) - self.line + over - y)
    }
}

/// `v` (units) on the nearest device pixel of the tablet's (2.5 px a unit), a half going up.
fn on_device_pixels(v: f32) -> f32 {
    let l = super::layout::DEVICE_LINE;
    (v / l + 0.5 + 1e-3).floor() * l
}

/// The tablet app's thumbnail from the row's own part's left (+ 4 units, as the desktop's): 18 px
/// after the part begins (measured), centred in the row.
const TABLET_THUMB_IN: f32 = 18.0 / 2.5 - 4.0;
/// The tablet app's thumbnail checker's squares (measured: 10 px, 2.5 px a unit).
pub(crate) const TABLET_THUMB_CELL: f32 = 10.0 / 2.5;
/// The desktop's thumbnail checker's squares (measured at 150 %: 6 px, under Smallest and Largest).
pub(crate) const DESKTOP_THUMB_CELL: f32 = 6.0 / 1.5;
/// The tablet app's text after the thumbnail's rim (measured: the ink 22 px after it; our face's
/// first figure sits 0.7 px into its box).
const TABLET_TEXT_AFTER: f32 = 21.3 / 2.5;
/// The tablet app's paper mark (measured): a white 45 px square with a one-px `#222222` rim, 30 px
/// after the thumbnail, 7 px under the row's top, its page `#4D4D4D`; "Paper" 9 px after it.
const TABLET_PAPER_MARK: f32 = 45.0 / 2.5;
const TABLET_PAPER_MARK_AFTER: f32 = 30.0 / 2.5;
const TABLET_PAPER_MARK_DOWN: f32 = 7.0 / 2.5;
const TABLET_PAPER_INK: u32 = 0x4D4D4D;
const TABLET_PAPER_TEXT_AFTER: f32 = 8.3 / 2.5;

/// The result's row while Convert to lines and tones is open (measured): lit, an empty box in
/// the eye's column, the editing pen, an empty (checked) thumbnail and "100 % Normal" with no
/// name under it.
/// The tablet app's drag handle at a layer row's right (measured on the tablet, 2.5 px a unit: three
/// `#222222` lines 16 px across and 3 px tall, 33, 40 and 48 px under the row's top, their right
/// 17 px in from the row's).
const LAYER_HANDLE: u32 = 0x222222;
/// The tablet app's marks in a row (measured on the paper's lock: ink 25 x 33 px, 2341-2365 x 557-589
/// in the row 544-619 ending at 2437, so its middle 83.5 px from the row's right and 29.5 px under
/// its top, left of the handle); the lock's ink height, and how much of its drawing our tall
/// lock's ink spans down (3 to 21 of 24; across 13.6, the measured 25 px).
const TABLET_MARK_FROM: f32 = 83.5 / 2.5;
const TABLET_MARK_DOWN: f32 = 29.5 / 2.5;
pub(crate) const TABLET_LOCK_MARK: f32 = 33.0 / 2.5;
pub(crate) const LOCK_MARK_INK: f32 = 18.0 / 24.0;

/// The tablet app's row mark `icon` with its middle at (cx, cy): its lock our tall one, as tall as
/// measured; the others as the desktop's.
fn tablet_mark(out: &mut Out, icon: Icon, (cx, cy): (f32, f32), th: &Theme) {
    let b = R::new(cx - 7.0, cy - 7.0, 14.0, 14.0);
    if icon == Icon::Lock {
        out.icon(b, Icon::LockMark, TABLET_LOCK_MARK / (super::draw::GLYPH_SCALE * LOCK_MARK_INK), th.icon);
    } else {
        out.icon(b, icon, 13.0, th.icon);
    }
}
const LAYER_HANDLE_FROM: f32 = 33.0 / 2.5;

pub(super) fn layer_handle(out: &mut Out, rr: R, th: &Theme) {
    // centred in the row (measured: 3 px higher in a 77 px row than in an 83 px one)
    let down = (rr.h * 2.5 - 83.0) / 2.0;
    for top in [33.0, 40.0, 48.0] {
        out.rect(
            R::new(rr.right() - LAYER_HANDLE_FROM, rr.y + (top + down) / 2.5, 16.0 / 2.5, 3.0 / 2.5),
            shade(th, LAYER_HANDLE, th.divider),
        );
    }
}

fn pending_row(out: &mut Out, rr: R, indent: f32, cols: RowCols, shape: Option<(f32, f32)>, th: &Theme) {
    let body = R::new(rr.x + cols.body(), rr.y, rr.w - cols.body(), rr.h);
    out.rect(body, th.chosen_row);
    layer_row_lines(out, rr, cols, th);
    let boxed = |x: f32| R::new(x + (cols.target - TICK_BOX) / 2.0, rr.y + (rr.h - TICK_BOX) / 2.0, TICK_BOX, TICK_BOX);
    tick_box(out, boxed(rr.x + (cols.eye - cols.target) / 2.0), th.tick_box);
    out.icon(R::new(rr.x + cols.eye + cols.line, rr.y, cols.target, rr.h), Icon::PenEdit, 15.0, th.icon);
    let x = body.x + 4.0 + indent;
    let thumb = layer_thumb(x, rr, shape, cols);
    out.rect(thumb, LAYER_THUMB_RIM);
    out.checker(thumb.inset(cols.rim), 4.0, th.checker_a, th.checker_b);
    let tx = if cols.tablet { thumb.right() + TABLET_TEXT_AFTER } else { cols.text_from(x) };
    out.text(
        R::new(tx, rr.y + 2.0, rr.right() - tx - 2.0, 15.0),
        "100 %Normal",
        if cols.tablet { TEXT - 1.0 } else { super::layout::sub_tool_text() },
        if cols.tablet { th.text_chosen } else { th.text },
        Align::Left,
    );
}

/// A thumbnail's rim: dark, the tablet app's in the light interface the rows' lines' grey (measured on
/// the phone: `#AEAEAE`, a chosen one's frame `#1E1E1E`).
fn thumb_rim(cols: RowCols, th: &Theme) -> u32 {
    if cols.tablet { shade(th, LAYER_THUMB_RIM, th.divider) } else { LAYER_THUMB_RIM }
}

/// The chosen layer's (or paper's) light frame round its thumbnail: 2 px outside the rim (measured;
/// the tablet's 3 px wide, 2 px outside the rim).
fn thumb_frame(out: &mut Out, thumb: R, cols: RowCols, th: &Theme) {
    let c = if cols.tablet { shade(th, LAYER_THUMB_FRAME, 0x1E1E1E) } else { LAYER_THUMB_FRAME };
    out.outline(thumb.inset(-2.0), c, cols.rim, 0.0);
}

/// A row's two text lines (top, height): the desktop's under the row's top with Small's thumbnails, a
/// taller row's first line moved down a quarter of what it gained and its second all of it but a pixel
/// (measured at 150 %: Large's 4 px taller rows 1 and 3 px, Largest's 58 px 15 and 57), with none
/// (None) the name alone centred (its ink's middle 20 px down a 40 px row); the tablet app's each
/// centred a little in from its half of the row (measured: the capitals' middles h / 4 + 3.5 px and
/// 3 h / 4 - 3 px down, in 77 and 83 px rows).
fn text_lines(rr: R, cols: RowCols) -> [(f32, f32); 2] {
    if cols.phone() {
        // (measured: the capitals' middles 31.5 px down and 21.5 px up from the foot)
        return [(rr.y + 31.5 / 2.57 - 7.5, 15.0), (rr.bottom() - 21.5 / 2.57 - 8.0, 16.0)];
    }
    if cols.tablet {
        return [(rr.y + rr.h / 4.0 + 3.5 / 2.5 - 7.5, 15.0), (rr.y + rr.h * 0.75 - 3.0 / 2.5 - 8.0, 16.0)];
    }
    if cols.thumbs == ThumbSize::None {
        return [(rr.y, 15.0), (rr.y + 6.0, 16.0)];
    }
    let gained = cols.taller();
    [(rr.y + 2.0 + gained / 4.0, 15.0), (rr.y + 16.0 + (gained - 1.0 / 1.5).max(0.0), 16.0)]
}

/// A layer row's lines: under it, and after the eye and the editing columns.
fn layer_row_lines(out: &mut Out, rr: R, cols: RowCols, th: &Theme) {
    out.rect(R::new(rr.x, rr.bottom(), rr.w, cols.line), th.divider);
    out.rect(R::new(rr.x + cols.eye, rr.y, cols.line, rr.h), th.divider);
    out.rect(R::new(rr.x + cols.eye + cols.line + cols.target, rr.y, cols.line, rr.h), th.divider);
}

/// A radio list's lines apart (measured 31 px at 150 %).
const RADIO_PITCH: f32 = 31.0 / 1.5;
/// A light's ball and its row, a button that does its work, an object list row's buttons (ours).
const BALL: f32 = 64.0;
pub(super) const BALL_ROW: f32 = 72.0;
const PUSH: (f32, f32) = (40.0, 24.0);
const ENTRY_CELL: f32 = 22.0;

/// A layer row's thumbnail box from its left `x` at the thumbnails' size in `cols` (measured: Small's
/// 34 × 26 px at 150 % with its rim, 12 px under the row's top, 3 px in; the others' in
/// [`ThumbSize::box_px`], Largest's down the canvas's shape). The tablet app's: the canvas's shape
/// (`shape`, its picture's size) in its rim, centred in the row.
fn layer_thumb(x: f32, rr: R, shape: Option<(f32, f32)>, cols: RowCols) -> R {
    if let Some((w, h)) = shape {
        let (w, h) = (w + 2.0 * TABLET_COLS.rim, h + 2.0 * TABLET_COLS.rim);
        // centred in the row on whole pixels (measured: 14 px down a 77 px row, 13 down a 76)
        return R::new(x + TABLET_THUMB_IN, rr.y + on_device_pixels((rr.h - h) / 2.0), w, h);
    }
    let (w, h, down) = cols.thumb_box_px();
    R::new(x + 2.67, rr.y + down / 1.5, w / 1.5, h / 1.5)
}

/// Thumbnail size None's sheet drawn in its white box (measured `#4D4D4D`), and its folded corner's
/// back (measured `#D2D2D2`).
const NO_THUMB_SHEET: u32 = 0x4D4D4D;
const NO_THUMB_FOLD: u32 = 0xD2D2D2;

/// Thumbnail size None's sheet in `r` (measured at 150 %: 21 px square 3 px in from its box's edge,
/// its line 1.5 px and rounded 3.5 px, its lower left corner folded over along a crease from 9 px up
/// its left side to 9 px along its foot, the fold's back light grey).
fn no_thumb_sheet(out: &mut Out, r: R) {
    let px = 1.0 / 1.5;
    let (line, fold) = (1.5 * px, 9.0 * px);
    let (x, b) = (r.x, r.bottom());
    // the fold's back: a band along the crease as deep as the corner, cut to the sheet's inside
    out.clip(r.inset(line));
    let q = fold / 4.0;
    out.line(x - q, b - fold + q, x + fold - q, b + q, NO_THUMB_FOLD, fold / std::f32::consts::SQRT_2);
    out.unclip();
    out.outline(r, NO_THUMB_SHEET, line, 3.5 * px);
    out.line(x, b - fold, x + fold, b, NO_THUMB_SHEET, line);
}

/// The thumbnails' dark rim (2 px) and the chosen layer's light frame (measured).
const THUMB_RIM: f32 = 4.0 / 3.0;
const LAYER_THUMB_RIM: u32 = 0x222222;
const LAYER_THUMB_FRAME: u32 = 0xE6E6E6;

/// The Quick Mask's mark beside its thumbnail (measured on the phone: its picture #BC32A3).
pub(super) const QUICK_MASK_MARK: u32 = 0xBC32A3;
/// The layer rows' bars (measured): clipped to the layer below (grey when that is a correction
/// layer), a draft layer.
const LAYER_CLIP_BAR: u32 = 0xE68080;
const LAYER_CLIP_BAR_IDLE: u32 = 0xC0C0C0;
const LAYER_DRAFT_BAR: u32 = 0x96DCF0;

/// The layer rows' tick (measured `#B2B2B2`), the empty tick box's side (17 px at 150 %), and the
/// red of a dragged row's landing place.
const LAYER_TICK: u32 = 0xB2B2B2;
pub(super) const TICK_BOX: f32 = 17.0 / 1.5;
const LAYER_DROP: u32 = 0xFF0000;

/// The empty tick box `b` (17 px at 150 %) in `rgb`: a 2 px rim in whole pixels, its corners rounded
/// as measured (see [`super::theme::TICK_ROUNDING`]).
pub(super) fn tick_box(out: &mut Out, b: R, rgb: u32) {
    let p = b.w / 17.0;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(b.x + x * p, b.y + y * p, w * p, h * p);
    for side in [
        at(3.0, 0.0, 11.0, 1.0),
        at(1.0, 1.0, 15.0, 1.0),
        at(1.0, 15.0, 15.0, 1.0),
        at(3.0, 16.0, 11.0, 1.0),
        at(0.0, 3.0, 1.0, 11.0),
        at(1.0, 2.0, 1.0, 13.0),
        at(15.0, 2.0, 1.0, 13.0),
        at(16.0, 3.0, 1.0, 11.0),
    ] {
        out.rect(side, rgb);
    }
    let [beside, beyond, inside] = super::theme::TICK_ROUNDING;
    let rgb = rgb & 0xFF_FFFF;
    for (x, y, a) in
        [(1.0, 0.0, beside), (0.0, 1.0, beside), (2.0, 0.0, beyond), (0.0, 2.0, beyond), (2.0, 2.0, inside)]
    {
        for (x, y) in [(x, y), (16.0 - x, y), (x, 16.0 - y), (16.0 - x, 16.0 - y)] {
            out.rect_a(at(x, y, 1.0, 1.0), (a << 24) | rgb, 0.0);
        }
    }
}

/// A filled box `b` in `rgb` whose corners are rounded in whole pixels at 150 % (see
/// [`super::theme::NAME_ROUNDING`]): the corner pixel and the two beside it blended.
fn name_box(out: &mut Out, b: R, rgb: u32) {
    let p = 1.0 / 1.5;
    let rgb = rgb & 0xFF_FFFF;
    out.rect(R::new(b.x + p, b.y + p, b.w - 2.0 * p, b.h - 2.0 * p), rgb);
    for side in [
        R::new(b.x + 2.0 * p, b.y, b.w - 4.0 * p, p),
        R::new(b.x + 2.0 * p, b.bottom() - p, b.w - 4.0 * p, p),
        R::new(b.x, b.y + 2.0 * p, p, b.h - 4.0 * p),
        R::new(b.right() - p, b.y + 2.0 * p, p, b.h - 4.0 * p),
    ] {
        out.rect(side, rgb);
    }
    let [corner, beside] = super::theme::NAME_ROUNDING;
    for (x, y, a) in [(0.0, 0.0, corner), (1.0, 0.0, beside), (0.0, 1.0, beside)] {
        let (l, t) = (b.x + x * p, b.y + y * p);
        let (r, d) = (b.right() - (x + 1.0) * p, b.bottom() - (y + 1.0) * p);
        for (x, y) in [(l, t), (r, t), (l, d), (r, d)] {
            out.rect_a(R::new(x, y, p, p), (a << 24) | rgb, 0.0);
        }
    }
}

/// The History palette's rows (measured 32 screen px at 150 % with their 1 px divider) and its
/// text's inset.
pub const HISTORY_ROW: f32 = 32.0 / 1.5;
const HISTORY_INSET: f32 = 7.0 / 1.5;

/// The History palette: the document's name (as it began), then each step, oldest first; the
/// state shown chosen, the steps undone greyed under it. A press goes to that state.
fn history(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.list);
    let (done, undone) = e.history_names();
    let current = done.len();
    let rows: Vec<(String, bool)> = std::iter::once((ui.name.clone(), true))
        .chain(done.into_iter().map(|n| (n, true)))
        .chain(undone.into_iter().map(|n| (n, false)))
        .collect();
    let content = rows.len() as f32 * HISTORY_ROW;
    let offset = scroll_list(out, ui, ScrollId::History, r, content, th);
    let width = if content > r.h { r.w - 8.0 } else { r.w };
    for (i, (name, taken)) in rows.iter().enumerate() {
        let y = r.y + i as f32 * HISTORY_ROW - offset;
        if y + HISTORY_ROW < r.y || y > r.bottom() {
            continue;
        }
        // a screen pixel's divider under each (at 150 %)
        let px = 1.0 / 1.5;
        let row = R::new(r.x, y, width, HISTORY_ROW - px);
        if i == current {
            out.rect(row, th.chosen_row);
        }
        let colour = if *taken { th.text } else { th.text_disabled };
        let label = R::new(r.x + HISTORY_INSET, y, width - HISTORY_INSET - 4.0, row.h);
        out.text(label, name.clone(), TEXT, colour, Align::Left);
        out.rect(R::new(r.x, row.bottom(), width, px), th.divider);
        out.hit(row, Hit::HistoryRow(i.min(u16::MAX as usize) as u16));
    }
}

fn layer_property(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    use craftstudiopaint_engine::fills::Expression;
    // measured: the palette on the list's darker grey
    out.rect(r, th.list);
    let layer = e.document().layer(e.layer());
    // the phone's (measured, 2.57 px a unit): the effects by name across the palette, their group's line
    // 15 px down, the expression's 114 px, its list to 138 px short of the right
    let phone = ui.mobile_shown();
    let u = |v: f32| v / 2.57;
    let group = |out: &mut Out, y: f32, title: &str| {
        if phone {
            let (from, w) = (r.x + u(16.0), text_width(title, super::mobile::PALETTE_WORDS));
            out.hline(r.x + u(5.0), from - u(2.0), y, th.separator);
            out.text(R::new(from, y - 9.0, w + 4.0, 18.0), title, TEXT, th.text, Align::Left);
            out.hline(from + w + u(3.0), r.right() - u(4.0), y, th.separator);
            return;
        }
        let w = text_width(title, TEXT);
        out.text(R::new(r.x + 10.0, y - 9.0, w + 4.0, 18.0), title, TEXT, th.text, Align::Left);
        out.hline(r.x + 14.0 + w, r.right() - 6.0, y, th.separator);
    };
    let label = |out: &mut Out, y: f32, text: &str, colour: u32| {
        out.text(R::new(r.x + 16.0, y - 10.0, r.w - 32.0, 20.0), text, TEXT, colour, Align::Left);
    };
    let check = |out: &mut Out, y: f32, on: bool, text: &str| {
        // shown as the reference has it, not built: greyed
        let b = R::new(r.x + 16.0, y - 7.0, 14.0, 14.0);
        out.rect(b, th.field);
        if on {
            out.icon(b, Icon::Check, 13.0, th.icon_disabled);
        }
        out.text(R::new(b.right() + 4.0, y - 10.0, r.w - 50.0, 20.0), text, TEXT, th.text_disabled, Align::Left);
    };
    // a number: its slider under the label, the value and spin arrows at the right (measured)
    let number = |out: &mut Out, ui: &Ui, y: f32, text: &str, i: u8| {
        label(out, y, text, th.text);
        let (min, max) = super::layer_prop_range(i);
        let v = super::layer_prop(e, i);
        let track = R::new(r.x + 37.3, y + 8.0, 117.3, 7.3);
        out.rect(track, th.track);
        let t = if i == 0 { ((v - min) / (max - min)).sqrt() } else { (v - min) / (max - min) };
        out.rect(R::new(track.x, track.y, track.w * t.clamp(0.0, 1.0), track.h), th.track_fill);
        out.hit(
            R::new(track.x - 4.0, track.y - 4.0, track.w + 8.0, track.h + 8.0),
            Hit::Slider(SliderId::LayerProp(i)),
        );
        let field = R::new(r.x + 160.0, y - 2.0, 39.0, 20.0);
        if ui.field.as_ref().is_none_or(|(id, _)| *id != FieldId::LayerProp(i)) {
            out.text(field, format!("{:.*}", usize::from(i == 0), v), TEXT, th.text, Align::Right);
        }
        out.hit(field, Hit::Field(FieldId::LayerProp(i)));
        let spin = R::new(field.right() + 2.0, field.y, 10.0, field.h);
        let (up, down) = spin.split_top(spin.h / 2.0);
        out.icon(up, Icon::ChevronUp, 9.0, th.icon);
        out.icon(down, Icon::ChevronDown, 9.0, th.icon);
        out.hit(up, Hit::Spin(SliderId::LayerProp(i), true));
        out.hit(down, Hit::Spin(SliderId::LayerProp(i), false));
    };
    // the effects: border, layer colour, tone (measured order)
    group(out, r.y + if phone { u(15.0) } else { 10.0 }, "Effect");
    let buttons = R::new(r.right() - 6.0 - 3.0 * 25.0 - 6.0, r.y + 16.0, 3.0 * 25.0 + 6.0, 23.3);
    let buttons = if phone { R::new(r.x + u(38.0), r.y + u(30.0), r.w - u(42.0), u(62.0)) } else { buttons };
    if phone {
        super::dialog::tablet_rimmed(out, buttons, slider_rim(th), slider_fill(th));
    } else {
        out.round(buttons, th.field, 2.0);
    }
    let mut effects = [
        (Icon::Border, Action::Layer(LayerAction::Border), layer.is_some_and(|l| l.border.on), "Border effect"),
        (Icon::LayerColour, Action::Layer(LayerAction::LayerColour), layer.is_some_and(|l| l.colour.on), "Layer color"),
        (Icon::Tone, Action::ToggleTone, layer.is_some_and(|l| l.tone.is_some()), "Tone"),
    ];
    if phone {
        // (its tone in the middle: measured)
        effects.swap(1, 2);
    }
    for (i, (icon, action, on, name)) in effects.into_iter().enumerate() {
        if phone {
            let w = buttons.w / 3.0;
            let b = R::new(buttons.x + i as f32 * w, buttons.y, w, buttons.h);
            if on {
                out.rect(b.inset(super::layout::DEVICE_LINE), th.chosen);
            }
            out.icon(R::new(b.x + u(5.0), b.y, u(40.0), b.h), icon, u(38.0), th.icon);
            out.text(R::new(b.x + u(48.0), b.y, b.w - u(48.0), b.h), name, TEXT, th.text, Align::Left);
            out.hit(b, Hit::Act(action));
            continue;
        }
        let b = R::new(buttons.x + 3.0 + i as f32 * 25.0, buttons.y, 24.0, 23.3);
        if on {
            out.rect(b, th.chosen);
        }
        out.icon(b, icon, 16.0, th.icon);
        out.hit(b, Hit::Act(action));
    }
    let first = r.y + if phone { u(114.0) } else { 51.3 };
    let mut y = first;
    if let Some(l) = layer.filter(|l| l.border.on) {
        // Border effect: its kind (edge; the watercolour edge not built), thickness, colour
        label(out, r.y + 55.3, "Border effect", th.text);
        let kinds = R::new(r.right() - 6.0 - 2.0 * 25.0 - 4.0, r.y + 44.0, 2.0 * 25.0 + 4.0, 22.7);
        out.round(kinds, th.field, 2.0);
        out.rect(R::new(kinds.x + 2.0, kinds.y, 24.0, kinds.h), th.chosen);
        out.icon(R::new(kinds.x + 2.0, kinds.y, 24.0, kinds.h), Icon::Border, 15.0, th.icon);
        out.icon(R::new(kinds.x + 27.0, kinds.y, 24.0, kinds.h), Icon::Tone, 15.0, th.icon_disabled);
        number(out, ui, r.y + 78.0, "Thickness of edges", 0);
        label(out, r.y + 110.0, "Edge color", th.text);
        let sw = R::new(r.x + 89.3, r.y + 100.0, 114.0, 20.7);
        out.rect(sw, th.button_rim);
        out.rect(sw.inset(1.0), l.border.colour.rgb_hex());
        let take = R::new(sw.right() + 3.3, sw.y, 21.3, sw.h);
        out.round(take, th.field, 2.0);
        out.icon(take, Icon::ToolFill, 15.0, th.icon);
        out.hit(take, Hit::Act(Action::BorderMainColour));
        check(out, r.y + 136.0, true, "Reflect opacity");
        check(out, r.y + 158.7, false, "Anti-aliasing on border effect");
        y = r.y + 180.0;
    } else {
        // the effects' own rows: layer colour and tone
        let mut yy = r.y + 51.3;
        if let Some(l) = layer.filter(|l| l.colour.on) {
            label(out, yy + 4.0, "Layer color", th.text);
            let sw = R::new(r.right() - 64.0, yy - 4.0, 24.0, 17.0);
            out.rect(sw, l.colour.main.rgb_hex());
            out.outline(sw, th.splitter, 1.0, 0.0);
            let sw2 = R::new(sw.right() + 8.0, sw.y, 24.0, 17.0);
            out.rect(sw2, l.colour.sub.rgb_hex());
            out.outline(sw2, th.splitter, 1.0, 0.0);
            yy += 28.0;
        }
        if let Some(tone) = layer.and_then(|l| l.tone) {
            label(out, yy + 4.0, &format!("Frequency  {:.1}    Angle  {:.0}", tone.frequency, tone.angle), th.text);
            yy += 28.0;
            // Reflect layer opacity: a working tick (the layer's opacity shrinks the dots)
            let b = R::new(r.x + 16.0, yy - 7.0, 14.0, 14.0);
            out.rect(b, th.field);
            if tone.reflect_opacity {
                out.icon(b, Icon::Check, 13.0, th.icon);
            }
            let row = R::new(b.x, b.y - 3.0, r.w - 32.0, 20.0);
            out.text(
                R::new(b.right() + 4.0, yy - 10.0, r.w - 50.0, 20.0),
                "Reflect layer opacity",
                TEXT,
                th.text,
                Align::Left,
            );
            out.hit(row, Hit::Act(Action::ToneReflectOpacity));
            yy += 24.0;
        }
        y = y.max(yy);
    }
    // the expression colour: colour, grey, black and white (measured)
    let expression = layer.map_or(Expression::Colour, |l| l.expression);
    let previewed = expression != Expression::Colour && !layer.is_some_and(|l| l.expression_kept);
    group(out, y, if previewed { "Expression color (preview)" } else { "Expression color" });
    let field = if phone {
        R::new(r.x + u(38.0), y + u(19.0), r.w - u(176.0), u(62.0))
    } else {
        R::new(r.x + 16.0, y + 10.0, 161.3, 23.3)
    };
    if phone {
        super::dialog::tablet_rimmed(out, field, slider_rim(th), slider_fill(th));
    } else {
        out.round(field, th.field, 2.0);
    }
    let name = Expression::NAMES.get(expression.index()).copied().unwrap_or("Color");
    out.text(R::new(field.x, field.y, field.w - 18.0, field.h), name, TEXT, th.text, Align::Centre);
    out.icon(R::new(field.right() - 18.0, field.y, 16.0, field.h), Icon::ChevronDown, 12.0, th.icon);
    out.hit(field, Hit::Choice(ChoiceId::Expression));
    let mut y = y + 46.0;
    if expression != Expression::Colour {
        // which shows (black, white): live on black and white, each switched by its button; on
        // grey drawn on and still
        let shows = match expression {
            Expression::Mono { black, white, .. } => Some([black, white]),
            _ => None,
        };
        for (k, colour) in [0x000000u32, 0xFFFFFF].into_iter().enumerate() {
            let b = R::new(field.right() + 2.0 + k as f32 * 24.0, field.y, 22.0, field.h);
            let on = shows.is_none_or(|s| s.get(k).copied().unwrap_or(true));
            out.rect(b, if on { th.chosen } else { th.field });
            out.rect(b.inset(5.0), colour);
            if shows.is_some() {
                out.hit(b, Hit::Act(Action::ExpressionShows(k as u8)));
            }
        }
        if let Expression::Mono { .. } = expression {
            number(out, ui, y + 4.0, "Color threshold", 1);
            number(out, ui, y + 32.0, "Alpha threshold", 2);
            check(out, y + 58.0, true, "Reflect layer opacity");
            y += 72.0;
        }
        let apply = R::new(r.x + 34.0, y - 4.0, 197.3, 22.0);
        out.round(apply, th.field, 2.0);
        let live = e.can_keep_expression();
        out.text(
            apply,
            "Apply expression color of preview",
            TEXT,
            if live { th.text } else { th.text_disabled },
            Align::Centre,
        );
        if live {
            out.hit(apply, Hit::Act(Action::Layer(LayerAction::KeepExpression)));
        }
        y += 30.0;
    }
    if let Some(text) = layer.and_then(|l| l.text.as_ref()) {
        group(out, y + 9.0, "Text");
        let f = R::new(r.x + 10.0, y + 22.0, r.w - 20.0, 24.0);
        out.rect(f, th.list);
        out.outline(f, th.splitter, 1.0, 0.0);
        if ui.field.as_ref().is_none_or(|(id, _)| *id != FieldId::LayerText) {
            let first = text.text.lines().next().unwrap_or("").to_owned();
            out.text(R::new(f.x + 5.0, f.y, f.w - 8.0, f.h), first, TEXT, th.text, Align::Left);
        }
        out.hit(f, Hit::Field(FieldId::LayerText));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slots_hold_the_tools_in_the_measured_order() {
        let names: Vec<&str> = SLOTS.iter().map(|s| s.name).collect();
        assert_eq!(&names[1..9], &["Pen", "Sketch", "Brush", "Eraser", "Airbrush", "Decoration", "Blend", "Liquify"]);
        assert_eq!((names[0], names.last()), ("Downloads", Some(&"Eyedropper")));
        // separators after the downloads, Liquify and Gradient
        let ends: Vec<usize> = SLOTS.iter().enumerate().filter(|(_, s)| s.group_end).map(|(i, _)| i).collect();
        assert_eq!(ends, vec![0, 8, 12]);
        // every brush tool of the default set has its slot
        for t in craftstudiopaint_engine::tools::ToolSet::defaults().tools {
            assert!(SLOTS.iter().any(|s| s.tool == Some(t.name.as_str())), "{}", t.name);
        }
        assert_eq!(SLOTS[slot_of_tool("Sketch") as usize].name, "Sketch");
        assert_eq!(slot_mode(19), ToolMode::Hand);
        assert_eq!(slot_sub_mode(19, 1), ToolMode::Rotate);
        assert_eq!(slot_sub_mode(20, 0), ToolMode::Eyedropper);
        assert_eq!(crate::colours::BASIC.len() % 8, 0);
        // the correct line tool's built sub tools, in the measured order
        assert_eq!(
            CORRECT_SUBS.map(|s| s.0),
            [
                "Control point",
                "Pinch vector line",
                "Simplify vector line",
                "Connect vector lines",
                "Adjust line width",
                "Redraw vector line",
                "Redraw vector line width"
            ]
        );
        let correct = SLOTS.iter().position(|s| s.name == "Correct line").unwrap() as u8;
        assert_eq!(slot_sub_mode(correct, 2), ToolMode::Correct(2));
        assert_eq!(slot_sub_mode(correct, 9), ToolMode::Correct(6));
    }
}
