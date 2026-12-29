//! The phone layout (measured on a phone at 2.57 px a unit, the unit 1.25 of the system's dp): an
//! edit bar down the left (the main menu, the tool switch, three tools, the brush size and the
//! opacity with their sliders), along the foot a palette bar over a command bar with the colour
//! discs at their left under the edit bar, and the canvas window between them. A palette bar
//! button pops its palette up over the canvas, from the edit bar to the right edge above the palette
//! bar; the main menu fills the screen under the edit bar's first button ([`menu`]). On its side (a
//! window wider than tall) the two bars run down the right, the command bar outside, the brush's
//! bubbles stand over the colour discs without their sliders, and a palette pops up at the canvas's
//! right.

pub(super) mod bar_page;
pub(super) mod colour_page;
mod export_page;
pub(super) mod fade;
pub(super) mod form;
pub mod menu;
mod modifier_page;
pub(super) mod new_page;
pub mod page;
mod prefs_page;
pub(super) mod shortcut_page;
pub(super) mod slider;
pub(super) mod tool_page;

use super::Ui;
use super::bar_settings::Bar;
use super::draw::{Align, Out, R, Shape};
use super::hits::{Action, Hit, SliderId};
use super::icons::Icon;
use super::layout::Palette;
use super::palettes;
use super::theme::{Theme, ThemeKind};
use crate::commands::Command;
use crate::editor::Editor;
use crate::touch::{ToolMode, Touches};

/// The measured phone's pixels a unit.
pub const PX: f32 = 2.57;
/// A unit in the system's dp on a phone (one on a tablet): 2.57 px a unit on a 2.056 px a dp screen.
pub const UNIT_DP: f32 = 1.25;

/// `v` of the measured phone's pixels in units.
const fn px(v: f32) -> f32 {
    v / PX
}

/// The edit bar with its line (measured: 77 px of the bar, a 1 px line).
pub const EDIT_BAR: f32 = px(78.0);
/// The palette bar with the line along its top, and the command bar under it (measured: a 1 px line,
/// 77 px and 77 px).
pub const PALETTE_BAR: f32 = px(78.0);
pub const COMMAND_BAR: f32 = px(77.0);
/// A bar's buttons: the first one's middle this far in from the bar's left, the next ones this far
/// apart (measured: 113, 185, ... 689 px with the bars from 78).
pub const BAR_FIRST: f32 = px(35.0);
pub const BAR_STEP: f32 = px(72.0);
/// The chosen palette's button's box (measured 60 x 65 px, `#F0F0F0` in a 1 px `#B8B8B8` rim).
pub const BAR_BOX: (f32, f32) = (px(60.0), px(65.0));
/// The bars' icons (ours fitted to the measured ink: the layer palette's 39 x 45 px, Save's 41 x 47) and
/// the command bar's back arrow, which is drawn larger (its ink 23 x 41 px).
pub const BAR_ICON: f32 = px(42.5);
pub const BACK_ICON: f32 = px(70.0);
/// The edit bar's buttons: the first one's middle under the bar's top, the next ones this far apart
/// (measured: 122.5, 197, 270.5, 343, 415 and 490.5 px from the top at 85).
pub const EDIT_FIRST: f32 = px(37.5);
pub const EDIT_STEP: f32 = px(73.6);
/// The edit bar's icons (their ink about 47 px) and the main menu button's box (measured 57 x 54 px,
/// 9 px in and 11 px down, `#F5F5F5`).
pub const EDIT_ICON: f32 = px(48.0);
pub const MENU_BOX: [f32; 4] = [px(9.0), px(11.0), px(57.0), px(54.0)];
/// The tool in hand's square (measured 72 px from 2 px in, `#BDCFE3`).
pub const TOOL_SQUARE: f32 = px(72.0);
pub const TOOL_SQUARE_IN: f32 = px(2.0);
/// The size and opacity bubbles (measured: 62 px across, their middles 38 px in) and their words
/// (two lines, their middles 14 px over and under the bubble's).
pub const BUBBLE: f32 = px(31.0);
pub const BUBBLE_X: f32 = px(38.0);
pub const BUBBLE_TEXT: f32 = px(20.5);
pub const BUBBLE_LINE: f32 = px(14.0);
/// The sliders under the bubbles (measured on a 2155 px edit bar: the size's bubble 460-521 px, its
/// track 558-1231, the opacity's bubble 1281-1342, its track 1379-2052, 33 px left over the palette
/// bar): the gap under a bubble, between a track and the next bubble and under the last track; the
/// tracks share what is left.
pub const UNDER_BUBBLE: f32 = px(37.0);
pub const BETWEEN: f32 = px(50.0);
pub const UNDER_TRACK: f32 = px(33.0);
/// A track's empty groove and filled part (measured 10 and 15 px across) and its knob (44 px).
pub const GROOVE: f32 = px(10.0);
pub const TRACK: f32 = px(15.0);
pub const KNOB: f32 = px(22.0);
/// The colour discs (measured: the main one 26 px in radius in a 6 px ring of the focus colour, its
/// middle 37.5 px in and 46.5 px down the palette bar's row with its line; the sub colour's 22 px with
/// its middle at (30, 33) px in the command bar's cell, the clear colour's checker 21.7 px at (46.7,
/// 48)).
pub const MAIN_DISC: f32 = px(26.0);
pub const MAIN_RING: f32 = px(6.0);
pub const MAIN_X: f32 = px(37.5);
pub const MAIN_Y: f32 = px(46.5);
pub const SUB_DISC: (f32, f32, f32) = (px(30.0), px(33.0), px(22.0));
pub const CLEAR_DISC: (f32, f32, f32) = (px(46.7), px(48.0), px(21.7));
/// The work only button (measured: a 55 x 57 px box of white at a third, 10 px under the canvas
/// window's top, 11 px in from its right; its arrows' ink 37 px).
pub const WORK_ONLY: [f32; 4] = [px(11.0), px(10.0), px(55.0), px(57.0)];
pub const WORK_ONLY_ICON: f32 = px(40.0);
const WORK_ONLY_FILL: u32 = 0x57FF_FFFF;
/// The phone on its side (measured): the command bar's width; the first palette button's and the first command
/// button's middles under the bars' top; the size's and the opacity's bubbles' middles over the foot.
pub const SIDE_COMMAND_BAR: f32 = px(78.0);
pub const SIDE_PALETTE_FIRST: f32 = px(35.5);
pub const SIDE_COMMAND_FIRST: f32 = px(114.5);
pub const SIDE_BUBBLES: [f32; 2] = [px(252.0), px(180.5)];
/// The slider a press on a bubble brings up there, as tall as the canvas window (measured): its panel's width
/// with its line, its track's middle in from the panel's left and gap at both ends; the four steps' middles over
/// the panel's top, in from its left, and their pictures' size.
pub const SIDE_SLIDER: [f32; 3] = [px(185.0), px(55.0), px(92.0)];
pub const SIDE_STEPS: ([f32; 4], f32, f32) = ([px(406.0), px(478.0), px(550.0), px(622.0)], px(128.0), px(44.0));
/// How far a double step's two heads stand from its middle.
const SIDE_DOUBLE: f32 = px(11.0);
/// The panel's shadow over the canvas at its right (measured: fading over 14 px).
const SIDE_SHADOW: f32 = px(14.0);
/// A popped up palette (measured: 769 px tall, 300 units, from the edit bar to the right edge over
/// the palette bar; its strip 51 px: the menu mark's three 22 x 4 px bars 7 px apart, 25 px in; the
/// grab bar 324 x 9 px in the middle; the pin's middle 50 px in from the right).
pub const POPUP: f32 = px(769.0);
/// The least of one its grab bar leaves (measured on a smaller phone: about 385 px; the most is the whole
/// canvas window, GUESS).
pub const POPUP_LEAST: f32 = px(385.0);
pub const STRIP: f32 = px(51.0);
pub const STRIP_MARK: [f32; 4] = [px(25.0), px(22.0), px(4.0), px(7.0)];
pub const GRAB: (f32, f32) = (px(324.0), px(9.0));
pub const PIN_IN: f32 = px(50.0);
pub const PIN_ICON: f32 = px(32.0);
/// A bubble of a tool without a size or an opacity (measured).
const BUBBLE_OFF: u32 = 0x959595;
/// The strip's grey running down a palette's right (measured: 25 px from the palette bar's line up).
pub const POPUP_SIDE: f32 = px(25.0);
/// A popped up palette's words (measured by their ink, 101 px of "Brush Size" and 160 of "Default color
/// set", in our face; laid out for the tablet they are a third larger): every word this size or larger
/// than [`PALETTE_WORDS_FROM`] drawn so.
pub const PALETTE_WORDS: f32 = px(20.6);
const PALETTE_WORDS_FROM: f32 = 10.0;
/// A fitted canvas's gap on the side that binds, screen pixels (measured: the paper 9 and 10 px from
/// the canvas window's top and foot after Reset Display; the tablet app's 10).
pub const FIT_MARGIN_PX: f32 = 10.0;
/// A new canvas's gap at either side as it fills the canvas window's width, screen pixels (measured:
/// a 1080 px canvas 986 px across in a 1001 px window).
pub const FIT_WIDTH_PX: f32 = 7.5;

