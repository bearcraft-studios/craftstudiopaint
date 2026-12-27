//! The editor: a document open with a layer chosen, a tool in hand, the view onto the canvas, and
//! every command the interfaces offer (drawing, erasing, undo and redo, the layers, moving the
//! view), as plain Rust both apps and the tests drive.

use std::sync::Arc;
use std::time::Duration;

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::compose::{Coarse, Composite};
use craftstudiopaint_engine::document::{Document, Layer, LayerBlend, LayerId, LayerKind, Mask, PAPER};
use craftstudiopaint_engine::fills;
use craftstudiopaint_engine::geom::{Affine, Vec2};
use craftstudiopaint_engine::history::History;
use craftstudiopaint_engine::paint::StrokePaint;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::stroke::{Dab, Sample, StrokeEngine, lay_path};
use craftstudiopaint_engine::subtool::{AntiAliasing, BlendMode, BrushSettings, ColourMixing, MAX_STABILIZATION};
use craftstudiopaint_engine::text::{DEFAULT_SIZE, TextBox};
use craftstudiopaint_engine::tools::ToolSet;
use craftstudiopaint_engine::vector::{self, VectorErase, VectorStroke};
use craftstudiopaint_engine::view::View;
use craftstudiopaint_gpu::{Frame, FrameLayer};

use crate::timelapse::{Lapse, LapseMode};
use acting::Act;

pub mod acting;
#[cfg(test)]
mod acting_tests;
pub mod adjusting;
pub mod aligning;
pub mod animating;
pub(crate) mod clipboard;
pub mod comic;
pub mod comic_edit;
mod comps;
pub mod correct;
#[cfg(test)]
mod drag_cost_tests;
mod extras;
pub mod figures;
pub mod foil;
pub mod frames;
#[cfg(test)]
mod gradient_drag_tests;
pub mod grid;
#[cfg(test)]
mod held_tests;
mod hold_shape;
pub mod keying;
mod layering;
mod laying;
#[cfg(test)]
mod laying_tests;
pub mod liquifying;
mod made_up;
#[cfg(test)]
mod merge_tests;
pub mod model3d;
pub mod object;
mod ops;
mod perspective;
#[cfg(test)]
mod picture_drag_tests;
mod placing;
mod pressing;
mod previewing;
pub mod rulers;
mod run;
pub mod snapping;
mod standing;
pub mod transforming;

pub use adjusting::Change;
pub use extras::ToolBack;
pub use foil::FoilPlace;
pub use ops::{Outline, Overlay, SELECTION_LAYER_COLOUR, Selected};

/// The pen's state at a point of a stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PenState {
    /// 0..1.
    pub pressure: f32,
    /// How far the pen leans from upright, radians (not a number: unknown, taken as upright).
    pub tilt: f32,
    /// Which way the pen leans on the screen, radians as screen angles go (0 to the right,
    /// clockwise positive; not a number: unknown).
    pub azimuth: f32,
    /// The pen's turn about its own axis, radians.
    pub twist: f32,
    /// Seconds.
    pub time: f64,
}

impl PenState {
    /// A pen (or mouse) with `pressure` at `time`, upright.
    pub fn new(pressure: f32, time: f64) -> PenState {
        PenState { pressure, tilt: f32::NAN, azimuth: f32::NAN, twist: 0.0, time }
    }
}

/// How many steps can be undone.
pub const UNDO_STEPS: usize = 200;

/// The gap kept round the canvas when it is fitted to the screen, interface units, until the
/// interface sets its own (`Editor::set_fit_margin`; the window's measured one is
/// `ui::layout::FIT_MARGIN`).
pub const FIT_MARGIN: f32 = 16.0;

/// The zoom steps of zooming in and out (screen pixels per canvas pixel), smallest first: the
/// default scale list, as measured (1/128 to 32), until the preferences set another
/// (`Prefs::zoom_steps`).
pub const ZOOM_STEPS: [f32; 16] = [
    1.0 / 128.0,
    1.0 / 64.0,
    1.0 / 32.0,
    1.0 / 16.0,
    1.0 / 8.0,
    1.0 / 4.0,
    1.0 / 3.0,
    1.0 / 2.0,
    2.0 / 3.0,
    1.0,
    1.5,
    2.0,
    4.0,
    8.0,
    16.0,
    32.0,
];

/// The first and last zoom steps.
pub const MIN_ZOOM_STEP: f32 = 1.0 / 128.0;
pub const MAX_ZOOM_STEP: f32 = 32.0;

/// How far the rotate commands (and a notch of the wheel with Shift) turn the canvas, degrees, until
/// the preferences set another step (`Prefs::rotation_step`; measured 5).
pub const ROTATION_STEP: f32 = 5.0;

/// The id the canvas's worked-out picture goes to the renderer under.
pub const COMPOSITE_ID: u64 = u64::MAX;
/// The id the masked area shown tinted goes under, and its opacity at the Preferences' default 30
/// (measured 75 / 255; other values in proportion, ours).
pub const MASK_AREA_ID: u64 = u64::MAX - 1;
pub const MASK_AREA_OPACITY: f32 = 0.294;
/// The id the area outside a frame folder's frames goes under, tinted (see `editor::frames`).
pub const FRAME_AREA_ID: u64 = u64::MAX - 2;
/// The id the palette colour over the canvas goes under, and its opacity (see
/// [`Editor::render_frame`]).
pub const PALETTE_AREA_ID: u64 = u64::MAX - 3;
pub const PALETTE_OPACITY: f32 = 0.5;

/// A picture `width` × `height`, solid everywhere (its tiles one shared tile).
fn solid_raster(width: u32, height: u32) -> Raster {
    let mut r = Raster::new(width, height);
    let tile = std::sync::Arc::new(craftstudiopaint_engine::raster::Tile {
        px: craftstudiopaint_engine::raster::Px::flat([255; 4]),
        version: craftstudiopaint_engine::raster::next_version(),
    });
    let (cols, rows) = r.grid();
    for ty in 0..rows {
        for tx in 0..cols {
            r.set_tile(tx, ty, Some(tile.clone()));
        }
    }
    r
}

/// What an undo step puts back: the document, the layer chosen in it and whether its mask is
/// being edited.
#[derive(Clone, Debug, PartialEq)]
struct Snapshot {
    document: Document,
    layer: LayerId,
    on_mask: bool,
    /// What was selected (none: nothing, so everything can be painted).
    selection: Option<Selected>,
    /// Quick Mask: its layer, and the layer chosen before it.
    quick_mask: Option<(LayerId, LayerId)>,
}

/// What a drag shows, waiting for the next frame: however many places the pointer sends in between,
/// the last alone is laid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Waiting {
    transform: bool,
    gradient: bool,
    /// How far the object tool has moved the layer.
    moved: Option<(i32, i32)>,
    /// The layer whose lines, balloons or placing were changed: its picture is drawn from them.
    drawn: Option<LayerId>,
}

/// A stroke under way.
struct Stroke {
    engine: StrokeEngine,
    paint: StrokePaint,
    layer: LayerId,
    /// Painting the layer's mask (else its picture).
    on_mask: bool,
    /// What the layer is (a vector layer keeps the stroke, or has it erase its lines).
    kind: LayerKind,
    /// The last frame left some of its dabs to the next: its brush is slower than the pen.
    behind: bool,
    /// The editor before the stroke.
    before: Snapshot,
    /// The ruler (or a special ruler's line through its start) it follows, and the symmetry ruler
    /// copying it.
    snap: Option<craftstudiopaint_engine::rulers::Ruler>,
    copies: Option<craftstudiopaint_engine::rulers::Ruler>,
    /// A perspective ruler (on the screen), where the stroke started and when (seconds), until
    /// the stroke's way along it is chosen.
    aim: Option<(craftstudiopaint_engine::rulers::Ruler, Vec2, f64)>,
    /// Whether it snaps to the grid, and the grid line it is on (none before its first point).
    snap_grid: bool,
    grid_on: Option<grid::GridOn>,
    /// Its undo step's name (none: the tool in hand's).
    name: Option<String>,
    /// The figure it lays (its curve kind and control points), none for a pen's stroke.
    figure: Option<figures::FigureLine>,
}

/// How long a frame lays a stroke's waiting dabs before it leaves the rest to the next: a brush slower than
/// the pen shows its paint all along so, further and further behind, and not in a few great strides.
const FRAME_LAYS: Duration = Duration::from_millis(30);

/// A layer property changed by a run of edits that make one undo step together (a slider
/// dragged).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edit {
    Opacity(LayerId),
    /// One number of a keyed layer's key (its layer, the channel, the frame).
    Key(LayerId, u8, u32),
    /// One of a 3D layer's settings (its layer, the setting, which press began its change).
    Scene(LayerId, u32, u32),
    /// The border's thickness, the black and white expression's thresholds.
    Border(LayerId),
    Threshold(LayerId),
}

/// The flags the layer palette turns over on the chosen layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerFlag {
    Clip,
    Lock,
    LockAlpha,
    Reference,
    Draft,
}

/// The screen the canvas shows on: its size and the interface's parts over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
    /// Screen units per interface unit.
    pub density: f32,
    /// What the bars cover: left, top, right, bottom (screen units).
    pub insets: [f32; 4],
}

impl Default for Viewport {
    fn default() -> Viewport {
        Viewport { width: 1.0, height: 1.0, density: 1.0, insets: [0.0; 4] }
    }
}

pub struct Editor {
    document: Document,
    layer: LayerId,
    /// The chosen layer's mask is painted on, not its picture.
    on_mask: bool,
    /// The other layers selected with it in the layer palette (Ctrl or Shift and a press).
    others: Vec<LayerId>,
    /// The chosen layer's masked area is shown tinted over the canvas (Layer › Layer Mask).
    show_mask_area: bool,
    /// What showed before a layer was shown alone (Alt and a press on its eye): each layer's
    /// eye and the paper's.
    alone: Option<(Vec<(LayerId, bool)>, bool)>,
    /// The draft layers Layer › Hide all visible draft layers hid, shown again when it is used again.
    drafts_hidden: Vec<LayerId>,
    /// The vector lines picked by the object tool (their layer and places in it).
    picked: Option<layering::Picked>,
    /// The object tool's drag under way, and whether scaling lines changes their thickness.
    object_drag: Option<object::ObjectDrag>,
    /// What a drag shows that isn't laid on the document yet (see [`Editor::lay_waiting`]).
    waiting: Waiting,
    /// How many times the object tool moved a layer's pixels, and how far it last did.
    moves: (u32, i32, i32),
    /// Commands being played in a row: how things were before them (`editor/run.rs`).
    run_before: Option<Box<run::Before>>,
    /// A keyed layer's box being dragged, how a new key moves on to the next, and Move within
    /// transformation frame by dragging › Enable on all layers.
    key_drag: Option<keying::KeyDrag>,
    key_interp: craftstudiopaint_engine::animation::Interp,
    object_move_all: bool,
    /// Layers made show in every layer comp there is (the Layer Comps palette's switch).
    comps_show_added: bool,
    /// The tool settings' Transform rows of a keyed layer shown.
    key_rows_open: bool,
    drag3d: Option<model3d::Drag3d>,
    scene_tools: model3d::SceneTools,
    /// Counts the interface's presses (a slider's drag is one step).
    presses: u32,
    comic_pick: Option<comic_edit::ComicPick>,
    comic_drag: Option<comic_edit::ComicDrag>,
    /// A slider of the tool settings is held.
    slider_held: bool,
    /// The perspective ruler's vanishing points and guides the object tool picked.
    perspective_picks: Option<perspective::PerspectivePicks>,
    object_thickness: bool,
    /// The object tool picks lines for a moment (Ctrl held with another tool), and how a press
    /// on a line changes the lines picked (new, add, remove, toggle).
    object_for_now: bool,
    object_select: u8,
    /// The object tool's "Operation of transparent part" section open, its Select area by
    /// dragging and what that picks (0 layers, 1 objects in this layer, 2 control points).
    transparent_open: bool,
    object_area: bool,
    object_area_of: u8,
    /// The object tool's Tiling "+" open.
    tiling_open: bool,
    /// The texture densities' "+" open (bit 0 the texture's, bit 1 the second brush's), shared by
    /// every sub tool.
    texture_plus: u8,
    /// The control point tool: its process, whether it is in hand, the line under the pointer
    /// and its drag under way.
    point_process: u8,
    point_tool: bool,
    point_hover: Option<usize>,
    point_drag: Option<correct::PointDrag>,
    /// The correct line sub tool in hand (0 control point, 1 pinch, 2 simplify, 3 connect vector
    /// line).
    correct_sub: u8,
    /// The Simplify and Connect vector line sub tools' settings.
    line_fix: [correct::LineFix; 2],
    fix_drag: Option<correct::FixDrag>,
    /// The Pinch vector line sub tool's settings and drag.
    pinch: correct::Pinch,
    pinch_drag: Option<correct::PinchDrag>,
    /// The Adjust line width and Redraw vector line sub tools' settings and drags.
    line_width: correct::LineWidth,
    width_drag: Option<correct::WidthDrag>,
    redraw: correct::Redraw,
    redraw_drag: Option<correct::RedrawDrag>,
    redraw_width: correct::RedrawWidth,
    width_redraw_drag: Option<correct::WidthRedrawDrag>,
    /// The document worked out for showing.
    composite: Composite,
    /// The smaller copy of the canvas a gradient is being dragged on.
    coarse: Option<Box<Coarse>>,
    /// The reference layers' lines the last stroke stopped at, for the next one while they stay the same.
    fence: Option<ops::Fenced>,
    /// The press under way, and the one before it.
    press: pressing::Press,
    /// A solid picture of the canvas's size (the palette colour's tint over it).
    solid: Raster,
    /// The last edit, when it may run on into the next (see [`Edit`]).
    last_edit: Option<Edit>,
    history: History<Snapshot>,
    /// The preferences the editor works by (the rotate step, the zoom steps).
    prefs: crate::prefs::Prefs,
    tools: ToolSet,
    colour: Rgba,
    sub_colour: Rgba,
    /// The clear colour is the one in use: drawing and filling take pixels away.
    clear_colour: bool,
    /// Strokes begun, to seed each one's random values.
    strokes: u64,
    view: View,
    /// The canvas is shown mirrored left to right.
    flipped: bool,
    viewport: Viewport,
    /// The view is the fitted one, and follows the screen's changes.
    fitted: bool,
    /// The gap kept round a fitted canvas, interface units.
    fit_margin: f32,
    stroke: Option<Stroke>,
    /// What is selected (none: nothing, so everything can be painted), and what was last.
    selection: Option<Selected>,
    last_selection: Option<Selected>,
    /// Quick Mask: its layer, and the layer chosen before it.
    quick_mask: Option<(LayerId, LayerId)>,
    /// A selection, gradient or polyline being drawn.
    job: Option<ops::Job>,
    /// A text being typed on the canvas.
    text_edit: Option<ops::TextEdit>,
    /// Counts selections of the typed text made on the canvas (by a drag).
    text_select_version: u64,
    /// A colour correction or filter being set in its dialog.
    preview: Option<adjusting::Preview>,
    /// The Preview of Convert to lines and tones, or of Insert and Delete frame: the layers and the
    /// timelines as they were under what is shown.
    shown_before: Option<Snapshot>,
    /// A transform under way.
    transform: Option<transforming::Transforming>,
    /// Mesh Transformation's selection modes for a tap and a drag, and its drag mode; Puppet
    /// warp's for a tap and a drag on its pins.
    mesh_modes: [u8; 5],
    /// The transform's snapping: its Enable snapping, View › Snap's switches it reads, Ctrl held.
    snapping: snapping::SnapSwitches,
    /// The liquify tool's settings and its drag under way.
    liquify: craftstudiopaint_engine::liquify::Liquify,
    /// The liquify tool is in hand (the size sliders are its own then).
    liquify_in_hand: bool,
    liquify_drag: Option<liquifying::LiquifyDrag>,
    /// What the last drags did to their layers, oldest first (see [`liquifying`]).
    liquified: Vec<craftstudiopaint_engine::liquify::Warp>,
    /// A ruler being dragged out; strokes snap to rulers; the symmetry ruler's lines and line
    /// symmetry.
    ruler_drag: Option<rulers::RulerDrag>,
    /// A ruler being made over several presses (a curve's points, a figure being turned).
    ruler_making: Option<rulers::RulerMaking>,
    ruler_shapes: rulers::RulerShapes,
    /// The frame border tools' settings and the frame being made.
    frame_settings: frames::FrameSettings,
    comic: comic::ComicSettings,
    comic_making: Option<comic::ComicMaking>,
    frame_making: Option<frames::FrameMaking>,
    snap_rulers: bool,
    /// View › Snap › Snap to special rulers (guides and special rulers).
    snap_special: bool,
    /// The stroke tool's perspective snap toggles (see [`Editor::perspective_toggles`]).
    perspective_toggles: [bool; 3],
    snap_grid: bool,
    /// View › Grid: shown or not, its size and divisions (each document its own).
    grid: grid::Grid,
    ruler_lines: u8,
    ruler_mirror: bool,
    /// Shift and Alt held (they add to or take from a selection, square a shape).
    held: (bool, bool),
    /// Whether the press under way is a finger's (a transform's handles grip it wider).
    finger: bool,
    /// Whether strokes are stabilized as on a tablet, not as at a desk.
    on_tablet: bool,
    /// Whether the press under way has no pressure of its own (a finger's, a mouse's), and the stroke
    /// watched for being held still.
    unpressed: bool,
    held_stroke: Option<hold_shape::Held>,
    /// The keys held switch a fill's "refer multiple" for this press (a modifier key's extra).
    refer_switch: bool,
    /// Where the pointer hovers over the canvas (canvas pixels), for a polyline's next side.
    hover: Option<Vec2>,
    revision: u64,
    /// Counts the document's changes (edits, strokes, undo and redo), for knowing whether it was
    /// saved as it stands.
    edits: u64,
    /// The name of the step being made (none: the tool in hand's, as a stroke's).
    step_name: Option<&'static str>,
    /// Counts changes to the tools and colours (what the kept settings hold).
    setting_changes: u64,
    /// The colour sets and the colours drawn with.
    colours: crate::colours::Colours,
    /// What Edit › Copy or Cut took last (a layer with its settings), and the part of the canvas
    /// its picture for other apps shows.
    clipboard: Option<Layer>,
    clipboard_area: craftstudiopaint_engine::geom::IRect,
    /// The figure tool's sub tool making a figure (with the ruler tool's machinery), and the
    /// direct draw sub tools' settings.
    figure: Option<u8>,
    figure_settings: figures::FigureSettings,
    /// Playback under way, and Animation › Playback settings.
    playback: Option<animating::Playback>,
    play: animating::PlaySettings,
    /// The canvas's time-lapse (no part of the document: undo leaves it alone).
    lapse: Lapse,
}