/// The light theme's own colours where the phone was measured (the dark one takes the theme's).
const TOOL_SQUARE_LIGHT: u32 = 0xBDCFE3;
const MENU_BOX_LIGHT: u32 = 0xF5F5F5;
const FOCUS_LIGHT: u32 = 0x95ADDF;

/// What a palette bar button opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarButton {
    Palette(Palette),
    /// The Timeline palette.
    Timeline,
}

/// The palette bar as shipped, after the main colour (measured): Quick Access, Layer, Layer
/// Properties, Tool Settings, Color Wheel, Color Set, Color History, Material [1].
pub const PALETTE_BUTTONS: [(Icon, BarButton); 8] = [
    (Icon::QuickAccess, BarButton::Palette(Palette::QuickAccess)),
    (Icon::TabLayer, BarButton::Palette(Palette::Layer)),
    (Icon::TabLayerProperty, BarButton::Palette(Palette::LayerProperty)),
    (Icon::TabToolSettings, BarButton::Palette(Palette::ToolSettings)),
    (Icon::TabColourWheel, BarButton::Palette(Palette::ColourWheel)),
    (Icon::TabColourSet, BarButton::Palette(Palette::ColourSet)),
    (Icon::TabColourHistory, BarButton::Palette(Palette::ColourHistory)),
    (Icon::MaterialPattern, BarButton::Palette(Palette::Material(0))),
];

/// The command bar as shipped, after the sub and clear colours (measured): back to the start
/// screen (not built yet), save (lit on a new canvas too, measured), undo, redo, clear, transform,
/// copy, cut, paste. Command Bar Settings changes those after the first (`bar_settings::Bar::Phone`).
pub const COMMAND_BUTTONS: [(Icon, Action); 9] = [
    (Icon::ChevronLeft, Action::NotYet),
    (Icon::SavePicture, Action::Save),
    (Icon::Undo, Action::Cmd(Command::Undo)),
    (Icon::Redo, Action::Cmd(Command::Redo)),
    (Icon::Clear, Action::Clear),
    (Icon::ScaleRotate, Action::Transform(0)),
    (Icon::Copy, Action::Copy),
    (Icon::Cut, Action::Cut),
    (Icon::Paste, Action::Paste),
];

/// The phone's own picture of the command bar's button that does `a`, `icon` for one it doesn't come with.
pub(super) fn phone_picture(icon: Icon, a: Action) -> Icon {
    COMMAND_BUTTONS.iter().skip(1).find(|(_, own)| *own == a).map_or(icon, |(own, _)| *own)
}

/// The edit bar's two tools after the first, as shipped (measured: the selection's lasso, then the
/// operation tool); the first holds the pen at first and then the last other tool taken (GUESS).
pub const FIXED_TOOLS: [&str; 2] = ["Selection area", "Operation"];

/// The phone layout's own state.
#[derive(Clone, Debug, PartialEq)]
pub struct Mobile {
    /// The palette bar button whose palette is popped up.
    pub open: Option<u8>,
    /// The palette popped up that has no button on the bar (chosen in the Window menu); never one with
    /// `open`.
    pub other: Option<Palette>,
    /// The popped up palette's pin: it stays while the canvas is worked on (GUESS: unpinned, a press
    /// on the canvas puts it away).
    pub pinned: bool,
    /// The work only button: the bars hidden, the canvas window the whole screen.
    pub work_only: bool,
    /// The edit bar's first tool (a tool palette slot).
    pub first_tool: u8,
    /// The tool the switch left for the eraser (the switch takes it back).
    pub before_eraser: Option<u8>,
    /// The menu shown as a sheet, with the rows opened in it (none: shut).
    pub menu: Option<menu::Sheet>,
    /// The full page shown last (see `page`), its pop-up slider while open, and the fill of the box being
    /// typed in on it (none: none is).
    pub page: Option<(u8, u8)>,
    pub slider: Option<slider::PageSlider>,
    pub typed_fill: Option<u32>,
    /// The slider up beside the edit bar with the phone on its side (0 the brush size, 1 the opacity).
    pub bubble: Option<u8>,
    /// A palette or a menu coming up.
    pub fade: fade::Fade,
    /// The tool page shown over the whole screen (a press on the tool in hand opens it).
    pub tool_page: Option<tool_page::ToolPage>,
    /// How large a palette pops up, as its grab bar was dragged: its height, and its width with the phone on
    /// its side. The same for every palette (measured of two).
    pub popup: [f32; 2],
    /// The width of Select tool's column of tools, and where its divider being dragged would leave it.
    pub tools: f32,
    pub tools_to: Option<f32>,
}

impl Default for Mobile {
    fn default() -> Mobile {
        Mobile {
            open: None,
            other: None,
            pinned: false,
            work_only: false,
            first_tool: palettes::slot_of_tool("Pen"),
            before_eraser: None,
            menu: None,
            page: None,
            slider: None,
            typed_fill: None,
            bubble: None,
            fade: fade::Fade::default(),
            tool_page: None,
            popup: [POPUP; 2],
            tools: tool_page::COLUMN.1,
            tools_to: None,
        }
    }
}

/// Where the phone layout's parts are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The edit bar down the left over the colour cells, its line at its right.
    pub edit_bar: R,
    /// The palette bar with the line along its top, and the command bar under it.
    pub palette_bar: R,
    pub command_bar: R,
    /// The edit bar's column at the palette bar's row (the main colour) and at the command bar's
    /// (the sub and the clear colours).
    pub main_cell: R,
    pub sub_cell: R,
    /// The canvas window inside its lines.
    pub canvas: R,
    /// Where a palette pops up: its strip, then the palette.
    pub popup: R,
    /// The bars run down the right (the phone on its side).
    pub side: bool,
}

/// The parts in `area`, its lines `line` thick (a device pixel); with the bars hidden by the work
/// only button the canvas window takes the whole area; `side`: the phone is on its side; `popup`: how large
/// a palette pops up ([`Mobile::popup`]).
pub fn frame(area: R, work_only: bool, line: f32, side: bool, [high, wide]: [f32; 2]) -> Frame {
    let popped = |canvas: R| {
        if side {
            canvas.split_right(wide.max(POPUP_LEAST).min(canvas.w)).0
        } else {
            canvas.split_bottom(high.max(POPUP_LEAST).min(canvas.h)).0
        }
    };
    if work_only {
        let none = R::new(area.x, area.bottom(), 0.0, 0.0);
        let popup = popped(area);
        return Frame {
            edit_bar: R::new(area.x, area.y, 0.0, area.h),
            palette_bar: none,
            command_bar: none,
            main_cell: none,
            sub_cell: none,
            canvas: area,
            popup,
            side,
        };
    }
    if side {
        let (left, rest) = area.split_left(EDIT_BAR.min(area.w / 4.0));
        let (cells, edit_bar) = left.split_bottom((PALETTE_BAR + COMMAND_BAR).min(area.h / 2.0));
        let (main_cell, sub_cell) = cells.split_top(cells.h / 2.0);
        let (command_bar, rest) = rest.split_right(SIDE_COMMAND_BAR.min(area.w / 4.0));
        let (palette_bar, rest) = rest.split_right(PALETTE_BAR.min(area.w / 4.0));
        let canvas = R::new(rest.x, rest.y + line, rest.w, (rest.h - line).max(1.0));
        let popup = popped(canvas);
        return Frame { edit_bar, palette_bar, command_bar, main_cell, sub_cell, canvas, popup, side };
    }
    let foot = (PALETTE_BAR + COMMAND_BAR).min(area.h / 2.0);
    let (lower, upper) = area.split_bottom(foot);
    let (cells, bars) = lower.split_left(EDIT_BAR.min(area.w / 2.0));
    let (palette_bar, command_bar) = bars.split_top(foot - COMMAND_BAR.min(foot / 2.0));
    let (main_cell, sub_cell) = cells.split_top(palette_bar.h);
    let (edit_bar, rest) = upper.split_left(EDIT_BAR.min(area.w / 2.0));
    // the window's lines along its top and down its right
    let canvas = R::new(rest.x, rest.y + line, (rest.w - line).max(1.0), (rest.h - line).max(1.0));
    let popup = popped(canvas);
    Frame { edit_bar, palette_bar, command_bar, main_cell, sub_cell, canvas, popup, side }
}

/// A device pixel in units.
pub(crate) fn line(ui: &Ui) -> f32 {
    1.0 / ui.density.max(0.01)
}

/// The phone layout's frame as it stands.
pub(crate) fn frame_of(ui: &Ui) -> Frame {
    frame(ui.area, ui.mobile.work_only, line(ui), ui.on_its_side(), ui.mobile.popup)
}

/// The middle of the palette bar's button `i` (or the command bar's) in `bar`; down a bar on the phone's side.
pub fn button_rect(bar: R, i: usize) -> R {
    if bar.h > bar.w {
        return side_button(bar, SIDE_PALETTE_FIRST, i);
    }
    let x = bar.x + BAR_FIRST + i as f32 * BAR_STEP;
    R::new(x - BAR_STEP / 2.0, bar.y, BAR_STEP, bar.h)
}

/// The command bar's button `i` in `bar`: down the phone's side under the work only button.
pub fn command_rect(bar: R, i: usize) -> R {
    if bar.h > bar.w { side_button(bar, SIDE_COMMAND_FIRST, i) } else { button_rect(bar, i) }
}

fn side_button(bar: R, first: f32, i: usize) -> R {
    R::new(bar.x, bar.y + first + (i as f32 - 0.5) * BAR_STEP, bar.w, BAR_STEP)
}

/// The panel and the track of the slider a bubble's press brings up on the phone's side.
pub fn side_slider(f: &Frame) -> (R, R) {
    let [w, mid, ends] = SIDE_SLIDER;
    let b = R::new(f.canvas.x, f.canvas.y, w.min(f.canvas.w), f.canvas.h);
    (b, R::new(b.x + mid - TRACK / 2.0, b.y + ends, TRACK, (b.h - 2.0 * ends).max(1.0)))
}

/// The edit bar's button `i` (0 the main menu, 1 the switch, 2 to 4 the tools), as wide as the bar.
pub fn edit_rect(bar: R, i: usize) -> R {
    let y = bar.y + EDIT_FIRST + i as f32 * EDIT_STEP;
    R::new(bar.x, y - EDIT_STEP / 2.0, bar.w, EDIT_STEP)
}

/// The size's and the opacity's bubbles' middles and their tracks in edit bar `bar`.
pub fn sliders(bar: R) -> [(f32, R); 2] {
    let y0 = bar.y + EDIT_FIRST + 5.0 * EDIT_STEP;
    let top = y0 - BUBBLE;
    let fixed = 2.0 * (2.0 * BUBBLE + UNDER_BUBBLE) + BETWEEN + UNDER_TRACK;
    let track = ((bar.bottom() - top - fixed) / 2.0).max(px(40.0));
    let x = bar.x + BUBBLE_X - TRACK / 2.0;
    let size = R::new(x, y0 + BUBBLE + UNDER_BUBBLE, TRACK, track);
    let y1 = size.bottom() + BETWEEN + BUBBLE;
    let opacity = R::new(x, y1 + BUBBLE + UNDER_BUBBLE, TRACK, track);
    [(y0, size), (y1, opacity)]
}