impl Editor {
    pub fn new(mut document: Document) -> Editor {
        let lapse = Lapse::taken(&mut document);
        let layer = document.layers.last().map_or(0, |l| l.id);
        let composite = Composite::new(document.width, document.height);
        let solid = solid_raster(document.width, document.height);
        let mut e = Editor {
            solid,
            document,
            layer,
            on_mask: false,
            others: Vec::new(),
            show_mask_area: false,
            alone: None,
            drafts_hidden: Vec::new(),
            picked: None,
            object_drag: None,
            waiting: Waiting::default(),
            moves: (0, 0, 0),
            run_before: None,
            drag3d: None,
            scene_tools: model3d::SceneTools::default(),
            presses: 0,
            comic_pick: None,
            comic_drag: None,
            slider_held: false,
            perspective_picks: None,
            object_thickness: false,
            key_drag: None,
            key_interp: craftstudiopaint_engine::animation::Interp::Smooth,
            object_move_all: false,
            comps_show_added: true,
            key_rows_open: true,
            object_for_now: false,
            object_select: 0,
            transparent_open: false,
            object_area: false,
            object_area_of: 1,
            tiling_open: false,
            texture_plus: 0,
            point_process: correct::POINT_PROCESS_DEFAULT,
            point_tool: false,
            point_hover: None,
            point_drag: None,
            correct_sub: 0,
            line_fix: [correct::LineFix::SIMPLIFY, correct::LineFix::CONNECT],
            fix_drag: None,
            pinch: correct::Pinch::DEFAULT,
            pinch_drag: None,
            line_width: correct::LineWidth::DEFAULT,
            width_drag: None,
            redraw: correct::Redraw::DEFAULT,
            redraw_drag: None,
            redraw_width: correct::RedrawWidth::DEFAULT,
            width_redraw_drag: None,
            composite,
            coarse: None,
            fence: None,
            press: pressing::Press::default(),
            last_edit: None,
            history: History::new(UNDO_STEPS),
            prefs: crate::prefs::Prefs::default(),
            tools: ToolSet::defaults(),
            colour: Rgba::BLACK,
            sub_colour: Rgba::WHITE,
            clear_colour: false,
            strokes: 0,
            view: View::fit((1, 1), (1, 1)),
            flipped: false,
            viewport: Viewport::default(),
            fitted: true,
            fit_margin: FIT_MARGIN,
            stroke: None,
            selection: None,
            last_selection: None,
            quick_mask: None,
            job: None,
            text_edit: None,
            text_select_version: 0,
            preview: None,
            shown_before: None,
            transform: None,
            mesh_modes: [0; 5],
            snapping: Default::default(),
            liquify: Default::default(),
            liquify_in_hand: false,
            liquify_drag: None,
            liquified: Vec::new(),
            ruler_drag: None,
            ruler_making: None,
            ruler_shapes: rulers::RulerShapes::default(),
            frame_settings: frames::FrameSettings::default(),
            comic: comic::ComicSettings::default(),
            comic_making: None,
            frame_making: None,
            snap_rulers: true,
            snap_special: true,
            perspective_toggles: [true; 3],
            snap_grid: false,
            grid: grid::Grid::default(),
            ruler_lines: 2,
            ruler_mirror: true,
            held: (false, false),
            finger: false,
            on_tablet: cfg!(any(target_os = "android", target_os = "ios")),
            unpressed: false,
            held_stroke: None,
            refer_switch: false,
            hover: None,
            revision: 1,
            edits: 0,
            step_name: None,
            setting_changes: 0,
            colours: crate::colours::Colours::default(),
            clipboard: None,
            clipboard_area: craftstudiopaint_engine::geom::IRect::EMPTY,
            figure: None,
            figure_settings: figures::FigureSettings::default(),
            playback: None,
            play: animating::PlaySettings::default(),
            lapse,
        };
        e.document.show_frame();
        e.fit();
        e
    }

    fn changed(&mut self) {
        if self.key_editing() {
            self.key_editing_follows();
        }
        // what each animation folder shows follows the frame, the tracks and the cels
        self.document.show_frame();
        self.document.follow_comps(self.comps_show_added);
        self.revision = self.revision.wrapping_add(1);
        self.last_edit = None;
    }

    /// Something shown changed outside the document (the interface's colours round the canvas).
    pub fn mark_changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Takes what all open documents share from `other` (the editor of the document shown until
    /// now): the tools and their settings, the colours, the clipboard, the rulers' and frames'
    /// settings, the Preferences, the screen's size and the keys held. The document, its view,
    /// history and selection stay each document's own.
    pub fn take_shared_from(&mut self, other: &mut Editor) {
        std::mem::swap(&mut self.tools, &mut other.tools);
        std::mem::swap(&mut self.colour, &mut other.colour);
        std::mem::swap(&mut self.sub_colour, &mut other.sub_colour);
        std::mem::swap(&mut self.clear_colour, &mut other.clear_colour);
        std::mem::swap(&mut self.colours, &mut other.colours);
        std::mem::swap(&mut self.clipboard, &mut other.clipboard);
        std::mem::swap(&mut self.clipboard_area, &mut other.clipboard_area);
        std::mem::swap(&mut self.figure, &mut other.figure);
        std::mem::swap(&mut self.figure_settings, &mut other.figure_settings);
        std::mem::swap(&mut self.play, &mut other.play);
        std::mem::swap(&mut self.frame_settings, &mut other.frame_settings);
        std::mem::swap(&mut self.comic, &mut other.comic);
        std::mem::swap(&mut self.ruler_shapes, &mut other.ruler_shapes);
        std::mem::swap(&mut self.snap_rulers, &mut other.snap_rulers);
        std::mem::swap(&mut self.snap_special, &mut other.snap_special);
        std::mem::swap(&mut self.perspective_toggles, &mut other.perspective_toggles);
        std::mem::swap(&mut self.snap_grid, &mut other.snap_grid);
        std::mem::swap(&mut self.ruler_lines, &mut other.ruler_lines);
        std::mem::swap(&mut self.ruler_mirror, &mut other.ruler_mirror);
        std::mem::swap(&mut self.object_thickness, &mut other.object_thickness);
        std::mem::swap(&mut self.key_interp, &mut other.key_interp);
        std::mem::swap(&mut self.object_move_all, &mut other.object_move_all);
        std::mem::swap(&mut self.comps_show_added, &mut other.comps_show_added);
        std::mem::swap(&mut self.key_rows_open, &mut other.key_rows_open);
        std::mem::swap(&mut self.scene_tools, &mut other.scene_tools);
        std::mem::swap(&mut self.object_select, &mut other.object_select);
        std::mem::swap(&mut self.transparent_open, &mut other.transparent_open);
        std::mem::swap(&mut self.object_area, &mut other.object_area);
        std::mem::swap(&mut self.object_area_of, &mut other.object_area_of);
        std::mem::swap(&mut self.tiling_open, &mut other.tiling_open);
        std::mem::swap(&mut self.object_for_now, &mut other.object_for_now);
        std::mem::swap(&mut self.point_process, &mut other.point_process);
        std::mem::swap(&mut self.point_tool, &mut other.point_tool);
        std::mem::swap(&mut self.correct_sub, &mut other.correct_sub);
        std::mem::swap(&mut self.line_fix, &mut other.line_fix);
        std::mem::swap(&mut self.pinch, &mut other.pinch);
        std::mem::swap(&mut self.line_width, &mut other.line_width);
        std::mem::swap(&mut self.redraw, &mut other.redraw);
        std::mem::swap(&mut self.redraw_width, &mut other.redraw_width);
        std::mem::swap(&mut self.viewport, &mut other.viewport);
        std::mem::swap(&mut self.fit_margin, &mut other.fit_margin);
        std::mem::swap(&mut self.held, &mut other.held);
        std::mem::swap(&mut self.liquify, &mut other.liquify);
        std::mem::swap(&mut self.liquify_in_hand, &mut other.liquify_in_hand);
        std::mem::swap(&mut self.mesh_modes, &mut other.mesh_modes);
        std::mem::swap(&mut self.snapping, &mut other.snapping);
        // (the Preferences are the app's: a page or a document opened after works by them too)
        self.set_prefs(other.prefs.clone());
        self.strokes = self.strokes.max(other.strokes);
        self.setting_changes = self.setting_changes.wrapping_add(other.setting_changes).wrapping_add(1);
        // shown afresh: past every revision either showed
        self.revision = self.revision.max(other.revision).wrapping_add(1);
        self.last_edit = None;
    }

    /// Ends what is under way before the document is put aside: a stroke, a selection or shape
    /// being drawn, a text being typed (kept).
    pub fn settle(&mut self) {
        self.call_off_preview();
        self.end_work();
        self.cancel_job();
    }

    /// Whether a dialog's change is shown on the canvas without being made yet.
    pub fn previewing(&self) -> bool {
        self.preview.is_some() || self.shown_before.is_some()
    }

    /// A change a dialog shows but that wasn't kept is taken back.
    fn call_off_preview(&mut self) {
        self.adjust_cancel();
        if self.shown_before.is_some() {
            self.lines_and_tones_show(None);
        }
    }

    /// Ends what is under way before the document is changed another way: a stroke, and a transform
    /// or a text being typed, kept as the step it is. So the change after it is a step of its own,
    /// from the document as it is then.
    fn end_work(&mut self) {
        self.end_stroke();
        // (the name asked for is the change's to come)
        let name = self.step_name.take();
        self.object_release_3d();
        if self.transforming() {
            self.transform_commit();
        }
        if self.text_edit.is_some() {
            self.text_commit();
        }
        self.step_name = name;
    }

    /// The document counts as changed since it was saved (a document made from a picture).
    pub fn mark_edited(&mut self) {
        self.edits = self.edits.wrapping_add(1);
        self.changed();
    }

    /// Selects `s` as it is.
    #[cfg(test)]
    pub(crate) fn set_selection_for_test(&mut self, s: craftstudiopaint_engine::selection::Selection) {
        self.selection = Selected::new(s);
    }

    /// The document, to set up what a test starts from.
    #[cfg(test)]
    pub(crate) fn document_for_test(&mut self) -> &mut craftstudiopaint_engine::document::Document {
        self.changed();
        &mut self.document
    }

    /// Changes whenever the document changes (not the view).
    pub fn edits(&self) -> u64 {
        self.edits
    }

    /// Changes whenever anything shown changes.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn canvas_size(&self) -> (u32, u32) {
        self.document.size()
    }

    /// The layer painted on.
    pub fn layer(&self) -> LayerId {
        self.layer
    }