/// The edit bar's tools: the first one, then the two as shipped (tool palette slots).
pub fn edit_tools(ui: &Ui) -> [u8; 3] {
    let [a, b] = FIXED_TOOLS.map(slot_named);
    [ui.mobile.first_tool, a, b]
}

/// The tool palette slot named `name`.
fn slot_named(name: &str) -> u8 {
    palettes::SLOTS.iter().position(|s| s.name == name).unwrap_or(0) as u8
}

/// The eraser's slot.
pub fn eraser_slot() -> u8 {
    slot_named("Eraser")
}

/// The palette bar's buttons for the canvas in `e`: those as shipped, then the Timeline palette's
/// while the canvas has a timeline (measured: the reference ships without it, Palette Bar Settings
/// adding it at the bar's end; GUESS, until that dialog is built: shown with a timeline).
pub fn bar_buttons(e: &Editor) -> Vec<(Icon, BarButton)> {
    let mut v = PALETTE_BUTTONS.to_vec();
    if e.timeline().is_some() {
        v.push((Icon::Timeline, BarButton::Timeline));
    }
    v
}

/// What the palette bar button `i` pops up.
pub fn bar_button(e: &Editor, i: u8) -> Option<BarButton> {
    bar_buttons(e).get(usize::from(i)).map(|b| b.1)
}

/// What is popped up: a palette bar button's palette, or one chosen in the Window menu.
fn popped(ui: &Ui, e: &Editor) -> Option<BarButton> {
    let other = ui.mobile.other.map(BarButton::Palette);
    ui.mobile.open.and_then(|i| bar_button(e, i)).or(other)
}

/// The colours drawn with: the theme's, the light one's measured on the phone where they differ.
struct Look {
    tool_square: u32,
    menu_box: u32,
    focus: u32,
    /// The size bubble (measured `#4D4D4D` in the light theme; the dark one's readouts' grey).
    bubble: u32,
}

fn look(ui: &Ui, th: &Theme) -> Look {
    match ui.theme {
        ThemeKind::Light => {
            Look { tool_square: TOOL_SQUARE_LIGHT, menu_box: MENU_BOX_LIGHT, focus: FOCUS_LIGHT, bubble: th.track_fill }
        }
        ThemeKind::Dark => Look { tool_square: th.chosen, menu_box: th.hover, focus: th.focus, bubble: th.readout },
    }
}

/// Draws the phone layout's bars, the canvas window's lines and overlay, a popped up palette and the
/// main menu.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, t: &Touches, th: &Theme) {
    ui.mobile_tool_taken();
    ui.follow_fade();
    let f = frame_of(ui);
    let l = line(ui);
    let lk = look(ui, th);
    // the canvas window's lines (the edit bar's and the palette bar's own run along its left and foot)
    if !ui.mobile.work_only {
        out.rect(R::new(f.canvas.x, f.canvas.y - l, f.canvas.w + l, l), th.splitter);
        if !f.side {
            out.rect(R::new(f.canvas.right(), f.canvas.y, l, f.canvas.h), th.splitter);
        }
    }
    super::build::canvas_overlay(out, ui, e, f.canvas, th);
    // a work's page: its crop marks; its page manager: its own tab over the canvas window
    ui.make_page_numbers(e, f.canvas);
    ui.draw_page_marks(out, e, f.canvas);
    ui.draw_story_phone(out, th);
    // while a text is typed on the canvas only the canvas shows, where it stood, the bars' places in the
    // surround's grey (measured)
    let typing = e.editing_text().is_some();
    if typing && !ui.mobile.work_only {
        for bar in [f.edit_bar, f.palette_bar, f.command_bar] {
            out.rect(bar, th.surround);
            out.hit(bar, Hit::Block);
        }
    } else if !ui.mobile.work_only {
        edit_bar(out, ui, e, f.edit_bar, th, &lk);
        palette_bar(out, ui, e, f.palette_bar, th);
        command_bar(out, ui, e, t, f.command_bar, th);
        colour_cells(out, ui, e, &f, th, &lk);
        if f.side {
            side_bubbles(out, ui, e, &f, th, &lk);
        }
    }
    // the work only button at the canvas window's top right
    let [right, down, w, h] = WORK_ONLY;
    // (on its side in the command bar's corner while the bars show)
    let edge = if f.side && !ui.mobile.work_only { f.command_bar.right() } else { f.canvas.right() };
    let b = R::new(edge - right - w, f.canvas.y + down, w, h);
    if !typing {
        if f.side && !ui.mobile.work_only {
            out.rect(b, lk.menu_box);
        } else {
            out.rect_a(b, WORK_ONLY_FILL, 0.0);
        }
        out.icon(b, Icon::WorkOnly, WORK_ONLY_ICON, th.icon);
        out.hit(b, Hit::Act(Action::WorkOnly));
    }
    // with several canvases open, their list's button at the top left (read: the phone has one, in a
    // corner of the canvas; its corner and picture GUESS), as large as the work only button
    if ui.doc_count() > 1 && !typing {
        let b = R::new(f.canvas.x + right, b.y, w, h);
        out.rect_a(b, WORK_ONLY_FILL, 0.0);
        out.icon(b, Icon::ImageList, WORK_ONLY_ICON, th.icon);
        out.hit(b, Hit::Act(Action::DocList));
    }
    if let Some(b) = popped(ui, e) {
        let from = out.shapes.len();
        popup(out, ui, e, t, b, f.popup, th);
        ui.mobile.fade.covers(fade::Faded::Palette, from, out.shapes.len());
    }
    // the tool page over the whole screen (it fades in as the main menu does: measured)
    if ui.mobile.tool_page.is_some() {
        let from = out.shapes.len();
        tool_page::draw(out, ui, e, t, th);
        ui.mobile.fade.covers(fade::Faded::Menu, from, out.shapes.len());
    }
    // the advanced tool settings float over the bars, under any dialog or menu
    super::advanced::draw(out, ui, e, th);
    super::advanced::draw_dynamics(out, ui, e, th);
    super::advanced::draw_targets(out, ui, e, th);
    // a material dragged towards the canvas
    super::materials::draw_drag(out, ui);
    if ui.mobile.menu.is_some() {
        let from = out.shapes.len();
        menu::draw(out, ui, e, th);
        ui.mobile.fade.covers(fade::Faded::Menu, from, out.shapes.len());
    }
}

fn edit_bar(out: &mut Out, ui: &mut Ui, e: &Editor, bar: R, th: &Theme, lk: &Look) {
    let l = line(ui);
    out.rect(bar, th.bar);
    out.hit(bar, Hit::Block);
    out.rect(R::new(bar.right() - l, bar.y, l, bar.h), th.splitter);
    let inside = R::new(bar.x, bar.y, (bar.w - l).max(0.0), bar.h);
    // the main menu, in its own lighter box (measured: the same while the menu shows)
    let menu = edit_rect(inside, 0);
    let [bx, by, bw, bh] = MENU_BOX;
    out.rect(R::new(inside.x + bx, inside.y + by, bw, bh), lk.menu_box);
    out.icon(menu, Icon::Menu, EDIT_ICON, th.icon);
    out.hit(menu, Hit::Act(Action::MainMenu));
    // the switch: the tool in hand and the eraser trading places
    let switch = edit_rect(inside, 1);
    // (the one in hand at the upper left, the eraser at the lower right, arrows between: measured)
    let held = match palettes::SLOTS.get(usize::from(ui.slot)) {
        Some(s) if ui.slot != eraser_slot() => s.icon,
        _ => palettes::SLOTS.get(usize::from(ui.mobile.first_tool)).map_or(Icon::ToolPen, |s| s.icon),
    };
    let small = EDIT_ICON * 0.6;
    let (sx, sy) = (switch.x + switch.w / 2.0, switch.y + switch.h / 2.0);
    let q = EDIT_ICON * 0.24;
    out.icon(switch, Icon::SwitchArrows, EDIT_ICON, th.icon);
    out.icon(R::new(sx - q - small / 2.0, sy - q - small / 2.0, small, small), held, small, th.icon);
    out.icon(R::new(sx + q - small / 2.0, sy + q - small / 2.0, small, small), Icon::ToolEraser, small, th.icon);
    out.hit(switch, Hit::Act(Action::ToolSwitch));
    // the three tools, the one in hand on its square
    for (k, slot) in edit_tools(ui).into_iter().enumerate() {
        let r = edit_rect(inside, k + 2);
        if slot == ui.slot {
            let side = TOOL_SQUARE.min(r.h);
            out.rect(R::new(inside.x + TOOL_SQUARE_IN, r.y + (r.h - side) / 2.0, side, side), lk.tool_square);
        }
        if let Some(s) = palettes::SLOTS.get(usize::from(slot)) {
            out.icon(r, s.icon, EDIT_ICON, th.icon);
        }
        out.hit(r, Hit::Act(Action::EditTool(k as u8)));
    }
    if !frame_of(ui).side {
        sliders_drawn(out, ui, e, inside, th, lk);
    }
}

/// The phone on its side: the brush's two bubbles over the colour discs, a press on one bringing its slider
/// up beside the bar with four steps, two up and two down (measured), again putting it away.
fn side_bubbles(out: &mut Out, ui: &mut Ui, e: &Editor, f: &Frame, th: &Theme, lk: &Look) {
    let foot = f.sub_cell.bottom();
    let draws = takes_size(ui, e);
    if let Some(k) = ui.mobile.bubble.filter(|_| draws) {
        let (b, track) = side_slider(f);
        // a press on the canvas puts it away (GUESS)
        out.hit(f.canvas, Hit::Act(Action::PhoneBubble(k)));
        for n in 0..4 {
            let w = SIDE_SHADOW / 4.0;
            out.rect_a(R::new(b.right() + n as f32 * w, b.y, w, b.h), (0x20 - 8 * n) << 24, 0.0);
        }
        out.rect(b, th.bar);
        out.rect(R::new(b.right() - line(ui), b.y, line(ui), b.h), th.splitter);
        out.hit(b, Hit::Block);
        slider_track(out, ui, e, k, R::new(b.x, track.y, 2.0 * SIDE_SLIDER[1], track.h), track, th);
        let (at, x, side) = SIDE_STEPS;
        let icons = [Icon::ChevronUp, Icon::ChevronUp, Icon::ChevronDown, Icon::ChevronDown];
        for (i, (y, icon)) in at.into_iter().zip(icons).enumerate() {
            let r = R::new(b.x + x - BAR_STEP / 2.0, b.y + y - BAR_STEP / 2.0, BAR_STEP, BAR_STEP);
            if r.bottom() <= b.bottom() {
                // (the outer two double)
                let apart = if i == 0 || i == 3 { SIDE_DOUBLE } else { 0.0 };
                for dy in if apart > 0.0 { &[-1.0, 1.0][..] } else { &[0.0][..] } {
                    out.icon(R { y: r.y + dy * apart, ..r }, icon, side, th.icon);
                }
                out.hit(r, Hit::Act(Action::PhoneStep(k, i as u8)));
            }
        }
    }
    for (k, up) in SIDE_BUBBLES.into_iter().enumerate() {
        let (cx, y, k) = (f.edit_bar.x + BUBBLE_X, foot - up, k as u8);
        bubble(out, ui, e, k, (cx, y), draws, th, lk);
        if draws {
            out.hit(R::new(f.edit_bar.x, y - BAR_STEP / 2.0, EDIT_BAR, BAR_STEP), Hit::Act(Action::PhoneBubble(k)));
        }
    }
}

/// The tool in hand has a brush size and an opacity (only a tool that draws; a selection by hand, a fill, a
/// line's figure: plain grey bubbles, measured).
fn takes_size(ui: &Ui, e: &Editor) -> bool {
    e.liquify_in_hand() || (palettes::slot_mode(ui.slot) == ToolMode::Draw && palettes::paints(e))
}

/// The brush size's and the opacity's bubbles and sliders.
fn sliders_drawn(out: &mut Out, ui: &mut Ui, e: &Editor, bar: R, th: &Theme, lk: &Look) {
    let draws = takes_size(ui, e);
    for (k, (y, track)) in sliders(bar).into_iter().enumerate() {
        let k = k as u8;
        bubble(out, ui, e, k, (bar.x + BUBBLE_X, y), draws, th, lk);
        if draws {
            slider_track(out, ui, e, k, R::new(bar.x, track.y, bar.w, track.h), track, th);
        } else if k == 0 {
            // (measured: the tracks without a knob, the size's empty)
            out.round(track.centred(GROOVE, track.h), th.track, GROOVE / 2.0);
        } else {
            opacity_track(out, ui, e, track);
        }
    }
}

/// Bubble `k` (0 the brush size, 1 the opacity) with its number, or plain.
#[allow(clippy::too_many_arguments)]
fn bubble(out: &mut Out, ui: &mut Ui, e: &Editor, k: u8, (cx, y): (f32, f32), draws: bool, th: &Theme, lk: &Look) {
    if !draws {
        out.disc(cx, y, BUBBLE, if ui.theme == ThemeKind::Light { BUBBLE_OFF } else { th.icon_disabled });
        return;
    }
    let (top, bottom) = if k == 0 {
        let size = e.tool_size();
        out.disc(cx, y, BUBBLE, lk.bubble);
        (if size < 100.0 { format!("{size:.1}") } else { format!("{size:.0}") }, "px")
    } else {
        // the opacity, on the tablet's dark checker (measured the same)
        let disc = R::new(cx - BUBBLE, y - BUBBLE, 2.0 * BUBBLE, 2.0 * BUBBLE);
        let v = ui.images.want(super::images::CHECKER_DISC, disc.w, disc.h, ui.density, 0, 0.0);
        out.image(disc, super::images::CHECKER_DISC, v);
        (format!("{:.0}", e.settings().ink.opacity), "%")
    };
    let row = |dy: f32| R::new(cx - BUBBLE, y + dy - BUBBLE_TEXT / 2.0, 2.0 * BUBBLE, BUBBLE_TEXT);
    out.text(row(-BUBBLE_LINE), top, BUBBLE_TEXT, th.readout_text, Align::Centre);
    out.text(row(BUBBLE_LINE), bottom, BUBBLE_TEXT, th.readout_text, Align::Centre);
}