    /// Whether the chosen layer's mask is painted on (else its picture).
    pub fn on_mask(&self) -> bool {
        self.on_mask
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            document: self.document.clone(),
            layer: self.layer,
            on_mask: self.on_mask,
            selection: self.selection.clone(),
            quick_mask: self.quick_mask,
        }
    }

    fn restore(&mut self, s: Snapshot) {
        // a step that changed the canvas's size (a crop) brings its picture's size back too
        if s.document.size() != self.document.size() {
            self.composite = Composite::new(s.document.width, s.document.height);
        }
        // (a keyed layer being drawn on stays so: no step of its own)
        let editing = self.animation().and_then(|a| a.editing);
        self.document = s.document;
        if let Some(a) = self.document.animation.as_mut() {
            a.editing = editing.filter(|id| a.timeline().is_some_and(|t| t.keys(*id).is_some()));
        }
        self.layer = s.layer;
        self.on_mask = s.on_mask;
        self.selection = s.selection.filter(|sel| sel.fits(self.document.size()));
        self.quick_mask = s.quick_mask.filter(|(id, _)| self.document.layer(*id).is_some());
        if self.chosen_gone() {
            self.layer = self.document.layers.last().map_or(PAPER, |l| l.id);
        }
        self.on_mask &= self.document.layer(self.layer).is_some_and(|l| l.mask.is_some());
        let (doc, chosen) = (&self.document, self.layer);
        self.others.retain(|id| *id != chosen && doc.layer(*id).is_some());
        self.picked = None;
        self.changed();
    }

    // ---- layers ----

    /// Whether the chosen layer is gone (neither a layer nor the paper is chosen).
    pub(crate) fn chosen_gone(&self) -> bool {
        self.document.layer(self.layer).is_none() && !self.paper_chosen()
    }

    /// Whether the paper is chosen in the layer palette (nothing paints on it: measured).
    pub fn paper_chosen(&self) -> bool {
        self.layer == PAPER && self.document.paper.present
    }

    /// Chooses the paper (its row pressed in the layer palette); false when there is none.
    pub fn select_paper(&mut self) -> bool {
        if !self.document.paper.present {
            return false;
        }
        self.end_stroke();
        self.layer = PAPER;
        self.on_mask = false;
        self.others.clear();
        self.picked = None;
        self.changed();
        true
    }

    /// Whether the layer palette's Delete can take the chosen layer, or the paper when it is
    /// chosen: something, a layer or the paper, is always left (measured).
    pub fn can_delete_layer(&self) -> bool {
        self.document.can_delete(self.layer)
    }

    /// Locks or unlocks the paper while it is chosen (the lock flag; an undo step, measured).
    pub fn toggle_paper_lock(&mut self) -> bool {
        if !self.paper_chosen() {
            return false;
        }
        self.name_step("Lock Layer");
        self.edit_document(None, |e| {
            e.document.paper.locked = !e.document.paper.locked;
            true
        })
    }

    /// Chooses layer `id` to work on (its picture, not its mask); false if there is none.
    pub fn select_layer(&mut self, id: LayerId) -> bool {
        if self.document.layer(id).is_none() {
            return false;
        }
        self.end_stroke();
        self.layer = id;
        self.on_mask = false;
        self.others.clear();
        self.picked = None;
        self.comic_unpick_others(id);
        self.changed();
        true
    }

    /// A change to the document: what it was goes on the undo list (unless `run` continues the
    /// last edit of the same kind), then `f` changes it. False when `f` changes nothing.
    fn edit_document(&mut self, run: Option<Edit>, f: impl FnOnce(&mut Editor) -> bool) -> bool {
        self.end_work();
        let name = self.take_step_name();
        let continues = run.is_some() && self.last_edit == run;
        let before = self.snapshot();
        if !f(self) {
            return false;
        }
        if !continues {
            self.history.record(before, name);
        }
        self.edits += 1;
        self.changed();
        self.last_edit = run;
        true
    }

    /// The next step is called `name` (else it takes the tool in hand's).
    pub(crate) fn name_step(&mut self, name: &'static str) {
        self.step_name = Some(name);
    }

    /// The name of the step being made: the one asked for, else the tool in hand's ("tool /
    /// group / sub tool", as a stroke's).
    fn take_step_name(&mut self) -> String {
        match self.step_name.take() {
            Some(n) => n.to_owned(),
            None => self.tool_step_name(),
        }
    }

    /// The tool in hand's step name: its tool, group and sub tool.
    pub fn tool_step_name(&self) -> String {
        let t = &self.tools;
        let tool = t.tool().map_or("", |x| x.name.as_str());
        let group = t.group().map_or("", |g| g.name.as_str());
        format!("{tool}/{group}/{}", t.sub_tool().name)
    }

    /// The steps' names in the order they were made: those made, then those undone (the next to
    /// redo first).
    pub fn history_names(&self) -> (Vec<String>, Vec<String>) {
        let (done, undone) = self.history.names();
        (done.into_iter().map(str::to_owned).collect(), undone.into_iter().map(str::to_owned).collect())
    }

    /// How many steps are made (and could be undone).
    pub fn history_done(&self) -> usize {
        self.history.done()
    }

    /// Goes to the document as it was after `steps` steps (0: as it began), undoing or redoing as
    /// many; false when it is there already.
    pub fn go_to_step(&mut self, steps: usize) -> bool {
        let mut moved = false;
        while self.history.done() > steps && self.undo() {
            moved = true;
        }
        while self.history.done() < steps && self.redo() {
            moved = true;
        }
        moved
    }

    /// A new raster layer just above the chosen one, chosen.
    pub fn add_layer(&mut self) -> LayerId {
        self.name_step("New Raster Layer");
        self.add_kind(LayerKind::Raster)
    }

    /// A new folder just above the chosen layer, chosen.
    pub fn add_folder(&mut self) -> LayerId {
        self.name_step("New Layer Folder");
        self.add_with(
            |e| {
                let id = e.document.add_above(Some(e.layer), LayerKind::Folder);
                e.new_folder_blend(id);
                id
            },
            false,
        )
    }

    /// Folder `id`, just made by a command, put in Through when the preferences ask.
    pub(crate) fn new_folder_blend(&mut self, id: LayerId) {
        if self.prefs.folders_through
            && let Some(l) = self.document.layer_mut(id)
        {
            l.blend = LayerBlend::Through;
        }
    }

    /// A new vector layer just above the chosen one, chosen.
    pub fn add_vector_layer(&mut self) -> LayerId {
        self.name_step("New vector layer");
        self.add_kind(LayerKind::Vector)
    }

    fn add_kind(&mut self, kind: LayerKind) -> LayerId {
        self.add_with(|e| e.document.add_above(Some(e.layer), kind), false)
    }

    /// Adds a layer by `make` (given the editor, returning its id) as one undo step and chooses
    /// it, painting its mask when `on_mask`.
    fn add_with(&mut self, make: impl FnOnce(&mut Editor) -> LayerId, on_mask: bool) -> LayerId {
        let mut id = 0;
        self.edit_document(None, |e| {
            id = make(e);
            e.layer = id;
            e.others.clear();
            e.on_mask = on_mask && e.document.layer(id).is_some_and(|l| l.mask.is_some());
            true
        });
        id
    }

    /// A new fill layer of the main colour just above the chosen one, chosen with its mask to
    /// paint on.
    pub fn add_fill_layer(&mut self) -> LayerId {
        self.name_step("New Fill Layer");
        self.add_with(|e| e.document.add_fill(Some(e.layer), e.colour), true)
    }

    /// A new gradient layer from the main colour to the sub colour, down the canvas.
    pub fn add_gradient_layer(&mut self) -> LayerId {
        self.name_step("New Gradient Layer");
        self.add_with(|e| e.document.add_gradient(Some(e.layer), e.colour, e.sub_colour), true)
    }

    /// A new tone layer (a 40 % fill turned into 60 lpi dots).
    pub fn add_tone_layer(&mut self) -> LayerId {
        self.name_step("New Tone Layer");
        self.add_with(|e| e.document.add_tone(Some(e.layer)), true)
    }

    /// A new text layer saying `text` in the main colour, its corner a tenth of the way into the
    /// canvas. (Where a tap would put it comes with the text tool.)
    pub fn add_text_layer(&mut self, text: &str) -> LayerId {
        let (w, h) = self.canvas_size();
        let t = TextBox::new(text, w as f32 / 10.0, h as f32 / 10.0, DEFAULT_SIZE, self.colour);
        self.name_step("New Text Layer");
        self.add_with(|e| e.document.add_text(Some(e.layer), t), false)
    }

    /// The chosen text layer's text becomes `text` (and its name with it).
    pub fn set_layer_text(&mut self, text: &str) -> bool {
        let id = self.layer;
        self.name_step("Edit Text");
        self.edit_document(None, |e| {
            let Some(l) = e.document.layer_mut(id) else { return false };
            let Some(t) = l.text.as_mut().filter(|t| t.text != text) else { return false };
            t.text = text.to_owned();
            l.name = t.name();
            e.document.redraw(id);
            true
        })
    }

    /// Clears the chosen layers' pixels, a chosen folder's (a vector layer's lines; on a mask, shows all
    /// again): inside the selection when there is one, else the object tool's picked lines when it has
    /// some, else the whole layer.
    pub fn clear_layer(&mut self) -> bool {
        // a 3D layer's picked objects; without any its picture stays (it is drawn from its space)
        if self.scene().is_some() && !self.on_mask {
            return self.deletes_3d() && self.delete_picked_3d();
        }
        if self.selection.is_some() {
            return self.clear_selected(false);
        }
        if self.picked.as_ref().is_some_and(|p| p.layer == self.layer && !p.lines.is_empty() && !self.on_mask) {
            return self.delete_picked_lines();
        }
        self.name_step("Delete");
        self.edit_document(None, |e| {
            let mut changed = false;
            for t in e.acted_on(Act::Clear) {
                changed |= e.document.layer_mut(t.layer).is_some_and(|l| cleared(l, t.mask));
            }
            changed
        })
    }

    /// Fills the chosen raster layers with `colour` (keeping each pixel's opacity when its
    /// transparency is locked); on its mask, hides all.
    pub fn fill_layer(&mut self, colour: Rgba) -> bool {
        if self.selection.is_some() {
            return self.fill_selected(colour);
        }
        let c = colour.clamped().with_alpha(1.0).premultiplied_bytes();
        self.name_step("Fill");
        self.edit_document(None, |e| {
            let targets = e.acted_on(Act::Fill);
            for t in &targets {
                if let Some(l) = e.document.layer_mut(t.layer) {
                    filled(l, t.mask, c);
                }
            }
            !targets.is_empty()
        })
    }

    /// Takes the colour shown at screen point `at` as the main colour; false off the canvas or
    /// where nothing shows.
    pub fn pick_colour(&mut self, at: Vec2) -> bool {
        match self.colour_under(at) {
            Some(rgb) => {
                self.set_colour(Rgba::from_rgb_hex(rgb));
                true
            }
            None => false,
        }
    }

    /// The canvas's colour (`0xRRGGBB`) under screen point `at`, as the layers show it over the
    /// paper, the selection layers left out (read: the eyedropper's render lays none over the
    /// picture); none off the canvas or where nothing shows.
    pub fn colour_under(&mut self, at: Vec2) -> Option<u32> {
        let p = self.screen_to_canvas(at)?;
        let (w, h) = self.canvas_size();
        if !(p.x >= 0.0 && p.y >= 0.0 && p.x < w as f32 && p.y < h as f32) {
            return None;
        }
        self.flush();
        let (x, y) = (p.x as u32, p.y as u32);
        let [r, g, b, a] = self.composite.plain().pixel(x, y);
        if a == 0 {
            return None;
        }
        let un = |v: u8| ((f32::from(v) / f32::from(a)).min(1.0) * 255.0).round() as u32;
        Some(un(r) << 16 | un(g) << 8 | un(b))
    }

    /// The colour (`0xRRGGBB`) the window shows at screen point `at` when the canvas is laid over
    /// `behind`: its pixel there over that colour; none off the canvas.
    pub fn colour_shown(&mut self, at: Vec2, behind: u32) -> Option<u32> {
        let p = self.screen_to_canvas(at)?;
        let (w, h) = self.canvas_size();
        if !(p.x >= 0.0 && p.y >= 0.0 && p.x < w as f32 && p.y < h as f32) {
            return None;
        }
        self.flush();
        let px = self.composite.picture().pixel(p.x as u32, p.y as u32);
        let k = 255 - u32::from(px[3]);
        let mix = |c: u8, s: u32| ((u32::from(c) * 255 + ((behind >> s) & 0xFF) * k + 127) / 255).min(255) << s;
        Some(mix(px[0], 16) | mix(px[1], 8) | mix(px[2], 0))
    }

    /// A new document in place of this one: its history gone, its top layer chosen, the view
    /// fitted again; the tools and colours stay.
    pub fn replace_document(&mut self, mut document: Document) {
        self.end_stroke();
        self.lapse = Lapse::taken(&mut document);
        self.layer = document.layers.last().map_or(0, |l| l.id);
        self.on_mask = false;
        self.others.clear();
        self.alone = None;
        self.drafts_hidden.clear();
        self.picked = None;
        self.composite = Composite::new(document.width, document.height);
        self.fence = None;
        self.document = document;
        self.selection = None;
        self.last_selection = None;
        self.quick_mask = None;
        self.text_edit = None;
        self.history.clear();
        self.run_parted();
        self.flipped = false;
        self.view = View::fit((1, 1), (1, 1));
        self.fit_turned(0.0);
        self.changed();
    }

    /// Turns the chosen layer's tone effect on (60 lpi circles at 45°, as a new tone starts) or
    /// off.
    pub fn toggle_tone(&mut self) -> bool {
        let id = self.layer;
        self.name_step("Tone");
        self.edit_document(None, |e| match e.document.layer_mut(id) {
            Some(l) if !l.is_folder() => {
                l.tone = match l.tone {
                    Some(_) => None,
                    None => Some(craftstudiopaint_engine::fills::Tone::default()),
                };
                true
            }
            _ => false,
        })
    }

    /// Turns the chosen layer's layer colour on or off.
    pub fn toggle_layer_colour(&mut self) -> bool {
        let id = self.layer;
        self.name_step("Layer Color");
        self.edit_document(None, |e| match e.document.layer_mut(id) {
            Some(l) => {
                l.colour.on = !l.colour.on;
                true
            }
            None => false,
        })
    }

    /// Turns the chosen layer's border effect on or off.
    pub fn toggle_border(&mut self) -> bool {
        let id = self.layer;
        self.name_step("Switch use of border effect");
        self.edit_document(None, |e| match e.document.layer_mut(id) {
            Some(l) => {
                l.border.on = !l.border.on;
                true
            }
            None => false,
        })
    }

    /// The chosen layer's border thickness, pixels (a run of changes is one undo step).
    pub fn set_border_thickness(&mut self, thickness: f32) -> bool {
        if !thickness.is_finite() {
            return false;
        }
        let id = self.layer;
        let t = ((thickness * 10.0).round() / 10.0).clamp(fills::BORDER_MIN, fills::BORDER_MAX);
        self.name_step("Change edge thickness");
        self.edit_document(Some(Edit::Border(id)), |e| match e.document.layer_mut(id) {
            Some(l) if l.border.thickness != t => {
                l.border.thickness = t;
                true
            }
            _ => false,
        })
    }

    /// The chosen layer's border colour.
    pub fn set_border_colour(&mut self, colour: Rgba) -> bool {
        let id = self.layer;
        let c = colour.clamped().with_alpha(1.0);
        self.name_step("Change edge color");
        self.edit_document(None, |e| match e.document.layer_mut(id) {
            Some(l) if l.border.colour != c => {
                l.border.colour = c;
                true
            }
            _ => false,
        })
    }

    /// The chosen layer's tone's Reflect layer opacity tick (see [`fills::Tone::reflect_opacity`]);
    /// false without a tone or when it was so already.
    pub fn set_tone_reflects_opacity(&mut self, on: bool) -> bool {
        let id = self.layer;
        self.name_step("Reflect layer opacity");
        self.edit_document(None, |e| match e.document.layer_mut(id).and_then(|l| l.tone.as_mut()) {
            Some(t) if t.reflect_opacity != on => {
                t.reflect_opacity = on;
                true
            }
            _ => false,
        })
    }

    /// How the chosen layer's colours show. Moving a black and white layer's thresholds joins one
    /// step; switching its Black or White on or off is a step of its own.
    pub fn set_expression(&mut self, expression: fills::Expression) -> bool {
        let id = self.layer;
        let shows = |x: fills::Expression| match x {
            fills::Expression::Mono { black, white, .. } => Some((black, white)),
            _ => None,
        };
        let run =
            shows(expression).is_some_and(|s| self.document.layer(id).is_some_and(|l| shows(l.expression) == Some(s)));
        self.name_step("Change expression color");
        self.edit_document(run.then_some(Edit::Threshold(id)), |e| match e.document.layer_mut(id) {
            Some(l) if l.expression != expression => {
                l.expression = expression;
                l.expression_kept = false;
                true
            }
            _ => false,
        })
    }

    /// Switches the chosen black and white layer's Black (`k` 0) or White (`k` 1) on or off;
    /// false on any other expression.
    pub fn toggle_expression_shows(&mut self, k: u8) -> bool {
        let Some(fills::Expression::Mono { threshold, alpha, black, white }) =
            self.document.layer(self.layer).map(|l| l.expression)
        else {
            return false;
        };
        let (black, white) = if k == 0 { (!black, white) } else { (black, !white) };
        self.set_expression(fills::Expression::Mono { threshold, alpha, black, white })
    }

    /// Deletes the chosen layer, or the paper when it is chosen (something always stays: see
    /// [`Editor::can_delete_layer`]); the next one down the list is chosen (else the one above,
    /// else the paper, measured); the paper gone, the bottom row. The Quick Mask's layer ends Quick
    /// Mask first (read: it becomes an ordinary selection layer, then goes).
    pub fn delete_layer(&mut self) -> bool {
        self.name_step("Delete Layer");
        self.edit_document(None, |e| {
            e.quick_mask_to_selection_layer(e.layer);
            if e.layer == PAPER {
                if !e.document.delete(PAPER) {
                    return false;
                }
                e.layer = e.document.listed().last().map_or(PAPER, |(_, l)| l.id);
                e.on_mask = false;
                return true;
            }
            let next = {
                let listed = e.document.listed();
                listed.iter().position(|(_, l)| l.id == e.layer).and_then(|i| {
                    let depth = listed.get(i).map_or(0, |(d, _)| *d);
                    listed
                        .iter()
                        .skip(i + 1)
                        .find(|(d, _)| *d <= depth)
                        .or_else(|| i.checked_sub(1).and_then(|j| listed.get(j)))
                        .map(|(_, l)| l.id)
                })
            };
            // a cel deleted: its keys go from the timelines (the official help)
            let cel = e.document.cel_of(e.layer).filter(|c| *c == e.layer).and_then(|c| {
                let folder = e.document.place(c).and_then(|p| p.parent)?;
                Some((folder, e.document.layer(c)?.name.clone()))
            });
            if !e.document.delete(e.layer) {
                return false;
            }
            if let Some((folder, name)) = cel {
                e.cel_deleted(folder, &name);
            }
            e.layer = next.or_else(|| e.document.layers.last().map(|l| l.id)).unwrap_or(PAPER);
            e.on_mask = false;
            true
        })
    }

    /// Moves the chosen layer one place up or down (into and out of folders as it meets them).
    pub fn move_layer(&mut self, up: bool) -> bool {
        self.name_step("Move Layer");
        self.edit_document(None, |e| e.document.shift(e.layer, up))
    }

    /// Shows or hides layer `id`: not an undo step (measured), so it stays as it is whichever
    /// step is gone to.
    pub fn set_layer_visible(&mut self, id: LayerId, visible: bool) -> bool {
        match self.document.layer_mut(id) {
            Some(l) if l.visible != visible => l.visible = visible,
            _ => return false,
        }
        self.end_stroke();
        self.history.each_snapshot(|s| {
            if let Some(l) = s.document.layer_mut(id) {
                l.visible = visible;
            }
        });
        self.edits += 1;
        self.changed();
        true
    }

    /// Opens or closes folder `id` in the list (not an undo step).
    pub fn set_folder_open(&mut self, id: LayerId, open: bool) -> bool {
        match self.document.layer_mut(id) {
            Some(l) if l.is_folder() && l.open != open => {
                l.open = open;
                self.changed();
                true
            }
            _ => false,
        }
    }

    /// The chosen layer's opacity, 0..1 (a run of changes is one undo step).
    pub fn set_layer_opacity(&mut self, opacity: f32) -> bool {
        self.set_opacity_of(self.layer, opacity)
    }

    /// Layer `id`'s opacity (see [`Editor::set_layer_opacity`]).
    fn set_opacity_of(&mut self, id: LayerId, opacity: f32) -> bool {
        if !opacity.is_finite() {
            return false;
        }
        let v = opacity.clamp(0.0, 1.0);
        self.name_step("Change layer opacity");
        self.edit_document(Some(Edit::Opacity(id)), |e| match e.document.layer_mut(id) {
            Some(l) if l.opacity != v => {
                l.opacity = v;
                // keyframes on: the opacity keyed at the frame shown (measured)
                e.key_opacity(id, v);
                true
            }
            _ => false,
        })
    }

    /// The chosen layer's blending mode (through only for folders).
    pub fn set_layer_blend(&mut self, blend: LayerBlend) -> bool {
        let id = self.layer;
        self.name_step("Change blending mode");
        self.edit_document(None, |e| match e.document.layer_mut(id) {
            Some(l) if l.blend != blend && (l.is_folder() || blend != LayerBlend::Through) => {
                l.blend = blend;
                true
            }
            _ => false,
        })
    }

    /// The selected layers' palette colour (`0xRRGGBB`; none: no colour), all of them at once (the
    /// official help: several layers selected change together).
    pub fn set_palette_colour(&mut self, colour: Option<u32>) -> bool {
        let ids = self.selected_layers();
        self.name_step(if colour.is_some() { "Change layer palette color" } else { "Turn off palette color" });
        self.edit_document(None, |e| {
            let mut changed = false;
            for id in &ids {
                if let Some(l) = e.document.layer_mut(*id)
                    && l.palette != colour
                {
                    l.palette = colour.map(|c| c & 0xFF_FFFF);
                    changed = true;
                }
            }
            changed
        })
    }

    /// Turns the chosen layer's palette colour showing in its folder (`canvas` false) or over the
    /// canvas over; only while it has a colour (measured: the lines greyed without one).
    pub fn toggle_palette_display(&mut self, canvas: bool) -> bool {
        let id = self.layer;
        self.name_step("Change layer palette color settings");
        self.edit_document(None, |e| {
            let Some(l) = e.document.layer_mut(id).filter(|l| l.palette.is_some()) else { return false };
            let f = if canvas { &mut l.palette_on_canvas } else { &mut l.palette_in_folder };
            *f = !*f;
            true
        })
    }

    /// Turns one of the chosen layer's flags over (a folder has no locked transparency or draft).
    /// Locking the Quick Mask's layer or its transparent pixels ends Quick Mask first (read: it
    /// becomes an ordinary selection layer).
    pub fn toggle_layer_flag(&mut self, flag: LayerFlag) -> bool {
        let id = self.layer;
        self.name_step(match flag {
            LayerFlag::Clip => "Clip at Layer Below",
            LayerFlag::Lock => "Lock Layer",
            LayerFlag::LockAlpha => "Lock Transparent Pixels",
            LayerFlag::Reference => "Set as Reference Layer",
            LayerFlag::Draft => "Set as Draft Layer",
        });
        self.edit_document(None, |e| {
            if matches!(flag, LayerFlag::Lock | LayerFlag::LockAlpha) {
                e.quick_mask_to_selection_layer(id);
            }
            let Some(l) = e.document.layer_mut(id) else { return false };
            let raster = !l.is_folder();
            // a selection layer is never made a draft (read: the draft setters leave it as it is)
            let draft_ok = raster && !l.selection;
            let f = match flag {
                LayerFlag::Clip => &mut l.clip,
                LayerFlag::Lock => &mut l.locked,
                LayerFlag::LockAlpha if raster => &mut l.lock_alpha,
                LayerFlag::Reference => &mut l.reference,
                LayerFlag::Draft if draft_ok => &mut l.draft,
                _ => return false,
            };
            *f = !*f;
            true
        })
    }

    /// Gives the chosen layer a mask showing everything, and edits it.
    pub fn add_mask(&mut self) -> bool {
        let (w, h) = self.canvas_size();
        self.name_step("Create Layer Mask");
        self.edit_document(None, |e| match e.document.layer_mut(e.layer) {
            Some(l) if l.mask.is_none() => {
                l.mask = Some(Mask::clear(w, h));
                e.on_mask = true;
                true
            }
            _ => false,
        }) && self.mask_made()
    }

    /// A layer mask was made: its area shown when the Preferences ask (true).
    pub(crate) fn mask_made(&mut self) -> bool {
        if self.prefs.mask_shown_on_make {
            self.set_show_mask_area(true);
        }
        true
    }

    /// Takes the chosen layer's mask away.
    pub fn delete_mask(&mut self) -> bool {
        self.name_step("Delete Mask");
        self.edit_document(None, |e| match e.document.layer_mut(e.layer) {
            Some(l) if l.mask.is_some() => {
                l.mask = None;
                e.on_mask = false;
                true
            }
            _ => false,
        })
    }

    /// Turns the chosen layer's mask on or off.
    pub fn toggle_mask(&mut self) -> bool {
        self.name_step("Enable Mask");
        self.edit_document(None, |e| match e.document.layer_mut(e.layer).and_then(|l| l.mask.as_mut()) {
            Some(m) => {
                m.enabled = !m.enabled;
                true
            }
            None => false,
        })
    }

    /// Paints on the chosen layer's mask (`true`) or its picture.
    pub fn edit_mask(&mut self, on: bool) -> bool {
        let has = self.document.layer(self.layer).is_some_and(|l| l.mask.is_some());
        if on == self.on_mask || (on && !has) {
            return false;
        }
        self.end_stroke();
        self.on_mask = on;
        self.changed();
        true
    }

    /// Shows or hides the paper (as a layer's eye: not an undo step).
    pub fn set_paper_visible(&mut self, visible: bool) -> bool {
        if self.document.paper.visible == visible || !self.document.paper.present {
            return false;
        }
        self.end_stroke();
        self.document.paper.visible = visible;
        self.history.each_snapshot(|s| s.document.paper.visible = visible);
        self.edits += 1;
        self.changed();
        true
    }

    /// The paper's colour, `rgb` (`0xRRGGBB`), as one undo step ("Change paper color": GUESS, the
    /// step's name). False when nothing changes: there is no paper, it is locked (its swatch is
    /// greyed then: measured), or it has that colour.
    pub fn set_paper_colour(&mut self, rgb: u32) -> bool {
        let p = self.document.paper;
        if !p.present || p.locked || p.colour.rgb_hex() & 0xFF_FFFF == rgb & 0xFF_FFFF {
            return false;
        }
        self.end_stroke();
        self.name_step("Change paper color");
        self.edit_document(None, |e| {
            e.document.paper.colour = Rgba::from_rgb_hex(rgb & 0xFF_FFFF);
            true
        })
    }

    // ---- undo ----

    pub fn undo(&mut self) -> bool {
        // measured: inside a transform its last change is taken back, never the steps before it
        if self.transforming() {
            return self.transform_undo();
        }
        // (the public guide: while a line is laid point by point, its last point)
        if self.take_point_back() {
            return true;
        }
        self.end_work();
        self.run_parted();
        let mut current = self.snapshot();
        if self.history.undo(&mut current) {
            self.restore(current);
            self.edits += 1;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if self.transforming() {
            return self.transform_redo();
        }
        self.end_work();
        self.run_parted();
        let mut current = self.snapshot();
        if self.history.redo(&mut current) {
            self.restore(current);
            self.edits += 1;
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        self.lays_points() || self.transform_steps().map_or_else(|| self.history.can_undo(), |s| s.0)
    }

    pub fn can_redo(&self) -> bool {
        self.transform_steps().map_or_else(|| self.history.can_redo(), |s| s.1)
    }

    // ---- tools ----

    pub fn tools(&self) -> &ToolSet {
        &self.tools
    }

    /// Changes the tools (choosing, settings); a stroke under way ends first.
    pub fn tools_mut(&mut self) -> &mut ToolSet {
        self.end_stroke();
        self.changed();
        self.setting_changes += 1;
        &mut self.tools
    }

    /// Whether something is being drawn: a stroke, or a selection, a figure or a gradient.
    pub(crate) fn drawing(&self) -> bool {
        self.stroke.is_some() || self.job.is_some()
    }

    /// [`Self::tools_mut`] for tools that come in beside the one in hand: what is being drawn goes on, so
    /// the hand has to be what it was once they are in.
    pub(crate) fn tools_beside_a_stroke(&mut self) -> &mut ToolSet {
        self.changed();
        self.setting_changes += 1;
        &mut self.tools
    }

    /// Runs `f` on the tools without counting it as a change (reading every sub tool's rows for
    /// the kept settings, its choices put back after).
    pub(crate) fn with_tools_quiet<T>(&mut self, f: impl FnOnce(&mut ToolSet) -> T) -> T {
        self.tools.set_quiet(true);
        let out = f(&mut self.tools);
        self.tools.set_quiet(false);
        out
    }

    /// Changes whenever the tools' settings or the colours change.
    pub fn setting_changes(&self) -> u64 {
        self.setting_changes
    }

    /// Something kept between launches changed outside the tools and colours (the Sub View's
    /// pictures), so the settings are written again.
    pub fn mark_settings_changed(&mut self) {
        self.setting_changes = self.setting_changes.wrapping_add(1);
    }

    /// The settings in hand.
    pub fn settings(&self) -> &BrushSettings {
        self.tools.settings()
    }

    /// Takes the tool called `name` in hand; false if there is none or it already is.
    pub fn select_tool_named(&mut self, name: &str) -> bool {
        match self.tools.find(name) {
            Some(i) if i != self.tools.current() => self.tools_mut().select_tool(i),
            _ => false,
        }
    }

    /// The size the tool in hand works at, pixels: the liquify tool's own, else the brush's. What the size
    /// sliders, the size keys and a drag for the size show and set.
    pub fn tool_size(&self) -> f32 {
        if self.liquify_in_hand { self.liquify.size } else { self.settings().size_px() }
    }

    /// Sets [`Editor::tool_size`] (kept within its limits).
    pub fn set_tool_size(&mut self, px: f32) {
        if !self.liquify_in_hand {
            self.set_brush_size(px);
        } else if px.is_finite() {
            self.set_liquify(craftstudiopaint_engine::liquify::Liquify { size: px, ..self.liquify });
            self.mark_settings_changed();
        }
    }

    /// Whether the liquify tool is in hand.
    pub fn liquify_in_hand(&self) -> bool {
        self.liquify_in_hand
    }

    pub(crate) fn hold_liquify(&mut self, on: bool) {
        self.liquify_in_hand = on;
    }

    /// The brush size in hand, pixels (kept within its limits).
    pub fn set_brush_size(&mut self, px: f32) {
        if px.is_finite() {
            self.tools_mut().settings_mut().set_size_px(px);
        }
    }

    /// The opacity in hand, 0..1.
    pub fn set_opacity(&mut self, v: f32) {
        if v.is_finite() {
            self.tools_mut().settings_mut().ink.opacity = v.clamp(0.0, 1.0) * 100.0;
        }
    }

    pub fn set_anti_aliasing(&mut self, aa: AntiAliasing) {
        self.tools_mut().settings_mut().anti_aliasing = aa;
    }

    /// The stabilization in hand.
    pub fn set_stabilization(&mut self, v: u32) {
        self.tools_mut().settings_mut().correction.stabilization = v.min(u32::from(MAX_STABILIZATION)) as u8;
    }

    /// The main colour.
    pub fn colour(&self) -> Rgba {
        self.colour
    }

    pub fn set_colour(&mut self, c: Rgba) {
        self.colour = c.clamped();
        // a colour chosen is the one drawn with
        self.clear_colour = false;
        self.setting_changes += 1;
        // a text being typed: its selected characters take it (measured), or the whole text
        if let Some((from, to)) = self.text_selection() {
            let c = self.colour;
            self.style_editing_text(|t| t.set_colour(from, to, c));
        }
        self.changed();
    }

    /// The colour sets and the colour history.
    pub fn colours(&self) -> &crate::colours::Colours {
        &self.colours
    }

    /// Changes the colour sets or history by `f`; true (and kept) when it changed them.
    pub fn edit_colours(&mut self, f: impl FnOnce(&mut crate::colours::Colours, Rgba) -> bool) -> bool {
        let main = self.colour;
        if !f(&mut self.colours, main) {
            return false;
        }
        self.setting_changes += 1;
        self.mark_changed();
        true
    }

    pub fn sub_colour(&self) -> Rgba {
        self.sub_colour
    }

    pub fn set_sub_colour(&mut self, c: Rgba) {
        self.sub_colour = c.clamped();
        self.setting_changes += 1;
        self.changed();
    }

    /// Whether the clear colour is the one in use (drawing and filling take pixels away).
    pub fn clear_colour(&self) -> bool {
        self.clear_colour
    }

    /// The clear colour in use, or the colour it took over from back in use.
    pub fn set_clear_colour(&mut self, on: bool) {
        if self.clear_colour != on {
            self.clear_colour = on;
            self.changed();
        }
    }

    /// The main and sub colours change places.
    pub fn swap_colours(&mut self) {
        std::mem::swap(&mut self.colour, &mut self.sub_colour);
        self.setting_changes += 1;
        self.changed();
    }

    // ---- the view ----

    pub fn view(&self) -> View {
        self.view
    }

    /// The canvas-to-screen map, the mirror included.
    pub fn to_screen(&self) -> Affine {
        if self.flipped {
            let (w, _) = self.canvas_size();
            let mirror = Affine { a: -1.0, b: 0.0, c: 0.0, d: 1.0, e: w as f32, f: 0.0 };
            mirror.then(self.view.to_screen())
        } else {
            self.view.to_screen()
        }
    }

    /// The canvas point under screen point `p`.
    pub fn screen_to_canvas(&self, p: Vec2) -> Option<Vec2> {
        self.to_screen().inverse().map(|m| m.apply(p))
    }

    pub fn flipped(&self) -> bool {
        self.flipped
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// The screen changed size or the bars moved: a fitted canvas is fitted again.
    pub fn set_viewport(&mut self, vp: Viewport) {
        let ok = |v: f32| v.is_finite() && v > 0.0;
        if !(ok(vp.width) && ok(vp.height) && ok(vp.density)) {
            return;
        }
        let insets = vp.insets.map(|v| if v.is_finite() { v.max(0.0) } else { 0.0 });
        let vp = Viewport { insets, ..vp };
        if vp != self.viewport {
            self.viewport = vp;
            if self.fitted {
                self.fit();
            }
            self.changed();
        }
    }

    /// The bars moved for another layout: the zoom stays and the canvas point in the middle of
    /// the screen stays in its middle (measured: switching to the tablet interface keeps the zoom).
    /// Until the screen has a size there is no view to keep: the canvas stays fitted, for its first
    /// size.
    pub fn set_viewport_keeping_view(&mut self, vp: Viewport) {
        let none = Viewport::default();
        if (self.viewport.width, self.viewport.height) == (none.width, none.height) {
            self.set_viewport(vp);
            return;
        }
        let before = self.view_centre();
        let under = self.screen_to_canvas(before);
        self.fitted = false;
        self.set_viewport(vp);
        if let Some(under) = under {
            let now = self.to_screen().apply(under);
            let centre = self.view_centre();
            self.view.gesture(Vec2::ZERO, centre - now, 1.0, 0.0);
            self.changed();
        }
    }

    /// The gap kept round a fitted canvas, interface units (a fitted view fits again).
    pub fn set_fit_margin(&mut self, margin: f32) {
        if margin.is_finite() && margin >= 0.0 && margin != self.fit_margin {
            self.fit_margin = margin;
            if self.fitted {
                self.fit();
            }
        }
    }

    /// The middle of the screen clear of the bars, screen units.
    pub fn view_centre(&self) -> Vec2 {
        let vp = self.viewport;
        let [l, t, r, b] = vp.insets;
        Vec2::new(l + (vp.width - l - r).max(1.0) / 2.0, t + (vp.height - t - b).max(1.0) / 2.0)
    }

    /// The whole canvas centred in the screen clear of the bars, a margin round it, turned and
    /// mirrored as it was.
    pub fn fit(&mut self) {
        self.fit_turned(self.view.rotation());
    }

    fn fit_turned(&mut self, rotation: f32) {
        let vp = self.viewport;
        let m = self.fit_margin * vp.density;
        let [l, t, r, b] = vp.insets;
        let screen = (vp.width.round().max(1.0) as u32, vp.height.round().max(1.0) as u32);
        self.view = View::fit_rotated(self.canvas_size(), screen, [l + m, t + m, r + m, b + m], rotation);
        self.fitted = true;
        self.changed();
    }

    /// The canvas upright and as wide as the screen clear of the bars, `margin` screen pixels either
    /// side, in the middle: a canvas taller than the room runs past its top and foot (a new canvas on a
    /// phone, measured).
    pub fn fit_width(&mut self, margin: f32) {
        self.fit_turned(0.0);
        let vp = self.viewport;
        let [l, _, r, _] = vp.insets;
        let margin = if margin.is_finite() { margin.max(0.0) } else { 0.0 };
        let want = (vp.width - l - r - 2.0 * margin).max(1.0) / self.canvas_size().0.max(1) as f32;
        let now = self.zoom();
        if now > 0.0 && want > now {
            let c = self.view_centre();
            self.view.gesture(c, Vec2::ZERO, want / now, 0.0);
            self.fitted = false;
            self.changed();
        }
    }

    /// The view as it starts: upright, not mirrored, the whole canvas fitted.
    pub fn reset_display(&mut self) {
        self.flipped = false;
        self.fit_turned(0.0);
    }

    /// One step of a gesture (see [`View::gesture`]).
    pub fn gesture(&mut self, pivot: Vec2, pan: Vec2, scale: f32, rotation: f32) {
        self.view.gesture(pivot, pan, scale, rotation);
        self.fitted = false;
        self.changed();
    }

    /// Two fingers' part of [`Editor::gesture`]: the zoom kept between the scale list's smallest and
    /// largest steps while the preferences say so (a canvas already outside them only comes back).
    pub fn two_fingers(&mut self, pivot: Vec2, pan: Vec2, scale: f32, rotation: f32) {
        let now = self.zoom();
        let ends = self.prefs.zoom_steps.first().copied().zip(self.prefs.zoom_steps.last().copied());
        let scale = match ends {
            Some((lo, hi)) if self.prefs.more.zoom_limit && now > 0.0 && scale.is_finite() => {
                (now * scale).clamp(lo.min(now), hi.max(now)) / now
            }
            _ => scale,
        };
        self.gesture(pivot, pan, scale, rotation);
    }

    /// The app takes `share` percent of the system's memory: past what the preferences allow it, the
    /// oldest quarter of the undo steps goes (never the last one), and more the next time it is told.
    pub fn mind_memory(&mut self, share: u8) {
        if u32::from(share) > self.prefs.more.memory_share && self.history.done() > 1 {
            self.history.drop_oldest((self.history.done() / 4).max(1));
            self.changed();
        }
    }

    /// Hands every picture the editor keeps to `f`: the document's, those of the undo steps and of the
    /// clipboard, and what the canvas shows; `f` is told which one is being worked on (the chosen layer's
    /// pixels, or its mask).
    pub(crate) fn each_picture(&mut self, f: &mut impl FnMut(&mut Raster, bool)) {
        let (id, on_mask) = (self.layer, self.on_mask);
        if let Some(l) = self.document.layer_mut(id) {
            f(&mut l.pixels, !on_mask);
            if let Some(m) = &mut l.mask {
                f(&mut m.hidden, on_mask);
            }
        }
        let f = &mut |r: &mut Raster| f(r, false);
        self.document.each_picture(f);
        self.history.each_snapshot(|s| s.document.each_picture(f));
        if let Some(s) = &mut self.shown_before {
            s.document.each_picture(f);
        }
        if let Some(l) = &mut self.clipboard {
            l.each_picture(f);
        }
        let under_way = self.liquify_drag.as_mut().and_then(liquifying::LiquifyDrag::warp);
        self.liquified.iter_mut().chain(under_way).for_each(|w| w.each_picture(f));
        self.composite.each_picture(f);
    }

    /// The tiles packed for this editor's pictures taken in the place of those they had (see
    /// [`crate::resting`]).
    pub(crate) fn settle_tiles(&mut self, rest: &mut craftstudiopaint_engine::raster::Rest) {
        self.each_picture(&mut |r, _| {
            r.settle(rest);
        });
        self.history.recount();
    }

    /// The bytes the undo steps hold beside the document (the pictures no newer one shares).
    pub fn undo_bytes(&mut self) -> u64 {
        let now = self.snapshot();
        self.history.weigh(&now, |a, b| {
            let selected = |s: &Snapshot| s.selection.as_ref().map(|s| s.selection.clone());
            a.document.bytes_not_in(&b.document) + selected(a).map_or(0, |s| s.bytes_not_in(selected(b).as_ref()))
        })
    }

    /// Lets the oldest undo steps go until at least `bytes` of memory are free of them, never the last
    /// one: the bytes let go.
    pub fn let_go_of_undo(&mut self, bytes: u64) -> u64 {
        self.undo_bytes();
        let gone = self.history.let_go(bytes);
        if gone > 0 {
            log::info!("{} MB of undo steps let go: {} are left", gone >> 20, self.history.done());
            self.mark_changed();
        }
        gone
    }

    /// The zoom: screen pixels per canvas pixel.
    pub fn zoom(&self) -> f32 {
        self.view.zoom()
    }

    /// Zooms to `zoom` round screen point `pivot`.
    pub fn zoom_to(&mut self, zoom: f32, pivot: Vec2) {
        let now = self.zoom();
        if zoom.is_finite() && zoom > 0.0 && now > 0.0 {
            self.gesture(pivot, Vec2::ZERO, zoom / now, 0.0);
        }
    }

    /// The preferences the editor works by.
    pub fn prefs(&self) -> &crate::prefs::Prefs {
        &self.prefs
    }

    /// Works by preferences `p` from now on.
    pub fn set_prefs(&mut self, p: crate::prefs::Prefs) {
        // fewer undo levels drop the oldest steps
        self.history.set_limit(p.undo_levels as usize);
        self.history.set_gap(Duration::from_millis(u64::from(p.more.undo_gap_ms)));
        let shown = (p.mask_colour, p.mask_opacity) != (self.prefs.mask_colour, self.prefs.mask_opacity);
        // the checker's colours show on the canvas and in the thumbnails: drawn again
        let checker = p.checker != self.prefs.checker;
        self.prefs = p;
        if shown && self.show_mask_area {
            self.changed();
        } else if checker {
            self.mark_changed();
        }
    }

    /// The masked area's tint (red, green, blue, 0..1): the Preferences' colour.
    pub fn mask_area_tint(&self) -> [f32; 3] {
        let c = self.prefs.mask_colour;
        [(c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF].map(|v| v as f32 / 255.0)
    }

    /// The masked area's opacity (0..1) from the Preferences' percent.
    pub fn mask_area_opacity(&self) -> f32 {
        (MASK_AREA_OPACITY * self.prefs.mask_opacity as f32 / 30.0).min(1.0)
    }

    /// Zooms in to the next step of the scale list round `pivot` (the screen's middle if none).
    pub fn zoom_in(&mut self, pivot: Option<Vec2>) {
        let now = self.zoom();
        let steps = &self.prefs.zoom_steps;
        let next = steps.iter().copied().find(|z| *z > now * 1.001).or(steps.last().copied()).unwrap_or(MAX_ZOOM_STEP);
        let pivot = pivot.unwrap_or_else(|| self.view_centre());
        self.zoom_to(next, pivot);
    }

    /// Zooms out to the scale list's step before round `pivot` (the screen's middle if none).
    pub fn zoom_out(&mut self, pivot: Option<Vec2>) {
        let now = self.zoom();
        let steps = &self.prefs.zoom_steps;
        let next =
            steps.iter().rev().copied().find(|z| *z < now / 1.001).or(steps.first().copied()).unwrap_or(MIN_ZOOM_STEP);
        let pivot = pivot.unwrap_or_else(|| self.view_centre());
        self.zoom_to(next, pivot);
    }

    /// The canvas at its own size (one canvas pixel a screen pixel), round the screen's middle.
    pub fn actual_size(&mut self) {
        let centre = self.view_centre();
        self.zoom_to(1.0, centre);
    }

    /// The canvas's turn on the screen, degrees, -180..180 (clockwise positive).
    pub fn rotation_degrees(&self) -> f32 {
        let r = self.view.rotation().to_degrees();
        if r.is_finite() { r } else { 0.0 }
    }

    /// Turns the canvas by `degrees` (clockwise) round the screen's middle.
    pub fn rotate_by(&mut self, degrees: f32) {
        if degrees.is_finite() {
            let centre = self.view_centre();
            self.gesture(centre, Vec2::ZERO, 1.0, degrees.to_radians());
        }
    }

    /// Turns the canvas upright again round the screen's middle.
    pub fn reset_rotation(&mut self) {
        let r = -self.rotation_degrees();
        self.rotate_by(r);
    }

    /// Mirrors the canvas on the screen left to right, round the screen's middle.
    pub fn flip_horizontal(&mut self) {
        let centre = self.view_centre();
        let under = self.screen_to_canvas(centre);
        self.flipped = !self.flipped;
        // the canvas point that was in the middle stays there
        if let Some(under) = under {
            let now = self.to_screen().apply(under);
            self.view.gesture(Vec2::ZERO, centre - now, 1.0, 0.0);
        }
        self.fitted = false;
        self.changed();
    }

    /// Mirrors the canvas on the screen top to bottom: a left-to-right mirror and a half turn.
    pub fn flip_vertical(&mut self) {
        self.flip_horizontal();
        self.rotate_by(180.0);
    }

    // ---- strokes ----

    /// The canvas sample under screen point `at` with the pen's state.
    fn sample(&self, at: Vec2, pen: PenState) -> Option<Sample> {
        let inv = self.to_screen().inverse()?;
        let p = inv.apply(at);
        let upright = if pen.tilt.is_finite() {
            (1.0 - pen.tilt.abs() / std::f32::consts::FRAC_PI_2).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // the lean's direction on the canvas: the screen's direction taken back through the view,
        // counted from the canvas's up (measured: a pen leaning across turns the tips a quarter)
        let azimuth = if pen.azimuth.is_finite() {
            let (dx, dy) = (pen.azimuth.cos(), pen.azimuth.sin());
            let a = (inv.b * dx + inv.d * dy).atan2(inv.a * dx + inv.c * dy) + std::f32::consts::FRAC_PI_2;
            if a > std::f32::consts::PI { a - std::f32::consts::TAU } else { a }
        } else {
            0.0
        };
        let twist = if pen.twist.is_finite() { pen.twist } else { 0.0 };
        let time = if pen.time.is_finite() { pen.time } else { 0.0 };
        Some(Sample { x: p.x, y: p.y, pressure: pen.pressure, tilt: upright, azimuth, twist, time })
    }

    /// Whether a stroke started now is refused: the drawing tools (no transform or operation under
    /// way) with nothing that can be painted chosen (the paper, a folder, a fill, a hidden or locked
    /// layer).
    pub fn refuses_strokes(&self) -> bool {
        if self.transform.is_some() || self.tools.op().is_some() {
            return false;
        }
        self.document.layer(self.layer).is_none_or(|t| {
            let on_mask = self.on_mask && t.mask.is_some();
            !(if on_mask { t.mask_paintable() } else { t.paintable() })
        })
    }

    /// A stroke starts at screen point `at`. False when the layer can't be painted (none, a
    /// folder, a fill, hidden or locked; any layer's mask can be).
    pub fn stroke_begin(&mut self, at: Vec2, pen: PenState) -> bool {
        self.stroke_begin_as(at, pen, true)
    }

    /// A stroke starts, stabilized or not (a mouse's isn't: measured).
    pub fn stroke_begin_as(&mut self, at: Vec2, pen: PenState, stabilized: bool) -> bool {
        if self.transform.is_some() {
            // while transforming, the canvas takes the box's handles; a double press may finish it
            if self.transform_double_press(at, pen.time) {
                return false;
            }
            self.transform_press(at, pen.time);
            return true;
        }
        if self.tools.op().is_some() {
            if self.stroke.is_some() {
                self.stroke_end();
            }
            return self.op_begin(at, pen.time);
        }
        self.end_stroke();
        self.job = None;
        self.liquified.clear();
        let Some(target) = self.document.layer(self.layer) else { return false };
        let on_mask = self.on_mask && target.mask.is_some();
        if !(if on_mask { target.mask_paintable() } else { target.paintable() }) {
            return false;
        }
        let kind = target.kind;
        let mut settings = self.tools.settings().clone();
        let erasing = matches!(settings.ink.blend, BlendMode::Erase | BlendMode::EraseCompare);
        // the clear colour on a layer whose transparent pixels are locked, with the preference on:
        // drawn in opaque white instead (read for the fills; the brushes read the same setting)
        let white = self.clear_colour && !erasing && !on_mask && target.lock_alpha && self.prefs.transparent_white;
        // the clear colour in use: the drawing tools erase (on a mask: hide)
        if self.clear_colour && !erasing && !white {
            settings.ink.blend = BlendMode::Erase;
            settings.ink.mixing = ColourMixing::None;
        }
        if self.unpressed && self.prefs.more.taper_ends {
            made_up::taper(&mut settings);
        }
        let (pixels, colour) = match (&target.mask, on_mask) {
            (Some(m), true) => {
                // the mask keeps what it hides: drawing shows, erasing hides
                let erasing = matches!(settings.ink.blend, BlendMode::Erase | BlendMode::EraseCompare);
                settings.ink.blend = if erasing { BlendMode::Normal } else { BlendMode::Erase };
                settings.ink.mixing = ColourMixing::None;
                (&m.hidden, Rgba::BLACK)
            }
            _ if white => (&target.pixels, Rgba::WHITE),
            _ => (&target.pixels, target.drawing_colour(self.colour)),
        };
        self.strokes = self.strokes.wrapping_add(1);
        let seed = self.strokes.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let engine = StrokeEngine::new(&settings, colour, self.sub_colour, self.zoom(), seed);
        let engine = match (stabilized, self.on_tablet) {
            (false, _) => engine.unstabilized(),
            (true, true) => engine.on_tablet(!self.finger),
            (true, false) => engine,
        };
        let mut paint = StrokePaint::new(pixels, &settings, colour, seed as u32);
        paint.lock_alpha(target.lock_alpha && !on_mask);
        // a black-and-white layer keeps whole pixels, as it is drawn on too
        paint.whole_pixels(
            !on_mask && kind == LayerKind::Raster && matches!(target.expression, fills::Expression::Mono { .. }),
        );
        paint.select(self.selection.as_ref().map(|s| s.selection.clone()));
        // (an eraser on a vector layer takes away lines, whole or in part: nothing holds it there)
        let erasing = matches!(settings.ink.blend, BlendMode::Erase | BlendMode::EraseCompare);
        if on_mask || kind != LayerKind::Vector || !erasing {
            paint.hold(self.fence_for(&settings.overflow));
        }
        let before = self.snapshot();
        let layer = self.layer;
        // a ruler near the start takes the stroke along it (else a guide near it, else the
        // layer's first special ruler); a symmetry ruler copies it
        let snap = self.ruler_for(at).or_else(|| self.guide_for(at)).or_else(|| self.special_for(at));
        let copies = self.symmetry_for();
        let aim = if snap.is_none() { self.perspective_for().map(|r| (r, at, pen.time)) } else { None };
        let snap_grid = snap.is_none() && aim.is_none() && self.snap_grid && self.grid.shown;
        // snapped to the grid, laid as snapped: its staircase's corners sharp (measured)
        let mut engine = if snap_grid { engine.unstabilized() } else { engine };
        match snap.as_ref().and_then(|r| self.on_canvas(r)) {
            Some(r) => engine.along(&r),
            None if snap_grid || snap.is_some() => engine.straight(),
            None => {}
        }
        self.stroke = Some(Stroke {
            engine,
            paint,
            layer,
            on_mask,
            kind,
            behind: false,
            before,
            snap,
            copies,
            aim,
            snap_grid,
            grid_on: None,
            name: None,
            figure: None,
        });
        self.watch_hold();
        self.stroke_to(at, pen);
        true
    }

    /// The ruler `r`, given on the screen, on the canvas.
    fn on_canvas(&self, r: &craftstudiopaint_engine::rulers::Ruler) -> Option<craftstudiopaint_engine::rulers::Ruler> {
        let m = self.to_screen().inverse()?;
        Some(r.mapped(|p| m.apply(p)))
    }

    fn target_mut(&mut self, id: LayerId, on_mask: bool) -> Option<&mut Raster> {
        let l = self.document.layer_mut(id)?;
        if on_mask { l.mask.as_mut().map(|m| &mut m.hidden) } else { Some(&mut l.pixels) }
    }

    /// The stroke goes on to screen point `at`.
    pub fn stroke_to(&mut self, at: Vec2, pen: PenState) {
        if self.transform_held() {
            self.transform_drag(at, pen.time);
            return;
        }
        self.follow_hold(at, pen);
        if self.stroke.is_none() && self.job.is_some() {
            self.op_to(at);
            return;
        }
        // on a perspective ruler's layer: held at the start until its way is chosen
        if let Some((r, start, t0)) = self.stroke.as_ref().and_then(|s| s.aim.clone()) {
            match self.perspective_line(&r, start, at, pen.time - t0) {
                Some(line) => {
                    if let Some(s) = self.stroke.as_mut() {
                        s.snap = Some(line);
                        s.aim = None;
                        s.engine.straight();
                    }
                }
                None => {
                    self.lay_at(start, pen);
                    return;
                }
            }
        }
        // snapping to the grid: along its lines, turning at their crossings
        if self.stroke.as_ref().is_some_and(|s| s.snap_grid) {
            let on = self.stroke.as_ref().and_then(|s| s.grid_on);
            if let Some((line, turn, at)) = self.grid_snap(on, at) {
                if let Some(s) = self.stroke.as_mut() {
                    s.grid_on = Some(line);
                }
                if let Some(corner) = turn {
                    self.lay_at(corner, pen);
                }
                self.lay_at(at, pen);
                return;
            }
        }
        let at = match self.stroke.as_ref().and_then(|s| s.snap.as_ref()) {
            Some(r) => self.onto_ruler(r, at),
            None => at,
        };
        self.lay_at(at, pen);
    }

    /// The stroke's next point at screen point `at`, as it is.
    fn lay_at(&mut self, at: Vec2, pen: PenState) {
        let Some(sample) = self.sample(at, pen) else { return };
        let Some(stroke) = self.stroke.as_mut() else { return };
        let dabs = stroke.engine.add(sample);
        self.paint_dabs(&dabs);
    }

    /// Time passes: with the pen held continuous spraying lays more, a stroke held still becomes a
    /// figure; playback moves on.
    pub fn tick(&mut self, time: f64) {
        self.play_tick(time);
        self.tick_hold(time);
        let Some(stroke) = self.stroke.as_mut() else { return };
        let dabs = stroke.engine.tick(time);
        self.paint_dabs(&dabs);
    }

    /// Whether a stroke under way wants [`Editor::tick`] called while the pen is held.
    pub fn wants_ticks(&self) -> bool {
        self.playback.is_some()
            || self.awaits_hold()
            || self.stroke.as_ref().is_some_and(|s| s.engine.settings().stroke.continuous)
    }

    fn paint_dabs(&mut self, dabs: &[Dab]) {
        if dabs.is_empty() {
            return;
        }
        let Some(stroke) = self.stroke.as_mut() else { return };
        // (they are laid when the layer is next shown: see `flush`)
        if stroke.paint.add(&rulers::with_copies(stroke.copies.as_ref(), dabs)) {
            self.changed();
        }
    }

    /// How many of the stroke's dabs the next frame is to lay.
    #[cfg(test)]
    pub(crate) fn dabs_waiting(&self) -> usize {
        self.stroke.as_ref().map_or(0, |s| s.paint.waits())
    }

    /// Whether the last frame left some of the stroke's dabs to the next: its brush is slower than the pen.
    pub(crate) fn stroke_is_behind(&self) -> bool {
        self.stroke.as_ref().is_some_and(|s| s.behind)
    }

    /// Whether a stroke or a drag that changes a layer's picture (liquify's, the object tool's, a transform's,
    /// a gradient's) is under way: a frame has something to lay, and its end may have more.
    pub(crate) fn paint_waits(&self) -> bool {
        self.stroke.is_some()
            || self.liquifying()
            || self.object_dragging()
            || self.transform_held()
            || self.gradient_dragging()
    }

    /// Works the layer under a stroke out again from the dabs laid since the last time, then the
    /// canvas's picture where its layers changed: once a frame, before the canvas is drawn (and
    /// whenever the picture is read mid-stroke).
    ///
    /// The stroke's tail (the part its stabilization is still waiting on, tapering to the pen) is
    /// shown too, from a copy of the stroke, and taken away again at the next flush.
    pub fn flush(&mut self) {
        self.flush_within(Duration::MAX);
    }

    /// [`Editor::flush`] for a frame on the screen, which a slow brush doesn't hold up for longer than need be:
    /// true when some of the stroke's dabs are left for the next.
    #[cfg_attr(not(any(test, target_os = "android", target_os = "ios")), allow(dead_code))]
    pub(crate) fn flush_frame(&mut self) -> bool {
        self.flush_within(FRAME_LAYS);
        self.stroke_is_behind()
    }

    /// [`Editor::flush`], no more of the stroke's dabs laid than `most` gives the time for (one at least).
    pub(crate) fn flush_within(&mut self, most: Duration) {
        self.lay_waiting();
        if let Some(mut stroke) = self.stroke.take() {
            if let Some(pixels) = self.target_mut(stroke.layer, stroke.on_mask) {
                // last frame's tail goes, this frame's is laid over the stroke
                let tail = stroke.engine.tail();
                let tail = if tail.is_empty() { tail } else { rulers::with_copies(stroke.copies.as_ref(), &tail) };
                stroke.paint.flush_within(&tail, most, pixels);
                stroke.behind = stroke.paint.waits() > 0;
            }
            self.stroke = Some(stroke);
        }
        // the onion skins round the cel shown are the screen's alone: laid for this picture only
        let skins = self.document.lay_skins(self.layer);
        // (a gradient dragged shows on a smaller copy of the canvas while one can stand for it)
        self.coarse = self.coarse.take().filter(|_| self.gradient_dragging());
        if let Some(c) = &mut self.coarse {
            self.composite.update_but_drafts(&self.document);
            c.show(&mut self.composite);
        } else {
            // (many big layers going along together are shown from what stands in for them)
            let stand = self.transform.as_ref().and_then(transforming::Transforming::shown);
            let stand = stand.or_else(|| self.object_drag.as_ref().and_then(object::ObjectDrag::shown));
            self.composite.update(stand.unwrap_or(&self.document));
        }
        if !self.paint_waits() {
            // (kept for a stroke's or a drag's next frames: the last one was let go of, or was neither's)
            self.composite.rest();
        }
        if skins {
            self.document.clear_skins();
        }
        if (self.solid.width(), self.solid.height()) != (self.document.width, self.document.height) {
            self.solid = solid_raster(self.document.width, self.document.height);
        }
    }

    /// What a drag of a transform, a gradient or a layer shows, laid as it stands now (once a frame).
    /// What ended meanwhile has put the layer right itself.
    fn lay_waiting(&mut self) {
        self.lay_liquify();
        let waiting = std::mem::take(&mut self.waiting);
        if waiting.transform || self.transform_draft_is_old() {
            self.lay_transform(false);
        }
        if waiting.gradient || self.gradient_is_old() {
            self.gradient_show();
        }
        if let Some(by) = waiting.moved.or_else(|| self.moved_draft_is_old()) {
            self.lay_move(by);
        }
        if let Some(id) = waiting.drawn.or_else(|| self.draft_is_old()) {
            self.lay_drawn(id);
        }
    }

    /// The canvas's time-lapse.
    pub fn lapse(&self) -> &Lapse {
        &self.lapse
    }

    pub fn lapse_mut(&mut self) -> &mut Lapse {
        &mut self.lapse
    }

    /// Records the canvas's time-lapse as `mode` from now on (Off lets it go): it is kept with the
    /// file, so the document counts as changed.
    pub fn record_lapse(&mut self, mode: LapseMode) {
        if mode != self.lapse.mode() {
            self.lapse.set_mode(mode);
            self.edits += 1;
        }
    }

    /// A frame of the time-lapse, when the canvas changed since the last one and nothing is under way
    /// on it: the picture as just worked out (see [`Editor::flush`]) is handed to the thread making
    /// frames, its tiles shared.
    pub(crate) fn mind_lapse(&mut self) {
        let under_way = self.stroke.is_some()
            || self.comic_dragging()
            || self.gradient_dragging()
            || self.transform.is_some()
            || self.playback.is_some();
        if !under_way && self.lapse.due(self.edits) {
            self.lapse.take(self.edits, self.composite.plain());
        }
    }

    /// The canvas's picture as last worked out (see [`Editor::flush`]).
    pub fn composite(&self) -> &Raster {
        self.composite.picture()
    }

    /// [`Editor::composite`] without the selection layers laid over it (read: the Navigator's
    /// picture, the eyedropper's).
    pub fn composite_plain(&self) -> &Raster {
        self.composite.plain()
    }

    /// What working the canvas's picture out took since this was last asked (the log's frames).
    pub(crate) fn take_compose_times(&mut self) -> craftstudiopaint_engine::compose::timing::ComposeTimes {
        self.composite.take_times()
    }

    /// The stroke ends: its end is worked out (the stabilization's catch-up, the taper, the post
    /// correction, the ending) and it becomes an undo step.
    pub fn stroke_end(&mut self) {
        if self.transform_held() {
            self.transform_release();
            return;
        }
        if self.stroke.is_none() && self.job.is_some() {
            self.op_end();
            return;
        }
        let Some(mut stroke) = self.stroke.take() else { return };
        let end = stroke.engine.finish();
        // a black-and-white layer keeps whole pixels: what the stroke covered at all is drawn solid
        let whole = !stroke.on_mask
            && self
                .document
                .layer(stroke.layer)
                .is_some_and(|l| l.kind == LayerKind::Raster && matches!(l.expression, fills::Expression::Mono { .. }));
        if let Some(pixels) = self.target_mut(stroke.layer, stroke.on_mask) {
            // the tail shown goes; the end lays it for good
            match &end.redo {
                Some(all) => {
                    stroke.paint.redo(&rulers::with_copies(stroke.copies.as_ref(), all), pixels);
                }
                None => {
                    stroke.paint.paint(&rulers::with_copies(stroke.copies.as_ref(), &end.more), pixels);
                }
            }
            stroke.paint.finish(pixels);
            if whole && let Some(was) = find_target(&stroke.before.document, stroke.layer, false) {
                pixels.make_changes_whole(was);
            }
            pixels.drop_clear_tiles();
        }
        if stroke.kind == LayerKind::Vector && !stroke.on_mask {
            let fence = stroke.paint.fence().map(Arc::as_ref);
            self.keep_vector_stroke(stroke.layer, &stroke.engine, end.path, stroke.figure.as_ref(), fence);
        }
        if stroke.before.document != self.document {
            self.step_name = None;
            let name = stroke.name.clone().unwrap_or_else(|| self.tool_step_name());
            self.history.record(stroke.before, name);
            self.edits += 1;
            // a colour drawn with goes into the colour history (measured: not one only chosen)
            let blend = stroke.engine.settings().ink.blend;
            if !stroke.on_mask && !matches!(blend, BlendMode::Erase | BlendMode::EraseCompare) {
                let c = self.colour;
                if self.colours.record(c) {
                    self.setting_changes += 1;
                }
            }
        }
        self.changed();
    }

    pub(crate) fn end_stroke(&mut self) {
        if self.stroke.is_some() {
            self.stroke_end();
        }
        // (a picture dragged shows no more than a draft of itself)
        self.comic_object_release();
        self.moved_let_go();
        if let Some(id) = self.waiting.drawn.take() {
            self.lay_drawn(id);
        }
        // a selection or polyline under way is let go (the work goes on elsewhere)
        if self.drop_job() {
            self.mark_changed();
        }
    }

    /// A stroke on a vector layer ends: kept as a line (a pen's quadratic; a figure's of its kind,
    /// its control points the figure's), or (an eraser) taking lines away as its vector eraser
    /// says (any other eraser takes away the parts it touched), the layer drawn again from its
    /// lines.
    fn keep_vector_stroke(
        &mut self,
        id: LayerId,
        engine: &StrokeEngine,
        path: Vec<craftstudiopaint_engine::stroke::PathPoint>,
        figure: Option<&figures::FigureLine>,
        fence: Option<&craftstudiopaint_engine::area::Fence>,
    ) {
        let s = engine.settings();
        let erasing = matches!(s.ink.blend, BlendMode::Erase | BlendMode::EraseCompare);
        if !erasing {
            let (colour, sub) = engine.colours();
            let mut line = VectorStroke {
                path,
                pins: Vec::new(),
                corners: Vec::new(),
                fitted: false,
                settings: Arc::new(s.clone()),
                colour,
                sub,
                zoom: engine.zoom(),
                seed: engine.seed(),
                curve: vector::CurveKind::Quadratic,
                held: None,
            };
            if let Some(f) = figure {
                f.shape(&mut line);
            }
            // its starting and ending fixed as its end makes them (a figure's takes no speed), the
            // layer then drawn again from its lines (the stroke laid its own as it went)
            let mut fixed = false;
            if s.start_end.any_target() {
                let mut settings = (*line.settings).clone();
                settings.start_end = vector::baked_start_end(&s.start_end, &line.path, figure.is_none());
                fixed = settings.start_end != s.start_end;
                line.settings = Arc::new(settings);
            }
            // the reference layers' lines it stopped at stay with it
            if let Some(fence) = fence {
                let lines = self.document.layer(id).map(|l| l.strokes.as_slice()).unwrap_or_default();
                let like = lines.iter().rev().find_map(|s| s.held.clone());
                line.hold(fence, like.as_deref());
            }
            if let Some(l) = self.document.layer_mut(id) {
                l.strokes.push(Arc::new(line));
            }
            if fixed {
                self.document.redraw(id);
            }
            return;
        }
        let kind =
            if s.erase.vector_eraser { VectorErase::from_code(s.erase.vector_kind) } else { VectorErase::TouchedAreas };
        let (main, sub) = engine.colours();
        let footprint: Vec<(f32, f32, f32)> = lay_path(s, &path, main, sub, engine.zoom(), engine.seed())
            .iter()
            .filter(|d| !d.dual)
            .map(|d| (d.x, d.y, d.radius))
            .collect();
        let others: Vec<Arc<VectorStroke>> = if kind == VectorErase::UpToIntersection && s.erase.refer_all_layers {
            self.document
                .all()
                .into_iter()
                .filter(|l| l.id != id && l.kind == LayerKind::Vector)
                .flat_map(|l| l.strokes.iter().cloned())
                .collect()
        } else {
            Vec::new()
        };
        if let Some(l) = self.document.layer_mut(id) {
            l.strokes = vector::erase(&l.strokes, &footprint, kind, &others);
        }
        self.document.redraw(id);
    }

    /// The stroke is called off (a second finger came: a gesture, not a stroke): the document goes
    /// back to how it was before it.
    pub fn cancel_stroke(&mut self) {
        self.transform_release();
        if let Some(stroke) = self.stroke.take() {
            self.restore(stroke.before);
        }
        if self.drop_job() {
            self.mark_changed();
        }
    }

    pub fn stroking(&self) -> bool {
        self.stroke.is_some()
    }

    // ---- drawing ----

    /// What the canvas shows, for the renderer: its picture worked out with the paper (see
    /// [`Editor::flush`]).
    pub fn render_frame(&self) -> Frame<'_> {
        let layer = FrameLayer { id: COMPOSITE_ID, pixels: self.composite.picture(), opacity: 1.0, tint: None };
        let mut layers = vec![layer];
        // Show Mask Area: what the chosen layer's mask hides, tinted in the Preferences' colour and
        // opacity (by default blue at 29.4 %, measured)
        if self.show_mask_area
            && let Some(m) = self.document.layer(self.layer).and_then(|l| l.mask.as_ref())
        {
            layers.push(FrameLayer {
                id: MASK_AREA_ID,
                pixels: &m.hidden,
                opacity: self.mask_area_opacity(),
                tint: Some(self.mask_area_tint()),
            });
        }
        // outside the chosen layer's frame folder's frames: tinted blue (measured)
        if let Some((folder, k)) = self.frame_outside()
            && !(self.show_mask_area && folder == self.layer)
            && let Some(m) = self.document.layer(folder).and_then(|l| l.mask.as_ref())
        {
            layers.push(FrameLayer { id: FRAME_AREA_ID, pixels: &m.hidden, opacity: k, tint: Some([0.0, 0.0, 1.0]) });
        }
        // a palette colour shown over the canvas: the whole canvas tinted half way (the official
        // help's picture: its whites at 253, 171, 170 under red)
        if let Some(c) = self.document.canvas_palette() {
            let rgb = [(c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF].map(|v| v as f32 / 255.0);
            layers.push(FrameLayer {
                id: PALETTE_AREA_ID,
                pixels: &self.solid,
                opacity: PALETTE_OPACITY,
                tint: Some(rgb),
            });
        }
        Frame { canvas: self.document.size(), paper: None, layers }
    }
}

/// The picture a stroke paints: layer `id`'s, or its mask's.
fn find_target(d: &Document, id: LayerId, on_mask: bool) -> Option<&Raster> {
    let l = d.layer(id)?;
    if on_mask { l.mask.as_ref().map(|m| &m.hidden) } else { Some(&l.pixels) }
}

/// Layer `l` cleared (`mask`: its mask, which then hides nothing); whether there was anything.
fn cleared(l: &mut Layer, mask: bool) -> bool {
    if mask {
        let Some(m) = l.mask.as_mut().filter(|m| !m.hidden.is_clear()) else { return false };
        m.hidden.clear();
        return true;
    }
    match l.kind {
        LayerKind::Raster if !l.pixels.is_clear() => l.pixels.clear(),
        LayerKind::Vector if !l.strokes.is_empty() => {
            l.strokes.clear();
            l.pixels.clear();
        }
        _ => return false,
    }
    true
}

/// Layer `l` filled with the premultiplied colour `c` (`mask`: its mask, which then hides all).
fn filled(l: &mut Layer, mask: bool, c: [u8; 4]) {
    let (target, keep_alpha, px) = if mask {
        let Some(m) = l.mask.as_mut() else { return };
        (&mut m.hidden, false, [0, 0, 0, 255])
    } else {
        (&mut l.pixels, l.lock_alpha, c)
    };
    let (cols, rows) = target.grid();
    for ty in 0..rows {
        for tx in 0..cols {
            if keep_alpha {
                let Some(tile) = target.tile_mut(tx, ty) else { continue };
                for p in tile.px.as_chunks_mut::<4>().0 {
                    let a = u32::from(p[3]);
                    let s = |v: u8| ((u32::from(v) * a + 127) / 255) as u8;
                    *p = [s(c[0]), s(c[1]), s(c[2]), p[3]];
                }
            } else {
                let mut tile = craftstudiopaint_engine::raster::Tile::transparent();
                for p in tile.px.as_chunks_mut::<4>().0 {
                    *p = px;
                }
                target.set_tile(tx, ty, Some(Arc::new(tile)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(200, 100, 72));
        e.set_viewport(Viewport { width: 232.0, height: 132.0, density: 1.0, insets: [0.0; 4] });
        e
    }

    fn pen(p: f32) -> PenState {
        PenState::new(p, 0.0)
    }

    /// A plain pen in hand: the G-pen without its pressure, stabilization (not even the slow
    /// pen's) or tilt.
    fn plain(e: &mut Editor) {
        e.select_tool_named("Pen");
        let s = e.tools_mut().settings_mut();
        s.size_effector = craftstudiopaint_engine::dynamics::Effector::off();
        s.correction.stabilization = 0;
        s.correction.by_speed = false;
    }

    /// A line across the screen at `y` from x 50 to 150, a sample every 2 px at 400 px/s.
    fn line(e: &mut Editor, y: f32) {
        e.stroke_begin(Vec2::new(50.0, y), pen(1.0));
        for i in 1..=50 {
            e.stroke_to(Vec2::new(50.0 + 2.0 * i as f32, y), PenState::new(1.0, f64::from(i) * 0.005));
        }
        e.stroke_end();
    }

    fn pixel(e: &Editor, x: u32, y: u32) -> [u8; 4] {
        e.document().layer(e.layer()).unwrap().pixels.pixel(x, y)
    }

    #[test]
    fn a_new_editor_fits_the_canvas_with_the_pencil_in_hand() {
        let e = editor();
        // 200 x 100 in 232 x 132 less 16 all round: exactly its own size
        assert!((e.zoom() - 1.0).abs() < 1e-4);
        assert_eq!(e.to_screen().apply(Vec2::ZERO), Vec2::new(FIT_MARGIN, FIT_MARGIN));
        assert_eq!(e.tools().sub_tool().name, "Pencil");
        // 10 px (our defaults sit within 3 % of the facts)
        assert!((e.settings().size_px() / 10.0 - 1.0).abs() <= 0.03);
        assert_eq!((e.colour(), e.sub_colour()), (Rgba::BLACK, Rgba::WHITE));
        assert!(!e.can_undo() && !e.can_redo());
    }

    #[test]
    fn a_brush_slower_than_the_pen_is_laid_a_part_each_frame() {
        let mut whole = editor();
        plain(&mut whole);
        line(&mut whole, 66.0);
        let mut e = editor();
        plain(&mut e);
        e.stroke_begin(Vec2::new(50.0, 66.0), pen(1.0));
        for i in 1..=50 {
            e.stroke_to(Vec2::new(50.0 + 2.0 * i as f32, 66.0), PenState::new(1.0, f64::from(i) * 0.005));
        }
        let all = e.dabs_waiting();
        assert!(all > 10, "{all}");
        // no time at all is one dab's: the layer shows it, and the rest waits
        for left in (all - 4..all).rev() {
            e.flush_within(Duration::ZERO);
            assert_eq!(e.dabs_waiting(), left);
            assert!(pixel(&e, 36, 50)[3] > 128 && pixel(&e, 130, 50)[3] == 0);
            assert!(e.stroke_is_behind());
        }
        // a frame of a quick one lays them all, and so does the end
        while e.flush_frame() {}
        assert!(e.dabs_waiting() == 0 && !e.stroke_is_behind());
        e.stroke_end();
        let layer = |e: &Editor| e.document().layer(e.layer()).unwrap().pixels.clone();
        assert!(layer(&e) == layer(&whole));
    }

    #[test]
    fn what_is_kept_for_a_strokes_next_frames_goes_when_it_ends_or_is_let_go_of() {
        const RESTS: usize = 16 << 20;
        let mut e = Editor::new(Document::new(2048, 1536, 72));
        e.set_viewport(Viewport { width: 1056.0, height: 800.0, density: 1.0, insets: [0.0; 4] });
        // an edit that is no stroke, on a layer over a painted one
        assert!(e.fill_layer(Rgba::from_rgb_hex(0xC04020)));
        e.add_layer();
        e.flush();
        assert!(e.fill_layer(Rgba::from_rgb_hex(0x2040C0)));
        e.flush();
        assert!(e.composite.kept() <= RESTS, "{}", e.composite.kept());
        plain(&mut e);
        e.tools_mut().settings_mut().set_size_px(1500.0);
        let mid = e.to_screen().apply(Vec2::new(1024.0, 768.0));
        let draw = |e: &mut Editor| {
            e.stroke_begin(mid, pen(1.0));
            for i in 1..6 {
                e.stroke_to(mid + Vec2::new(i as f32 * 8.0, 0.0), PenState::new(1.0, f64::from(i) * 0.01));
                e.flush();
            }
            // (24 MB: the brush lies on some 400 tiles)
            assert!(e.composite.kept() > 3 * RESTS / 2, "{}", e.composite.kept());
        };
        draw(&mut e);
        e.cancel_stroke();
        e.flush();
        assert!(e.composite.kept() <= RESTS, "{}", e.composite.kept());
        draw(&mut e);
        e.stroke_end();
        e.flush();
        assert!(e.composite.kept() <= RESTS, "{}", e.composite.kept());
    }

    #[test]
    fn the_pen_draws_the_eraser_erases_and_each_stroke_undoes() {
        let mut e = editor();
        plain(&mut e);
        line(&mut e, 66.0);
        // screen (100, 66) is canvas (84, 50)
        assert_eq!(pixel(&e, 84, 50), [0, 0, 0, 255]);
        e.select_tool_named("Eraser");
        e.tools_mut().settings_mut().size_effector = craftstudiopaint_engine::dynamics::Effector::off();
        line(&mut e, 66.0);
        assert_eq!(pixel(&e, 84, 50), [0, 0, 0, 0]);
        assert!(e.undo());
        assert_eq!(pixel(&e, 84, 50), [0, 0, 0, 255]);
        assert!(e.undo());
        assert!(e.document().layers[0].pixels.is_clear());
        assert!(!e.undo());
        assert!(e.redo() && e.redo());
        assert_eq!(pixel(&e, 84, 50), [0, 0, 0, 0]);
        assert!(!e.redo());
        // a new stroke drops what could be redone
        e.undo();
        e.select_tool_named("Pen");
        line(&mut e, 30.0);
        assert!(!e.can_redo());
    }

    #[test]
    fn a_called_off_stroke_leaves_nothing_and_no_step() {
        let mut e = editor();
        plain(&mut e);
        e.stroke_begin(Vec2::new(50.0, 50.0), pen(1.0));
        e.stroke_to(Vec2::new(90.0, 50.0), pen(1.0));
        e.flush();
        assert!(!e.document().layers[0].pixels.is_clear());
        e.cancel_stroke();
        assert!(e.document().layers[0].pixels.is_clear() && !e.can_undo() && !e.stroking());
    }

    #[test]
    fn erasing_a_clear_layer_is_no_step() {
        let mut e = editor();
        e.select_tool_named("Eraser");
        line(&mut e, 50.0);
        assert!(!e.can_undo());
    }

    #[test]
    fn a_hidden_layer_isnt_painted() {
        let mut e = editor();
        let id = e.layer();
        e.document.layer_mut(id).unwrap().visible = false;
        assert!(!e.stroke_begin(Vec2::new(50.0, 50.0), pen(1.0)));
    }

    #[test]
    fn pressure_sets_the_pens_size() {
        let mut e = editor();
        e.select_tool_named("Pen");
        e.set_brush_size(20.0);
        e.stroke_begin(Vec2::new(30.0, 40.0), pen(1.0));
        e.stroke_end();
        e.stroke_begin(Vec2::new(130.0, 40.0), pen(0.25));
        e.stroke_end();
        let layer = &e.document().layers[0].pixels;
        let width = |x0: u32| (x0..x0 + 40).filter(|&x| layer.pixel(x, 24)[3] > 127).count();
        // a 20 px dot at full pressure, 5 px at a quarter, their edges fading inside the rim
        assert!((16..=19).contains(&width(0)), "{}", width(0));
        assert!((2..=4).contains(&width(100)), "{}", width(100));
    }

    #[test]
    fn the_zoom_steps_ends_are_named() {
        assert_eq!((ZOOM_STEPS[0], ZOOM_STEPS[ZOOM_STEPS.len() - 1]), (MIN_ZOOM_STEP, MAX_ZOOM_STEP));
        assert!(ZOOM_STEPS.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn zoom_steps_rotation_and_the_mirror() {
        let mut e = editor();
        e.zoom_in(None);
        assert!((e.zoom() - 1.5).abs() < 1e-4);
        e.zoom_out(None);
        e.zoom_out(None);
        assert!((e.zoom() - 2.0 / 3.0).abs() < 1e-4);
        e.actual_size();
        assert!((e.zoom() - 1.0).abs() < 1e-4);
        for _ in 0..200 {
            e.zoom_in(None);
        }
        assert!((e.zoom() - 32.0).abs() < 1e-3);
        e.fit();
        e.rotate_by(ROTATION_STEP);
        assert!((e.rotation_degrees() - 5.0).abs() < 1e-3);
        // the middle of the screen stays put while turning
        let centre = e.view_centre();
        let under = e.screen_to_canvas(centre).unwrap();
        e.rotate_by(-45.0);
        assert!(e.to_screen().apply(under).distance(centre) < 1e-2);
        e.reset_rotation();
        assert!(e.rotation_degrees().abs() < 1e-3);
        // mirrored, the canvas's left edge shows on the right and the middle stays
        e.fit();
        e.flip_horizontal();
        assert!(e.flipped());
        let left = e.to_screen().apply(Vec2::new(0.0, 0.0));
        assert!((left.x - 216.0).abs() < 1e-3, "{left:?}");
        assert!(e.to_screen().apply(under).distance(centre) < 1e-2);
        // drawing goes where the pen is on the mirrored canvas
        plain(&mut e);
        line(&mut e, 66.0);
        assert_eq!(pixel(&e, 115, 50), [0, 0, 0, 255]);
        e.flip_horizontal();
        assert!(!e.flipped());
    }

    #[test]
    fn fit_keeps_the_turn_and_mirror_and_reset_display_clears_them() {
        let mut e = editor();
        e.rotate_by(90.0);
        e.flip_horizontal();
        e.zoom_in(None);
        e.fit();
        assert!((e.rotation_degrees() - 90.0).abs() < 1e-3 && e.flipped());
        // 200 x 100 on its side in 200 x 100 (the screen less the margin): half the size
        assert!((e.zoom() - 0.5).abs() < 1e-4, "{}", e.zoom());
        e.reset_display();
        assert!(e.rotation_degrees().abs() < 1e-3 && !e.flipped());
        assert!((e.zoom() - 1.0).abs() < 1e-4);
        assert_eq!(e.to_screen().apply(Vec2::ZERO), Vec2::new(FIT_MARGIN, FIT_MARGIN));
    }

    #[test]
    fn a_fitted_view_follows_the_screen_and_a_moved_one_stays() {
        let mut e = editor();
        e.set_viewport(Viewport { width: 432.0, height: 232.0, density: 1.0, insets: [0.0; 4] });
        assert!((e.zoom() - 2.0).abs() < 1e-4);
        e.gesture(Vec2::ZERO, Vec2::new(5.0, 0.0), 1.0, 0.0);
        let moved = e.view();
        e.set_viewport(Viewport { width: 500.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        assert_eq!(e.view(), moved);
    }

    #[test]
    fn settings_of_each_sub_tool_are_their_own() {
        let mut e = editor();
        e.select_tool_named("Pen");
        e.set_brush_size(55.0);
        e.set_opacity(0.4);
        e.select_tool_named("Eraser");
        let eraser = e.settings().size_px();
        assert!((eraser / 30.0 - 1.0).abs() <= 0.03, "{eraser}");
        e.set_brush_size(f32::NAN);
        e.set_brush_size(1e9);
        assert_eq!(e.settings().size_px(), craftstudiopaint_engine::subtool::MAX_SIZE);
        e.select_tool_named("Pen");
        assert_eq!((e.settings().size_px(), e.settings().ink.opacity), (55.0, 40.0));
        e.set_stabilization(500);
        assert_eq!(e.settings().correction.stabilization, 100);
        e.set_anti_aliasing(AntiAliasing::None);
        assert_eq!(e.settings().anti_aliasing, AntiAliasing::None);
        e.swap_colours();
        assert_eq!((e.colour(), e.sub_colour()), (Rgba::WHITE, Rgba::BLACK));
    }

    #[test]
    fn the_pens_lean_turns_with_the_view() {
        let mut e = editor();
        // leaning to the screen's right: a quarter from the canvas's up
        let p = PenState { tilt: std::f32::consts::FRAC_PI_4, azimuth: 0.0, ..PenState::new(1.0, 0.0) };
        let s = e.sample(Vec2::new(100.0, 50.0), p).unwrap();
        assert!((s.tilt - 0.5).abs() < 1e-5 && (s.azimuth - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        // leaning up the screen: none; down: half a turn
        let up = PenState { azimuth: -std::f32::consts::FRAC_PI_2, ..p };
        assert!(e.sample(Vec2::new(100.0, 50.0), up).unwrap().azimuth.abs() < 1e-5);
        let down = PenState { azimuth: std::f32::consts::FRAC_PI_2, ..p };
        assert!((e.sample(Vec2::new(100.0, 50.0), down).unwrap().azimuth.abs() - std::f32::consts::PI).abs() < 1e-5);
        // the canvas turned a quarter clockwise: the screen's right is the canvas's up
        e.rotate_by(90.0);
        let s = e.sample(Vec2::new(100.0, 50.0), p).unwrap();
        assert!(s.azimuth.abs() < 1e-3, "{}", s.azimuth);
        // unknown: upright
        assert_eq!(e.sample(Vec2::new(10.0, 10.0), PenState::new(1.0, 0.0)).unwrap().tilt, 1.0);
    }

    #[test]
    fn every_default_brush_paints_or_erases_a_stroke() {
        let mut e = editor();
        let names: Vec<(usize, usize, usize)> = e
            .tools()
            .tools
            .iter()
            .enumerate()
            .flat_map(|(t, tool)| {
                tool.groups
                    .iter()
                    .enumerate()
                    .flat_map(move |(g, group)| (0..group.sub_tools.len()).map(move |s| (t, g, s)))
            })
            .collect();
        for (t, g, s) in names {
            // a stroke of solid black first, for the erasers and blenders to work on
            e.select_tool_named("Pen");
            plain(&mut e);
            e.set_brush_size(60.0);
            line(&mut e, 66.0);
            let before = e.document().layers[0].pixels.clone();
            {
                let set = e.tools_mut();
                set.select_tool(t);
                set.select_group(g);
                set.select_sub_tool(s);
            }
            let name = e.tools().sub_tool().name.clone();
            // the tools laying no strokes are tried on their own
            if e.tools().op().is_some() {
                continue;
            }
            let mut time = 0.0;
            // full pressure, as a mouse gives (some blenders only blend when pressed hard)
            e.stroke_begin(Vec2::new(40.0, 40.0), PenState::new(1.0, time));
            for i in 1..=40 {
                time += 0.01;
                e.stroke_to(
                    Vec2::new(40.0 + i as f32 * 3.0, 40.0 + (i as f32 * 0.2).sin() * 20.0),
                    PenState::new(1.0, time),
                );
            }
            e.tick(time + 0.2);
            e.stroke_end();
            assert!(e.document().layers[0].pixels != before, "{name} changed nothing");
            e.undo();
            e.undo();
        }
    }

    #[test]
    fn the_frame_shows_the_layers_worked_out_over_the_paper() {
        let mut e = editor();
        plain(&mut e);
        line(&mut e, 66.0);
        e.flush();
        let f = e.render_frame();
        assert_eq!((f.canvas, f.paper, f.layers.len(), f.layers[0].id), ((200, 100), None, 1, COMPOSITE_ID));
        assert_eq!(e.composite().pixel(84, 50), [0, 0, 0, 255]);
        assert_eq!(e.composite().pixel(84, 90), [255, 255, 255, 255]);
        let id = e.layer();
        e.set_layer_visible(id, false);
        e.set_paper_visible(false);
        e.flush();
        assert_eq!((e.composite().pixel(84, 50), e.composite().pixel(84, 90)), ([0; 4], [0; 4]));
    }

    #[test]
    fn layers_are_added_moved_and_deleted_and_each_change_undoes() {
        let mut e = editor();
        let one = e.layer();
        let two = e.add_layer();
        assert_eq!((e.layer(), e.document().layer(two).unwrap().name.as_str()), (two, "Layer 2"));
        let folder = e.add_folder();
        assert!(e.document().layer(folder).unwrap().is_folder());
        // a folder can't be painted
        assert!(!e.stroke_begin(Vec2::new(50.0, 50.0), pen(1.0)));
        // layer 2 into the folder: chosen, moved up into it
        e.select_layer(two);
        assert!(e.move_layer(true));
        assert_eq!(e.document().place(two).unwrap().parent, Some(folder));
        // deleting chooses the next one down the list
        e.select_layer(folder);
        assert!(e.delete_layer());
        assert_eq!((e.layer(), e.document().raster_count()), (one, 1));
        // the last layer can go too, leaving the paper chosen (measured); the paper alone stays
        assert!(e.can_delete_layer() && e.delete_layer());
        assert!(e.paper_chosen() && e.layer() == PAPER && e.document().layers.is_empty());
        assert!(!e.can_delete_layer() && !e.delete_layer());
        // every change undoes, the chosen layer with it
        assert!(e.undo());
        assert_eq!((e.layer(), e.document().raster_count()), (one, 1));
        assert!(e.undo());
        assert_eq!((e.layer(), e.document().raster_count()), (folder, 2));
        assert!(e.undo() && e.undo() && e.undo());
        assert_eq!((e.layer(), e.document().all().len()), (one, 1));
        assert!(!e.can_undo());
    }

    #[test]
    fn the_paper_can_be_chosen_and_deleted_and_nothing_paints_on_it() {
        let mut e = editor();
        let one = e.layer();
        // measured: the paper chosen, a stroke draws nothing and makes no layer
        assert!(e.select_paper() && e.paper_chosen() && e.layer() == PAPER);
        assert!(!e.stroke_begin(Vec2::new(50.0, 50.0), pen(1.0)));
        assert_eq!(e.document().layers.len(), 1);
        // a new layer goes just above the paper, chosen
        let low = e.add_layer();
        assert_eq!(e.document().layers.iter().map(|l| l.id).collect::<Vec<_>>(), vec![low, one]);
        assert!(e.layer() == low && !e.paper_chosen());
        // the paper can go while a layer is left; the bottom row is chosen after it
        assert!(e.select_paper() && e.can_delete_layer() && e.delete_layer());
        assert!(!e.document().paper.present && e.layer() == low && !e.paper_chosen());
        // undone, the paper comes back chosen
        assert!(e.undo());
        assert!(e.document().paper.present && e.paper_chosen());
        // without a paper it can't be chosen
        assert!(e.redo());
        assert!(!e.select_paper() && e.layer() == low);
    }

    #[test]
    fn layer_properties_change_the_picture_and_a_dragged_opacity_is_one_step() {
        let mut e = editor();
        plain(&mut e);
        line(&mut e, 66.0);
        let steps = |e: &mut Editor| {
            let mut n = 0;
            while e.undo() {
                n += 1;
            }
            while e.redo() {}
            n
        };
        for v in [0.9, 0.7, 0.5] {
            assert!(e.set_layer_opacity(v));
        }
        assert_eq!(steps(&mut e), 2);
        e.flush();
        assert_eq!(e.composite().pixel(84, 50), [128, 128, 128, 255]);
        assert!(e.set_layer_blend(LayerBlend::Mode(BlendMode::Screen)));
        // through is only for folders
        assert!(!e.set_layer_blend(LayerBlend::Through));
        e.flush();
        assert_eq!(e.composite().pixel(84, 50), [255, 255, 255, 255]);
        // flags turn over and undo
        assert!(e.toggle_layer_flag(LayerFlag::Reference) && e.toggle_layer_flag(LayerFlag::Draft));
        let l = e.document().layer(e.layer()).unwrap();
        assert!(l.reference && l.draft);
        e.undo();
        assert!(!e.document().layer(e.layer()).unwrap().draft);
        // a locked layer can't be painted
        assert!(e.toggle_layer_flag(LayerFlag::Lock));
        assert!(!e.stroke_begin(Vec2::new(50.0, 30.0), pen(1.0)));
    }

    #[test]
    fn a_clipped_layer_shows_only_over_the_one_under_it() {
        let mut e = editor();
        plain(&mut e);
        line(&mut e, 66.0);
        e.add_layer();
        e.set_colour(Rgba::new(1.0, 0.0, 0.0, 1.0));
        e.set_brush_size(40.0);
        line(&mut e, 66.0);
        e.flush();
        // red over the black line and round it
        assert_eq!(e.composite().pixel(84, 50), [255, 0, 0, 255]);
        assert_eq!(e.composite().pixel(84, 40), [255, 0, 0, 255]);
        assert!(e.toggle_layer_flag(LayerFlag::Clip));
        e.flush();
        assert_eq!(e.composite().pixel(84, 50), [255, 0, 0, 255]);
        assert_eq!(e.composite().pixel(84, 40), [255, 255, 255, 255]);
    }

    #[test]
    fn the_mask_hides_where_erased_and_shows_where_drawn() {
        let mut e = editor();
        plain(&mut e);
        e.set_brush_size(60.0);
        line(&mut e, 66.0);
        assert!(e.add_mask() && e.on_mask());
        // erasing on the mask hides; the layer's own pixels stay
        e.select_tool_named("Eraser");
        e.tools_mut().settings_mut().size_effector = craftstudiopaint_engine::dynamics::Effector::off();
        e.set_brush_size(10.0);
        line(&mut e, 66.0);
        e.flush();
        assert_eq!(e.composite().pixel(84, 50), [255, 255, 255, 255]);
        assert_eq!(pixel(&e, 84, 50), [0, 0, 0, 255]);
        assert_eq!(e.composite().pixel(84, 30), [0, 0, 0, 255]);
        // the mask off shows everything; drawing on the mask shows again
        assert!(e.toggle_mask());
        e.flush();
        assert_eq!(e.composite().pixel(84, 50), [0, 0, 0, 255]);
        assert!(e.toggle_mask());
        e.select_tool_named("Pen");
        e.tools_mut().settings_mut().correction.stabilization = 0;
        line(&mut e, 66.0);
        e.flush();
        assert_eq!(e.composite().pixel(84, 50), [0, 0, 0, 255]);
        // back to the picture; the mask goes away whole
        assert!(e.edit_mask(false) && !e.on_mask());
        assert!(e.delete_mask() && e.document().layer(e.layer()).unwrap().mask.is_none());
    }

    #[test]
    fn locked_transparency_paints_only_where_there_is_paint() {
        let mut e = editor();
        plain(&mut e);
        line(&mut e, 66.0);
        assert!(e.toggle_layer_flag(LayerFlag::LockAlpha));
        e.set_colour(Rgba::new(1.0, 0.0, 0.0, 1.0));
        e.set_brush_size(40.0);
        line(&mut e, 66.0);
        assert_eq!(pixel(&e, 84, 50), [255, 0, 0, 255]);
        assert_eq!(pixel(&e, 84, 40), [0, 0, 0, 0]);
    }

    #[test]
    fn the_tail_shows_while_held_and_the_end_lays_it_as_shown() {
        let drawn = || {
            let mut e = editor();
            e.select_tool_named("Pen");
            let s = e.tools_mut().settings_mut();
            s.size_effector = craftstudiopaint_engine::dynamics::Effector::off();
            s.correction.stabilization = 30;
            s.correction.by_speed = false;
            s.start_end.start = false;
            s.start_end.end = false;
            // a line held at its end: the stroke reaches the pen, tapering to it
            e.stroke_begin(Vec2::new(30.0, 66.0), pen(1.0));
            for i in 1..=60 {
                e.stroke_to(Vec2::new(30.0 + 2.0 * i as f32, 66.0), PenState::new(1.0, f64::from(i) * 0.005));
            }
            e
        };
        let mut e = drawn();
        e.flush();
        let row = |e: &Editor| (0..200).map(|x| pixel(e, x, 50)).collect::<Vec<_>>();
        let held = row(&e);
        // drawn up to near the pen (canvas x 134) while held
        assert!(held.get(125).is_some_and(|p| p[3] > 0), "{:?}", held.get(120..136));
        // a brush that lays one dab a frame leaves the tail to the last of them, and there it is: the frames go
        // on until then, the pen at rest
        let mut slow = drawn();
        let mut frames = 0;
        while frames == 0 || slow.stroke_is_behind() {
            assert!(row(&slow) != held, "{frames}");
            slow.flush_within(Duration::ZERO);
            frames += 1;
        }
        assert!(frames > 10, "{frames}");
        assert_eq!(row(&slow), held);
        e.flush();
        assert_eq!(row(&e), held);
        e.stroke_end();
        assert_eq!(row(&e), held);
        // on a tablet a line stabilized as much for its width ends behind the held pen, as wide as the
        // rest, and runs on to it once the pen lifts, thinning, a finger's not (a pen whose size follows the
        // pressure from nothing); one stabilized little is shown on to the pen
        for (finger, level, held_wide, end_wide) in
            [(false, 78, false, false), (true, 78, false, true), (false, 20, true, false)]
        {
            let mut e = editor();
            e.set_on_tablet(true);
            e.set_finger(finger);
            e.select_tool_named("Pen");
            let s = e.tools_mut().settings_mut();
            s.size = craftstudiopaint_engine::subtool::BrushSettings::round(12.0).size;
            s.size_effector = craftstudiopaint_engine::dynamics::Effector::pressure(0.0);
            s.correction.stabilization = level;
            s.correction.by_speed = false;
            s.start_end.start = false;
            s.start_end.end = false;
            e.stroke_begin(Vec2::new(30.0, 66.0), pen(1.0));
            for i in 1..=60 {
                e.stroke_to(Vec2::new(30.0 + 2.0 * i as f32, 66.0), PenState::new(1.0, f64::from(i) * 0.005));
            }
            let wide = |e: &Editor, x: u32| (30..70).filter(|y| pixel(e, x, *y)[3] > 128).count();
            e.flush();
            assert_eq!(wide(&e, 130) >= 10, held_wide, "held, finger {finger}: {}", wide(&e, 130));
            assert!(wide(&e, 60) >= 10 && (held_wide || wide(&e, 125) == 0));
            e.stroke_end();
            assert_eq!(wide(&e, 130) >= 10, end_wide, "lifted, finger {finger}: {}", wide(&e, 130));
            assert!(wide(&e, 120) > 1, "lifted, it comes to the pen");
        }
        // a mouse's line isn't stabilized: full width to its end
        let mut e = editor();
        e.select_tool_named("Pen");
        e.tools_mut().settings_mut().correction.stabilization = 30;
        e.stroke_begin_as(Vec2::new(30.0, 66.0), pen(1.0), false);
        e.stroke_to(Vec2::new(150.0, 66.0), PenState::new(1.0, 0.1));
        e.stroke_end();
        let col = |x: u32| (40..60).filter(|y| pixel(&e, x, *y)[3] > 128).count();
        assert_eq!(col(60), col(120));
    }

    #[test]
    fn vector_layers_keep_their_lines_and_the_vector_eraser_takes_whole_ones() {
        let mut e = editor();
        plain(&mut e);
        let v = e.add_vector_layer();
        assert_eq!(e.document().layer(v).unwrap().kind, LayerKind::Vector);
        line(&mut e, 66.0);
        line(&mut e, 90.0);
        let l = e.document().layer(v).unwrap();
        assert_eq!(l.strokes.len(), 2);
        // its picture is the lines drawn again
        let again = vector::render(&l.strokes, 200, 100);
        assert_eq!(again.read_rect(again.bounds()), l.pixels.read_rect(l.pixels.bounds()));
        // the eraser with "whole line" touching the first line takes it all
        e.select_tool_named("Eraser");
        {
            let s = e.tools_mut().settings_mut();
            s.erase.vector_eraser = true;
            s.erase.vector_kind = 2;
            s.correction.stabilization = 0;
        }
        e.stroke_begin(Vec2::new(100.0, 60.0), pen(1.0));
        e.stroke_to(Vec2::new(100.0, 70.0), pen(1.0));
        e.stroke_end();
        let l = e.document().layer(v).unwrap();
        assert_eq!(l.strokes.len(), 1);
        // all of the first line went, the second stayed
        assert_eq!(pixel(&e, 40, 50), [0, 0, 0, 0]);
        assert_eq!(pixel(&e, 40, 74)[3], 255);
        assert!(e.undo());
        assert_eq!(e.document().layer(v).unwrap().strokes.len(), 2);
    }

    #[test]
    fn a_vector_lines_starting_and_ending_are_fixed_as_it_ends() {
        use craftstudiopaint_engine::subtool::{InOutKind, target};
        let mut e = editor();
        plain(&mut e);
        let v = e.add_vector_layer();
        {
            let se = &mut e.tools_mut().settings_mut().start_end;
            se.set_target(target::SIZE, true, 0.0);
            se.kind = InOutKind::Percent;
            (se.start, se.end, se.by_speed) = (true, true, false);
            (se.start_percent, se.end_percent) = (20.0, 10.0);
        }
        line(&mut e, 50.0);
        // by speed: no further than one drawn piece (2 px) for each 25 px
        e.tools_mut().settings_mut().start_end.by_speed = true;
        line(&mut e, 80.0);
        let l = e.document().layer(v).unwrap();
        let length = |k: usize| l.strokes[k].path.windows(2).map(|w| w[0].distance(&w[1])).sum::<f32>();
        // the percentages of the line as drawn, in pixels, by speed no more
        let se = &l.strokes[0].settings.start_end;
        assert_eq!((se.kind, se.start, se.end, se.by_speed), (InOutKind::Length, true, true, false));
        assert!((se.start_length.pixels() - 0.2 * length(0)).abs() < 1e-3, "{se:?}");
        assert!((se.end_length.pixels() - 0.1 * length(0)).abs() < 1e-3, "{se:?}");
        let fast = &l.strokes[1].settings.start_end;
        assert!(fast.start_length.pixels() <= 2.5 && fast.end_length.pixels() <= 2.5, "{fast:?}");
        assert!(fast.start_length.pixels() > 0.0 || fast.end_length.pixels() > 0.0, "{fast:?}");
        // the tool's own settings unchanged
        assert_eq!(e.tools_mut().settings_mut().start_end.kind, InOutKind::Percent);
        // its picture is the lines drawn again
        let l = e.document().layer(v).unwrap();
        let again = vector::render(&l.strokes, 200, 100);
        assert_eq!(again.read_rect(again.bounds()), l.pixels.read_rect(l.pixels.bounds()));
    }

    #[test]
    fn a_fill_layers_mask_is_painted_and_its_layer_cant_be() {
        let mut e = editor();
        plain(&mut e);
        let f = e.add_fill_layer();
        assert!(e.on_mask());
        // erasing on its mask hides the fill there
        e.select_tool_named("Eraser");
        e.tools_mut().settings_mut().correction.stabilization = 0;
        line(&mut e, 66.0);
        let m = e.document().layer(f).unwrap().mask.as_ref().unwrap();
        assert!(m.hidden.pixel(84, 50)[3] > 200);
        // the fill itself takes no strokes
        assert!(e.edit_mask(false));
        assert!(!e.stroke_begin(Vec2::new(50.0, 50.0), pen(1.0)));
    }

    #[test]
    fn the_tones_reflect_opacity_tick_is_a_step_and_starts_on() {
        let mut e = editor();
        assert!(!e.set_tone_reflects_opacity(false), "no tone yet");
        assert!(e.toggle_tone());
        let reflects = |e: &Editor| e.document().layer(e.layer()).and_then(|l| l.tone).map(|t| t.reflect_opacity);
        assert_eq!(reflects(&e), Some(true));
        let steps = e.history_done();
        assert!(e.set_tone_reflects_opacity(false));
        assert!(!e.set_tone_reflects_opacity(false));
        assert_eq!((reflects(&e), e.history_done()), (Some(false), steps + 1));
        assert!(e.undo());
        assert_eq!(reflects(&e), Some(true));
    }

    /// The widths (pixels) of the chosen layer's row through `y` painted at all and fully, and
    /// whether every pixel there is whole (clear or opaque).
    fn row_widths(e: &Editor, y: u32) -> (usize, usize, bool) {
        let px: Vec<[u8; 4]> = (0..e.document().size().0).map(|x| pixel(e, x, y)).collect();
        let some = px.iter().filter(|p| p[3] > 0).count();
        let full = px.iter().filter(|p| p[3] == 255).count();
        (some, full, px.iter().all(|p| p[3] == 0 || p[3] == 255))
    }

    #[test]
    fn black_and_white_switches_are_steps_of_their_own() {
        let mut e = editor();
        let id = e.layer();
        let shows = |e: &Editor| match e.document().layer(id).map(|l| l.expression) {
            Some(fills::Expression::Mono { black, white, .. }) => Some((black, white)),
            _ => None,
        };
        // only a black and white layer has them
        assert!(!e.toggle_expression_shows(1));
        assert!(e.set_expression(fills::Expression::from_index(2)));
        assert_eq!(shows(&e), Some((true, true)));
        // a threshold move then White off: two steps, undone one by one
        let steps = e.history_done();
        assert!(e.set_expression(fills::Expression::Mono { threshold: 90, alpha: 128, black: true, white: true }));
        assert!(e.toggle_expression_shows(1));
        assert_eq!((shows(&e), e.history_done()), (Some((true, false)), steps + 2));
        assert!(e.toggle_expression_shows(0));
        assert_eq!(shows(&e), Some((false, false)));
        assert!(e.undo());
        assert_eq!(shows(&e), Some((true, false)));
        assert!(e.undo());
        assert_eq!(shows(&e), Some((true, true)));
        assert!(matches!(
            e.document().layer(id).map(|l| l.expression),
            Some(fills::Expression::Mono { threshold: 90, .. })
        ));
    }

    #[test]
    fn a_kept_grey_expression_stores_grey_pixels_and_draws_in_grey() {
        let mut e = editor();
        plain(&mut e);
        e.set_brush_size(40.0);
        e.set_colour(Rgba::from_rgb_hex(0xDC1E1E));
        let id = e.layer();
        e.document.layer_mut(id).unwrap().pixels.set_pixel(10, 10, [220, 30, 30, 255]);
        // a colour layer: nothing to keep
        assert!(!e.can_keep_expression() && !e.keep_expression());
        assert!(e.set_expression(fills::Expression::Grey));
        // shown grey, still stored in colour: drawing keeps the colour
        assert!(e.can_keep_expression());
        line(&mut e, 66.0);
        assert_eq!(pixel(&e, 84, 50), [220, 30, 30, 255]);
        assert!(e.undo());
        // kept: the stored pixels as they showed (whole levels, down), the drawing colour's grey
        // rounded: (220, 30, 30) is 86.79
        assert!(e.keep_expression());
        assert!(!e.can_keep_expression());
        assert_eq!(pixel(&e, 10, 10), [86, 86, 86, 255]);
        line(&mut e, 66.0);
        assert_eq!(pixel(&e, 84, 50), [87, 87, 87, 255]);
        // the drawing colour on a kept black and white layer: black, as dense as it is dark
        let mono = fills::Expression::from_index(2);
        let c = mono.stored_colour(Rgba::from_rgb_hex(0xDC1E1E));
        assert!(c.r == 0.0 && c.g == 0.0 && c.b == 0.0 && (c.a - (1.0 - 86.79 / 255.0)).abs() < 1e-3, "{c:?}");
        // kept with the document; another expression is a preview again
        let doc = e.document().clone();
        let (back, _) = crate::files::read_project(&crate::files::project_bytes(&doc, id)).expect("read");
        assert!(back.layer(id).is_some_and(|l| l.expression_kept));
        assert!(e.undo() && e.undo());
        assert_eq!(pixel(&e, 10, 10), [220, 30, 30, 255]);
        assert!(e.redo());
        assert!(e.set_expression(fills::Expression::Colour));
        assert!(!e.document().layer(id).unwrap().expression_kept);
    }

    #[test]
    fn a_soft_dab_on_a_black_and_white_layer_draws_a_solid_disc_as_wide_as_its_reach() {
        // measured: the soft airbrush's 150 px click on a Monochrome layer, a solid disc 223 px
        // across, every pixel black, white or clear
        let mut e = Editor::new(Document::new(300, 300, 72));
        e.set_viewport(Viewport { width: 332.0, height: 332.0, density: 1.0, insets: [0.0; 4] });
        e.select_tool_named("Airbrush");
        assert_eq!(e.tools().sub_tool().name, "Soft");
        e.tools_mut().settings_mut().size_effector = craftstudiopaint_engine::dynamics::Effector::off();
        e.set_brush_size(150.0);
        let click = |e: &mut Editor| {
            let at = e.to_screen().apply(Vec2::new(150.0, 150.0));
            e.stroke_begin(at, pen(1.0));
            e.stroke_end();
        };
        click(&mut e);
        let (soft, full, whole) = row_widths(&e, 150);
        assert!(!whole && full < soft / 2, "a colour layer keeps the soft edge: {soft} {full}");
        assert!(e.undo());
        assert!(e.set_expression(fills::Expression::from_index(2)));
        click(&mut e);
        let (some, full, whole) = row_widths(&e, 150);
        assert!(whole && some == full, "only whole pixels: {some} {full}");
        // as wide as the dab reaches at all (wider than its faint edge shows on a colour layer)
        assert!(some >= soft, "{some} {soft}");
        assert!((some as f32 - 223.0).abs() <= 3.0, "{some} px across");
        // a second dab over the first changes nothing already whole
        let before = e.document().layer(e.layer()).unwrap().pixels.clone();
        click(&mut e);
        assert_eq!(row_widths(&e, 150).0, some);
        assert_eq!(e.document().layer(e.layer()).unwrap().pixels.pixel(150, 150), before.pixel(150, 150));
    }
}