fn opacity_track(out: &mut Out, ui: &mut Ui, e: &Editor, track: R) {
    let id = super::images::ROUND_OPACITY_TRACK;
    let v = ui.images.want(id, track.w, track.h, ui.density, u64::from(e.colour().rgb_hex()), 0.0);
    out.image(track, id, v);
}

/// Slider `k`'s track with its knob, taking presses in `hit`.
fn slider_track(out: &mut Out, ui: &mut Ui, e: &Editor, k: u8, hit: R, track: R, th: &Theme) {
    let cx = track.x + track.w / 2.0;
    let (t, id) = if k == 0 {
        let size = e.tool_size();
        let t = crate::panels::slider_position(
            craftstudiopaint_engine::subtool::MIN_SIZE,
            craftstudiopaint_engine::subtool::MAX_SIZE,
            true,
            size,
        );
        let ky = track.bottom() - t * track.h;
        out.round(track.centred(GROOVE, track.h), th.track, GROOVE / 2.0);
        out.round(R::new(track.x, ky, track.w, track.bottom() - ky), th.track_fill, TRACK / 2.0);
        (t, SliderId::BrushSize)
    } else {
        opacity_track(out, ui, e, track);
        (e.settings().ink.opacity / 100.0, SliderId::Opacity)
    };
    out.disc(cx, track.bottom() - t * track.h, KNOB, th.track_fill);
    out.hit(hit, Hit::Slider(id));
}

/// Button `r` of a bar across the foot that has `n` as shipped: on the narrowest phones (320 dp) they stand
/// closer, or the last (the timeline's, Paste) are off the screen (ours). Down its side the same.
fn closer(bar: R, n: usize, r: R) -> R {
    if bar.h > bar.w {
        let k = (bar.h / (SIDE_PALETTE_FIRST + (n as f32 - 0.5) * BAR_STEP)).min(1.0);
        return R { y: bar.y + (r.y - bar.y) * k, h: r.h * k, ..r };
    }
    let needs = BAR_FIRST + (n as f32 - 0.5) * BAR_STEP;
    let k = (bar.w / needs).min(1.0);
    R { x: bar.x + (r.x - bar.x) * k, w: r.w * k, ..r }
}

fn palette_bar(out: &mut Out, ui: &Ui, e: &Editor, bar: R, th: &Theme) {
    let l = line(ui);
    out.rect(bar, th.header);
    out.hit(bar, Hit::Block);
    // (its line along its top, on the phone's side down its left: measured)
    let row = if bar.h > bar.w {
        out.rect(R::new(bar.x, bar.y, l, bar.h), th.splitter);
        R::new(bar.x + l, bar.y, (bar.w - l).max(0.0), bar.h)
    } else {
        out.rect(R::new(bar.x, bar.y, bar.w, l), th.splitter);
        R::new(bar.x, bar.y + l, bar.w, (bar.h - l).max(0.0))
    };
    let buttons = bar_buttons(e);
    for (i, (icon, _)) in buttons.iter().enumerate() {
        let r = closer(row, buttons.len(), button_rect(row, i));
        if r.x >= row.right() || r.y >= row.bottom() {
            break;
        }
        if ui.mobile.open == Some(i as u8) {
            let (w, h) = BAR_BOX;
            let b = r.centred(w, h);
            out.rect(b, th.splitter);
            out.rect(b.inset(l), th.bar);
        }
        out.icon(r, *icon, BAR_ICON, th.icon);
        out.hit(r, Hit::Act(Action::BarPalette(i as u8)));
    }
}

fn command_bar(out: &mut Out, ui: &Ui, e: &Editor, t: &Touches, bar: R, th: &Theme) {
    out.rect(bar, th.bar);
    out.hit(bar, Hit::Block);
    // the way back, then the bar as Command Bar Settings has it: those as shipped in the phone's own
    // pictures, the others lit while on as on the other layouts' bar (GUESS), a line between the groups
    let back = COMMAND_BUTTONS.iter().take(1).map(|(icon, a)| (*icon, *a, false));
    let groups = Bar::Phone.groups(ui.desktop, true, e.prefs());
    let buttons = groups.iter().enumerate().flat_map(|(g, group)| {
        group.iter().enumerate().map(move |(i, b)| (phone_picture(b.icon, b.action), b.action, g > 0 && i == 0))
    });
    // (while a transform is on its button is lit and all the others greyed: measured)
    let transforming = e.transforming();
    for (i, (icon, a, line_before)) in back.chain(buttons).enumerate() {
        let (icon, a) = (&icon, &a);
        let r = closer(bar, COMMAND_BUTTONS.len(), command_rect(bar, i));
        if r.x >= bar.right() || r.y >= bar.bottom() {
            break;
        }
        let enabled = match a {
            _ if transforming => false,
            Action::Save => true,
            Action::Paste => e.can_paste(),
            _ => super::build::command_enabled(ui, e, *a),
        };
        if !COMMAND_BUTTONS.iter().any(|(_, own)| own == a) && super::build::button_lit(ui, e, t, *a) {
            out.rect(r, th.chosen);
        }
        if line_before {
            let (l, short) = (line(ui), px(12.0));
            out.rect(
                if bar.h > bar.w {
                    R::new(r.x + short, r.y, r.w - 2.0 * short, l)
                } else {
                    R::new(r.x, r.y + short, l, r.h - 2.0 * short)
                },
                th.separator,
            );
        }
        let on = transforming && *a == Action::Transform(0);
        if on {
            out.rect(r, th.chosen_row);
        }
        let size = if *icon == Icon::ChevronLeft { BACK_ICON } else { BAR_ICON };
        let ink = if enabled || on { th.icon } else { th.icon_disabled };
        super::bar_lists::picture(out, r, *icon, *a, size, ink, th);
        if enabled {
            out.hit(r, Hit::Act(*a));
        }
    }
}

/// The colour discs in the edit bar's column at the foot: the main colour level with the palette bar,
/// the sub colour over the clear colour level with the command bar; the one drawn with ringed.
fn colour_cells(out: &mut Out, ui: &mut Ui, e: &Editor, f: &Frame, th: &Theme, lk: &Look) {
    out.rect(f.main_cell, th.bar);
    out.rect(f.sub_cell, th.bar);
    if f.side {
        // the bar's line goes on down to the foot (measured)
        let l = line(ui);
        out.rect(R::new(f.edit_bar.right() - l, f.main_cell.y, l, f.sub_cell.bottom() - f.main_cell.y), th.splitter);
    }
    out.hit(f.main_cell, Hit::Block);
    out.hit(f.sub_cell, Hit::Block);
    let (main, sub) = ui.shown_colours(e);
    let clear = e.clear_colour();
    let (mx, my) = (f.main_cell.x + MAIN_X, f.main_cell.y + MAIN_Y);
    if !ui.sub_active && !clear {
        out.disc(mx, my, MAIN_DISC + MAIN_RING, lk.focus);
    }
    out.disc(mx, my, MAIN_DISC, main.rgb_hex());
    out.hit(R::new(mx - MAIN_DISC, my - MAIN_DISC, 2.0 * MAIN_DISC, 2.0 * MAIN_DISC), Hit::MainColour);
    let c = f.sub_cell;
    // the clear colour's checker behind, the sub colour in front (each ringed while drawn with)
    let (cx, cy, cr) = CLEAR_DISC;
    let (kx, ky) = (c.x + cx, c.y + cy);
    let rim = px(1.5);
    out.disc(kx, ky, cr, if clear { lk.focus } else { th.icon_disabled });
    let r = R::new(kx - cr + rim, ky - cr + rim, 2.0 * (cr - rim), 2.0 * (cr - rim));
    let v = ui.images.want(super::images::CLEAR_DISC, r.w, r.h, ui.density, 0, 0.0);
    out.image(r, super::images::CLEAR_DISC, v);
    out.hit(R::new(kx - cr, ky - cr, 2.0 * cr, 2.0 * cr), Hit::ClearColour);
    let (sx, sy, sr) = SUB_DISC;
    let (sx, sy) = (c.x + sx, c.y + sy);
    out.disc(sx, sy, sr, if ui.sub_active && !clear { lk.focus } else { th.icon_disabled });
    out.disc(sx, sy, sr - rim, sub.rgb_hex());
    out.hit(R::new(sx - sr, sy - sr, 2.0 * sr, 2.0 * sr), Hit::SubColour);
}

/// Button `b`'s palette popped up in `r`: its strip (the palette's menu mark, a grab bar, the pin),
/// then the palette itself.
fn popup(out: &mut Out, ui: &mut Ui, e: &Editor, t: &Touches, b: BarButton, r: R, th: &Theme) {
    out.hit(r, Hit::Block);
    // (on its side down the palette's left, the pin at its foot: measured)
    let upright = !frame_of(ui).side;
    let (strip, body) = if upright { r.split_top(STRIP.min(r.h)) } else { r.split_left(STRIP.min(r.w)) };
    out.rect(strip, th.header);
    // the strip drags the palette larger and smaller, under its marks' own presses
    out.hit(strip, Hit::PaletteGrab);
    let [mx, mw, mh, gap] = STRIP_MARK;
    let mark = strip.split_top(STRIP.min(strip.h)).0;
    let cy = mark.y + mark.h / 2.0;
    for k in [-1.0, 0.0, 1.0] {
        out.rect(R::new(mark.x + mx - mw / 2.0, cy + k * gap - mh / 2.0, mw, mh), th.icon);
    }
    let p = match b {
        BarButton::Palette(p) => Some(p),
        _ => None,
    };
    if let Some(menu) = p.and_then(super::build::palette_menu) {
        out.hit(R::new(mark.x, mark.y, 2.0 * mx, mark.h), Hit::MenuTitle(menu));
    }
    let (gl, gh) = GRAB;
    let (gw, gh) = if upright { (gl.min(strip.w / 2.0), gh) } else { (gh, gl.min(strip.h / 2.0)) };
    out.round(strip.centred(gw, gh), th.splitter, gw.min(gh) / 2.0);
    let pin = if upright {
        R::new(strip.right() - PIN_IN - STRIP / 2.0, strip.y, STRIP, STRIP)
    } else {
        R::new(strip.x, strip.bottom() - PIN_IN - STRIP / 2.0, STRIP, STRIP)
    };
    out.icon(pin, Icon::Pin, PIN_ICON, if ui.mobile.pinned { th.focus } else { th.icon });
    out.hit(pin, Hit::Act(Action::PinPalette));
    match p {
        Some(p) => {
            // the strip's grey down the palette's right (its foot on the phone's side), the palette beside it
            // (measured)
            let (side, body) = if upright {
                body.split_right(POPUP_SIDE.min(body.w))
            } else {
                body.split_bottom(POPUP_SIDE.min(body.h))
            };
            out.rect(side, th.header);
            let from = out.shapes.len();
            palettes::draw(out, ui, e, t, p, body, th);
            small_words(&mut out.shapes, from);
        }
        None => super::timeline::draw(out, ui, e, body, th),
    }
    late_bars(out, ui);
}

/// The words among `shapes` from `from` on as small as the phone's palettes have them.
pub(crate) fn small_words(shapes: &mut [Shape], from: usize) {
    for s in shapes.iter_mut().skip(from) {
        match s {
            Shape::Text { size, scale_x, .. } if *size >= PALETTE_WORDS_FROM => {
                *size = PALETTE_WORDS;
                *scale_x = None;
            }
            Shape::TextUp { size, .. } if *size >= PALETTE_WORDS_FROM => *size = PALETTE_WORDS,
            _ => {}
        }
    }
}

/// The bars over the canvas in the light interface, and their grip (measured).
pub(crate) const LAUNCHER: u32 = 0xF2F2F2;
pub(crate) const LAUNCHER_GRIP: u32 = 0xE5E5E5;
/// The transform's bar on the phone (measured: 485 x 74 px, 120 px under the box): its size and gap.
pub(crate) const TRANSFORM_BAR: [f32; 3] = [px(485.0), px(74.0), px(120.0)];

/// Draws it in `r`: a cross and Cancel, a line, a tick in a ring and OK, each half taking the press.
pub(crate) fn transform_bar(out: &mut Out, r: R, th: &Theme) {
    let half = px(242.0);
    let light = th.text == super::theme::LIGHT.text;
    out.round(r, if light { LAUNCHER } else { th.launcher }, px(3.0));
    out.rect(R::new(r.x + half, r.y + px(3.0), px(1.0), r.h - px(6.0)), th.splitter);
    let cy = r.y + r.h / 2.0;
    let w = px(3.6);
    let (x, k) = (r.x + px(73.5), px(16.5));
    out.line(x - k, cy - k, x + k, cy + k, th.icon, w);
    out.line(x + k, cy - k, x - k, cy + k, th.icon, w);
    let x = r.x + px(344.5);
    out.ring(x, cy, px(19.0), th.icon, px(2.6));
    out.line(x - px(9.0), cy, x - px(1.5), cy + px(7.0), th.icon, w);
    out.line(x - px(1.5), cy + px(7.0), x + px(14.0), cy - px(7.5), th.icon, w);
    for (from, width, words, action) in
        [(134.0, half, "Cancel", Action::TransformCancel), (415.0, r.w - half, "OK", Action::TransformOk)]
    {
        out.text(R::new(r.x + px(from), r.y, px(100.0), r.h), words, PALETTE_WORDS, th.text, Align::Left);
        let left = if action == Action::TransformOk { r.x + half } else { r.x };
        out.hit(R::new(left, r.y, width, r.h), Hit::Act(action));
    }
}

/// The scroll bars of the lists drawn so far, over them.
pub(super) fn late_bars(out: &mut Out, ui: &mut Ui) {
    for b in std::mem::take(&mut ui.late_bars) {
        out.rect_a(b, palettes::PHONE_BAR_INK, b.w / 2.0);
    }
}

impl Ui {
    /// The popped up palette's strip, pressed at `start` where it showed in `strip`, is dragged to (`x`, `y`):
    /// the palette's edge follows it.
    pub(crate) fn popup_dragged(&mut self, strip: R, start: (f32, f32), x: f32, y: f32) {
        let f = frame_of(self);
        let [high, wide] = &mut self.mobile.popup;
        let (size, to, most) = if f.side {
            (wide, f.canvas.right() - (strip.x + x - start.0), f.canvas.w)
        } else {
            (high, f.canvas.bottom() - (strip.y + y - start.1), f.canvas.h)
        };
        *size = to.min(most).max(POPUP_LEAST);
    }

    /// The app is laid out for a phone, in Studio Mode or in Simple Mode.
    pub(crate) fn on_phone(&self) -> bool {
        self.work.kind == super::layout::LayoutKind::Mobile
    }

    /// Simple Mode shows in its phone form (on its side too, as wide: measured).
    pub(crate) fn simple_phone(&self) -> bool {
        self.simple && self.on_phone()
    }

    /// The window is wider than tall: a phone on its side.
    pub(crate) fn on_its_side(&self) -> bool {
        self.window.0 > self.window.1
    }

    /// Step `i` of bubble `k`'s slider: up by ten of its smallest steps, by one, down by one, by ten (measured:
    /// 1 and 0.1 px of the brush size, 10 and 1 % of the opacity).
    pub(crate) fn phone_step(&mut self, e: &mut Editor, k: u8, i: u8) {
        let by = [10.0, 1.0, -1.0, -10.0].get(usize::from(i)).copied().unwrap_or(0.0);
        if k == 0 {
            e.set_tool_size(((e.tool_size() * 10.0 + by).round() / 10.0).max(0.1));
        } else {
            e.set_opacity(((e.settings().ink.opacity + by).round() / 100.0).clamp(0.01, 1.0));
        }
        self.bump();
    }

    /// A press on bubble `k` on the phone's side: its slider, or away again.
    pub(crate) fn phone_bubble(&mut self, k: u8) {
        self.mobile.bubble = if self.mobile.bubble == Some(k) { None } else { Some(k) };
        self.bump();
    }

    /// The phone layout shows (Studio Mode).
    pub(crate) fn mobile_shown(&self) -> bool {
        self.work.kind == super::layout::LayoutKind::Mobile && !self.simple
    }

    /// Palette bar button `i`: its palette popped up, or put away when it shows; another's goes.
    pub(crate) fn bar_palette(&mut self, e: &Editor, i: u8) {
        if bar_button(e, i).is_none() {
            return;
        }
        self.mobile.open = if self.mobile.open == Some(i) { None } else { Some(i) };
        self.mobile.other = None;
        self.mobile.bubble = None;
        self.bump();
    }

    /// The palette popped up now.
    pub(crate) fn popped_up(&self) -> Option<Palette> {
        let Some(i) = self.mobile.open else { return self.mobile.other };
        match PALETTE_BUTTONS.get(usize::from(i)) {
            Some((_, BarButton::Palette(p))) => Some(*p),
            // the button after those as shipped is the Timeline palette's, with a timeline
            _ => self.animated.then_some(Palette::Timeline),
        }
    }

    /// A palette is popped up.
    pub(crate) fn popped_any(&self) -> bool {
        self.mobile.open.is_some() || self.mobile.other.is_some()
    }

    /// `palette` popped up as from its button on the palette bar, or without one (read: the phone's
    /// commands pop up any palette).
    pub(crate) fn pop_palette(&mut self, e: &Editor, palette: Palette) {
        let of = |b: BarButton| match b {
            BarButton::Palette(p) => p == palette,
            BarButton::Timeline => palette == Palette::Timeline,
        };
        self.mobile.open = bar_buttons(e).iter().position(|b| of(b.1)).map(|i| i as u8);
        self.mobile.other = if self.mobile.open.is_none() { Some(palette) } else { None };
        self.mobile.bubble = None;
        self.bump();
    }

    /// The palette popped up put away.
    pub(crate) fn palette_away(&mut self) {
        self.mobile.open = None;
        self.mobile.other = None;
        self.bump();
    }

    /// Edit bar tool `k`: taken up; the one in hand already opens Select tool (measured).
    pub(crate) fn edit_tool(&mut self, e: &mut Editor, t: &mut Touches, k: u8) {
        let Some(slot) = edit_tools(self).get(usize::from(k)).copied() else { return };
        if slot != self.slot {
            self.take_slot(e, t, slot);
        } else {
            self.tool_page(1);
        }
    }

    /// The edit bar's switch (GUESS: the tool in hand and the eraser trade places; again, back).
    pub(crate) fn tool_switch(&mut self, e: &mut Editor, t: &mut Touches) {
        let eraser = eraser_slot();
        if self.slot == eraser {
            let back = self.mobile.before_eraser.take().unwrap_or(self.mobile.first_tool);
            self.take_slot(e, t, back);
        } else {
            self.mobile.before_eraser = Some(self.slot);
            self.take_slot(e, t, eraser);
        }
    }

    /// The tool in hand changed: the edit bar's first tool follows it unless it is one of the two
    /// as shipped (or the eraser the switch took).
    pub(crate) fn mobile_tool_taken(&mut self) {
        let [a, b] = FIXED_TOOLS.map(slot_named);
        if self.slot != a && self.slot != b && self.slot != eraser_slot() {
            self.mobile.first_tool = self.slot;
        }
    }

    /// The work only button: the bars hidden or shown again, the canvas keeping its zoom and middle.
    pub(crate) fn work_only(&mut self, e: &mut Editor) {
        self.mobile.work_only = !self.mobile.work_only;
        self.palette_away();
        self.sync_viewport(e);
        self.bump();
    }

    /// A press went to the canvas: an unpinned palette goes (GUESS).
    pub(crate) fn mobile_canvas_pressed(&mut self) {
        if self.mobile_shown() && self.popped_any() && !self.mobile.pinned {
            self.palette_away();
        }
    }
}
