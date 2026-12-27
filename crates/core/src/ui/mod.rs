//! The window's interface, laid out and run by the core: the menu bar and its menus, the command
//! bar, the docks with their palettes (tools, tool groups, tool settings, brush sizes, the colour
//! wheel, sliders and set, the tool slider strip, the navigator, layers), the canvas window's bars
//! and the dialogs, as measured. Both apps paint the frame's shapes and hand over the pointer; a
//! press that lands on the interface is taken here, anything else goes to the canvas.

pub mod adjust;
mod advanced;
pub mod align;
pub mod animation;
pub mod auto_action;
pub(crate) mod bar_lists;
pub mod bar_settings;
pub(crate) mod bar_tools;
pub mod batch;
mod build;
pub mod canvas_menu;
pub(crate) mod curve_edit;
pub mod dialog;
pub(crate) mod docking;
pub mod draw;
mod draw3d;
pub mod edge;
pub(crate) mod export_colour;
pub(crate) mod export_look;
pub(crate) mod export_popup;
pub(crate) mod export_presets;
pub(crate) mod export_size;
pub(crate) mod export_watermark;
mod filing;
pub mod foil;
pub mod folio;
pub mod hits;
mod icon_data;
pub mod icons;
pub mod images;
pub mod importing;
pub(crate) mod keys;
pub mod lapse;
pub mod layer_comps;
pub mod layer_search;
pub mod layout;
pub(crate) mod layouts;
mod licences_dialog;
pub mod linetone;
pub(crate) mod log_offer;
pub mod materials;
pub mod menus;
pub mod mobile;
pub(crate) mod modifier_keys;
pub mod new_presets;
mod opening;
pub mod output_curve;
mod outside;
mod palettes;
pub mod pen_pressure;
mod popup_hold;
mod prefs;
pub mod quick_access;
mod recovering;
mod save_over;
pub mod shortcut_settings;
pub mod simple;
pub mod size_dialogs;
mod size_ring;
mod spws;
pub mod story;
mod story_comps;
pub mod story_create;
mod story_save;
mod strip_pop;
pub mod theme;
pub mod timeline;
mod tips;
pub(crate) mod tool_materials;
pub mod webtoon;
mod working;
pub mod workspaces;

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::geom::{Affine, Vec2};
use craftstudiopaint_engine::transform::Placement;

#[cfg(test)]
pub(crate) use build::ANTS_STEP;
pub(crate) use build::TEXT_BOX_PAD;
pub use dialog::{ColourTarget, Dialog, NewCanvas, Pending};
pub use draw::{Align, R, Shape};
pub use hits::{Action, ChoiceId, FieldId, Hit, ScrollId, SliderId, SliderPage, ToggleId, WindowEdge};
pub use icons::{Icon, icon_mask};
pub use images::UiImage;
pub use layout::{InterfaceSize, LayoutKind, Metrics, Palette, Scaling, Side, Workspace};
pub use layouts::{DeviceClass, DeviceFacts, LayoutChoice};
pub(crate) use opening::empty as empty_file_said;
pub use opening::{Recent, has_ending};
pub(crate) use outside::Writing;
pub use outside::{FileCheck, Seen};
pub use theme::ThemeKind;

use crate::commands::{self, Command};
use crate::editor::acting::Act;
use crate::editor::{Editor, Viewport};
use crate::layers::{self, LayerAction};
use crate::panels::{self, Control};
use crate::timelapse::LapseMode;
use crate::touch::{Phase, PointerEvent, PointerKind, ToolMode, Touches};

/// A file the interface writes or reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FileKind {
    /// The app's own project file (every layer kept).
    Project,
    Png,
    Psd,
    Jpeg,
    Bmp,
    Tiff,
    Tga,
    /// A `.clip` document (File › Save Duplicate).
    Clip,
    Webp,
    /// The big document form of PSD.
    Psb,
    /// A PDF of the pages (File › Export multiple pages).
    Pdf,
    /// File › Export animation: an animated GIF, an animated PNG, a movie (an uncompressed AVI).
    Gif,
    Apng,
    Avi,
    /// File › Export animation › Animated WebP (a still WebP is `Webp`).
    WebpAnim,
}

impl FileKind {
    /// Whether a file of this kind is the document's own (saved back to), not an export.
    pub fn is_document(self) -> bool {
        matches!(self, FileKind::Project | FileKind::Clip)
    }

    /// The document format a file's name says (`.clip`, else our project file).
    pub fn document_of(name: &str) -> FileKind {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(&format!(".{}", crate::clip::EXTENSION)) { FileKind::Clip } else { FileKind::Project }
    }

    pub fn extension(self) -> &'static str {
        match self {
            FileKind::Project => crate::files::EXTENSION,
            FileKind::Png => "png",
            FileKind::Psd => "psd",
            FileKind::Jpeg => "jpg",
            FileKind::Bmp => "bmp",
            FileKind::Tiff => "tif",
            FileKind::Tga => "tga",
            FileKind::Webp => "webp",
            FileKind::Psb => "psb",
            FileKind::Pdf => "pdf",
            FileKind::Gif => "gif",
            FileKind::Apng => "png",
            FileKind::Avi => "avi",
            FileKind::WebpAnim => "webp",
            FileKind::Clip => crate::clip::EXTENSION,
        }
    }
}

/// Something only the app can do (a system dialog, leaving), asked for by the interface.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum UiRequest {
    /// Pick a file to open and hand its bytes to `Session::open_file`.
    Open,
    /// Pick a picture (PNG, JPEG, BMP, Targa, TIFF or WebP) and hand its bytes to
    /// `Session::add_picture` (the watermark's).
    OpenPicture,
    /// Pick a picture in the system's photo library and hand its name and bytes to
    /// `Session::add_picture` (only asked where `SystemPictures` says there is one).
    PickPhoto,
    /// Take a picture with the device's camera and hand it to `Session::add_picture`.
    TakePhoto,
    /// Put the canvas (`Session::file_bytes` as a PNG) in the system's photo library, named `name`.
    SavePhoto {
        name: String,
    },
    /// Offer the canvas (`Session::file_bytes` as a PNG), a file named `name`, to other apps.
    SharePicture {
        name: String,
    },
    /// Pick a picture as `OpenPicture` does, or a .clip, PSD or PSB document, for Color Match's
    /// sources or the Sub View (`Session::add_picture` takes it flattened).
    OpenMatchPicture,
    /// Write `Session::file_bytes(kind)` to a file: `location` when there is one (the file this
    /// document was last saved to, a Save not asking where), else one the user picks (named
    /// `name` to start with); then tell `Session::saved_at`.
    Save {
        name: String,
        kind: FileKind,
        ask: bool,
        location: Option<String>,
    },
    /// Nothing will be written to `location`, picked by the user a moment ago (what was asked next was
    /// called off): the empty file the system made there goes, if it is still empty.
    PlaceUnused {
        location: String,
    },
    /// Read the file at `location` (File › Recent) and hand it to `Session::open_file_at`.
    OpenLocation {
        location: String,
    },
    /// Read a picture from the system's clipboard and hand it to `Session::paste_picture` (as a
    /// new document when `new_document`); when it holds none, call `Session::paste_own` (`shown`:
    /// pasted at the shown position).
    PasteClipboard {
        new_document: bool,
        shown: bool,
    },
    /// Something was copied in the app: the system's clipboard lets go of what it held (so a
    /// picture copied in another app afterwards is what pastes).
    ClaimClipboard,
    /// Something was copied in the app and Preferences › Performance › Clipboard asks for copied
    /// pictures on the system's clipboard: put `Session::copied_picture` (a PNG) there in place of
    /// what it held. Paste in the app still takes its own copy (`Session::paste_picture` tells
    /// the picture back).
    CopyPicture,
    /// Pick a sub tool file and hand its name and bytes to `Session::import_sub_tool`.
    ImportSubTool,
    /// Pick a colour set file (`.cls`) or a swatch file (`.aco`) and hand its name and bytes to
    /// `Session::import_colour_set`.
    ImportColourSet,
    /// Write `Session::colour_set_file` (given the picked file's name) to a file the user picks, a
    /// colour set file (`.cls`) or a swatch file (`.aco`), named `name` to start with.
    ExportColourSet {
        name: String,
    },
    /// Pick a workspace file (`.craftworkspace`, `.spws`) and hand its name and bytes to
    /// `Session::import_workspace`.
    ImportWorkspace,
    /// Write `Session::workspace_file` (given the picked file's name) to a file the user picks, named
    /// `name` to start with.
    ExportWorkspace {
        name: String,
    },
    /// Pick an auto action set's file (`.craftaction`, `.laf`) and hand its name and bytes to
    /// `Session::import_auto_actions`.
    ImportAutoActions,
    /// Write `Session::auto_action_file` (given the picked file's name) to a file the user picks, named
    /// `name` to start with.
    ExportAutoActions {
        name: String,
    },
    /// Write `Session::sub_tool_file` to a file the user picks, named `name` to start with.
    ExportSubTool {
        name: String,
    },
    /// Write `Session::tool_group_file` to a file the user picks (a tool group file), named `name`
    /// to start with.
    ExportToolGroup {
        name: String,
    },
    /// Pick where an export of `kind` goes (named `name` to start with) and hand it to
    /// `Session::export_chosen`; its settings are asked next, then a `Save` writes it there.
    ChooseExport {
        name: String,
        kind: FileKind,
    },
    /// Write each of the group in hand's sub tools (`Session::group_sub_tool_count`, its names and
    /// files) into a folder the user picks.
    ExportSubTools,
    /// Pick where the canvas's timelapse goes, an MP4 (named `name` to start with), then make it off the
    /// interface's thread: `Session::timelapse_begin`'s frames through the system's encoder into a file
    /// beside it, put in its place when whole; `Session::timelapse_ends` when it is, or isn't. None
    /// picked: nothing.
    ExportTimelapse {
        name: String,
    },
    /// Pick a folder (Batch export's, a work's) and hand it to `Session::folder_chosen`; none picked:
    /// `Session::save_cancelled`.
    ChooseFolder,
    /// Write `Session::file_bytes(kind)` into `folder` (as `Session::folder_chosen` named it) as
    /// a file named `name`, then tell `Session::saved_in_folder`.
    SaveInFolder {
        folder: String,
        name: String,
        kind: FileKind,
    },
    /// Write `Session::folder_bytes(name)` into `folder` as the file `name` (which may lead with
    /// a folder of its own inside it, made when missing: "Comic/page0001.clip"), then tell
    /// `Session::written_in_folder(name, ok)`. A file of that name there already is told of first
    /// (`Session::changed_outside`).
    WriteInFolder {
        folder: String,
        name: String,
    },
    /// Pick files (pictures, `.clip` or PSD documents; several at once) and hand each to
    /// `Session::import_page` (Story › Import Page(s)).
    ImportPages,
    /// Remove the file `name` from `folder` (a work's page taken out); nothing is told back.
    RemoveInFolder {
        folder: String,
        name: String,
    },
    /// A page of a work is asked for (`work`, `file`): `Session::read_page` with the same, off the thread the
    /// interface is on, after what was asked before it.
    ReadPage {
        work: u64,
        file: String,
        new_tab: bool,
    },
    /// Read the file `name` from `folder` and hand it to `Session::read_in_folder` (none when it
    /// couldn't be read).
    ReadInFolder {
        folder: String,
        name: String,
    },
    /// The window drawing its own title bar: move it with the pointer held, minimise it, maximise or
    /// restore it, or resize it from an edge with the pointer held.
    Window {
        op: WindowOp,
    },
    /// Hand the app's log over: Android's share sheet (`write_log_to_share` into the file
    /// provider's folder), the desktop's save dialog (into the file picked); `share_log_failed`
    /// is what to tell when it couldn't be written.
    ShareLog,
    Quit,
}

/// What the window's own title bar and edges ask of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum WindowOp {
    Move,
    Minimise,
    ToggleMaximise,
    Resize { edge: WindowEdge },
}

/// A document open beside the one shown (each has its own editor: its pictures, view, history and
/// selection), with its name, when it was last saved and where its file is.
pub(crate) struct DocTab {
    pub(crate) name: String,
    saved: Option<u64>,
    on_disk: bool,
    location: Option<String>,
    format: FileKind,
    /// What its `.clip` file was already saved without.
    lost: Vec<crate::clip::losses::Loss>,
    /// Its own number, and its file as it was last read or written here (`outside`).
    doc_id: u64,
    seen: Option<outside::Seen>,
    editor: Option<Box<Editor>>,
    /// The session's clock when it opened.
    work_from: f64,
    /// A document of its own, a work's page or a work's page manager.
    pub(crate) kind: story::TabKind,
}

/// How many files File › Recent keeps.
pub const RECENT_FILES: usize = 10;

/// A text field the app shows over the frame (its own, so typing and the system's keyboard work
/// as they do everywhere), with what it holds now.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TextField {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
    pub size: f32,
    /// Numbers only (the system's number keyboard).
    pub numeric: bool,
    pub colour: u32,
    pub background: u32,
    /// The caret's colour (a text typed on the canvas shows there, not in the field: the field's
    /// own text is clear).
    pub caret: u32,
    /// Enter makes a new line (a text typed on the canvas) rather than finishing.
    pub multiline: bool,
    /// Characters selected (from, to, counted in characters): as a one-line field opens, and
    /// for a text typed on the canvas when `select_version` changes, the field selects them.
    pub select_from: u32,
    pub select_to: u32,
    pub select_version: u64,
}

/// What the interface showed when it was last read, as far as a press on the canvas can change it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    /// [`Ui::shown_revision`].
    revision: u64,
    /// The tools' settings and the colours.
    settings: u64,
    clear_colour: bool,
    /// Whether a finger draws.
    fingers: bool,
    /// What is asked of the app and not taken yet.
    requests: usize,
    typing: bool,
    /// The editor's own revision: the document and its view.
    editor: u64,
}

/// What shows over the canvas, as [`Ui::overlay_key`] last saw it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Over {
    shapes: Vec<draw::Shape>,
    border: Option<Border>,
    /// The editor's revision while a text is typed on the canvas (its field shows more than its shapes).
    typing: Option<u64>,
}

/// The selection's border as it shows, but for how far it marched: its lines, where the view puts them.
#[derive(Clone, Debug)]
struct Border {
    outline: Arc<Vec<[f32; 6]>>,
    view: Affine,
}

impl PartialEq for Border {
    /// (the lines themselves aren't gone through: a selection changed has others)
    fn eq(&self, o: &Border) -> bool {
        Arc::ptr_eq(&self.outline, &o.outline) && self.view == o.view
    }
}

/// One frame of the interface: its shapes in painting order, the canvas window's place and the
/// text field being typed in (interface units).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct UiFrame {
    pub shapes: Vec<Shape>,
    pub canvas_x: f32,
    pub canvas_y: f32,
    pub canvas_w: f32,
    pub canvas_h: f32,
    pub field: Option<TextField>,
    /// The interface's colours' background (the window's own, under everything).
    pub background: u32,
    pub revision: u64,
    /// The window's edge under the pointer, where a press resizes it (its pointer shows that way).
    pub resize_edge: Option<WindowEdge>,
    /// Where the menu bar's titles and the menus' lines are among `shapes`: the app we match leaves
    /// them to the system, whose subpixel text there lights about a fifth less than the plain grey
    /// edges of the palettes' and dialogs' (measured at 150 % on the dark menu bar: 1690 against our
    /// 2092 lit pixels' worth; the palettes' and dialogs' words as ours, within a few in a hundred).
    /// An app that draws its text in grey coverage draws these with their edges as covered.
    pub system_text: Vec<u32>,
    /// Where the other texts in the system's interface face are among `shapes`: the window's title,
    /// the documents' and the palettes' tabs, the dialogs' titles and the tips (measured at 150 %:
    /// Segoe UI, as the menus' words are). Every other word is the app's own, in
    /// [`engine::text::words_face`](craftstudiopaint_engine::text::words_face) (measured: Microsoft
    /// Sans Serif at 18 px in the palettes, the dialogs and their lists alike).
    pub system_face: Vec<u32>,
    /// The shapes from `fade_from` up to `fade_to` are coming up as one picture, `fade` of the way there
    /// (0 not yet, 1 all of it): an app paints them together at that strength.
    pub fade_from: u32,
    pub fade_to: u32,
    pub fade: f32,
    /// The selection's border is the shapes from `border_from` up to `border_to` (none: the two alike).
    /// It marches on without the rest changing: `Session::ui_border` gives it anew.
    pub border_from: u32,
    pub border_to: u32,
    /// The system's navigation bar shows under the app (the phone layout's, measured: the app laid
    /// out between the status bar and the navigation bar); else it is hidden, coming back with a
    /// swipe from the edge (the tablet app's, measured).
    pub navigation_bar: bool,
}

/// A file taken as it stands and still to be made: slow for a large one, so not while the session is
/// held.
pub(crate) type Making = Box<dyn FnOnce() -> Result<Vec<u8>, String> + Send>;

/// The same, written as it is made: an animation's file, too large to be held in one piece.
pub(crate) type MakingInto = Box<dyn FnOnce(&mut dyn crate::animexport::Out) -> Result<(), String> + Send>;

/// The selection's border as it shows now, to be painted in place of the frame's shapes from
/// `border_from` up to `border_to`, under the clip in force there.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SelectionBorder {
    pub shapes: Vec<Shape>,
    /// Seconds until it marches on.
    pub after: f64,
}

/// A spin arrow that repeats while it is held: which way it steps, when the hold began by the
/// session's clock (none until the clock is next read) and the repeats made so far.
#[derive(Clone, Copy, Debug)]
struct SpinHold {
    up: bool,
    since: Option<f64>,
    done: u32,
}

/// A held spin arrow: how long before it repeats, and how many times a second then (measured: a
/// 2 s hold makes 15 steps, the press's own among them; the wait and the rate apart are ours).
const SPIN_HOLD_DELAY: f64 = 0.5;
/// The notice of a button needing an online service (our own words).
pub(crate) const NOT_YET: &str = "Not available yet.";
const SPIN_HOLD_RATE: f64 = 9.0;

/// The repeats a spin arrow has made `held` seconds into its hold.
fn spin_repeats(held: f64) -> u32 {
    if held < SPIN_HOLD_DELAY { 0 } else { 1 + ((held - SPIN_HOLD_DELAY) * SPIN_HOLD_RATE) as u32 }
}

/// When (seconds into the hold) the repeat after `done` of them comes.
fn spin_repeat_at(done: u32) -> f64 {
    SPIN_HOLD_DELAY + f64::from(done) / SPIN_HOLD_RATE
}

/// A press on the interface being followed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Press {
    id: u64,
    hit: Hit,
    rect: R,
    start: (f32, f32),
    last: (f32, f32),
    /// It became a drag of the list under it.
    scrolling: Option<ScrollId>,
    under: Option<ScrollId>,
    /// When it went down, seconds.
    at: f64,
    /// A finger's (a handle's grip is wider for it).
    finger: bool,
    /// A finger's on a slider of a list longer than its place, which hasn't said yet whether it
    /// slides (across) or scrolls the list (up or down).
    waits: bool,
}

/// Edit › Pick screen color under way: where the pointer is (units), the canvas's colour shown
/// there (none off the canvas), and the colour the window shows there as last drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ScreenPick {
    pub at: (f32, f32),
    pub canvas: Option<u32>,
    pub colour: u32,
}

/// An open dropdown list.
#[derive(Clone, Debug)]
pub(crate) struct Popup {
    choice: ChoiceId,
    anchor: R,
    items: Vec<String>,
    selected: Option<usize>,
    /// The font list: each row's name drawn in its own face, scrolled.
    pub(crate) fonts: bool,
}

/// The open menu: the menu bar's entry (or the command bar's own lists) and its open submenu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OpenMenu {
    menu: u8,
    sub: Option<u8>,
    /// The submenu's line whose own submenu is open.
    deep: Option<u8>,
    /// Where it hangs from (the title's or the button's rectangle).
    anchor: R,
    /// Lines scrolled past at the top of a menu taller than the window (its arrows scroll it).
    scroll: u8,
}

impl OpenMenu {
    fn new(menu: u8, anchor: R) -> Self {
        OpenMenu { menu, sub: None, deep: None, anchor, scroll: 0 }
    }
}

/// The command bar's save button's list and the menu button's: menus not on the menu bar.
pub(crate) const SAVE_MENU: u8 = 100;
pub(crate) const APP_MENU: u8 = 101;
/// Simple Mode's menu and its layer strip's list button's.
pub(crate) const SIMPLE_MENU: u8 = 110;
pub(crate) const SIMPLE_LAYER_MENU: u8 = 111;
/// The tab bar's list of the open documents.
pub(crate) const DOC_MENU: u8 = 102;
/// The tool group palette's menu (its tab row's menu mark).
pub(crate) const GROUP_MENU: u8 = 103;
/// The layer palette's menu (its tab row's menu mark).
pub(crate) const LAYER_MENU: u8 = 104;
/// The Sub View's menu (its tab row's menu mark).
pub(crate) const SUB_MENU: u8 = 105;
/// The colour history's menu (its tab row's menu mark).
pub(crate) const HISTORY_MENU: u8 = 106;
/// The colour set's menu (its tab row's menu mark).
pub(crate) const COLOUR_SET_MENU: u8 = 107;
/// The Intermediate Color palette's menu.
pub(crate) const BLEND_MENU: u8 = 112;
/// The Approximate Color palette's menu.
pub(crate) const APPROX_MENU: u8 = 113;
/// The Information palette's menu.
pub(crate) const INFO_MENU: u8 = 114;
/// The tool settings palette's menu.
pub(crate) const SETTINGS_MENU: u8 = 115;
/// The canvas's own menu, opened where a press set to Show Menu was made.
pub(crate) const CANVAS_MENU: u8 = 116;
/// The Quick Access palette's menu, and the material palettes' (this plus the palette's number).
pub(crate) const QUICK_MENU: u8 = 119;
/// A folded dock's icon's own menu (`strip_pop`).
pub(crate) const ICON_MENU: u8 = 117;
/// The command bar's own menu, and its buttons' (`bar_tools`).
pub(crate) const BAR_MENU: u8 = 118;
pub(crate) const MATERIAL_MENU: u8 = 120;
/// The Align/Distribute palette's menu and its bases' list; the Auto Action palette's and its sets' list.
pub(crate) const ALIGN_MENU: u8 = 160;
pub(crate) const ALIGN_BASE_MENU: u8 = 161;
pub(crate) const AUTO_MENU: u8 = 162;
pub(crate) const AUTO_SET_MENU: u8 = 163;
/// The Layer Comps palette's menu; the Search Layer palette's, and the lists of its kinds, of what must be so,
/// of what is left out and of the words typed before.
pub(crate) const COMPS_MENU: u8 = 164;
pub(crate) const SEARCH_MENU: u8 = 165;
pub(crate) const SEARCH_KIND_MENU: u8 = 166;
pub(crate) const SEARCH_INCLUDE_MENU: u8 = 167;
pub(crate) const SEARCH_EXCLUDE_MENU: u8 = 168;
pub(crate) const SEARCH_WORDS_MENU: u8 = 169;
/// The tablet's command bar's buttons that didn't fit, in a column under its chevron.
pub(crate) const OVERFLOW_MENU: u8 = 108;
/// The tablet app's logo menu, at the menu bar's left.
pub(crate) const LOGO_MENU: u8 = 109;

/// A menu of the menu bar (its titles' and the tablet's logo's): it hangs from the bar's foot, and
/// moving over another title opens that one.
/// Whether the canvas window `now` is `was` with only its left or right edge moved (the same
/// screen, the same top and foot).
pub(crate) fn sides_moved(was: &Viewport, now: &Viewport) -> bool {
    let same = (was.width, was.height, was.density, was.insets[1], was.insets[3])
        == (now.width, now.height, now.density, now.insets[1], now.insets[3]);
    same && (was.insets[0], was.insets[2]) != (now.insets[0], now.insets[2])
}

pub(crate) fn bar_menu(menu: u8) -> bool {
    menu < SAVE_MENU || menu == LOGO_MENU
}

/// The window's size until the app first tells it.
const NO_WINDOW: (f32, f32) = (1.0, 1.0);

/// A drag of this many units turns a press on a list into scrolling it.
const SCROLL_SLOP: f32 = 8.0;
/// The same for a mouse or a pen on the movement manipulator's buttons.
const MOUSE_SLOP: f32 = 4.0;

/// The tool palette's slot holding the operation tool.
pub fn operation_slot() -> usize {
    slot_named("Operation")
}

/// The tool palette's slot called `name` (the first one when there is none).
pub fn slot_named(name: &str) -> usize {
    palettes::SLOTS.iter().position(|s| s.name == name).unwrap_or(0)
}

/// The interface's state.
pub struct Ui {
    /// The screen as the shell reports it: its own dots per inch (its pixels over its width in
    /// millimetres) and its pixels to one unit of the interface. None until a shell says.
    pub screen: Option<(f32, f32)>,
    pub(crate) theme: ThemeKind,
    pub(crate) work: Workspace,
    /// The layout chosen, and the palettes of those not shown.
    pub(crate) layouts: layouts::Layouts,
    pub(crate) workspaces: workspaces::Workspaces,
    pub(crate) hover: Option<Hit>,
    press: Option<Press>,
    /// A finger's press on a layer's row whose hold opened its menu, until it lifts.
    row_held: Option<Press>,
    /// Where the last press was let go (units; a pop-up slider opens there: read).
    release: (f32, f32),
    /// The gradient bar's node held in a drag (`Some(None)`: dragged off and gone).
    bar_grab: Option<Option<usize>>,
    /// The pointer's height in that drag.
    bar_y: f32,
    /// The gradient bar's (+) pressed: Flip and Advanced Settings... show under it.
    pub(crate) bar_open: bool,
    pub(crate) menu: Option<OpenMenu>,
    /// Where the canvas's menu was last opened (screen pixels): its control point and ruler lines
    /// work there.
    pub(crate) canvas_at: Option<Vec2>,
    pub(crate) popup: Option<Popup>,
    /// The dialog's list whose list was open last: the tablet's box keeps a white rim (measured)
    /// until another of the dialog's controls is pressed.
    pub(crate) list_focus: Option<ChoiceId>,
    pub(crate) dialog: Option<Dialog>,
    /// The field typed in and what it holds.
    pub(crate) field: Option<(FieldId, String)>,
    /// The field as it opened with all its text selected (a layer's new name): selected until
    /// it is typed in.
    field_selected: Option<(FieldId, String)>,
    pub(crate) scroll: HashMap<ScrollId, f32>,
    /// How tall each list's content was when last drawn, and its view's height.
    pub(crate) extents: HashMap<ScrollId, (f32, f32)>,
    hits: Vec<(R, Hit)>,
    /// The curves' graphs among them, whole.
    graphs: Vec<(SliderId, R)>,
    /// The point of a dynamics curve held.
    pub(crate) curve_grab: Option<usize>,
    /// What the interface last read by an app showed (none: something may have changed since).
    read: Option<Shown>,
    /// What shows over the canvas as last looked at, and how often it had changed.
    over: RefCell<(Over, u64)>,
    /// How often the interface was built, and whether an app reads it whenever a press comes or
    /// goes, as they did (the tests' "before").
    #[cfg(test)]
    pub(crate) builds: u32,
    #[cfg(test)]
    pub(crate) read_always: bool,
    /// What shows over the canvas told by the editor's revision, as it was (the tests' "before").
    #[cfg(test)]
    pub(crate) over_by_revision: bool,
    requests: Vec<UiRequest>,
    pub(crate) images: images::Images,
    revision: u64,
    /// The tool palette's slot in hand.
    pub(crate) slot: u8,
    /// Simple Mode is shown (else Studio Mode): the same document and tools under another interface.
    pub(crate) simple: bool,
    /// Simple Mode's card open over the canvas, its tool bar's chosen button, the brush category
    /// its brush button takes, and its layer strip folded.
    pub(crate) card: simple::Card,
    pub(crate) simple_brush: u8,
    pub(crate) simple_layers_folded: bool,
    /// The phone's Simple Mode shows its layer strip.
    pub(crate) simple_layers: bool,
    /// Simple Mode's colour card's tab (the set, or the sliders), its sliders' kind (red, green
    /// and blue, else hue, saturation and value) and its start sheet's tab.
    pub(crate) simple_colour_tab: u8,
    pub(crate) simple_rgb: bool,
    pub(crate) simple_start_tab: u8,
    /// Simple Mode asks before Studio Mode comes back (until told not to), and its question's
    /// "do not show again" switch.
    pub(crate) simple_switch_asks: bool,
    pub(crate) simple_never_ask: bool,
    /// The question before Studio Mode was asked for Create animation: a timeline comes next.
    simple_animates: bool,
    /// The view tools' and eyedropper's sub tool in hand.
    pub(crate) mode_sub: u8,
    /// The tool in hand as the app started (the first frame's, or the one the kept settings put
    /// back) and whether another has been in hand since: the tablet app's tool group foot stays
    /// greyed until then (measured).
    pub(crate) start_tool: Option<[usize; 5]>,
    pub(crate) tool_chosen: bool,
    /// The tool group palette's rows ticked while Select with checkbox is on, besides the sub tool in
    /// hand (whose box is always ticked): the tool, group and sub tool in hand they were ticked
    /// with, and the rows. Another sub tool in hand, or a press on a row, leaves only its own ticked
    /// (measured: a press on the chosen row took the second row's tick off).
    pub(crate) sub_ticks: ([usize; 3], Vec<usize>),
    /// The sub tool in hand when the Tool Group palette's list was last drawn: its tool, group, place and
    /// number (`palettes::show_chosen`).
    pub(crate) list_hand: Option<[u64; 4]>,
    /// The sub tools registered as tool materials (kept between launches), and the work on them
    /// the session does after the interface's turn (it holds their files).
    pub(crate) tool_materials: Vec<tool_materials::ToolMaterial>,
    pub(crate) material_jobs: Vec<tool_materials::MaterialJob>,
    /// The comic tool's group in hand (`editor::comic::COMIC_GROUPS`).
    pub(crate) comic_group: u8,
    /// The sub colour is the one drawn with (its icon chosen).
    pub(crate) sub_active: bool,
    /// The colour wheel's hue, kept while the colour is grey.
    pub(crate) hue: f32,
    /// The colour slider tab's page shown, and its pages' order: its strip's two, then its menu's
    /// (measured).
    pub(crate) slider_page: SliderPage,
    pub(crate) slider_order: [SliderPage; 4],
    /// The inks the CMYK page's sliders last set, with the colour they made: shown while the colour
    /// stays that one.
    pub(crate) slider_cmyk: Option<(u32, [f32; 4])>,
    /// The colour wheel shows its triangle of hue, lightness and saturation (else its square).
    pub(crate) wheel_hls: bool,
    /// The layer palette's thumbnails' size (its menu's Thumbnail size; Small at first, measured).
    pub(crate) thumbs: layout::ThumbSize,
    /// The layer palette's display options (its menu's Thumbnail display settings and bars; read).
    pub(crate) layer_view: layout::LayerView,
    /// The Intermediate Color palette's grid as last drawn: its rows and columns.
    pub(crate) blend_cells: (usize, usize),
    /// The Approximate Color palette's grid as last drawn: its rows and columns.
    pub(crate) approx_cells: (usize, usize),
    /// What the Information palette shows (its menu's ticks, all on at first, measured): the memory
    /// use, the pointer's place, the lengths and the work time.
    pub(crate) info_shows: [bool; 4],
    /// The memory in use as the app's shell reads it, percent of the system's: the whole system's and
    /// this app's (none: the shell can't tell, the numbers left blank).
    pub(crate) memory: Option<(u8, u8)>,
    /// The device's memory, bytes (none: not told).
    pub(crate) device_memory: Option<u64>,
    /// Where the works' pages' files are put, so that they aren't all in memory; with it a page asked for is
    /// read off the interface's thread (`UiRequest::ReadPage`). None in a session without a settings folder.
    pub(crate) page_store: Option<Arc<crate::pagefile::Store>>,
    /// The session's clock when the shown document opened (its work time counts from it).
    pub(crate) work_from: f64,
    /// The window draws its own title bar and frame (the desktop on Windows), and is maximised.
    pub(crate) own_title_bar: bool,
    pub(crate) window_maximised: bool,
    /// When the title bar was last pressed (a second press soon after maximises or restores).
    title_press: f64,
    /// The document's name, the editor's count of edits when it was last saved or opened, and
    /// whether it has a file (Save asks for one when it hasn't).
    pub(crate) name: String,
    saved: Option<u64>,
    on_disk: bool,
    /// Where the shown document's file is (a path, or the system's address for it), once known,
    /// and the format Save writes there (our project file or `.clip`).
    pub(crate) location: Option<String>,
    pub(crate) format: FileKind,
    /// What the shown document's `.clip` file was already saved without (not asked about again), and
    /// whether the save asked for last goes over it (`save_over`).
    lost: Vec<crate::clip::losses::Loss>,
    saving_over: bool,
    /// The shown document's number (each opened has its own), and its file as it was last read or
    /// written here; the file being written now, the time of the one handed over next, and whether the
    /// next save goes over a file changed by another program (`outside`).
    doc_id: u64,
    last_doc_id: u64,
    seen: Option<outside::Seen>,
    writing: Option<outside::Writing>,
    file_time: Option<i64>,
    overwrite: bool,
    /// The document the last save asked for is of; the losses in a `.clip` its document's person was told
    /// of and took; the place picked for one being asked about (`save_over`).
    asked_doc: Option<u64>,
    /// Whether the system's window picks its place now.
    asking: bool,
    /// The document whose place was being picked as the app was stopped, open again.
    resumed: Option<u64>,
    /// What was told of it.
    recovered_told: Option<String>,
    /// The place picked for a file while something is asked before it is written.
    place_waiting: Option<String>,
    /// The files the system lent only for now.
    lent: std::collections::HashSet<String>,
    /// The notices another was shown over, unread: the last one shows next.
    notices: Vec<String>,
    clip_told: Option<(u64, Vec<crate::clip::losses::Loss>)>,
    clip_place: Option<(String, String)>,
    /// File › Revert under way: the file at this location, once read, takes the shown document's place.
    reverting: Option<(String, u64)>,
    /// The dialog a notice was shown over ([`Ui::tell_over`]): it comes back when the notice closes.
    told_over: Option<Box<Dialog>>,
    /// A Save Duplicate under way: the file written isn't the document's own.
    duplicating: Option<FileKind>,
    /// The last export's settings (the dialog starts from them).
    pub(crate) export_options: crate::files::ExportOptions,
    /// Batch export's last folder (the system's address for it, how it reads).
    pub(crate) batch_folder: Option<(String, String)>,
    /// The vector conversion's settings as last chosen.
    pub(crate) vector_conversion: dialog::VectorConversion,
    /// The text list open (while a text is typed): under its row, showing this block.
    pub(crate) text_list: Option<(R, u8)>,
    /// The text list's blocks' list is open.
    pub(crate) text_blocks: bool,
    /// Every open document in the tab bar's order (empty while one alone is open; the shown one's
    /// entry holds no editor) and which is shown.
    pub(crate) tabs: Vec<DocTab>,
    pub(crate) active_tab: usize,
    /// Files opened or saved lately, newest first: name and location.
    pub(crate) recent: Vec<Recent>,
    /// The app reads and clears the system's clipboard (else Paste takes only our own copy).
    pub(crate) system_clipboard: bool,
    /// What the last picture handed to the system's clipboard hashes to (its PNG's bytes, or its
    /// size and pixels), to tell it from a picture another app copied.
    pub(crate) own_picture: Option<u64>,
    /// What the Preferences' OK asked of the fingers (Touch gestures), until the touches take it.
    pub(crate) fingers_asked: Option<bool>,
    /// The window's area for the interface (inside the system's bars) and units' size in pixels.
    pub(crate) area: R,
    pub(crate) density: f32,
    window: (f32, f32),
    /// The system's bars over the window's edges (left, top, right, bottom pixels).
    insets: [f32; 4],
    /// The system's keyboard over the window's foot (pixels, 0 while it is away). Nothing is laid
    /// out for it: only the typed text's launcher keeps clear of it.
    keyboard: f32,
    /// The tablet app's on-screen edge keyboard (not on the desktop).
    pub(crate) edge: edge::EdgeKeyboard,
    /// The phone's scroll bars, drawn over their lists once those are.
    pub(crate) late_bars: Vec<R>,
    /// Whether this is the desktop app (it has a Quit, and the touch option).
    pub(crate) desktop: bool,
    /// The interface's sizes chosen (the desktop layout's; the tablet's are always touch).
    pub(crate) size: InterfaceSize,
    /// The selection border's march, steps since the session began.
    pub(crate) ants: u64,
    /// A spin arrow held down, repeating (none: no arrow that repeats is pressed).
    spin_hold: Option<SpinHold>,
    /// A pop-up slider's ">" or step button held down.
    popup_hold: Option<popup_hold::PopupHold>,
    /// Interface Scaling (with the touch sizes).
    pub(crate) scaling: Scaling,
    /// Pixels a unit as the app gave them (the interface's units are these times the scaling).
    app_density: f32,
    /// What waits on a save the prompt asked for.
    pending: Option<Pending>,
    /// Simple Mode keeps one canvas: the shown document, at this count of edits, was saved or let
    /// go for another, which takes its place when it comes.
    let_go: Option<u64>,
    /// The New dialog's values when last OK'd.
    pub(crate) last_new: Option<NewCanvas>,
    /// The bottom bar's tools folded away (the mouse sizes).
    pub(crate) bar_folded: bool,
    /// Where each correction and filter dialog was last moved to (from its place over the canvas).
    adjust_at: HashMap<adjust::AdjustKind, (f32, f32)>,
    /// Select Color Gamut's settings as its last OK left them (measured: it opens with them again;
    /// a change cancelled is dropped).
    gamut: dialog::ColourGamut,
    /// Outline Selection's settings as its last OK left them (the dialog keeps all five).
    outline: crate::editor::Outline,
    /// Blur border's width as its last OK left it, in the unit it was shown in (the dialog keeps
    /// it: read; none before the first OK).
    blur: Option<(f32, crate::prefs::LengthUnit)>,
    /// Expand's and Shrink's values as their last OK left them (read: kept; none before the first).
    expand: Option<dialog::SelectionChange>,
    shrink: Option<dialog::SelectionChange>,
    /// Convert to lines and tones' settings as the last OK left them.
    line_tone: craftstudiopaint_engine::linetone::LineTone,
    /// The settings its Preview shows on the canvas (none: no preview shown).
    line_tone_shown: Option<craftstudiopaint_engine::linetone::LineTone>,
    /// What Insert frame's or Delete frame's Preview shows now.
    frames_shown: Option<crate::editor::animating::FramesChange>,
    /// Lines and tones' presets (kept in the settings).
    pub(crate) line_tone_presets: Vec<linetone::Preset>,
    /// The export settings' presets (Add to presets), kept between launches.
    pub(crate) export_presets: Vec<export_presets::ExportPreset>,
    /// New's presets added (its Add to presets) and the items last ticked, kept between launches.
    pub(crate) new_presets: new_presets::NewPresets,
    /// Color Match's source pictures (ours, then those added from files).
    match_pictures: Vec<craftstudiopaint_engine::colormatch::Picture>,
    /// What the font list's search holds.
    pub(crate) font_search: String,
    /// The advanced tool settings window, when open.
    pub(crate) advanced: Option<advanced::Advanced>,
    /// Pen Pressure Settings' window, when open.
    pub(crate) pen_pressure: Option<pen_pressure::PenPressure>,
    /// The tool settings palette heads its rows with their categories.
    pub(crate) show_category: bool,
    /// A sub tool being dragged along its list: which, and where the pointer is.
    pub(crate) reorder: Option<(usize, f32, f32)>,
    /// Where the palette open as a pop-up beside its icon stands, as last laid out (`strip_pop`).
    pub(crate) pop_at: Option<R>,
    /// It was opened from a bar's button, and stands beside that (`bar_lists`).
    pub(crate) pop_bar: bool,
    /// Where the pointer was when a pop-up palette was opened by its shortcut.
    pub(crate) pop_from: Option<(f32, f32)>,
    /// A tool's key held down (the temporary tool switch).
    pub(crate) tool_hold: Option<keys::ToolHold>,
    /// The palette whose icon's own menu is open.
    pub(crate) icon_menu: Option<Palette>,
    /// A tool or a tool group being dragged towards the command bar, or a bar's button on its way.
    pub(crate) bar_tool: Option<bar_settings::BarDrag>,
    /// The command bar's button whose menu is open: its group and its place (none: the bar's ground).
    pub(crate) bar_menu_of: Option<(u8, u8)>,
    /// View › Selection Launcher and Text launcher: the bars under a selection and under the text
    /// being typed show (both on, measured).
    pub(crate) selection_launcher: bool,
    /// View › Selection Border: the selection's marching border shows (ticked at first, ours).
    pub(crate) selection_border: bool,
    pub(crate) text_launcher: bool,
    /// View › Object Launcher(3).
    pub(crate) object_launcher: bool,
    /// View › Ruler Bar: the bars along the canvas window's top and left show (off at first).
    pub(crate) ruler_bar: bool,
    /// The grid settings saved as the default, if any (kept until the app closes).
    pub(crate) grid_default: Option<dialog::GridSettings>,
    /// A layer row dragged along the layer list: its layer and where the pointer is.
    pub(crate) layer_drag: Option<(u64, f32)>,
    /// The works of many pages open, their page managers and the files they write.
    pub(crate) story: story::StoryState,
    /// New's comic page's Save to as last chosen.
    pub(crate) story_folder: Option<(String, String)>,
    /// The tablet app's layer list split in two (its list button on): how tall its lower part is,
    /// the bar with it (units; it keeps this when the screen turns).
    pub(crate) layer_split: Option<f32>,
    /// A colour set's tile dragged along the set: which, and where the pointer is.
    pub(crate) tile_drag: Option<(usize, (f32, f32))>,
    /// The dynamics popup open for this setting.
    pub(crate) dynamics: Option<u32>,
    /// The starting and ending targets' popup open.
    pub(crate) targets: bool,
    /// The time of the pointer's last event (seconds), and the last thumbnail pressed with when
    /// (a double press opens a correction layer's dialog).
    now: f64,
    last_thumb: Option<(Hit, f64)>,
    /// The Sub View's pictures and how the shown one is looked at.
    pub(crate) sub_view: crate::subview::SubView,
    /// What the next picture picked is for.
    picture_for: importing::PictureFor,
    /// What the system has for pictures (`Session::set_system_pictures`).
    pub(crate) system_pictures: importing::SystemPictures,
    /// Open image on canvas was pressed: the session opens the picture as a document.
    pub(crate) open_sub_view_picture: bool,
    /// Where the Sub View's image list hangs from (its last row of controls), as last drawn.
    pub(crate) sub_list_at: Option<R>,
    /// The button the pointer rests on, for its tooltip; the session's clock (seconds) as last
    /// given; whether the tip showed at that time.
    pub(crate) tip: Option<tips::Tip>,
    clock: f64,
    pub(crate) tip_shown: bool,
    /// The log of the run before, which crashed, is offered.
    pub(crate) log_offer: Option<log_offer::LogOffer>,
    /// Edit › Pick screen color under way.
    pub(crate) screen_pick: Option<ScreenPick>,
    /// Where the pointer was last (units).
    pointer_at: (f32, f32),
    /// The phone layout's own state (its popped up palette, its main menu).
    pub(crate) mobile: mobile::Mobile,
    /// How much smaller a dialog shown in the phone layout is drawn to fit the screen (1: none).
    pub(crate) dialog_k: f32,
    /// The Timeline palette's zoom.
    pub(crate) timeline: timeline::TimelineView,
    /// The document shown is an animation work (as last drawn: the File menu lights its export).
    pub(crate) animated: bool,
    /// Whether the canvas shown records its timelapse, and has recorded something.
    lapse_state: (bool, bool),
    /// File › Export animation's settings last OK'd, and the image sequence's frames still to write.
    /// The export preview's picture, written off the interface's thread.
    export_look: export_look::ExportLook,
    /// The foil window's picture as it tilts.
    foil: foil::FoilView,
    /// When what shows was last read again for something worked out meanwhile (`working`).
    looked: f64,
    /// The timelapse video being made, and the export's choices as last made.
    lapse_making: Option<lapse::Making>,
    pub(crate) lapse_choices: lapse::Choices,
    /// The files being opened and saved off the interface's thread.
    filing: Vec<filing::Filing>,
    /// The app is to close once the files being written are.
    quit_waits: bool,
    pub(crate) anim_export: Option<crate::animexport::AnimExport>,
    pub(crate) anim_queue: std::collections::VecDeque<u32>,
    /// A palette, a booth or a floating window being dragged (`docking`).
    pub(crate) dock_drag: Option<docking::DockDrag>,
    /// The materials and the material palettes' own state (`materials`), Quick Access's sets and view
    /// (`quick_access`).
    pub(crate) materials: materials::Materials,
    pub(crate) quick: quick_access::QuickAccess,
    /// The Auto Action palette.
    pub(crate) auto: auto_action::Autos,
    /// The Layer Comps palette, and the Search Layer palette.
    pub(crate) comps: layer_comps::Comps,
    pub(crate) search: layer_search::Search,
}

/// How soon a second press makes a double press, seconds.
const DOUBLE_PRESS: f64 = 0.5;

impl Ui {
    /// The shell's screen: its width in pixels and in millimetres as the system reports them, and its
    /// pixels to one unit of the interface. Display resolution settings start from it.
    pub fn set_screen(&mut self, width_px: f32, width_mm: f32, unit: f32) {
        let unit = if unit.is_finite() && unit > 0.0 { unit } else { 1.0 };
        self.screen = crate::prefs::screen_dpi(width_px, width_mm).map(|dpi| (dpi, unit));
    }

    pub fn new(kind: LayoutKind, desktop: bool) -> Ui {
        Ui {
            screen: None,
            theme: ThemeKind::Dark,
            work: Workspace::for_app(kind, InterfaceSize::Touch, desktop),
            layouts: layouts::Layouts::starting(kind, desktop),
            workspaces: workspaces::Workspaces::default(),
            hover: None,
            press: None,
            row_held: None,
            release: (0.0, 0.0),
            bar_grab: None,
            bar_y: 0.0,
            bar_open: false,
            menu: None,
            canvas_at: None,
            popup: None,
            list_focus: None,
            dialog: None,
            field: None,
            field_selected: None,
            scroll: HashMap::new(),
            extents: HashMap::new(),
            hits: Vec::new(),
            graphs: Vec::new(),
            curve_grab: None,
            read: None,
            over: RefCell::default(),
            #[cfg(test)]
            builds: 0,
            #[cfg(test)]
            read_always: false,
            #[cfg(test)]
            over_by_revision: false,
            requests: Vec::new(),
            images: images::Images::default(),
            revision: 1,
            slot: palettes::slot_of_tool("Sketch"),
            simple: false,
            card: simple::Card::None,
            simple_brush: palettes::slot_of_tool("Sketch"),
            simple_layers_folded: false,
            simple_layers: false,
            simple_colour_tab: 0,
            simple_rgb: false,
            simple_start_tab: 0,
            simple_switch_asks: true,
            simple_never_ask: false,
            simple_animates: false,
            now: 0.0,
            tip: None,
            clock: 0.0,
            tip_shown: false,
            log_offer: None,
            screen_pick: None,
            pointer_at: (0.0, 0.0),
            mobile: mobile::Mobile::default(),
            dialog_k: 1.0,
            timeline: timeline::TimelineView::default(),
            animated: false,
            lapse_state: (false, false),
            export_look: Default::default(),
            foil: Default::default(),
            looked: 0.0,
            lapse_making: None,
            lapse_choices: Default::default(),
            filing: Vec::new(),
            quit_waits: false,
            anim_export: None,
            anim_queue: std::collections::VecDeque::new(),
            dock_drag: None,
            materials: materials::Materials::default(),
            quick: quick_access::QuickAccess::default(),
            auto: auto_action::Autos::default(),
            comps: layer_comps::Comps::default(),
            search: layer_search::Search::default(),
            last_thumb: None,
            mode_sub: 0,
            start_tool: None,
            tool_chosen: false,
            sub_ticks: ([0; 3], Vec::new()),
            list_hand: None,
            tool_materials: Vec::new(),
            material_jobs: Vec::new(),
            comic_group: 0,
            sub_active: false,
            hue: 0.0,
            slider_page: SliderPage::Rgb,
            slider_order: SliderPage::FIRST,
            slider_cmyk: None,
            wheel_hls: false,
            thumbs: layout::ThumbSize::Small,
            layer_view: layout::LayerView::default(),
            blend_cells: (10, 10),
            approx_cells: (11, 11),
            info_shows: [true; 4],
            memory: None,
            device_memory: None,
            page_store: None,
            work_from: 0.0,
            own_title_bar: false,
            window_maximised: false,
            title_press: f64::NEG_INFINITY,
            // measured: the canvas the app starts with is named as a new one, "Illustration" and the date
            name: format!("Illustration {}", dialog::today()),
            saved: None,
            on_disk: false,
            location: None,
            format: FileKind::Project,
            lost: Vec::new(),
            saving_over: false,
            doc_id: 0,
            last_doc_id: 0,
            seen: None,
            writing: None,
            file_time: None,
            overwrite: false,
            asked_doc: None,
            asking: false,
            resumed: None,
            recovered_told: None,
            place_waiting: None,
            lent: std::collections::HashSet::new(),
            notices: Vec::new(),
            clip_told: None,
            clip_place: None,
            reverting: None,
            told_over: None,
            duplicating: None,
            export_options: crate::files::ExportOptions::default(),
            batch_folder: None,
            vector_conversion: dialog::VectorConversion::default(),
            text_list: None,
            text_blocks: false,
            tabs: Vec::new(),
            active_tab: 0,
            recent: Vec::new(),
            system_clipboard: false,
            own_picture: None,
            fingers_asked: None,
            area: R::new(0.0, 0.0, 1.0, 1.0),
            density: 1.0,
            window: NO_WINDOW,
            insets: [0.0; 4],
            keyboard: 0.0,
            edge: edge::EdgeKeyboard::default(),
            late_bars: Vec::new(),
            desktop,
            size: InterfaceSize::Touch,
            ants: 0,
            spin_hold: None,
            popup_hold: None,
            scaling: Scaling::Default,
            app_density: 1.0,
            pending: None,
            let_go: None,
            last_new: None,
            bar_folded: false,
            adjust_at: HashMap::new(),
            gamut: dialog::ColourGamut::default(),
            outline: crate::editor::Outline::default(),
            blur: None,
            expand: None,
            shrink: None,
            line_tone: craftstudiopaint_engine::linetone::LineTone::default(),
            line_tone_shown: None,
            frames_shown: None,
            line_tone_presets: linetone::stock_presets(),
            export_presets: Vec::new(),
            new_presets: new_presets::NewPresets::default(),
            match_pictures: craftstudiopaint_engine::colormatch::our_pictures(),
            font_search: String::new(),
            advanced: None,
            pen_pressure: None,
            show_category: false,
            reorder: None,
            bar_tool: None,
            bar_menu_of: None,
            pop_at: None,
            pop_bar: false,
            pop_from: None,
            tool_hold: None,
            icon_menu: None,
            selection_launcher: true,
            selection_border: true,
            text_launcher: true,
            object_launcher: true,
            ruler_bar: false,
            grid_default: None,
            layer_drag: None,
            story: story::StoryState::default(),
            story_folder: None,
            layer_split: None,
            tile_drag: None,
            dynamics: None,
            targets: false,
            sub_view: crate::subview::SubView::default(),
            picture_for: importing::PictureFor::default(),
            system_pictures: importing::SystemPictures::default(),
            open_sub_view_picture: false,
            sub_list_at: None,
        }
    }

    /// How much bigger than the app's units the interface is drawn: Interface Scaling, offered
    /// with the touch sizes; the phone layout's unit a quarter larger than the app's (measured: 1.25
    /// dp; its Simple Mode is laid out in dp).
    pub fn zoom(&self) -> f32 {
        let unit = if self.mobile_shown() { mobile::UNIT_DP } else { 1.0 };
        if self.work.size == InterfaceSize::Touch { unit * self.scaling.factor() } else { 1.0 }
    }

    /// Interface Scaling: the whole interface drawn bigger (Large), smaller (Small) or neither.
    pub fn set_scaling(&mut self, e: &mut Editor, scaling: Scaling) {
        if scaling != self.scaling {
            self.scaling = scaling;
            self.lay_out_again(e);
        }
    }

    /// The window laid out again (kept settings put back).
    pub(crate) fn relaid(&mut self, e: &mut Editor) {
        self.lay_out_again(e);
    }

    /// Whether a press on the interface is under way (a slider dragged).
    pub fn pressing(&self) -> bool {
        self.press.is_some()
    }

    /// Something shown changed (the font list's faces).
    pub(crate) fn bump_revision(&mut self) {
        self.bump();
    }

    /// The layer list in two panes as kept: the lower pane `lower` tall with its bar (at least the bar).
    pub(crate) fn two_panes_as_kept(&mut self, lower: f32) {
        self.layer_split = Some(lower.max(palettes::LAYER_SPLIT_BAR));
    }

    /// The window's area and units worked out again (the scaling changed).
    fn lay_out_again(&mut self, e: &mut Editor) {
        let d = self.unit_px();
        self.density = d;
        self.area = self.interface_area();
        self.sync_viewport(e);
        self.bump();
    }

    /// Whether the device has a touch screen: the interface's sizes follow (the measured rule),
    /// the workspace laid out again in them.
    pub fn set_touch_screen(&mut self, e: &mut Editor, touch: bool) {
        let size = InterfaceSize::default_for(touch);
        if size != self.size {
            self.size = size;
            self.layouts.forget_palettes();
            self.work = Workspace::for_app(self.work.kind, size, self.desktop);
            self.lay_out_again(e);
        }
    }

    /// The interface's sizes chosen.
    pub fn interface_size(&self) -> InterfaceSize {
        self.size
    }

    /// The session's clock (seconds): the selection's border marches on with it.
    pub fn set_clock(&mut self, now: f64) {
        if now.is_finite() && now >= 0.0 {
            self.ants = (now / build::ANTS_STEP) as u64;
            // the Information palette's work time shows whole minutes: redrawn when one passes
            let minute = |t: f64| ((t - self.work_from) / 60.0).floor() as i64;
            if self.work_time_shows() && minute(now) != minute(self.clock) {
                self.bump();
            }
            self.clock = now;
            self.spin_held(now);
            self.popup_held(now);
            self.fade_clock(now);
            self.collect_export_look();
            self.collect_lapse();
            self.foil_clock(now);
            self.refresh_tip();
            self.mind_log_offer();
        }
    }

    /// The held spin arrow's repeats due by `now`. The hold counts from the clock's first reading
    /// after the press, so a clock that stood while nothing moved makes no burst of steps.
    fn spin_held(&mut self, now: f64) {
        let Some(mut h) = self.spin_hold else { return };
        if self.press.is_none() {
            self.spin_hold = None;
            return;
        }
        let since = *h.since.get_or_insert(now);
        let due = spin_repeats(now - since);
        if due > h.done
            && let Some(Dialog::DisplayResolution(d)) = self.dialog.as_mut()
        {
            let step = if h.up { crate::prefs::DISPLAY_DPI_STEP } else { -crate::prefs::DISPLAY_DPI_STEP };
            // never more than the whole range in one reading (a clock that jumped)
            for _ in 0..(due - h.done).min(5500) {
                d.dpi = crate::prefs::display_dpi(d.dpi + step);
            }
            self.bump();
        }
        h.done = h.done.max(due);
        self.spin_hold = Some(h);
    }

    /// The tooltip shown or put away as the clock says (the interface redrawn when that changes).
    fn refresh_tip(&mut self) {
        let shown = self.tip.is_some_and(|t| t.shows_at(self.clock));
        // (fading in: drawn again as it strengthens)
        if shown != self.tip_shown || self.tip.is_some_and(|t| t.fading_at(self.clock)) {
            self.tip_shown = shown;
            self.bump();
        }
    }

    /// The pointer over `now` at (x, y) units: a button with a tip starts its wait (sooner while
    /// another's tip shows); on the same button the tip follows the pointer until it shows.
    fn follow_tip(&mut self, e: &Editor, now: Option<Hit>, x: f32, y: f32) {
        if let Some(t) = self.tip.as_mut()
            && Some(t.hit) == now
        {
            if !t.pressed && !t.shows_at(self.clock) {
                (t.x, t.y) = (x, y);
            }
            return;
        }
        let showing = self.tip.is_some_and(|t| t.shows_at(self.clock));
        let since = if showing { self.clock - (tips::DELAY - tips::RESHOW) } else { self.clock };
        self.tip =
            now.filter(|h| tips::text(self, e, *h).is_some()).map(|hit| tips::Tip { hit, x, y, since, pressed: false });
        self.refresh_tip();
    }

    /// The desktop layout under fingers: one held still on a button shows what the mouse shows resting
    /// there (ours; a hold on the canvas is the canvas's own).
    fn finger_holds(&self) -> bool {
        self.work.kind == LayoutKind::Desktop && !self.simple
    }

    /// A finger went down on button `hit`: held still there, the button's tip comes up over it as the
    /// mouse resting on it brings it.
    fn finger_tip_down(&mut self, e: &Editor, ev: &PointerEvent, hit: Hit, (x, y): (f32, f32)) {
        if ev.kind != PointerKind::Touch || !self.finger_holds() || hit.drags() || tips::text(self, e, hit).is_none() {
            return;
        }
        // (under it where the window's top leaves no room)
        let over = y - tips::OVER_FINGER;
        let y = if over < self.area.y { y + tips::UNDER_FINGER } else { over };
        self.tip = Some(tips::Tip { hit, x, y, since: self.now, pressed: false });
        self.refresh_tip();
    }

    /// The finger moved away or lifted: its tip goes. Whether the tip of `hit` was showing (the press
    /// asked what the button is, and doesn't press it).
    fn finger_tip_up(&mut self, hit: Option<Hit>) -> bool {
        if !self.finger_holds() {
            return false;
        }
        let told = self.tip_shown && self.tip.is_some_and(|t| Some(t.hit) == hit);
        self.tip = None;
        self.refresh_tip();
        told
    }

    /// The middle of where `hit` showed in the last frame, screen pixels (the headless snapshots
    /// point at buttons with it).
    pub fn hit_centre(&self, hit: Hit) -> Option<(f32, f32)> {
        let d = self.density;
        self.hits.iter().rev().find(|(_, h)| *h == hit).map(|(r, _)| ((r.x + r.w / 2.0) * d, (r.y + r.h / 2.0) * d))
    }

    /// Where `hit` took presses in the last frame, screen pixels (x, y, width, height): none when
    /// it didn't show or something over it takes the presses at its middle.
    pub fn hit_pixels(&self, hit: Hit) -> Option<[f32; 4]> {
        let d = self.density;
        let (r, _) = self.hits.iter().rev().find(|(_, h)| *h == hit)?;
        let top = draw::Out::hit_at(&self.hits, r.x + r.w / 2.0, r.y + r.h / 2.0).map(|h| h.1);
        (top == Some(hit)).then_some([r.x * d, r.y * d, r.w * d, r.h * d])
    }

    /// The pointer left the window: nothing is lit and no tip shows.
    pub fn hover_gone(&mut self, e: &mut Editor) {
        if e.pointer_pixel().is_some() && self.palette_shows(layout::Palette::Information) {
            self.bump();
        }
        e.hover_at(None);
        self.tip = None;
        self.refresh_tip();
        if self.hover.take().is_some() {
            self.bump();
        }
    }

    /// The selection's border at `now` (the session's clock); none when there is none to show.
    pub(crate) fn border(&mut self, e: &Editor, now: f64) -> Option<SelectionBorder> {
        if !(now.is_finite() && now >= 0.0) || !self.selection_border || e.selection().is_none() {
            return None;
        }
        self.ants = (now / build::ANTS_STEP) as u64;
        let mut out = draw::Out::default();
        build::selection_border(&mut out, self, e);
        let z = self.zoom() * self.dialog_k;
        if z != 1.0 {
            out.shapes.iter_mut().for_each(|s| s.scale(z));
        }
        let next = (self.ants + 1) as f64 * build::ANTS_STEP;
        Some(SelectionBorder { shapes: out.shapes, after: (next - now).clamp(0.01, build::ANTS_STEP) })
    }

    /// A number that changes whenever what shows over the canvas does (a shape, ruler or frame being
    /// drawn, a transform's box, the view moving under any of them or under the selection's border),
    /// and only then: a stroke under a selection leaves it as it is, and so does the border marching
    /// (see [`Ui::border`]). The apps read the frame again when it changes.
    pub fn overlay_key(&self, e: &Editor, t: &Touches) -> u64 {
        const SPREAD: u64 = 0x9E37_79B9_7F4A_7C15;
        #[cfg(test)]
        if self.over_by_revision {
            let live = e.job_overlay().is_some() || e.editing_text().is_some();
            return match (e.selection().is_some() && self.selection_border, live) {
                (true, _) => e.revision().wrapping_mul(SPREAD) ^ self.ants,
                (false, true) => e.revision().wrapping_mul(SPREAD),
                (false, false) => 0,
            };
        }
        let now = Over {
            shapes: build::over_canvas(self, e, t),
            border: e
                .selection()
                .filter(|_| self.selection_border)
                .map(|s| Border { outline: s.outline.clone(), view: e.to_screen() }),
            typing: e.editing_text().map(|_| e.revision()),
        };
        let nothing = now == Over::default();
        let mut over = self.over.borrow_mut();
        if over.0 != now {
            over.0 = now;
            over.1 = over.1.wrapping_add(1);
        }
        if nothing { 0 } else { over.1.wrapping_mul(SPREAD) }
    }

    /// Seconds until what shows over the canvas changes on its own (none: it won't).
    pub fn wake_after(&self, e: &Editor, now: f64) -> Option<f64> {
        if !now.is_finite() {
            return None;
        }
        // a tooltip showing or going
        let tip = self.tip.and_then(|t| t.changes_in(now)).map(|s| s.max(0.01));
        let held_menu = self.held_menu_in(now);
        // a spin arrow held: its next repeat
        let hold = self.spin_hold.map(|h| match h.since {
            Some(since) => (since + spin_repeat_at(h.done) - now).clamp(0.01, SPIN_HOLD_DELAY),
            None => 0.01,
        });
        // the work time's next minute
        let work = self.work_time_shows().then(|| (60.0 - (now - self.work_from).rem_euclid(60.0)).clamp(0.01, 60.0));
        // playback's next frame
        let play = e.play_wake(now);
        let fade = self.fade_wake();
        // a filter being worked out, the export preview's file being written
        let work_out = (e.adjust_working() || self.export_look.working()).then_some(working::EVERY);
        [
            work_out,
            self.lapse_wake(),
            self.foil_wake(now),
            tip,
            held_menu,
            hold,
            self.popup_wake(now),
            work,
            play,
            fade,
            self.log_offer_wake(now),
        ]
        .into_iter()
        .flatten()
        .reduce(f64::min)
    }

    /// Whether the Information palette shows, with its work time.
    fn work_time_shows(&self) -> bool {
        self.info_shows[3] && self.palette_shows(layout::Palette::Information)
    }

    /// How many documents are open beside the shown one's place.
    pub(crate) fn tabs_open(&self) -> usize {
        self.tabs.len()
    }

    /// Hands the editors of the open documents not shown to `f`.
    pub(crate) fn each_parked_editor(&mut self, mut f: impl FnMut(&mut Editor)) {
        for e in self.tabs.iter_mut().filter_map(|t| t.editor.as_deref_mut()) {
            f(e);
        }
    }

    /// The bytes the undo steps of all open documents hold.
    pub(crate) fn undo_bytes(&mut self, e: &mut Editor) -> u64 {
        self.tabs.iter_mut().filter_map(|t| t.editor.as_mut()).map(|e| e.undo_bytes()).sum::<u64>() + e.undo_bytes()
    }

    /// Lets the oldest undo steps go while those of all open documents hold more than `most` bytes: of
    /// the documents not shown first.
    pub(crate) fn hold_undo_to(&mut self, e: &mut Editor, most: u64) {
        let mut over = self.undo_bytes(e).saturating_sub(most);
        let parked = self.tabs.iter_mut().filter_map(|t| t.editor.as_deref_mut());
        for e in parked.chain([e]) {
            if over == 0 {
                break;
            }
            over = over.saturating_sub(e.let_go_of_undo(over));
        }
    }

    /// The canvas the open dialog's OK would make is too large for this device: told over the dialog.
    /// One smaller than the canvas already is goes through.
    fn canvas_too_large(&mut self, e: &Editor) -> bool {
        let now = e.document().size();
        let (size, made) = match &self.dialog {
            Some(Dialog::NewCanvas(n)) if n.properties => ((n.width, n.height), false),
            Some(Dialog::NewCanvas(n)) => {
                (n.animation.as_ref().map_or((n.width, n.height), |w| w.document().size()), true)
            }
            Some(Dialog::Resolution(r)) => (r.applied(), false),
            Some(Dialog::CanvasSize(c)) => ((c.width, c.height), false),
            _ => return false,
        };
        let pixels = |s: (u32, u32)| u64::from(s.0) * u64::from(s.1);
        if !made && pixels(size) <= pixels(now) {
            return false;
        }
        let Some(why) = crate::memory::too_large(self.device_memory, self.desktop, size.0, size.1) else {
            return false;
        };
        self.tell_over(why);
        true
    }

    /// The memory in use, percent of the system's: the whole system's and this app's, as the shell
    /// reads them (none: it can't tell). The Information palette shows them.
    pub fn set_memory(&mut self, memory: Option<(u8, u8)>) {
        let memory = memory.map(|(s, a)| (s.min(100), a.min(100)));
        if self.memory != memory {
            self.memory = memory;
            self.bump();
        }
    }

    /// The shown document's work time counts from `seconds` ago.
    pub fn set_work_time(&mut self, seconds: f64) {
        if seconds.is_finite() {
            self.work_from = self.clock - seconds.max(0.0);
            self.bump();
        }
    }

    /// How long the shown document has been open, seconds.
    pub(crate) fn work_seconds(&self) -> f64 {
        (self.clock - self.work_from).max(0.0)
    }

    fn bump(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Changes whenever the interface's own state changes (the document's changes are the
    /// editor's revision).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn theme(&self) -> ThemeKind {
        self.theme
    }

    pub fn workspace(&self) -> &Workspace {
        &self.work
    }

    /// The window: `width` × `height` pixels, `density` pixels a unit, the system's bars over
    /// `insets` (left, top, right, bottom pixels).
    pub fn set_window(&mut self, e: &mut Editor, width: f32, height: f32, density: f32, insets: [f32; 4]) {
        let app = if density.is_finite() && density > 0.0 { density } else { 1.0 };
        let ok = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
        let insets = insets.map(ok);
        let window = (ok(width), ok(height));
        if (app, window, insets) == (self.app_density, self.window, self.insets) {
            return;
        }
        // measured on the tablet: turned (or resized), the canvas keeps its zoom and the point in
        // the middle of the canvas window stays there; the first size fits it
        let turned = !self.desktop && self.window != NO_WINDOW && window != self.window;
        self.app_density = app;
        self.window = window;
        self.insets = insets;
        if turned {
            // an open menu hung from where its title or button was (ours: closed)
            self.menu = None;
            self.density = self.unit_px();
            self.area = self.interface_area();
            e.set_fit_margin(self.fit_margin());
            e.set_viewport_keeping_view(self.viewport());
            self.bump();
        } else {
            self.lay_out_again(e);
        }
    }

    /// The window's pixels to a unit of the frames' shapes.
    #[cfg(feature = "paint")]
    pub(crate) fn app_density(&self) -> f32 {
        self.app_density
    }

    /// The system's keyboard covers `height` pixels of the window's foot (0: it is away).
    pub fn set_keyboard(&mut self, e: &Editor, height: f32) {
        let height = if height.is_finite() { height.max(0.0) } else { 0.0 };
        if height == self.keyboard {
            return;
        }
        self.keyboard = height;
        if e.editing_text().is_some() {
            self.bump();
        }
    }

    /// Where the launcher of a text typed in `field` goes: `gap` under it. While the system's
    /// keyboard is up it stays in the part of `canvas` that shows: under the text if there is
    /// room, else as far over it, else at the shown part's foot.
    fn text_launcher_rect(&self, field: R, canvas: R, [w, h, gap]: [f32; 3]) -> R {
        let under = R::new(field.x + field.w / 2.0 - w / 2.0, field.bottom() + gap, w, h);
        if self.keyboard <= 0.0 {
            return under;
        }
        let foot = canvas.bottom().min((self.window.1 - self.keyboard) / self.density.max(1e-3));
        let fits = |y: f32| y >= canvas.y && y + h <= foot;
        let over = field.y - gap - h;
        let y = if fits(under.y) {
            under.y
        } else if fits(over) {
            over
        } else {
            (foot - h).max(canvas.y)
        };
        R { x: under.x.min(canvas.right() - w).max(canvas.x), y, ..under }
    }

    /// The room a canvas fitted to the window leaves at each side, in units: Simple Mode's; the
    /// desktop's canvas window's measured one; the tablet app's canvas window's 10 screen pixels
    /// (measured: 4 units at 2.5 px a unit).
    fn fit_margin(&self) -> f32 {
        if self.simple {
            simple::FIT_MARGIN
        } else if self.work.kind == LayoutKind::Mobile {
            mobile::FIT_MARGIN_PX / self.density.max(0.01)
        } else if self.desktop {
            layout::FIT_MARGIN
        } else {
            layout::FIT_MARGIN_PX / self.density.max(0.01)
        }
    }

    /// The edge keyboard is there: the tablet app's, in Studio Mode (measured: Simple Mode has no
    /// edge keyboard).
    pub(crate) fn edge_shown(&self) -> bool {
        !self.desktop && !self.simple
    }

    /// The window's area under the system's bars (units).
    fn whole_area(&self) -> R {
        self.whole_area_at(self.density)
    }

    /// [`Ui::whole_area`] at `d` pixels a unit.
    fn whole_area_at(&self, d: f32) -> R {
        let (w, h) = self.window;
        let i = self.insets;
        R::new(i[0] / d, i[1] / d, ((w - i[0] - i[2]) / d).max(1.0), ((h - i[1] - i[3]) / d).max(1.0))
    }

    /// Simple Mode's title bar where the window draws its own (the desktop's, ours): over the canvas,
    /// its controls and cards under it.
    pub(crate) fn simple_title(&self) -> Option<R> {
        (self.simple && self.own_title_bar).then(|| self.whole_area().split_top(layout::TITLE_BAR).0)
    }

    /// The area the interface is laid out in: the whole area, less the edge keyboard's key column
    /// while it shows (measured on the tablet: the interface is laid out again beside it; on the phone
    /// the column lies over it, nothing moving) and Simple Mode's title bar.
    fn interface_area(&self) -> R {
        let a = self.whole_area();
        if let Some(title) = self.simple_title() {
            return a.split_top(title.h).1;
        }
        let cell = self.edge.cell * self.edge_scale();
        if self.edge_shown() && self.edge.open && !self.mobile_shown() {
            R::new(a.x, a.y, (a.w - cell).max(1.0), a.h)
        } else {
            a
        }
    }

    /// The edge keyboard's area: the whole area under the system's bars.
    pub(crate) fn edge_area(&self) -> R {
        self.whole_area()
    }

    /// The edge keyboard's size against the interface's units: it is laid out in the system's dp
    /// (measured: its button 50 dp across on the phone too), the phone layout's units being larger.
    pub(crate) fn edge_scale(&self) -> f32 {
        if self.mobile_shown() { 1.0 / (mobile::UNIT_DP * self.dialog_k) } else { 1.0 }
    }

    /// The edge keyboard told the screen it is on (its squares on whole pixels, the phone's own places).
    pub(crate) fn edge_laid(&mut self) {
        let (px, phone) = (self.density * self.edge_scale(), self.mobile_shown());
        self.edge.on(px, phone);
    }

    /// The pixels of one of the interface's units with no dialog fitted.
    pub(crate) fn app_unit(&self) -> f32 {
        self.app_density * self.zoom()
    }

    /// Pixels a unit: the app's times Interface Scaling (and the phone layout's larger unit), times the
    /// phone dialog's fitting ([`Ui::dialog_k`]).
    fn unit_px(&self) -> f32 {
        self.app_unit() * self.dialog_k
    }

    /// How much smaller the phone layout draws the dialog shown, so that the tablet's dialog fits the
    /// screen (ours, until a dialog has its full-page form): 1 without one, or where it fits.
    fn dialog_scale(&self) -> f32 {
        if !self.on_phone() {
            return 1.0;
        }
        let Some(d) = &self.dialog else { return 1.0 };
        // (over the phone's Simple Mode, laid out in dp, a dialog is as large as in Studio Mode)
        let most = if self.simple { mobile::UNIT_DP } else { 1.0 };
        if mobile::page::built(d) {
            return most;
        }
        let (w, h) = d.size_on(true);
        let base = self.app_density * self.zoom();
        let a = self.whole_area_at(base);
        let k = (a.w / w.max(1.0)).min(a.h / h.max(1.0));
        if k.is_finite() { k.clamp(0.25, most) } else { 1.0 }
    }

    /// The phone dialog's fitting worked out again for the dialog shown now (a frame and every input
    /// do it first): the unit and the area follow; the canvas keeps its place (see [`Ui::viewport`]).
    pub(crate) fn refresh_dialog_scale(&mut self) {
        if self.on_phone() && matches!(self.dialog, Some(Dialog::Foil(_))) {
            self.foil_fit(self.whole_area_at(self.app_density * self.zoom()));
        }
        let k = self.dialog_scale();
        if (k - self.dialog_k).abs() > 1e-6 {
            self.dialog_k = k;
            self.density = self.unit_px();
            self.area = self.interface_area();
            self.bump();
        }
        if self.on_phone() {
            let (area, lift) = (self.area, self.dialog_lift());
            if let Some(Dialog::Adjust(a)) = self.dialog.as_mut() {
                a.keep_in(area, lift);
            }
        }
    }

    /// Tells the editor where the canvas window is, so the view fits and centres in it. In the
    /// tablet app a canvas window that only moves its left or right edge (a palette's column
    /// opening or closing) keeps the zoom and the canvas point in its middle, as turning the
    /// tablet and the edge keyboard's column do (measured: opening the layer palette in landscape
    /// the canvas stayed as large and moved to the narrower window's middle).
    pub(crate) fn sync_viewport(&self, e: &mut Editor) {
        let vp = self.viewport();
        e.set_fit_margin(self.fit_margin());
        if self.work.app && sides_moved(&e.viewport(), &vp) {
            e.set_viewport_keeping_view(vp);
        } else {
            e.set_viewport(vp);
        }
    }

    /// The canvas window's place on the screen as the editor takes it (as laid out without a phone
    /// dialog's fitting, which leaves the canvas where it is).
    fn viewport(&self) -> Viewport {
        let d = self.density / self.dialog_k.max(0.01);
        let (w, h) = self.window;
        let c = if self.dialog_k == 1.0 {
            self.canvas_rect()
        } else if self.simple {
            self.whole_area_at(d)
        } else {
            mobile::frame(self.whole_area_at(d), self.mobile.work_only, 1.0 / d, w > h, self.mobile.popup).canvas
        };
        let bar = if self.ruler_bar && !self.simple { build::RULER_BAR_SIDE.min(c.w.min(c.h) / 2.0) } else { 0.0 };
        Viewport {
            width: w.max(1.0),
            height: h.max(1.0),
            density: d,
            insets: [(c.x + bar) * d, (c.y + bar) * d, (w - c.right() * d).max(0.0), (h - c.bottom() * d).max(0.0)],
        }
    }

    /// Switches between Simple Mode and Studio Mode: the document, its history and the tools stay
    /// as they are, only the interface around the canvas changes. Simple Mode turns the dark
    /// interface on but on a phone (a light one chosen there holds for both).
    pub fn set_simple(&mut self, e: &mut Editor, on: bool) {
        self.menu = None;
        self.popup = None;
        self.card = simple::Card::None;
        if on && !self.simple {
            // (measured: the phone's keeps the interface's colour, light as it starts)
            if !self.on_phone() {
                self.theme = ThemeKind::Dark;
            }
            // the tool in hand, whose button on the bar is lit (the brush button for any brush)
            let held = e.tools().tool().map(|tool| tool.name.as_str());
            let slot =
                palettes::SLOTS.iter().position(|s| s.mode == ToolMode::Draw && s.tool.is_some() && s.tool == held);
            if let Some(slot) = slot
                && palettes::slot_mode(self.slot) == ToolMode::Draw
            {
                self.slot = slot as u8;
            }
            if simple::is_brush(self.slot) {
                self.simple_brush = self.slot;
            }
        }
        self.simple = on;
        // the phone layout's units are larger than Simple Mode's
        self.density = self.unit_px();
        // the edge keyboard's column goes with Studio Mode and comes back with it
        self.area = self.interface_area();
        e.set_fit_margin(self.fit_margin());
        let vp = self.viewport();
        e.set_viewport_keeping_view(vp);
        self.bump();
    }

    /// Simple Mode's tool bar button `i` pressed: its tool taken, or (pressed again) the brush or
    /// eraser list opened or closed.
    fn simple_tool(&mut self, e: &mut Editor, t: &mut Touches, i: u8) {
        let Some((_, slot)) = simple::TOOLS.get(usize::from(i)) else { return };
        let Some(slot) = *slot else {
            // the filters' list: the Filter menu's
            let r = simple::tool_rect(self.area, usize::from(i));
            self.card = simple::Card::None;
            self.toggle_menu(simple::FILTER_MENU, R::new(r.right(), r.y, 1.0, 1.0));
            return;
        };
        if simple::tool_of_slot(self.slot) == Some(i) && i < 2 {
            self.simple_card(e, simple::Card::Brushes);
            return;
        }
        self.simple_take(e, t, if i == 0 { self.simple_brush } else { slot });
        // the selection button is the lasso (measured): the shape Studio Mode left chosen has nothing
        // here to change it by
        if slot == simple::SELECTION
            && let Some(k) = e.tools().group().and_then(|g| g.sub_tools.iter().position(palettes::is_lasso))
        {
            e.tools_mut().select_sub_tool(k);
        }
    }

    /// Simple Mode's card `card` opened, or put away when it shows; the brush list at the sub tool in hand.
    fn simple_card(&mut self, e: &Editor, card: simple::Card) {
        self.menu = None;
        self.card = if self.card == card { simple::Card::None } else { card };
        if self.card == simple::Card::Brushes {
            self.scroll.insert(ScrollId::SimpleBrushes, simple::scroll_to_chosen(self, e));
        }
    }

    /// The bar's button `i` of the phone's Simple Mode.
    fn simple_foot(&mut self, e: &mut Editor, t: &mut Touches, i: u8) {
        match i {
            // from a brush to the eraser, from anything else to the brush last in hand
            0 => {
                let slot = if simple::is_brush(self.slot) { simple::ERASER } else { self.simple_brush };
                self.simple_take(e, t, slot);
            }
            1 => self.simple_card(e, simple::Card::Tools),
            2 => self.simple_card(e, simple::Card::Brushes),
            3 => self.simple_card(e, simple::Card::Colour),
            _ => {
                // over a card, which hides the strip, the layers come up whatever they were
                let over = matches!(self.card, simple::Card::Tools | simple::Card::Brushes | simple::Card::Colour);
                self.simple_layers = over || !self.simple_layers;
                self.menu = None;
                self.card = simple::Card::None;
            }
        }
    }

    /// Simple Mode takes the tool palette's slot `slot`, any card put away.
    fn simple_take(&mut self, e: &mut Editor, t: &mut Touches, slot: u8) {
        self.menu = None;
        self.card = simple::Card::None;
        // the object tool is Simple Mode's move and transform (measured): what is drawn on a raster
        // layer comes up in the transform box at once (GUESS), pressed again while it is up it is done
        let object = palettes::slot_mode(slot) == ToolMode::Operation(0);
        let under_way = e.transforming();
        self.select_slot(e, t, slot);
        // (several layers, or a folder's, all in the one box; a text, a balloon or a placed picture alone
        // has the object tool's own handles)
        let raster = |l: &craftstudiopaint_engine::document::Layer| {
            l.kind == craftstudiopaint_engine::document::LayerKind::Raster && !l.keyed
        };
        let boxed = e.acts_on_several() || e.document().layer(e.layer()).is_some_and(raster);
        if object && !under_way && boxed && e.can_act(Act::Transform) {
            e.transform_begin((false, false));
        }
    }

    /// Simple Mode's layer settings card opened for the chosen layer, scrolled to its top.
    fn open_layer_card(&mut self) {
        self.card = simple::Card::Layer;
        self.scroll.remove(&ScrollId::SimpleLayer);
    }

    /// The question before Studio Mode answered (or closed): its "do not show again" kept.
    fn keep_never_ask(&mut self) {
        if self.card == simple::Card::SwitchAsk && self.simple_never_ask {
            self.simple_switch_asks = false;
        }
    }

    /// Simple Mode keeps one canvas: the sheet goes and the shown document is asked about (when it
    /// changed since it was saved) before `then` brings another in its place.
    fn simple_replace(&mut self, e: &mut Editor, then: Pending) {
        self.card = simple::Card::None;
        self.close_then(e, then);
    }

    /// The New dialog with the values it was last OK'd with, the window's pixels for its Preset
    /// list's screen size and square.
    fn new_dialog(&self) -> Dialog {
        let mut d = Dialog::new_canvas(&self.name, self.last_new.as_ref());
        if let Dialog::NewCanvas(n) = &mut d {
            n.screen = [self.window.0, self.window.1].map(|v| v.round().max(1.0) as u32);
            // the phone's own stock presets, the first at first: a canvas of the screen's size (measured)
            n.phone = self.on_phone();
            // the phone's whole screen, under the system's bars too (measured: 1080 x 2340), as it is held
            if n.phone
                && let Some(d) = self.layouts.device.as_ref().filter(|d| d.width > 0 && d.height > 0)
            {
                let (short, long) = (d.width.min(d.height), d.width.max(d.height));
                n.screen = if self.window.0 > self.window.1 { [long, short] } else { [short, long] };
            }
            if n.phone && self.last_new.is_none() {
                n.set_preset(0);
            }
            // the presets added as kept; the one last chosen while it is still there
            let chosen = n.user.chosen.filter(|j| *j < self.new_presets.list.len());
            n.user = new_presets::UserPresets { kept: self.new_presets.clone(), chosen, add: None, ask: None };
        }
        d
    }

    /// The start sheet's tile `i` (the shown canvas saved or let go): a canvas from a picture, the
    /// new canvas dialog, or a new canvas of the tile's size.
    fn simple_tile(&mut self, e: &mut Editor, i: u8) {
        let last = self.last_new.as_ref().map(|n| (n.width, n.height));
        let tiles = simple::start_tiles(self.simple_start_tab, self.window, last);
        let Some(tile) = tiles.into_iter().nth(usize::from(i)) else { return };
        self.card = simple::Card::None;
        match tile {
            simple::StartTile::FromImage => self.requests.push(UiRequest::Open),
            simple::StartTile::Custom => {
                let mut d = self.new_dialog();
                if let Dialog::NewCanvas(n) = &mut d {
                    n.name = self.fresh_name();
                    // (Simple Mode has no timeline to play it by)
                    n.illustrated.on = false;
                    if n.timelapse == LapseMode::Off.index() {
                        n.timelapse = LapseMode::Size.index();
                    }
                }
                self.dialog = Some(d);
            }
            simple::StartTile::Size { width, height, .. } => {
                let dpi = self.last_new.as_ref().map_or(dialog::DEFAULT_CANVAS.2, |n| n.dpi);
                let doc = craftstudiopaint_engine::document::Document::new(width, height, dpi);
                let name = self.fresh_name();
                self.last_new = Some(NewCanvas::sized(name.clone(), width, height, dpi));
                self.add_doc(e, doc, &name, false, None, FileKind::Project);
                // (Simple Mode records by itself: the official help; GUESS: as the smaller files)
                e.lapse_mut().set_mode(LapseMode::Size);
            }
        }
    }

    /// Whether the app has said how large its window is.
    fn has_window(&self) -> bool {
        self.window != NO_WINDOW
    }

    /// The window laid out again with other palettes, the canvas keeping its zoom and its middle.
    fn relay_keeping_view(&mut self, e: &mut Editor) {
        let d = self.unit_px();
        self.density = d;
        self.area = self.interface_area();
        let vp = self.viewport();
        e.set_viewport_keeping_view(vp);
        // (after: a fitted canvas would be fitted again for a margin the scaling changed)
        e.set_fit_margin(self.fit_margin());
        self.bump();
    }

    /// A press set to Show Menu that the canvas took and let go (`t`'s): the canvas's menu opens
    /// with its top left corner where the press was made.
    pub fn canvas_menu_from(&mut self, t: &mut Touches) {
        if let Some(at) = t.take_menu() {
            let (x, y) = (at.x / self.density, at.y / self.density);
            if x.is_finite() && y.is_finite() {
                self.popup = None;
                self.canvas_at = Some(at);
                if self.mobile_shown() {
                    // the phone layout's: a sheet (GUESS, as its palettes' menus)
                    self.open_sheet(CANVAS_MENU);
                    return;
                }
                self.menu = Some(OpenMenu::new(CANVAS_MENU, R::new(x, y, 0.0, 0.0)));
                self.bump();
            }
        }
    }

    /// Opens menu `menu` of the menu bar (as a press on its title does).
    pub fn open_menu(&mut self, menu: u8) {
        if self.mobile_shown() && mobile::menu::as_sheet(menu) {
            self.open_sheet(menu);
            return;
        }
        let bar = self.layout_frame().menu_bar;
        let anchor = if menu == LOGO_MENU && !self.desktop {
            Some(build::logo_box(bar))
        } else {
            build::title_boxes(bar, self.desktop).get(menu as usize).copied()
        };
        if let Some(anchor) = anchor {
            self.menu = Some(OpenMenu::new(menu, anchor));
        }
        self.bump();
    }

    /// Takes up the tool palette's slot `i` (as a press on it does; the apps' snapshots).
    pub fn take_slot(&mut self, e: &mut Editor, t: &mut Touches, i: u8) {
        self.select_slot(e, t, i);
    }

    /// Opens the text list under its row (as a press on it does; the snapshots).
    pub fn open_text_list(&mut self, e: &mut Editor, t: &mut Touches) {
        self.frame(e, t);
        self.activate(e, t, Hit::Choice(ChoiceId::Prop(craftstudiopaint_engine::optools::item::TEXT_LIST)));
    }

    /// Takes the comic tool's group `i` (as a press on its button does; the snapshots).
    pub fn take_comic_group(&mut self, e: &mut Editor, t: &mut Touches, i: u8) {
        self.activate(e, t, Hit::Group(u16::from(i)));
    }

    /// Takes the slot's sub tool `i` (as a press on its row does; the snapshots).
    pub fn take_sub_tool(&mut self, e: &mut Editor, t: &mut Touches, i: u8) {
        self.activate(e, t, Hit::SubTool(u16::from(i)));
    }

    /// Shows layer `id`'s row dragged to `y` (as a drag along the list does; the snapshots).
    pub fn show_layer_drag(&mut self, id: u64, y: f32) {
        self.layer_drag = Some((id, y));
    }

    /// Opens dropdown `id`'s list, as a press on it does (the apps' snapshots).
    pub fn open_choice(&mut self, e: &mut Editor, t: &mut Touches, id: ChoiceId) {
        self.relayout(e, t);
        self.activate(e, t, Hit::Choice(id));
    }

    /// Line `i` of the open list chosen (as a press on it).
    pub fn pick_popup(&mut self, e: &mut Editor, t: &mut Touches, i: u16) {
        self.relayout(e, t);
        self.activate(e, t, Hit::PopupItem(i));
    }

    /// Takes up tool palette button `slot`, as a press on it does (the apps' snapshots).
    pub fn press_tool(&mut self, e: &mut Editor, t: &mut Touches, slot: u8) {
        self.relayout(e, t);
        self.activate(e, t, Hit::Tool(slot));
    }

    /// The Window menu's palette line (measured): a palette that shows is hidden, any other shown in
    /// front (a hidden one back in its booth).
    pub fn toggle_palette(&mut self, e: &mut Editor, palette: Palette) {
        if self.palette_shows(palette) {
            self.hide_palette(e, palette);
        } else {
            self.show_palette(e, palette);
        }
    }

    /// Hides `palette` (its tab leaves its booth; see [`layout::Workspace::hide`]).
    /// A material palette's button on the right strip goes with it (GUESS: as a hidden palette's icon
    /// goes); the strip's own button only shuts its palette (`Action::ShowMaterial`).
    pub fn hide_palette(&mut self, e: &mut Editor, palette: Palette) {
        if self.mobile_shown() {
            if self.palette_shows(palette) {
                self.palette_away();
            }
            return;
        }
        if let Palette::Material(k) = palette {
            self.work.keep_strip_material(k, false);
        }
        if self.work.hide(palette) {
            self.sync_viewport(e);
            self.bump();
        }
    }

    /// Brings `palette` to the front of its booth, opening its column; on the phone, which has no docks,
    /// it pops up.
    pub fn show_palette(&mut self, e: &mut Editor, palette: Palette) {
        if self.mobile_shown() {
            return self.pop_palette(e, palette);
        }
        self.work.bring(palette);
        self.sync_viewport(e);
        self.bump();
    }

    /// The column of the docks holding `palette` made `width` wide, as its splitter dragged there would
    /// (the snapshot's scenes of widened columns).
    pub fn widen(&mut self, e: &mut Editor, palette: Palette, width: f32) {
        let mut columns = self.work.left.iter_mut().chain(self.work.right.iter_mut());
        if let Some(c) = columns.find(|c| c.booths.iter().any(|b| b.tabs.contains(&palette))) {
            c.width = width.clamp(layout::MIN_COLUMN, 800.0);
        }
        self.sync_viewport(e);
        self.bump();
    }

    /// Whether `palette` shows now: in the docks or a window, or popped up on the phone.
    pub(crate) fn palette_shows(&self, palette: Palette) -> bool {
        if self.mobile_shown() { self.popped_up() == Some(palette) } else { self.work.shows(palette) }
    }

    /// The canvas window's rectangle, units.
    pub fn canvas_rect(&self) -> R {
        // Simple Mode's canvas fills the window under its floating controls (measured)
        if self.simple {
            return self.area;
        }
        if self.mobile_shown() {
            return mobile::frame_of(self).canvas;
        }
        self.layout_frame().canvas
    }

    /// Expand's or Shrink's values as its dialog opens (read): those its last OK left, a width kept
    /// in another unit shown in the preferences' unit for the canvas's resolution; else the first
    /// ones (1 px or 0.5 mm, square corners, Shrink at edge of canvas on).
    fn selection_dialog(&self, e: &Editor, shrink: bool) -> dialog::SelectionChange {
        let unit = e.prefs().length_unit;
        let kept = if shrink { self.shrink } else { self.expand };
        match kept {
            Some(c) => {
                let width = dialog::kept_selection_width(c.width, c.unit, unit, false, e.document().dpi as f32);
                dialog::SelectionChange { width, unit, popup: None, ..c }
            }
            None => dialog::SelectionChange {
                shrink,
                width: dialog::first_selection_width(unit),
                unit,
                round: false,
                at_edge: true,
                popup: None,
            },
        }
    }

    /// How far dialogs stand above the middle of the area: the desktop's half its window's title bar,
    /// the tablet app's none (measured: centred in the app's area).
    pub(crate) fn dialog_lift(&self) -> f32 {
        if self.desktop { dialog::DIALOG_LIFT } else { 0.0 }
    }

    /// The window's parts as they stand (the tab bar while several documents are open).
    pub(crate) fn layout_frame(&self) -> layout::Frame {
        let mut f = self.raw_frame();
        // a work's page shows with its page manager's strip beside it
        self.carve_strip(&mut f);
        f
    }

    /// The window's parts as the workspace lays them, before the page manager's strip.
    pub(crate) fn raw_frame(&self) -> layout::Frame {
        let title = self.own_title_bar && self.work.bars_hidden == 0;
        layout::frame(&self.work, self.area, self.tabs.len() > 1 || self.work.always_tabs, title)
    }

    /// The window's title (measured): the document's name (a star when unsaved), its size, resolution,
    /// zoom and colour (RGB in the standard profile), and the app's name.
    pub(crate) fn window_title(&self, e: &Editor) -> String {
        // a work's page manager: the work's name alone (measured)
        if matches!(self.story.shown, story::TabKind::Manager { .. }) {
            return format!("{} - {}", self.name, crate::APP_NAME);
        }
        let d = e.document();
        let star = if self.unsaved(e) { "*" } else { "" };
        // a work's page: its sizes in millimetres (measured)
        if let Some(t) = self.page_title(e, star) {
            return t;
        }
        format!(
            "{}{star} ({} x {}px {}dpi {:.1}% : RGB:sRGB IEC61966-2.1)  - {}",
            self.name,
            d.width,
            d.height,
            d.dpi,
            e.zoom() * 100.0,
            crate::APP_NAME
        )
    }

    /// Whether the window draws its own title bar and frame (the app says), and whether it is
    /// maximised (its edges then don't resize it).
    pub fn set_own_title_bar(&mut self, e: &mut Editor, own: bool) {
        self.own_title_bar = own;
        self.area = self.interface_area();
        e.set_viewport_keeping_view(self.viewport());
    }

    pub fn set_window_maximised(&mut self, maximised: bool) {
        self.window_maximised = maximised;
    }

    // ---- several documents ----

    /// How many documents are open.
    pub fn doc_count(&self) -> usize {
        self.tabs.len().max(1)
    }

    /// The open documents' names in the tab bar's order, and which is shown.
    pub fn doc_names(&self) -> (Vec<String>, usize) {
        if self.tabs.len() < 2 {
            return (vec![self.name.clone()], 0);
        }
        let names = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| if i == self.active_tab { self.name.clone() } else { t.name.clone() })
            .collect();
        (names, self.active_tab)
    }

    /// Whether open document `i` changed since it was saved (`e`: the shown one's editor).
    pub fn doc_unsaved(&self, e: &Editor, i: usize) -> bool {
        if i == self.active_tab || self.tabs.len() < 2 {
            return self.unsaved(e);
        }
        let Some(t) = self.tabs.get(i) else { return false };
        t.editor.as_ref().is_some_and(|ed| t.saved.unwrap_or(0) != ed.edits()) || self.work_unsaved(&t.kind)
    }

    /// A new document's name: today's, numbered past the names open (measured: "Illustration
    /// <date>", then "... 2", "... 3").
    pub fn fresh_name(&self) -> String {
        let base = format!("Illustration {}", dialog::today());
        let (names, _) = self.doc_names();
        if !names.contains(&base) {
            return base;
        }
        (2..).map(|k| format!("{base} {k}")).find(|n| !names.contains(n)).unwrap_or(base)
    }

    /// How many open documents changed since they were saved.
    pub fn unsaved_count(&self, e: &Editor) -> usize {
        (0..self.doc_count()).filter(|&i| self.doc_unsaved(e, i)).count()
    }

    /// The shown document as a tab (its editor kept elsewhere).
    fn shown_tab(&self) -> DocTab {
        DocTab {
            name: self.name.clone(),
            saved: self.saved,
            on_disk: self.on_disk,
            location: self.location.clone(),
            format: self.format,
            lost: self.lost.clone(),
            doc_id: self.doc_id,
            seen: self.seen.clone(),
            editor: None,
            work_from: self.work_from,
            kind: self.story.shown.clone(),
        }
    }

    /// Shows open document `i` (the one shown until now put aside as it stands).
    pub fn switch_doc(&mut self, e: &mut Editor, i: usize) -> bool {
        if i == self.active_tab || i >= self.tabs.len() {
            return false;
        }
        let Some(mut other) = self.tabs.get_mut(i).and_then(|t| t.editor.take()) else { return false };
        self.end_work(e);
        self.field = None;
        self.let_go = None;
        std::mem::swap(e, &mut *other);
        e.take_shared_from(&mut other);
        let parked = DocTab { editor: Some(other), ..self.shown_tab() };
        if let Some(slot) = self.tabs.get_mut(self.active_tab) {
            *slot = parked;
        }
        if let Some(t) = self.tabs.get(i) {
            self.name = t.name.clone();
            self.saved = t.saved;
            self.on_disk = t.on_disk;
            self.location = t.location.clone();
            self.format = t.format;
            self.lost = t.lost.clone();
            self.doc_id = t.doc_id;
            self.seen = t.seen.clone();
            self.work_from = t.work_from;
            self.story.shown = t.kind.clone();
        }
        self.active_tab = i;
        self.after_doc_change(e, false);
        true
    }

    /// Opens `doc` beside the open documents and shows it (measured: a new tab at the end). Simple
    /// Mode keeps one canvas: there it takes the shown one's place when that one was saved or let
    /// go (else both stay open, nothing lost); true then.
    pub fn add_doc(
        &mut self,
        e: &mut Editor,
        doc: craftstudiopaint_engine::document::Document,
        name: &str,
        on_disk: bool,
        location: Option<String>,
        format: FileKind,
    ) -> bool {
        self.end_work(e);
        self.field = None;
        let replace = self.simple && (!self.unsaved(e) || self.let_go == Some(e.edits()));
        self.let_go = None;
        if self.tabs.is_empty() {
            self.tabs.push(self.shown_tab());
            self.active_tab = 0;
        }
        let old = self.active_tab;
        let mut fresh = Box::new(Editor::new(doc));
        std::mem::swap(e, &mut *fresh);
        e.take_shared_from(&mut fresh);
        // the grid saved as the default (ours: what a later canvas starts with isn't measured)
        if let Some(d) = &self.grid_default {
            e.set_grid(d.grid(e.grid()));
        }
        let parked = DocTab { editor: Some(fresh), ..self.shown_tab() };
        if let Some(slot) = self.tabs.get_mut(self.active_tab) {
            *slot = parked;
        }
        self.last_doc_id += 1;
        self.tabs.push(DocTab {
            name: name.to_owned(),
            saved: None,
            on_disk,
            location: location.clone(),
            format,
            lost: Vec::new(),
            doc_id: self.last_doc_id,
            seen: None,
            editor: None,
            work_from: self.clock,
            kind: story::TabKind::Document,
        });
        self.story.shown = story::TabKind::Document;
        self.active_tab = self.tabs.len() - 1;
        self.work_from = self.clock;
        self.name = name.to_owned();
        self.saved = Some(e.edits());
        self.on_disk = on_disk;
        self.location = location;
        self.format = format;
        self.lost = Vec::new();
        self.doc_id = self.last_doc_id;
        self.seen = None;
        self.after_doc_change(e, true);
        if replace {
            self.replace_doc(e, old);
        }
        replace
    }

    /// Closes the document shown: the next one takes its place, else the one before (measured).
    /// The last one open stays.
    pub fn close_doc(&mut self, e: &mut Editor) -> bool {
        if self.tabs.len() < 2 {
            return false;
        }
        let gone = self.active_tab;
        let next = if gone + 1 < self.tabs.len() { gone + 1 } else { gone.saturating_sub(1) };
        if !self.switch_doc(e, next) {
            return false;
        }
        self.tabs.remove(gone);
        if self.active_tab > gone {
            self.active_tab -= 1;
        }
        if self.tabs.len() < 2 {
            self.tabs.clear();
            self.active_tab = 0;
        }
        self.after_doc_change(e, false);
        true
    }

    fn after_doc_change(&mut self, e: &mut Editor, fit: bool) {
        self.menu = None;
        self.popup = None;
        self.images.clear();
        self.sync_viewport(e);
        if fit && self.mobile_shown() {
            // the phone's new canvas fills the canvas window's width (measured)
            e.fit_width(mobile::FIT_WIDTH_PX);
        } else if fit {
            e.fit();
        }
        e.mark_changed();
        self.bump();
    }

    /// Before the document shown is closed or put aside: a dialog showing its change on the canvas
    /// called off (its preview isn't the picture), a text being typed and a transform kept, so that
    /// they count as changes to save.
    fn end_work(&mut self, e: &mut Editor) {
        // (a dialog over it closes first)
        for _ in 0..8 {
            if !e.previewing() || self.dialog.is_none() {
                break;
            }
            self.close_dialog(e);
        }
        if self.field.as_ref().is_some_and(|f| f.0 == FieldId::CanvasText) {
            self.field_done(e, true);
        }
        e.settle();
    }

    /// Quitting: at once when every document is saved; with one open, its save prompt; with
    /// several and some not saved, the question (measured).
    fn quit(&mut self, e: &mut Editor) {
        // the tablet app has no Quit, but a keyboard's Ctrl+Q still asks for one: the app stays, and so
        // must what it keeps for recovery
        if !self.desktop {
            return;
        }
        if self.quit_waits_for_files() {
            return;
        }
        self.end_work(e);
        let count = self.unsaved_count(e);
        if count == 0 {
            self.requests.push(UiRequest::Quit);
        } else if self.tabs.len() < 2 {
            self.close_then(e, Pending::Quit);
        } else {
            self.dialog = Some(Dialog::QuitAsk { count });
        }
        self.bump();
    }

    /// The app's window is asked to close: as Quit.
    pub fn request_quit(&mut self, e: &mut Editor) {
        self.quit(e);
    }

    /// Confirm changes: each document not saved in turn, shown and asked about.
    fn confirm_quit(&mut self, e: &mut Editor) {
        if !self.unsaved(e)
            && let Some(i) = (0..self.doc_count()).find(|&i| self.doc_unsaved(e, i))
        {
            self.switch_doc(e, i);
        }
        if self.unsaved(e) {
            let then = if self.tabs.len() < 2 { Pending::Quit } else { Pending::QuitNext };
            self.dialog = Some(Dialog::save_prompt(&self.name, then));
        } else {
            self.requests.push(UiRequest::Quit);
        }
        self.bump();
    }

    /// The frame as it stands.
    pub fn frame(&mut self, e: &Editor, t: &Touches) -> UiFrame {
        self.refresh_dialog_scale();
        self.auto_watch(e);
        self.animated = e.document().animated();
        self.lapse_state = (e.lapse().recording(), e.lapse().frames() > 0);
        // (the tablet's grows evenly, ours)
        let large = self.desktop
            && self.work.kind != LayoutKind::Mobile
            && self.work.size == InterfaceSize::Touch
            && self.scaling.factor() > 1.0;
        self.work.set_large(large);
        // a text typed on the canvas takes the keyboard; its field goes when it is done
        match (&self.field, e.editing_text()) {
            (None, Some((_, _, _, text))) => self.field = Some((FieldId::CanvasText, text)),
            (Some((FieldId::CanvasText, _)), None) => self.field = None,
            _ => {}
        }
        self.images.held = self.press.is_some() || t.size_drag().is_some();
        let out = self.build(e, t);
        self.hits = out.hits;
        self.graphs = out.graphs;
        let (system_text, system_face) = (out.system_text, out.system_face);
        let c = self.canvas_rect();
        let mut field = self.text_field(e);
        // the interface's units to the app's (Interface Scaling)
        let z = self.zoom() * self.dialog_k;
        let mut shapes = out.shapes;
        if z != 1.0 {
            for s in &mut shapes {
                s.scale(z);
            }
            if let Some(f) = field.as_mut() {
                (f.x, f.y, f.w, f.h, f.size) = (f.x * z, f.y * z, f.w * z, f.h * z, f.size * z);
            }
        }
        let (fade_from, fade_to, fade) = self.fading(self.clock);
        UiFrame {
            shapes,
            canvas_x: c.x * z,
            canvas_y: c.y * z,
            canvas_w: c.w * z,
            canvas_h: c.h * z,
            field,
            background: self.theme.colours().surround,
            revision: self.revision,
            resize_edge: match self.hover {
                Some(Hit::WindowEdge(edge)) => Some(edge),
                Some(Hit::Slider(SliderId::FoilEdge(k))) => Some(foil::edge_of(k)),
                _ => None,
            },
            system_text,
            system_face,
            fade_from,
            fade_to,
            fade,
            border_from: u32::try_from(out.border.start).unwrap_or(0),
            border_to: u32::try_from(out.border.end).unwrap_or(0),
            navigation_bar: self.work.kind == LayoutKind::Mobile,
        }
    }

    /// What the Preferences asked of the fingers reaches the touch settings (kept with them).
    pub(crate) fn fingers_sync(&mut self, t: &mut Touches) {
        if let Some(on) = self.fingers_asked.take() {
            t.settings.finger_drawing = on;
        }
    }

    /// The hits of the interface as it stands (laid out again, without keeping the shapes).
    /// A press on the movement manipulator's button that went on to (`x`, `y`): from a tap's reach on
    /// it does its work there, whichever mode is on.
    fn move_3d_follow(&self, e: &mut Editor, p: Press, x: f32, y: f32) -> bool {
        let Hit::Move3d(k) = p.hit else { return false };
        let at = |x: f32, y: f32| Vec2::new(x * self.density, y * self.density);
        let far = (x - p.start.0).hypot(y - p.start.1) > if p.finger { SCROLL_SLOP } else { MOUSE_SLOP };
        let works = e.dragging_3d() || (far && e.move_mode_drag(usize::from(k), at(p.start.0, p.start.1)));
        if works {
            e.object_to_3d(at(x, y));
        }
        true
    }

    fn relayout(&mut self, e: &Editor, t: &Touches) {
        let out = self.build(e, t);
        self.hits = out.hits;
        self.graphs = out.graphs;
    }

    fn build(&mut self, e: &Editor, t: &Touches) -> draw::Out {
        #[cfg(test)]
        {
            self.builds += 1;
        }
        build::build(self, e, t)
    }

    /// A number that changes whenever the interface's own state does, or what shows over the canvas,
    /// or the sign under a refused stroke's pointer (which follows it), or a drag of the brush size begins
    /// or ends.
    pub(crate) fn shown_revision(&self, e: &Editor, t: &Touches) -> u64 {
        let refused = t.refused_at().map_or(0, |p| {
            ((u64::from(p.x.to_bits()) << 32) | u64::from(p.y.to_bits())).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1
        });
        let sizing = if t.size_drag().is_some() { 1 << 62 } else { 0 };
        self.revision() ^ self.overlay_key(e, t) ^ refused ^ sizing
    }

    fn shown(&self, e: &Editor, t: &Touches) -> Shown {
        Shown {
            revision: self.shown_revision(e, t),
            settings: e.setting_changes(),
            clear_colour: e.clear_colour(),
            fingers: t.settings.finger_drawing,
            requests: self.requests.len(),
            typing: self.field.is_some(),
            editor: e.revision(),
        }
    }

    /// The app has read the frame as it stands: until something changes, a press neither lays the
    /// interface out again nor has the app read it again.
    pub(crate) fn mark_read(&mut self, e: &Editor, t: &Touches) {
        self.read = Some(self.shown(e, t));
    }

    /// Something other than a pointer on the canvas may have changed the interface.
    pub(crate) fn mark_unread(&mut self) {
        self.read = None;
    }

    /// What was asked of the app is taken (it asks once it has read the frame).
    pub(crate) fn requests_taken(&mut self) {
        if let Some(read) = &mut self.read {
            read.requests = 0;
        }
    }

    /// The frame as it would be read now, counting neither as read nor as built.
    #[cfg(test)]
    pub(crate) fn peek(&mut self, e: &Editor, t: &Touches) -> UiFrame {
        let (read, builds) = (self.read, self.builds);
        let frame = self.frame(e, t);
        (self.read, self.builds) = (read, builds);
        frame
    }

    /// What the tools show over the canvas as it would be read now, but the selection's border, counted
    /// as neither.
    #[cfg(test)]
    pub(crate) fn peek_over(&mut self, e: &Editor, t: &Touches) -> Vec<draw::Shape> {
        let builds = self.builds;
        let mut out = self.build(e, t);
        self.builds = builds;
        let border = out.border.len();
        out.shapes.drain(out.border);
        out.shapes.drain(out.over.start..out.over.end - border).collect()
    }

    /// Whether the interface may show something else than when it was last read. What a stroke under
    /// way, or two fingers moving the canvas, change of the document counts once they are over: what
    /// shows it (undo, the thumbnails, the zoom) is read then.
    pub(crate) fn unread(&self, e: &Editor, t: &Touches) -> bool {
        #[cfg(test)]
        if self.read_always {
            return true;
        }
        let Some(read) = &self.read else { return true };
        let mut now = self.shown(e, t);
        if e.stroking() || t.moving_canvas() {
            now.editor = read.editor;
        }
        *read != now
    }

    /// Whether something is asked of the app ([`crate::Session::take_requests`]).
    #[cfg_attr(not(feature = "paint"), allow(dead_code))]
    pub(crate) fn asks(&self) -> bool {
        !self.requests.is_empty() || self.open_sub_view_picture || self.place_let_go()
    }

    /// A picture a frame named.
    pub fn image(&mut self, id: u64, e: &Editor) -> Option<UiImage> {
        self.images.get(id, e)
    }

    // ---- the pointer ----

    /// A pointer event (screen pixels); true when the interface took it.
    pub fn pointer(&mut self, e: &mut Editor, t: &mut Touches, ev: &PointerEvent) -> bool {
        // (the size sliders are the liquify tool's own while it is in hand)
        e.hold_liquify(t.mode == ToolMode::Liquify);
        let taken = self.pointer_event(e, t, ev);
        if self.press.is_none() {
            e.slider_let_go();
        }
        self.auto_resume(e, t);
        e.hold_liquify(t.mode == ToolMode::Liquify);
        if taken {
            self.mark_unread();
        }
        self.fingers_sync(t);
        self.pen_pressure_sync(t);
        self.line_tone_sync(e);
        self.export_preset_sync();
        self.next_notice();
        // (a dialog opened or closed: the phone's unit follows at once)
        self.refresh_dialog_scale();
        taken
    }

    /// Whether a pointer is held on the interface.
    pub fn pressed(&self) -> bool {
        self.press.is_some()
    }

    /// The pointer held on the interface.
    pub(crate) fn pressed_by(&self) -> Option<u64> {
        self.press.map(|p| p.id)
    }

    /// Pointer `id`'s lift won't come: its press on the interface is called off.
    pub fn pointer_lost(&mut self, e: &mut Editor, t: &mut Touches, id: u64) {
        let (x, y) = self.pointer_at;
        let (kind, d) = (PointerKind::Mouse, self.density);
        self.pointer(e, t, &PointerEvent::new(id, Phase::Cancel, kind, x * d, y * d, 1.0, 0.0, f64::NAN));
    }

    fn pointer_event(&mut self, e: &mut Editor, t: &mut Touches, ev: &PointerEvent) -> bool {
        self.refresh_dialog_scale();
        // each pointer is its press's to the lift: one that pressed the canvas stays the canvas's
        // whatever is held or opens on the interface
        if ev.phase != Phase::Down && t.owns(ev.id) {
            return false;
        }
        if ev.phase == Phase::Down {
            // a palm presses nothing here either
            let palm = crate::touch::PALM_RADIUS * e.viewport().density;
            if ev.kind == PointerKind::Touch && ev.radius.is_finite() && ev.radius > palm {
                return false;
            }
            // (its last lift never came)
            if t.owns(ev.id) {
                t.lost(e, ev.id);
            }
            if self.press.is_some_and(|p| p.id == ev.id) {
                self.pointer_lost(e, t, ev.id);
            }
        }
        let (x, y) = (ev.x / self.density, ev.y / self.density);
        if !(x.is_finite() && y.is_finite()) {
            return false;
        }
        if ev.time.is_finite() {
            self.now = ev.time;
        }
        self.pointer_at = (x, y);
        if ev.phase == Phase::Move {
            self.held_row_dragged(ev.id, x, y);
        } else {
            self.row_held = None;
        }
        // Pick screen color takes every press: the colour under it becomes the colour drawn with
        // and the picking ends (measured); a finger dragged shows the colour under it
        if self.screen_pick.is_some() {
            self.screen_pick_follow(e, ev.x, ev.y);
            if ev.phase == Phase::Down && self.press.is_none() {
                self.relayout(e, t);
                if let Some(sp) = self.screen_pick.take() {
                    self.set_colour(e, Rgba::from_rgb_hex(sp.colour));
                }
                // its lift goes nowhere
                let start = (x, y);
                self.press = Some(Press {
                    id: ev.id,
                    hit: Hit::Block,
                    rect: R::new(x, y, 0.0, 0.0),
                    start,
                    last: start,
                    scrolling: None,
                    under: None,
                    at: self.now,
                    finger: ev.kind == PointerKind::Touch,
                    waits: false,
                });
            }
            self.bump();
            return true;
        }
        // the edge keyboard lies over everything, its keys held alongside other fingers and the pen
        if self.edge_shown() && self.edge_pointer(e, t, ev, x, y) {
            self.bump();
            return true;
        }
        match ev.phase {
            Phase::Down => {
                // a press puts the tooltip away until the pointer leaves that button
                if let Some(t) = self.tip.as_mut() {
                    t.pressed = true;
                    self.refresh_tip();
                }
                if self.unread(e, t) {
                    self.relayout(e, t);
                }
                let over = draw::Out::hit_at(&self.hits, x, y);
                if let Some(p) = self.press
                    && over.is_some()
                {
                    // a second finger while one is on the interface: nothing. The pen takes over from
                    // a finger (a thumb or palm resting there; GUESS)
                    if !p.finger || ev.kind == PointerKind::Touch {
                        return true;
                    }
                    self.pointer_lost(e, t, p.id);
                    self.pointer_at = (x, y);
                    self.relayout(e, t);
                }
                let Some((rect, hit)) = over else {
                    self.mobile_canvas_pressed();
                    // off the interface: a field being typed in is done, the press goes to the
                    // canvas (a text typed on the canvas is kept, the press taken: measured)
                    if self.field.is_some() {
                        let canvas_text = self.field.as_ref().is_some_and(|f| f.0 == FieldId::CanvasText);
                        self.field_done(e, true);
                        if canvas_text {
                            self.bump();
                            return true;
                        }
                    }
                    return false;
                };
                // the mouse's right and middle buttons work the canvas alone (GUESS: nothing on
                // the interface); the lift goes nowhere
                // (a palette's row or a folded dock's icon opens its own menu: read)
                if t.buttons & crate::modkeys::RIGHT_CLICK != 0 && self.own_menu(e, hit, (x, y)) {
                    return true;
                }
                if t.buttons & (crate::modkeys::RIGHT_CLICK | crate::modkeys::MIDDLE_CLICK) != 0 {
                    let start = (x, y);
                    let at = self.now;
                    self.press = Some(Press {
                        id: ev.id,
                        hit: Hit::Block,
                        rect,
                        start,
                        last: start,
                        scrolling: None,
                        under: None,
                        at,
                        finger: ev.kind == PointerKind::Touch,
                        waits: false,
                    });
                    return true;
                }
                let under = self.hits.iter().rev().find_map(|(r, h)| match h {
                    Hit::Scroll(s) if r.contains(x, y) => Some(*s),
                    _ => None,
                });
                // a text typed on the canvas stays while its settings, the palettes' tabs and the
                // colours are used (measured: bold on the selected characters); anything else
                // keeps it and ends its typing
                let canvas_text = self.field.as_ref().is_some_and(|f| f.0 == FieldId::CanvasText);
                let keeps = canvas_text
                    && matches!(
                        hit,
                        Hit::Block
                            | Hit::Slider(_)
                            | Hit::Spin(..)
                            | Hit::PropButton(..)
                            | Hit::Toggle(_)
                            | Hit::Choice(_)
                            | Hit::PopupItem(_)
                            | Hit::Tab { .. }
                            | Hit::BoothGrip { .. }
                            | Hit::Collapse { .. }
                            | Hit::Fold { .. }
                            | Hit::StripIcon { .. }
                            | Hit::Scroll(_)
                            | Hit::MainColour
                            | Hit::SubColour
                            | Hit::ClearColour
                            | Hit::Swatch(_)
                            | Hit::HistorySwatch(_)
                            | Hit::BlendCell(_)
                            | Hit::BlendCorner(_)
                            | Hit::ApproxCell(_)
                            | Hit::ColourRing
                            | Hit::ColourSquare
                            | Hit::TextHandle(_)
                            | Hit::TextTurn
                            | Hit::TextArc(_)
                            | Hit::Act(Action::TextDone | Action::TextCancel | Action::TextListBackspace)
                            | Hit::TextListChar(_)
                            | Hit::TextListBlock(_)
                            | Hit::TextListBlocks
                    );
                if self.field.is_some() && !matches!(hit, Hit::Field(_)) && !keeps {
                    self.field_done(e, true);
                }
                let waits = ev.kind == PointerKind::Touch
                    && matches!(hit, Hit::Slider(s) if !matches!(s, SliderId::List(_) | SliderId::LightWay))
                    // (a curve's point goes up and down as well as across: held from the press)
                    && !self.on_curve_point(e, hit, (x, y))
                    && under.and_then(|s| self.extents.get(&s)).is_some_and(|(content, view)| content > view);
                self.press = Some(Press {
                    id: ev.id,
                    hit,
                    rect,
                    start: (x, y),
                    last: (x, y),
                    scrolling: None,
                    under,
                    at: self.now,
                    finger: ev.kind == PointerKind::Touch,
                    waits,
                });
                // (a slider dragged from here is one step)
                e.pressed_anew();
                if matches!(hit, Hit::Slider(SliderId::Prop(_))) {
                    e.slider_taken();
                }
                if hit == Hit::TextTurn {
                    e.text_turn_begin();
                }
                self.finger_tip_down(e, ev, hit, (x, y));
                match hit {
                    Hit::MenuTitle(i) => self.toggle_menu(i, rect),
                    // the window's own title bar moves the window with the pointer; a second press
                    // soon after maximises or restores it
                    Hit::TitleBar => {
                        let again = self.now - self.title_press < 0.5;
                        self.title_press = if again { f64::NEG_INFINITY } else { self.now };
                        let op = if again { WindowOp::ToggleMaximise } else { WindowOp::Move };
                        self.requests.push(UiRequest::Window { op });
                        self.press = None;
                    }
                    Hit::WindowEdge(edge) => {
                        self.requests.push(UiRequest::Window { op: WindowOp::Resize { edge } });
                        self.press = None;
                    }
                    Hit::Backdrop => {
                        // (a palette open as a pop-up closes by a press outside it: read; the menu or
                        // list over it first)
                        if self.menu.is_none() && self.popup.is_none() {
                            self.work.pop = None;
                        }
                        self.menu = None;
                        self.keep_list_focus();
                        self.popup = None;
                        self.press = None;
                    }
                    // Display resolution settings' arrows step at the press and go on while held
                    Hit::Spin(SliderId::DisplayDpi, up) => {
                        self.spin(e, SliderId::DisplayDpi, up);
                        self.spin_hold = Some(SpinHold { up, since: None, done: 0 });
                    }
                    h if h.drags() && !waits => {
                        self.popup_press(h, y);
                        self.drag(e, t, x, y);
                    }
                    h => self.popup_press(h, y),
                }
                self.bump();
                true
            }
            Phase::Move => {
                let Some(mut p) = self.press else { return false };
                if p.id != ev.id {
                    return false;
                }
                if p.finger && (x - p.start.0).hypot(y - p.start.1) > SCROLL_SLOP {
                    self.finger_tip_up(None);
                }
                self.popup_press_moved(x, y);
                if p.waits {
                    // (ours: a short list, all of it sliders, couldn't be scrolled by a finger else)
                    let (across, along) = ((x - p.start.0).abs(), (y - p.start.1).abs());
                    if across.max(along) <= SCROLL_SLOP {
                        return true;
                    }
                    p.waits = false;
                    p.scrolling = p.under.filter(|_| along > across);
                }
                // a drag starts at once with the mouse or the pen; a finger holds still first, as moved
                // at once it scrolls the list under it (ours)
                let mouse_or_pen = ev.kind != PointerKind::Touch;
                let held = p.scrolling.is_none() && simple::held_to_drag(self.now - p.at, p.start, p.last, SCROLL_SLOP);
                let far = (x - p.start.0).hypot(y - p.start.1) > SCROLL_SLOP;
                // a floating window's fold or close mark dragged moves the window (ours: over a palette as
                // narrow as the Tool palette the marks cover the title bar's middle)
                if let Hit::FloatFold(i) | Hit::FloatClose(i) = p.hit
                    && far
                    && !self.work.locked
                {
                    p.hit = Hit::FloatTitle(i);
                    p.last = p.start;
                    self.press = Some(p);
                }
                if p.hit.drags() && p.scrolling.is_none() {
                    self.drag(e, t, x, y);
                } else if self.move_3d_follow(e, p, x, y) {
                    // the movement manipulator dragged by a button works at once (read)
                } else if self.dock_follow(p.hit, p.start, x, y, SCROLL_SLOP) {
                    // a palette, a booth or a floating window dragged (`docking`)
                } else if self.bar_tool_follow(
                    e,
                    p.hit,
                    far && (held || (mouse_or_pen && self.leaves_list(&p, x, y))),
                    x,
                    y,
                ) {
                    // a tool, a tool group or a sub tool that doesn't draw dragged towards the command bar
                } else if far && self.bar_button_follow(e, &p, held || t.keys.ctrl, x, y) {
                    // a bar's button dragged along it, or off it
                } else if (ev.kind != PointerKind::Touch
                    || self.materials.drag.is_some()
                    || self.quick.drag.is_some()
                    || self.auto.drag.is_some()
                    || self.comps.drag.is_some()
                    || matches!(p.hit, Hit::CompGrip(_))
                    || (p.scrolling.is_none() && simple::held_to_drag(self.now - p.at, p.start, p.last, SCROLL_SLOP)))
                    && (self.material_follow(p.hit, p.start, x, y)
                        || self.quick_follow(p.hit, p.start, x, y, t.keys.ctrl)
                        || self.auto_follow(p.hit, p.start, y)
                        || self.comp_follow(e, p.hit, p.start, y))
                {
                    // (a finger holds it first: moved at once it scrolls the list, ours)
                    // a material dragged towards the canvas, a Quick Access item along its set,
                    // auto actions along their list, layer comps along theirs (by their grips at once)
                } else if let Hit::SubTool(i) = p.hit
                    && (mouse_or_pen || !(self.simple || self.mobile_shown()))
                    // (Simple Mode's list has no scroll bar: a pen scrolls it too, unless it held first)
                    && (self.reorder.is_some() || held || (mouse_or_pen && !self.simple))
                    && palettes::slot_mode(self.slot) == ToolMode::Draw
                    && (self.reorder.is_some()
                        || (y - p.start.1).abs() > SCROLL_SLOP
                        || ((self.tool_cells() || !mouse_or_pen) && (x - p.start.0).abs() > SCROLL_SLOP))
                {
                    // measured: the row follows the pointer, a red line where it will land
                    if self.reorder.is_none() {
                        e.tools_mut().select_sub_tool(usize::from(i));
                    }
                    self.reorder = Some((usize::from(i), x, y));
                } else if let Hit::ColourSetHandle(i) = p.hit
                    && let Some(Dialog::ColourSets(d)) = self.dialog.as_mut()
                {
                    // a set dragged by its handle along the list (fingers too: the handle is for them)
                    if d.drag.is_some() || (y - p.start.1).abs() > SCROLL_SLOP {
                        if d.drag.is_none() {
                            d.colours.show_set(usize::from(i));
                        }
                        d.drag = Some((usize::from(i), y));
                    }
                } else if let Hit::LayerRow(id) | Hit::LayerThumb(id, _) = p.hit
                    // (a finger holds the row first: moved at once it scrolls the list)
                    && (mouse_or_pen || self.layer_drag.is_some() || held)
                    && (self.layer_drag.is_some() || (y - p.start.1).abs() > SCROLL_SLOP)
                {
                    self.layer_drag = Some((id, y));
                } else if let Hit::Page(i) = p.hit
                    && ev.kind != PointerKind::Touch
                    && (!self.story.reorder_ctrl || t.keys.ctrl)
                    && (self.story.page_drag.is_some() || (x - p.start.0).hypot(y - p.start.1) > SCROLL_SLOP)
                {
                    // a page dragged in the page manager: the chosen pages move where it lands
                    self.story.page_drag = Some((usize::from(i), (x, y)));
                } else if let Hit::Swatch(i) = p.hit
                    && ev.kind != PointerKind::Touch
                    && (self.tile_drag.is_some() || (x - p.start.0).hypot(y - p.start.1) > SCROLL_SLOP)
                {
                    // a tile dragged within its set: it shows at the pointer, a red line where it
                    // will land (ours, as a set dragged along its list)
                    self.tile_drag = Some((usize::from(i), (x, y)));
                } else if let Hit::BarRow(i) = p.hit
                    && (mouse_or_pen || held || self.bar_dragging())
                    && (far || self.bar_dragging())
                    && self.bar_drag_move(e, i, x, y)
                {
                    // a command line of Command Bar Settings' tree follows the pointer (a finger moved
                    // at once scrolls the tree)
                } else if let Some(s) = p.scrolling {
                    self.scroll_by(s, p.last.1 - y);
                } else if let Some(s) = p.under
                    && (y - p.start.1).abs() > SCROLL_SLOP
                {
                    p.scrolling = Some(s);
                    self.scroll_by(s, p.last.1 - y);
                } else if self.menu.is_some() {
                    self.hover_menu(x, y);
                }
                p.last = (x, y);
                if let Some(q) = self.press.as_mut() {
                    q.last = p.last;
                    q.scrolling = p.scrolling;
                    q.waits = p.waits;
                }
                self.bump();
                true
            }
            Phase::Up => {
                let Some(p) = self.press else { return false };
                if p.id != ev.id {
                    return false;
                }
                // (held long enough, the clock not read since)
                if self.held_menu(e, self.now) || self.bar_held_up(e, p) {
                    return true;
                }
                if p.waits {
                    // let go where it went down: a tap on the slider
                    self.drag(e, t, x, y);
                }
                self.press = None;
                self.release = (x, y);
                // an arrow or a step button that stepped at its press doesn't step again when let go
                let stepped = self.popup_press_done();
                let told = p.finger && self.finger_tip_up(Some(p.hit));
                let held = self.spin_hold.take().is_some() || stepped || told;
                if matches!(p.hit, Hit::Move3d(_)) && e.dragging_3d() {
                    e.object_to_3d(Vec2::new(x * self.density, y * self.density));
                    e.object_release_3d();
                } else if let Some(d) = self.dock_drag.take() {
                    self.dock_drop(e, d);
                } else if let Some((_, id, _)) = self.materials.drag.take() {
                    self.material_drop(e, t, id, x, y);
                } else if let Some(d) = self.quick.drag.take() {
                    self.quick_drop(d, x, y);
                } else if self.auto.drag.take().is_some() {
                    self.auto_drop(e, y);
                } else if self.comps.drag.take().is_some() {
                    self.comp_drop(e, y);
                } else if let Some(d) = self.bar_tool.take()
                    && self.bar_tool_drop(e, &d, x, y)
                {
                    // (let go elsewhere, the press was on its button: the same as a press)
                } else if let Some((from, ..)) = self.reorder {
                    self.reorder = Some((from, x, y));
                    let out = self.sub_tool_out(e);
                    self.reorder = None;
                    match out {
                        // out of its palette: on the command bar a button of its own, elsewhere nothing
                        Some(d) => {
                            self.bar_tool_drop(e, &d, x, y);
                        }
                        None => {
                            // on another group's button: into that group
                            let group = self.hits.iter().rev().find_map(|(r, h)| match h {
                                Hit::Group(i) if r.contains(x, y) => Some(usize::from(*i)),
                                _ => None,
                            });
                            let to = self.drop_slot(x, y);
                            match group {
                                Some(g) => {
                                    e.tools_mut().move_sub_tool_to_group(from, g);
                                }
                                None => {
                                    e.tools_mut().move_sub_tool(from, to);
                                }
                            }
                        }
                    }
                } else if let Some((id, _)) = self.layer_drag.take() {
                    if let Some((target, drop)) = self.layer_drop(e, y) {
                        e.move_layer_to(id, target, drop);
                    }
                } else if let Hit::LayerRow(id) = p.hit
                    && self.simple
                    && simple::is_swipe_left(p.start, (x, y))
                {
                    // Simple Mode: a thumbnail swiped to the left shows the layer's settings
                    layers::select(e, id);
                    self.open_layer_card();
                } else if let Some((from, _)) = self.story.page_drag.take() {
                    self.drop_page(from, (x, y));
                } else if let Some((from, _)) = self.tile_drag.take() {
                    let to = grid_slot(&self.hits, x, y, |h| if let Hit::Swatch(i) = h { Some(*i) } else { None });
                    e.edit_colours(|c, _| c.move_tile(from, to));
                } else if let Some(Dialog::ColourSets(d)) = self.dialog.as_mut()
                    && d.drag.take().is_some()
                {
                    let to = slot_among(&self.hits, y, |h| {
                        if let Hit::ColourSetRow(i) = h { Some(u16::from(*i)) } else { None }
                    });
                    d.colours.move_shown_to(to);
                } else if let Some(Dialog::BarSettings(b)) = self.dialog.as_mut()
                    && let Some(drag) = b.drag.take()
                {
                    self.bar_drop(e, drag.key, x, y);
                } else if !p.hit.drags() && p.scrolling.is_none() {
                    // it acts when let go over what it pressed (a menu's item: over any item)
                    self.relayout(e, t);
                    let now = draw::Out::hit_at(&self.hits, x, y).map(|h| h.1);
                    match (p.hit, now) {
                        (_, Some(h @ (Hit::MenuItem(..) | Hit::MenuDeep(..)))) => self.activate(e, t, h),
                        (h, Some(n)) if h == n && !held && !matches!(h, Hit::MenuTitle(_)) => self.activate(e, t, h),
                        _ => {}
                    }
                } else if matches!(p.hit, Hit::Slider(_)) {
                    self.drag_done();
                } else if let Some(w) = self.mobile.tools_to.take() {
                    self.mobile.tools = w;
                }
                self.sync_viewport(e);
                self.bump();
                true
            }
            Phase::Cancel => {
                let took = self.press.is_some_and(|p| p.id == ev.id);
                if took {
                    if self.press.is_some_and(|p| matches!(p.hit, Hit::Move3d(_))) {
                        e.object_release_3d();
                    }
                    // (a point held isn't the next press's)
                    if self.press.is_some_and(|p| matches!(p.hit, Hit::Slider(s) if s.is_graph())) {
                        self.drag_done();
                    }
                    self.popup_press_done();
                    self.finger_tip_up(None);
                    self.press = None;
                    self.mobile.tools_to = None;
                    self.spin_hold = None;
                    self.reorder = None;
                    self.bar_tool = None;
                    self.dock_drag = None;
                    self.materials.drag = None;
                    self.quick.drag = None;
                    self.auto.drag = None;
                    self.comps.drag = None;
                    self.layer_drag = None;
                    self.tile_drag = None;
                    self.story.page_drag = None;
                    if let Some(Dialog::ColourSets(d)) = self.dialog.as_mut() {
                        d.drag = None;
                    }
                    if let Some(Dialog::BarSettings(b)) = self.dialog.as_mut() {
                        b.drag = None;
                    }
                    self.bump();
                }
                took
            }
        }
    }

    /// The mouse moved with no button down (screen pixels): what it is over lights up (over the
    /// canvas, a polyline's next side follows it).
    pub fn hover(&mut self, e: &mut Editor, x: f32, y: f32) {
        self.refresh_dialog_scale();
        let (sx, sy) = (x, y);
        let (x, y) = (x / self.density, y / self.density);
        if !(x.is_finite() && y.is_finite()) {
            return;
        }
        self.pointer_at = (x, y);
        if self.screen_pick.is_some() {
            // the box follows the pointer, showing the colour under it
            self.screen_pick_follow(e, sx, sy);
            self.bump();
            return;
        }
        let now = draw::Out::hit_at(&self.hits, x, y).map(|h| h.1);
        let on_canvas = now.is_none() || now == Some(Hit::Field(FieldId::CanvasText));
        let was = e.pointer_pixel();
        e.hover_at(on_canvas.then_some(Vec2::new(sx, sy)));
        // the Information palette follows the pointer's canvas pixel
        if self.info_shows[1] && e.pointer_pixel() != was && self.palette_shows(layout::Palette::Information) {
            self.bump();
        }
        if self.menu.is_some() {
            self.hover_menu(x, y);
        }
        self.follow_tip(e, now, x, y);
        if now != self.hover {
            self.hover = now;
            self.bump();
        }
    }

    /// The wheel turned `notches` over (x, y) (screen pixels); true when a list took it.
    pub fn wheel(&mut self, x: f32, y: f32, notches: f32) -> bool {
        self.refresh_dialog_scale();
        let (x, y) = (x / self.density, y / self.density);
        if !notches.is_finite() {
            return false;
        }
        let over: Vec<Hit> = self.hits.iter().rev().filter(|(r, _)| r.contains(x, y)).map(|h| h.1).collect();
        if over.is_empty() {
            return false;
        }
        if let Some(s) = over.iter().find_map(|h| if let Hit::Scroll(s) = h { Some(*s) } else { None }) {
            self.scroll_by(s, -notches * 40.0);
            self.bump();
        } else if let Some((r, _)) = self.hits.iter().rev().find(|(r, h)| *h == Hit::SubViewArea && r.contains(x, y)) {
            // the Sub View: a step in or out round the pointer (measured)
            let d = self.density;
            let about = ((x - r.x - r.w / 2.0) * d, (y - r.y - r.h / 2.0) * d);
            if notches != 0.0 {
                self.sub_view.zoom_step(notches > 0.0, Some(about));
                self.bump();
            }
        }
        // the interface keeps the wheel from the canvas under it
        true
    }

    /// Scrolls list `id` to `top` (units; held to the list's length when it is next drawn).
    pub fn scroll_to(&mut self, id: ScrollId, top: f32) {
        self.scroll.insert(id, top.max(0.0));
        self.bump();
    }

    /// Whether press `p` moved to (`x`, `y`) takes what it is on out of its list rather than scrolling
    /// the list: a list with nothing to scroll, a move that began sideways, or one gone past the list's
    /// side (ours).
    fn leaves_list(&self, p: &Press, x: f32, y: f32) -> bool {
        let Some(s) = p.under else { return true };
        let sideways = p.scrolling.is_none() && (x - p.start.0).abs() > (y - p.start.1).abs();
        let list = self.hits.iter().rev().find(|(r, h)| *h == Hit::Scroll(s) && r.contains(p.start.0, p.start.1));
        let past = list.is_some_and(|(r, _)| x < r.x - SCROLL_SLOP || x > r.right() + SCROLL_SLOP);
        sideways || past || self.extents.get(&s).is_none_or(|(content, view)| content <= view)
    }

    fn scroll_by(&mut self, s: ScrollId, dy: f32) {
        let (content, view) = self.extents.get(&s).copied().unwrap_or((0.0, 0.0));
        let max = (content - view).max(0.0);
        let v = self.scroll.entry(s).or_insert(0.0);
        *v = (*v + dy).clamp(0.0, max);
    }

    /// A dialog's list closing, chosen from or not, keeps the focus (see [`Ui::list_focus`]).
    fn keep_list_focus(&mut self) {
        if self.dialog.is_some()
            && let Some(p) = &self.popup
        {
            self.list_focus = Some(p.choice);
        }
    }

    fn toggle_menu(&mut self, i: u8, anchor: R) {
        // the phone layout's palettes' menus fill the screen (measured)
        if self.mobile_shown() && mobile::menu::as_sheet(i) {
            self.open_sheet(i);
            return;
        }
        self.popup = None;
        self.menu = if self.menu.is_some_and(|m| m.menu == i) { None } else { Some(OpenMenu::new(i, anchor)) };
    }

    /// With a menu open, moving over another title opens it; over an item with a submenu opens
    /// that.
    fn hover_menu(&mut self, x: f32, y: f32) {
        let Some(m) = self.menu else { return };
        match draw::Out::hit_at(&self.hits, x, y) {
            Some((r, Hit::MenuTitle(i))) if i != m.menu && bar_menu(m.menu) && bar_menu(i) => {
                self.menu = Some(OpenMenu::new(i, r));
                self.bump();
            }
            Some((_, Hit::MenuItem(i, None))) if m.sub != Some(i) => {
                self.menu = Some(OpenMenu { sub: Some(i), deep: None, ..m });
                self.bump();
            }
            Some((_, Hit::MenuItem(i, Some(s)))) if m.sub == Some(i) && m.deep != Some(s) => {
                self.menu = Some(OpenMenu { deep: Some(s), ..m });
                self.bump();
            }
            _ => {}
        }
    }

    // ---- keys and fields ----

    /// A key pressed; true when the interface took it.
    pub fn key(&mut self, e: &mut Editor, t: &mut Touches, key: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
        let taken = self.key_event(e, t, key, ctrl, shift, alt);
        self.auto_resume(e, t);
        self.next_notice();
        self.refresh_dialog_scale();
        self.line_tone_sync(e);
        self.export_preset_sync();
        taken
    }

    fn key_event(&mut self, e: &mut Editor, t: &mut Touches, key: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
        let k = key.to_ascii_uppercase();
        // Pick screen color: Esc calls it off (ours), other keys wait
        if self.screen_pick.is_some() {
            if k == "ESCAPE" {
                self.screen_pick = None;
                self.bump();
            }
            return true;
        }
        // Shortcut Settings waits for a key: any key is that one
        if self.shortcut_key(e, &k, ctrl, shift, alt) {
            return true;
        }
        // a phone's tool page: Esc (the system's back) goes back a page (ours)
        if k == "ESCAPE" && self.dialog.is_none() && self.mobile.menu.is_none() && self.tool_page_back() {
            return true;
        }
        // the phone layout's menu sheet: Esc (the system's back) goes up a list, or shuts it (ours)
        if k == "ESCAPE" && self.dialog.is_none() && self.mobile.menu.is_some() {
            if self.mobile.menu.as_ref().is_some_and(|s| s.path.is_empty()) {
                self.mobile.menu = None;
                self.bump();
            } else {
                self.main_menu_back();
            }
            return true;
        }
        // playback stops on Esc (the official help)
        if k == "ESCAPE" && self.dialog.is_none() && e.stop_playing() {
            self.bump();
            return true;
        }
        // the Sub View's image list closes on Esc (measured)
        if k == "ESCAPE" && self.sub_view.list_open {
            self.sub_view.list_open = false;
            self.bump();
            return true;
        }
        // a transform under way: Enter keeps it, Esc calls it off (measured)
        if e.transforming() && self.field.is_none() && self.dialog.is_none() {
            match k.as_str() {
                "ENTER" => {
                    e.transform_commit();
                    self.bump();
                    return true;
                }
                "ESCAPE" => {
                    e.transform_cancel();
                    self.bump();
                    return true;
                }
                _ => {}
            }
        }
        if k == "ESCAPE" && self.field.is_none() && self.dialog.is_none() && e.cancel_job() {
            self.bump();
            return true;
        }
        // a line laid point by point: its last point goes (the public guide)
        if matches!(k.as_str(), "BACKSPACE" | "DELETE")
            && self.field.is_none()
            && self.dialog.is_none()
            && e.take_point_back()
        {
            self.bump();
            return true;
        }
        if k == "ENTER" && self.field.is_none() && self.dialog.is_none() && e.drawing_polyline() {
            e.polyline_done();
            self.bump();
            return true;
        }
        if k == "ENTER" && self.field.is_none() && self.dialog.is_none() && e.ruler_making() {
            e.ruler_curve_done();
            self.bump();
            return true;
        }
        if k == "ENTER" && self.field.is_none() && self.dialog.is_none() && e.frame_making() {
            e.frame_done();
            self.bump();
            return true;
        }
        if k == "ENTER" && self.field.is_none() && self.dialog.is_none() && e.comic_making() {
            e.comic_done();
            self.bump();
            return true;
        }
        // Pen Pressure Settings: Esc calls it off, Enter presses its blue button (GUESS)
        if self.field.is_none() && self.dialog.is_none() && self.menu.is_none() && self.popup.is_none() {
            let press = self.pen_pressure.as_ref().and_then(|p| match k.as_str() {
                "ESCAPE" => Some(pen_pressure::PressureAction::Cancel),
                "ENTER" if p.checking => Some(pen_pressure::PressureAction::Done),
                "ENTER" => Some(pen_pressure::PressureAction::Check),
                _ => None,
            });
            if let Some(a) = press {
                self.act(e, t, Action::PenPressure(a));
                return true;
            }
        }
        if k == "ESCAPE" {
            let open = self.menu.is_some() || self.popup.is_some() || self.dialog.is_some() || self.field.is_some();
            self.menu = None;
            self.popup = None;
            self.list_focus = None;
            if self.field.is_some() {
                self.field_done(e, false);
            } else {
                self.close_dialog(e);
            }
            self.bump();
            return open;
        }
        if self.field.is_some() {
            // Enter ends a field's typing; in a text typed on the canvas it makes a new line
            if k == "ENTER" && !self.field.as_ref().is_some_and(|f| f.0 == FieldId::CanvasText) {
                self.field_done(e, true);
                self.bump();
                return true;
            }
            // the app's own field takes the typing
            return true;
        }
        if self.dialog.is_some() {
            if k == "ENTER" {
                self.act(e, t, Action::DialogOk);
            }
            return true;
        }
        crate::shortcuts::Keys::new(&k, ctrl, shift, alt).is_some_and(|keys| self.command_key(e, t, &keys))
    }

    /// The text in the field being typed in changed (the app's field); a text typed on the
    /// canvas shows there as it is typed.
    pub fn set_field_text(&mut self, e: &mut Editor, text: String) {
        if let Some((id, t)) = self.field.as_mut() {
            if *id == FieldId::CanvasText {
                e.set_editing_text(&text);
            }
            if *id == FieldId::FontSearch {
                // the list follows the typing
                self.font_search.clone_from(&text);
                self.scroll.insert(ScrollId::Fonts, 0.0);
            }
            // the material lists and Quick Access follow the typing too
            if let FieldId::MaterialSearch(k) = *id {
                self.materials.set_search(k, &text);
                self.scroll.insert(ScrollId::MaterialList(k), 0.0);
            }
            if *id == FieldId::QuickSearch {
                self.quick.search = text.chars().filter(|c| !c.is_control()).take(256).collect();
                self.scroll.insert(ScrollId::QuickAccess, 0.0);
            }
            if *id == FieldId::LayerSearch {
                self.search.set_words(&text);
                self.scroll.insert(ScrollId::LayerSearch, 0.0);
            }
            *t = text;
            self.field_selected = None;
            self.bump();
        }
    }

    /// The characters selected in the field being typed in changed (from, to, in characters):
    /// a text typed on the canvas styles them.
    pub fn set_field_selection(&mut self, e: &mut Editor, from: usize, to: usize) {
        if self.field.as_ref().is_some_and(|(id, _)| *id == FieldId::CanvasText) {
            e.set_text_selection(from, to);
            self.bump();
        }
    }

    /// The field is done: its text is taken (`commit`) or dropped.
    pub fn field_done(&mut self, e: &mut Editor, commit: bool) {
        let Some((id, text)) = self.field.take() else { return };
        self.field_selected = None;
        self.bump();
        if id == FieldId::CanvasText {
            if commit {
                e.set_editing_text(&text);
                e.text_commit();
            } else {
                e.text_cancel();
            }
            return;
        }
        if !commit {
            return;
        }
        let number = crate::numbers::number_in(&text, "%").map(|v| v as f32);
        match id {
            FieldId::Zoom => {
                if let Some(z) = number.filter(|z| z.is_finite() && *z > 0.0) {
                    let c = e.view_centre();
                    e.zoom_to((z / 100.0).clamp(crate::editor::MIN_ZOOM_STEP, crate::editor::MAX_ZOOM_STEP), c);
                }
            }
            FieldId::Angle => {
                if let Some(a) = number.filter(|a| a.is_finite()) {
                    let now = e.rotation_degrees();
                    e.rotate_by(a - now);
                }
            }
            FieldId::LayerText => {
                e.set_layer_text(&text);
            }
            FieldId::Prop(item) => {
                if let Some(v) = number {
                    panels::set_property(e, item, v);
                }
            }
            FieldId::CanvasText => {}
            FieldId::FontSearch => self.font_search = text,
            FieldId::MaterialSearch(k) => self.materials.set_search(k, &text),
            FieldId::QuickSearch => self.quick.search = text,
            FieldId::AutoName => self.auto_name_done(e, &text),
            FieldId::CompName => self.comp_name_done(e, &text),
            FieldId::LayerSearch => {
                self.search.set_words(&text);
                self.search.remember();
                e.mark_settings_changed();
            }
            FieldId::DialogName
            | FieldId::DialogWidth
            | FieldId::DialogHeight
            | FieldId::DialogDpi
            | FieldId::DialogAmount
            | FieldId::Pref(_)
            | FieldId::LineTone(_)
            | FieldId::Adjust(_)
            | FieldId::Anim(_) => {
                if let Some(d) = self.dialog.as_mut() {
                    d.set_field(id, &text);
                }
                self.adjust_preview(e);
                self.line_tone_sync(e);
            }
            FieldId::LayerProp(i) => {
                if let Some(v) = number {
                    layer_prop_set(e, i, v);
                }
            }
        }
    }

    /// The canvas text's field takes the text as the core changed it (the text list).
    fn sync_canvas_field(&mut self, e: &Editor) {
        if let (Some((FieldId::CanvasText, text)), Some(t)) = (self.field.as_mut(), e.editing_text_box()) {
            text.clone_from(&t.text);
        }
        self.bump();
    }

    /// The field being typed in, where it shows.
    fn text_field(&self, e: &Editor) -> Option<TextField> {
        let (id, text) = self.field.as_ref()?;
        let r = self.hits.iter().find_map(|(r, h)| (*h == Hit::Field(*id)).then_some(*r))?;
        let th = self.theme.colours();
        if *id == FieldId::CanvasText {
            // the text shows on the canvas as typed: the field's own text clear, its caret in the
            // text's colour at its size
            let colour = e
                .editing_text()
                .and_then(|(layer, ..)| {
                    e.document().layer(layer).and_then(|l| l.text.as_ref()).map(|t| t.colour.rgb_hex())
                })
                .unwrap_or(0);
            return Some(TextField {
                x: r.x,
                y: r.y,
                w: r.w.max(120.0),
                h: r.h,
                text: text.clone(),
                // a line's size on the screen
                size: e
                    .editing_text_box()
                    .map_or(12.0, |t| t.size_px(e.document().dpi) * e.zoom() / self.density.max(1e-3))
                    .max(4.0),
                numeric: false,
                colour: 0,
                background: 0,
                // a turned text's (or a circle's) caret is drawn on the canvas instead
                caret: if e.editing_text_box().is_some_and(build::caret_drawn) { 0 } else { theme::opaque(colour) },
                multiline: true,
                select_from: e.text_selection().map_or(0, |s| s.0) as u32,
                select_to: e.text_selection().map_or(0, |s| s.1) as u32,
                select_version: e.text_select_version(),
            });
        }
        // the caret after the text, or all of it selected as the field opened
        let n = text.chars().count() as u32;
        let from = if self.field_selected.as_ref() == self.field.as_ref() { 0 } else { n };
        // a phone page's box: its own fill and its numbers' size
        // (a work's folio's words before and after its number)
        let words =
            matches!((id, &self.dialog), (FieldId::Adjust(k), Some(Dialog::Story(_))) if folio::takes_words(*k));
        let page =
            self.mobile.typed_fill.filter(|_| self.dialog.as_ref().is_some_and(|d| mobile::page::shows(self, d)));
        Some(TextField {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            text: text.clone(),
            size: if page.is_some() { mobile::form::WORDS } else { layout::TEXT },
            numeric: !matches!(
                id,
                FieldId::DialogName
                    | FieldId::LayerText
                    | FieldId::FontSearch
                    | FieldId::MaterialSearch(_)
                    | FieldId::QuickSearch
                    | FieldId::AutoName
                    | FieldId::CompName
                    | FieldId::LayerSearch
            ) && !words,
            colour: theme::opaque(th.text),
            background: theme::opaque(page.unwrap_or(th.list)),
            caret: theme::opaque(th.text),
            multiline: false,
            select_from: from,
            select_to: n,
            select_version: 0,
        })
    }

    /// What a field holds when typing starts.
    fn field_text(&self, e: &Editor, id: FieldId) -> String {
        match id {
            FieldId::Zoom => format!("{:.1}", e.zoom() * 100.0),
            FieldId::Angle => format!("{:.1}", e.rotation_degrees()),
            FieldId::LayerText => {
                e.document().layer(e.layer()).and_then(|l| l.text.as_ref()).map_or(String::new(), |t| t.text.clone())
            }
            FieldId::CanvasText => e.editing_text().map_or(String::new(), |t| t.3),
            FieldId::Prop(item) => panels::find_row(e, item).map_or(String::new(), |r| match r.control {
                Control::Levels { value, .. } | Control::Slider { value, .. } => format!("{value:.1}"),
                _ => String::new(),
            }),
            FieldId::LayerProp(i) => format!("{:.*}", usize::from(i == 0), layer_prop(e, i)),
            FieldId::FontSearch => self.font_search.clone(),
            FieldId::MaterialSearch(k) => self.materials.view(k).map_or_else(String::new, |v| v.search.clone()),
            FieldId::QuickSearch => self.quick.search.clone(),
            FieldId::LayerSearch => self.search.words.clone(),
            _ => self.dialog.as_ref().map_or(String::new(), |d| d.field(id)),
        }
    }

    // ---- what presses do ----

    /// What the pointer does with sub tool `sub` of the slot in hand (the comic tool's by its
    /// group in hand).
    pub(crate) fn sub_mode(&self, sub: u8) -> ToolMode {
        if palettes::is_comic(palettes::slot_mode(self.slot)) {
            palettes::comic_mode(self.comic_group, sub)
        } else {
            palettes::slot_sub_mode(self.slot, sub)
        }
    }

    fn activate(&mut self, e: &mut Editor, t: &mut Touches, hit: Hit) {
        // another control takes the focus from a dialog's list (a press on blank space or on the
        // list's own rows leaves it)
        if !matches!(hit, Hit::Block | Hit::Backdrop | Hit::PopupItem(_) | Hit::Scroll(_)) {
            self.list_focus = None;
        }
        // the Sub View's image list closes on a press elsewhere
        if self.sub_view.list_open
            && !matches!(
                hit,
                Hit::SubThumb(_)
                    | Hit::SubCheck(_)
                    | Hit::Block
                    | Hit::Act(
                        Action::SubList
                            | Action::SubImport
                            | Action::SubClear
                            | Action::SubChecking
                            | Action::SubCheckAll
                    )
            )
        {
            self.sub_view.list_open = false;
        }
        match hit {
            Hit::SubThumb(i) => {
                if self.sub_view.show(usize::from(i)) {
                    e.mark_settings_changed();
                }
            }
            Hit::SubCheck(i) => self.sub_view.toggle_check(usize::from(i)),
            Hit::PickTile(i) => {
                let tiles = match self.dialog.as_ref() {
                    Some(Dialog::ColourPick(c)) if c.way == 3 => {
                        let colours = e.colours();
                        colours.sets.get(colours.current).map(|s| s.colours.clone()).unwrap_or_default()
                    }
                    Some(Dialog::ColourPick(_)) => e.colours().history.clone(),
                    _ => Vec::new(),
                };
                if let (Some(Dialog::ColourPick(c)), Some(&rgb)) = (self.dialog.as_mut(), tiles.get(usize::from(i))) {
                    c.set_rgb(rgb);
                }
            }
            Hit::Act(a) => {
                // a button from the command bar's column closes it (ours)
                if self.menu.is_some_and(|m| m.menu == OVERFLOW_MENU) {
                    self.menu = None;
                }
                self.act(e, t, a)
            }
            Hit::Tool(i) => self.select_slot(e, t, i),
            Hit::MainColour => {
                e.set_clear_colour(false);
                self.set_sub_active(e, false);
            }
            Hit::SubColour => {
                e.set_clear_colour(false);
                self.set_sub_active(e, true);
            }
            Hit::ClearColour => e.set_clear_colour(true),
            Hit::Group(i) => {
                if palettes::slot_mode(self.slot) == ToolMode::Draw {
                    e.tools_mut().select_group(i as usize);
                } else if palettes::is_comic(palettes::slot_mode(self.slot)) {
                    // the comic tool's groups (measured): each its own sub tools
                    e.cancel_job();
                    self.comic_group = usize::from(i).min(crate::editor::comic::COMIC_GROUPS.len() - 1) as u8;
                    self.mode_sub = 0;
                    t.mode = self.sub_mode(0);
                }
            }
            Hit::SubToolCheck(i) => self.tick_sub_tool(e, usize::from(i)),
            Hit::SubTool(i) => {
                if self.tool_page_again(e, i) {
                    // (the phone's Select tool: the sub tool in hand pressed again shows its settings)
                } else if palettes::slot_mode(self.slot) == ToolMode::Draw {
                    e.tools_mut().select_sub_tool(i as usize);
                    // a press on a row leaves only it ticked (measured on the chosen row)
                    self.sub_ticks.1.clear();
                } else {
                    if matches!(t.mode, ToolMode::Operation(0)) {
                        e.unpick();
                        if e.transforming() {
                            e.transform_commit();
                        }
                    }
                    e.cancel_job();
                    self.mode_sub = i.min(u16::from(u8::MAX)) as u8;
                    t.mode = self.sub_mode(self.mode_sub);
                    e.set_correct_tool(if let ToolMode::Correct(s) = t.mode { Some(s) } else { None });
                    e.hold_liquify(t.mode == ToolMode::Liquify);
                }
            }
            // (the desktop's strip beside a folded dock: its tabs open the dock, or their palette alone,
            // as the dock's own icons do)
            Hit::StripIcon { .. } | Hit::Tab { .. } if self.pop_from_icon(hit) => {}
            Hit::Tab { side, col, booth, tab } => {
                if let Some(c) = self.work.column_mut(side, col) {
                    c.collapsed = false;
                    // a tab of a booth not on the page shown (the strip's): the column's own booths back
                    if c.page.is_some_and(|p| p != booth) {
                        c.page = None;
                    }
                    if let Some(b) = c.booths.get_mut(booth as usize) {
                        b.front = tab as usize;
                    }
                }
                self.sync_viewport(e);
            }
            h @ (Hit::MatFolder(..) | Hit::MatOpen(..) | Hit::MatItem(..) | Hit::MatCheck(..)) => {
                self.material_press(e, t, h);
            }
            Hit::QuickItem(i) => self.quick_press(e, t, i),
            Hit::AutoRow(i) => self.auto_press(e, t, i),
            h @ (Hit::AutoTick(_) | Hit::AutoAsk(_) | Hit::AutoOpen(_)) => self.auto_box(e, h),
            h @ (Hit::CompRow(_) | Hit::CompEye(_) | Hit::CompTick(_) | Hit::CompGrip(_)) => self.comp_press(e, t, h),
            Hit::FloatFold(i) => self.float_fold(i),
            Hit::FloatClose(i) => self.float_close(i),
            Hit::FloatTab(i, t) => self.float_tab(i, t),
            Hit::FootTab => {}
            Hit::BoothGrip { .. } => {}
            Hit::Collapse { side, col } => {
                if let Some(c) = self.work.column_mut(side, col) {
                    if c.booths.is_empty() {
                        // the desktop's right strip: its double chevron folds it to its bar, hiding the
                        // dock beside it too, and opens both again (measured)
                        c.strip = !c.strip;
                    } else {
                        // the tool group's column collapses to its header alone (measured), whatever its
                        // single chevron did before
                        if c.booths.iter().any(|b| b.tabs.contains(&layout::Palette::ToolGroup)) {
                            c.strip = false;
                        }
                        c.collapsed = !c.collapsed;
                    }
                }
                self.sync_viewport(e);
            }
            Hit::Fold { side, col } => {
                if let Some(c) = self.work.column_mut(side, col) {
                    if c.pinned_strip {
                        // the tablet's right strip's double chevron: the strip (its dock with it) folded
                        // to its bar at the edge, and back (ours, as the desktop's strip's does)
                        c.strip = !c.strip;
                        c.collapsed = true;
                    } else {
                        c.strip = true;
                        c.collapsed = !c.collapsed;
                    }
                }
                self.sync_viewport(e);
            }
            Hit::StripIcon { side, col, booth, tab } => {
                if let Some(c) = self.work.column_mut(side, col) {
                    let showing = !c.collapsed
                        && c.booth_shown(booth as usize)
                        && c.booths.get(booth as usize).is_some_and(|b| b.front == tab as usize);
                    c.collapsed = showing;
                    if c.page.is_some_and(|p| p != booth) {
                        c.page = None;
                    }
                    if let Some(b) = c.booths.get_mut(booth as usize) {
                        b.front = tab as usize;
                    }
                }
                self.sync_viewport(e);
            }
            Hit::Toggle(id) => self.toggle(e, id),
            Hit::Choice(ChoiceId::Prop(crate::detail::item::TARGETS)) => self.targets = true,
            // the text list: a character map under its row (measured), the button again closes it
            Hit::Choice(ChoiceId::Prop(craftstudiopaint_engine::optools::item::TEXT_LIST)) => {
                let anchor = self.hits.iter().find_map(|(r, h)| (*h == hit).then_some(*r)).unwrap_or_default();
                self.text_list = match self.text_list {
                    Some(_) => None,
                    None if e.editing_text_box().is_some() => Some((anchor, 0)),
                    None => None,
                };
                // it opens on Basic Latin, its blocks' list shut
                self.text_blocks = false;
                self.scroll.insert(ScrollId::TextList, 0.0);
            }
            // Reading setting: the selected characters' reading, typed in a dialog
            Hit::Choice(ChoiceId::Prop(craftstudiopaint_engine::optools::item::READING)) => {
                if let Some((target, text)) = e.editing_reading() {
                    self.dialog = Some(Dialog::Reading { target, text });
                    self.field = Some((FieldId::DialogName, self.field_text(e, FieldId::DialogName)));
                    self.field_selected.clone_from(&self.field);
                }
            }
            Hit::TextListBlock(b) => {
                if let Some((anchor, _)) = self.text_list {
                    self.text_list = Some((anchor, b));
                    self.scroll.insert(
                        ScrollId::TextList,
                        build::text_block_row(usize::from(b)) as f32 * build::TEXT_LIST_CELL,
                    );
                }
                self.text_blocks = false;
            }
            Hit::TextListBlocks => {
                self.text_blocks = !self.text_blocks && self.text_list.is_some();
                if self.text_blocks {
                    // the block in sight a few rows down
                    let shown = build::text_block_of(build::TEXT_LIST_FIRST + build::text_list_top(self) * 16);
                    self.scroll.insert(ScrollId::TextBlocks, shown.saturating_sub(3) as f32 * build::TEXT_BLOCK_ROW);
                }
            }
            Hit::TextListChar(c) => {
                if let Some(ch) = char::from_u32(c) {
                    e.type_into_editing_text(Some(ch));
                    self.sync_canvas_field(e);
                }
            }
            Hit::Choice(id) => {
                let anchor = self.hits.iter().find_map(|(r, h)| (*h == hit).then_some(*r)).unwrap_or_default();
                let (items, selected) = self.choices(e, id);
                self.menu = None;
                let fonts = id == ChoiceId::Prop(craftstudiopaint_engine::optools::item::FONT);
                if fonts {
                    // the chosen face in sight, a few rows down; nothing searched for
                    let top = selected.unwrap_or(0).saturating_sub(3) as f32 * build::FONT_ROW;
                    self.scroll.insert(ScrollId::Fonts, top);
                    self.font_search.clear();
                }
                self.scroll.remove(&ScrollId::PageList);
                // (a list taller than the screen opens with the chosen row in sight: `build::popup`)
                self.scroll.remove(&ScrollId::Popup);
                self.popup = Some(Popup { choice: id, anchor, items, selected, fonts });
            }
            Hit::PopupItem(i) => {
                if self.field.as_ref().is_some_and(|f| f.0 == FieldId::FontSearch) {
                    self.field = None;
                }
                self.keep_list_focus();
                if let Some(p) = self.popup.take() {
                    self.choose(e, p.choice, i as usize);
                }
            }
            Hit::BrushPreset(i) => {
                if let Some(s) = commands::SIZE_STEPS.get(i as usize) {
                    e.set_tool_size(*s);
                }
            }
            Hit::Swatch(i) => {
                let mut chosen = None;
                e.edit_colours(|c, _| {
                    chosen = c.choose(usize::from(i));
                    chosen.is_some()
                });
                // a clear tile puts the clear colour in use
                match chosen {
                    Some(crate::colours::CLEAR) => e.set_clear_colour(true),
                    Some(c) => self.set_colour(e, Rgba::from_rgb_hex(c)),
                    None => {}
                }
            }
            Hit::HistorySwatch(i) => {
                // the empty history's clear tile puts the clear colour in use
                match e.colours().history_tiles().get(usize::from(i)).copied() {
                    Some(crate::colours::CLEAR) => e.set_clear_colour(true),
                    Some(c) => self.set_colour(e, Rgba::from_rgb_hex(c)),
                    None => {}
                }
            }
            // measured: a tile of the Intermediate Color palette takes its colour (and is framed); a
            // corner takes the colour in use, the grid following
            Hit::BlendCell(i) => {
                let (rows, cols) = self.blend_cells;
                let i = usize::from(i);
                let tiles = crate::colours::blend_tiles(e.colours().blend.corners, rows, cols);
                if let Some(c) = tiles.get(i).copied() {
                    e.edit_colours(|c, _| {
                        c.blend.chosen = Some((i / cols.max(1), i % cols.max(1)));
                        true
                    });
                    self.set_colour(e, Rgba::from_rgb_hex(c));
                }
            }
            // measured: a tile of the Approximate Color palette takes its colour and is framed, the
            // grid staying as it was
            Hit::ApproxCell(i) => {
                let (rows, cols) = self.approx_cells;
                let k = usize::from(i);
                let a = e.colours().approx.clone();
                let (base, _) = a.view(e.colour().clamped().rgb_hex(), rows, cols);
                let tiles = crate::colours::approx_tiles(base, rows, cols, a.v_range, a.s_range);
                if let Some(c) = tiles.get(k).copied() {
                    e.edit_colours(|cs, _| {
                        cs.approx.base = base;
                        cs.approx.taken = Some(c);
                        cs.approx.chosen = Some((k / cols.max(1), k % cols.max(1)));
                        true
                    });
                    self.set_colour(e, Rgba::from_rgb_hex(c));
                }
            }
            Hit::BlendCorner(k) => {
                e.edit_colours(|c, main| match c.blend.corners.get_mut(usize::from(k)) {
                    Some(corner) => {
                        let was = *corner;
                        *corner = main.clamped().rgb_hex();
                        was != *corner
                    }
                    None => false,
                });
                self.bump();
            }
            Hit::BarButton(g, i) => {
                if let Some(Dialog::BarSettings(b)) = self.dialog.as_mut() {
                    b.button = Some((g, i));
                }
            }
            Hit::BarRow(i) if matches!(self.dialog, Some(Dialog::Shortcuts(_))) => self.shortcut_row(e, usize::from(i)),
            Hit::BarRow(i) => {
                if let Some(Dialog::BarSettings(b)) = self.dialog.as_ref() {
                    let rows = bar_settings::shown(self, e, b);
                    if let (Some(row), Some(Dialog::BarSettings(b))) = (rows.get(usize::from(i)), self.dialog.as_mut())
                    {
                        b.press(row);
                    }
                }
            }
            Hit::WorkspaceRow(i) => {
                if let Some(Dialog::Workspace(d)) = self.dialog.as_mut() {
                    d.choose(i);
                }
            }
            Hit::ColourSetRow(i) | Hit::ColourSetHandle(i) => {
                if let Some(Dialog::ColourSets(d)) = self.dialog.as_mut() {
                    d.colours.show_set(usize::from(i));
                }
            }
            Hit::LayerRow(id) if self.simple => {
                // Simple Mode: the chosen layer's thumbnail pressed shows its settings, pressed
                // again hides them; another's is chosen (measured)
                let chosen = e.layer() == id;
                layers::select(e, id);
                if self.card == simple::Card::Layer {
                    self.card = simple::Card::None;
                } else if chosen {
                    self.open_layer_card();
                }
            }
            Hit::Page(i) => self.press_page(e, usize::from(i), t.keys.ctrl, t.keys.shift),
            Hit::PageArea => self.press_page_area(),
            Hit::LayerRow(id) | Hit::FoundRow(id) => {
                // Ctrl adds the layer to those selected (or takes it out), Shift selects the run
                if t.keys.ctrl {
                    e.toggle_selected(id);
                } else if t.keys.shift {
                    e.select_range(id);
                } else {
                    layers::select(e, id);
                }
            }
            Hit::LayerTick(id) => {
                e.toggle_selected(id);
            }
            Hit::LayerThumb(id, mask) => {
                // a double press on a correction layer's picture opens its dialog (measured)
                let again = self.last_thumb.is_some_and(|(h, at)| h == hit && self.now - at < DOUBLE_PRESS);
                self.last_thumb = Some((hit, self.now));
                let correction = e.document().layer(id).is_some_and(|l| l.correction.is_some());
                if again && correction && !mask {
                    self.last_thumb = None;
                    if let Some(c) = e.correction_edit_begin(id) {
                        let d = adjust::AdjustDialog::from_correction(&c, (0.0, 0.0));
                        let at = self.adjust_at.get(&d.kind).copied().unwrap_or((0.0, 0.0));
                        self.dialog = Some(Dialog::Adjust(Box::new(adjust::AdjustDialog { at, ..d })));
                        self.adjust_preview(e);
                    }
                } else {
                    if id != e.layer() {
                        layers::select(e, id);
                    }
                    e.edit_mask(mask);
                }
            }
            Hit::HistoryRow(i) => {
                e.go_to_step(usize::from(i));
            }
            Hit::LayerEye(id) => {
                // Alt shows the layer alone, or puts back what showed (measured)
                if t.keys.alt {
                    e.show_alone(id);
                } else {
                    let shown = e.document().layer(id).is_some_and(|l| l.visible);
                    e.set_layer_visible(id, !shown);
                }
            }
            Hit::LayerLink(id) => {
                e.toggle_mask_link(id);
            }
            Hit::LayerFolder(id) => {
                let open = e.document().layer(id).is_some_and(|l| l.open);
                e.set_folder_open(id, !open);
            }
            Hit::PaperEye => {
                layers::layer_action(e, LayerAction::Paper);
            }
            Hit::PaperRow => {
                e.select_paper();
            }
            Hit::PaperThumb => {
                // a double press opens the colour settings dialog for the paper's colour
                let again = self.last_thumb.is_some_and(|(h, at)| h == hit && self.now - at < DOUBLE_PRESS);
                self.last_thumb = Some((hit, self.now));
                e.select_paper();
                if again {
                    self.last_thumb = None;
                    self.open_paper_colour(e);
                }
            }
            Hit::Field(id) => {
                let text = self.field_text(e, id);
                self.field = Some((id, text));
                self.field_selected = None;
            }
            Hit::Spin(s, up) => self.spin(e, s, up),
            Hit::AdvancedCategory(c) => {
                if let Some(a) = self.advanced.as_mut() {
                    a.category = c;
                }
                self.scroll.insert(ScrollId::Advanced, 0.0);
            }
            Hit::AdvancedEye(item) => {
                crate::detail::toggle_shown(e, item);
            }
            Hit::DynamicsButton(item) => self.dynamics = Some(item),
            // the object launcher's Object list: the advanced settings at that category (read)
            Hit::PropButton(panels::scene_item::SHOW_LIST, _) => {
                self.advanced = Some(advanced::Advanced::new(self.area));
                self.scroll.insert(ScrollId::Advanced, 0.0);
            }
            Hit::PropButton(item, i) => {
                // an object's name with Shift: chosen beside the others (read)
                let too = panels::is_scene_row(item) && i == panels::scene_item::CHOOSE && t.keys.shift;
                panels::press_button(e, item, if too { panels::scene_item::CHOOSE_TOO } else { i });
            }
            Hit::Move3d(k) => e.press_move_mode(usize::from(k)),
            Hit::MenuItem(i, sub) => self.menu_item(e, t, i, sub, None),
            Hit::MenuDeep(i, sub, deep) => self.menu_item(e, t, i, Some(sub), Some(deep)),
            Hit::MenuScroll(down) => {
                if let Some(m) = self.menu {
                    let most = build::menu_scroll_most(self, e, &m);
                    let scroll = if down { m.scroll.saturating_add(1) } else { m.scroll.saturating_sub(1) };
                    self.menu = Some(OpenMenu { scroll: scroll.min(most), sub: None, deep: None, ..m });
                }
            }
            Hit::Backdrop => {
                self.menu = None;
                self.keep_list_focus();
                self.popup = None;
            }
            _ => {}
        }
        self.bump();
    }

    /// Item `i` of the open menu, `sub` of its submenu, `deep` of that one's.
    fn menu_item(&mut self, e: &mut Editor, t: &mut Touches, i: u8, sub: Option<u8>, deep: Option<u8>) {
        let Some(m) = self.menu else { return };
        let list = build::menu_items(self, e, m.menu);
        let mut item = list.get(i as usize);
        for k in [sub, deep].into_iter().flatten() {
            item = item.and_then(|it| it.sub.get(k as usize));
        }
        let Some(item) = item.cloned() else { return };
        if !item.sub.is_empty() {
            self.menu = Some(OpenMenu { sub: Some(i), deep: sub, ..m });
            return;
        }
        if !item.enabled {
            return;
        }
        // (Search Layer's lists of ticks stay open: several are ticked at a time)
        use layer_search::SearchDo as S;
        if !matches!(item.action, Some(Action::Search(S::Kind(_) | S::Include(_) | S::Exclude(_)))) {
            self.menu = None;
        }
        if let Some(a) = item.action {
            self.act(e, t, a);
        }
    }

    /// Runs an action.
    pub fn act(&mut self, e: &mut Editor, t: &mut Touches, a: Action) {
        let recorded = self.auto_before(e, a);
        self.act_now(e, t, a);
        self.auto_after(e, a, recorded);
        self.auto_resume(e, t);
        self.pen_pressure_sync(t);
        self.next_notice();
        self.refresh_dialog_scale();
        self.line_tone_sync(e);
        self.export_preset_sync();
        self.new_preset_sync();
    }

    /// New's presets added or deleted, and the items ticked as one is added, are kept at once.
    fn new_preset_sync(&mut self) {
        if let Some(Dialog::NewCanvas(n)) = &self.dialog
            && n.user.kept != self.new_presets
        {
            self.new_presets = n.user.kept.clone();
        }
    }

    /// What a press on New's presets did: a notice over the dialog, or Add to presets' name ready
    /// for typing (all of it chosen).
    fn new_preset_done(&mut self, done: new_presets::Done) {
        match done {
            new_presets::Done::Open => {}
            new_presets::Done::Tell(m) => self.tell_over(m),
            new_presets::Done::TypeName => {
                if let Some(d) = &self.dialog {
                    self.field = Some((FieldId::DialogName, d.field(FieldId::DialogName)));
                    self.field_selected = self.field.clone();
                }
            }
        }
        self.new_preset_sync();
    }

    /// Presets added, renamed, saved or deleted in the export settings are kept at once.
    fn export_preset_sync(&mut self) {
        if let Some(Dialog::ExportSettings(x)) = &self.dialog
            && x.presets != self.export_presets
        {
            self.export_presets = x.presets.clone();
        }
    }

    /// Convert to lines and tones' Preview: the conversion shown while the dialog is open with
    /// Preview on, made again when a setting changes, taken back when Preview goes off or the
    /// dialog closes without OK (OK makes it for good).
    fn line_tone_sync(&mut self, e: &mut Editor) {
        self.frames_sync(e);
        let want = match &self.dialog {
            Some(Dialog::LinesTones(d)) if d.preview => Some(d.s),
            _ => None,
        };
        if want != self.line_tone_shown {
            e.lines_and_tones_show(want.as_ref());
            self.line_tone_shown = want;
        }
        // presets confirmed on Edit preset are kept at once, whatever closes the dialog
        if let Some(Dialog::LinesTones(d)) = &self.dialog
            && d.presets != self.line_tone_presets
        {
            self.line_tone_presets = d.presets.clone();
        }
    }

    fn act_now(&mut self, e: &mut Editor, t: &mut Touches, a: Action) {
        self.bump();
        if !matches!(a, Action::Nothing | Action::TextListBackspace) {
            crate::applog::actions::remember(&format!("{a:?}"));
        }
        match a {
            Action::Cmd(c) => {
                commands::run(e, c);
                if matches!(c, Command::Pen | Command::Eraser) {
                    self.follow_tool(e, t);
                }
            }
            // another document opens beside this one (measured: nothing closes, a new tab)
            Action::New => {
                let mut d = self.new_dialog();
                if let Dialog::NewCanvas(n) = &mut d {
                    n.name = self.fresh_name();
                }
                self.dialog = Some(d);
            }
            Action::Open if self.simple => self.simple_replace(e, Pending::Open),
            Action::Open => self.requests.push(UiRequest::Open),
            Action::Close => {
                if self.doc_count() > 1 && !self.close_story_tab(e) {
                    self.close_then(e, Pending::Close);
                }
            }
            Action::CloseDoc(i) => {
                self.switch_doc(e, usize::from(i));
                if self.doc_count() > 1 && !self.close_story_tab(e) {
                    self.close_then(e, Pending::Close);
                }
            }
            Action::Story(s) => self.story_action(e, s),
            Action::SwitchDoc(i) => {
                self.switch_doc(e, usize::from(i));
            }
            Action::DocList if self.mobile_shown() => self.open_sheet(DOC_MENU),
            Action::DocList => {
                let bar = self.layout_frame().tab_bar;
                let anchor = R::new(bar.right() - 16.0, bar.y, 16.0, bar.h);
                self.menu = Some(OpenMenu::new(DOC_MENU, anchor));
            }
            Action::OpenRecent(i) if self.simple => self.simple_replace(e, Pending::Recent(i)),
            Action::OpenRecent(i) => self.open_recent(i),
            Action::Revert => {
                if self.location.is_some() {
                    self.dialog = Some(Dialog::RevertAsk);
                }
            }
            Action::NewFromClipboard => {
                self.requests.push(UiRequest::PasteClipboard { new_document: true, shown: false })
            }
            Action::QuitConfirm => {
                self.dialog = None;
                self.confirm_quit(e);
            }
            Action::QuitDiscard => {
                self.dialog = None;
                self.requests.push(UiRequest::Quit);
            }
            Action::Save => {
                if !self.save_page(e) {
                    self.request_save(e);
                }
            }
            Action::SaveAs if self.save_page_as(e) => {}
            Action::SaveAs => {
                self.duplicating = None;
                self.save_somewhere(e, self.format);
            }
            // an export: where it goes first, then its settings (measured)
            Action::ExportPng => {
                self.requests.push(UiRequest::ChooseExport { name: self.file_name(FileKind::Png), kind: FileKind::Png })
            }
            Action::ExportPsd => {
                self.requests.push(UiRequest::ChooseExport { name: self.file_name(FileKind::Psd), kind: FileKind::Psd })
            }
            Action::ExportPdf | Action::BatchExport => {
                // measured: .pdf opens Batch export with PDF chosen; Batch export starts on PNG
                let kind = if a == Action::ExportPdf { FileKind::Pdf } else { FileKind::Png };
                let (folder, shown) = self.batch_folder.clone().map_or((None, String::new()), |(f, s)| (Some(f), s));
                // a work's: its name the prefix, its pages' range live (measured: the manager's
                // chosen pages as the body pages, else all)
                let mut b = batch::BatchExport {
                    kind,
                    folder,
                    shown,
                    prefix: self.name.clone(),
                    waiting: false,
                    pages: None,
                    range: 0,
                    start: 1,
                    end: 1,
                    split: self.story.split,
                    cover: false,
                    comps: batch::CompExport::of(self.comp_names(e, None)),
                };
                if let Some(w) = self.story.shown_work().and_then(|id| self.story.work(id)) {
                    let count = w.work.count();
                    b.prefix = w.work.name.clone();
                    b.pages = Some(count);
                    b.cover = w.work.cover;
                    b.end = count;
                    b.comps = batch::CompExport::of(self.comp_names(e, Some(w.id)));
                    let chosen: Vec<usize> = w.work.selected.iter().copied().collect();
                    if let (Some(&a), Some(&z), story::TabKind::Manager { .. }) =
                        (chosen.first(), chosen.last(), &self.story.shown)
                    {
                        b.range = 2;
                        b.start = w.work.number(a);
                        let (s, t) = w.work.numbers(z);
                        b.end = t.unwrap_or(s);
                    }
                }
                self.dialog = Some(Dialog::BatchExport(Box::new(b)));
            }
            Action::BatchFolder => self.ask_folder(),
            Action::ShowPalette(p) => self.show_palette(e, p),
            Action::TogglePalette(p) => self.toggle_palette(e, p),
            Action::HidePalette(p) => self.hide_palette(e, p),
            Action::TakeTool(key) => self.take_bar_tool(e, t, key),
            // (the phone has no docks to stand one beside: its palette shown or hidden)
            Action::PopPalette(p) if self.mobile_shown() || self.simple => self.toggle_palette(e, p),
            Action::PopPalette(p) => self.pop_from_bar(p),
            Action::TakeColour(c) => self.set_colour(e, Rgba::from_rgb_hex(c)),
            Action::BarColour => {}
            Action::ShowMaterial(k) => {
                let palette = Palette::Material(k);
                if self.pop_from_button(palette) {
                    self.bump();
                } else if self.work.shows(palette) {
                    self.work.hide(palette);
                    self.sync_viewport(e);
                } else {
                    self.show_palette(e, palette);
                }
            }
            Action::Material(k, a) => self.material_action(e, t, k, a),
            Action::Quick(a) => self.quick_action(e, t, a),
            Action::Align(a) => self.align_action(e, a),
            Action::Auto(a) => self.auto_do(e, t, a),
            Action::Comps(a) => self.comp_do(e, a),
            Action::Search(a) => self.search_do(e, a),
            Action::PopUp(p, on) => self.set_pop_up(p, on),
            Action::PaletteDock(k) => {
                let w = &mut self.work;
                let flag = match k {
                    0 => &mut w.fixed_width,
                    1 => &mut w.fixed_height,
                    _ => &mut w.locked,
                };
                *flag = !*flag;
            }
            Action::BlendGrid(g) => {
                e.edit_colours(|c, _| {
                    let was = c.blend.grid;
                    c.blend.grid = g;
                    was != g
                });
            }
            Action::BlendLines => {
                e.edit_colours(|c, _| {
                    c.blend.lines = !c.blend.lines;
                    true
                });
            }
            Action::ApproxGrid(g) => {
                e.edit_colours(|c, _| {
                    let was = c.approx.grid;
                    c.approx.grid = g;
                    was != g
                });
            }
            Action::ApproxLines => {
                e.edit_colours(|c, _| {
                    c.approx.lines = !c.approx.lines;
                    true
                });
            }
            Action::InfoShows(k) => {
                if let Some(on) = self.info_shows.get_mut(usize::from(k)) {
                    *on = !*on;
                    self.bump();
                }
            }
            Action::ThumbSize(s) => {
                if self.thumbs != s {
                    self.thumbs = s;
                    self.bump();
                }
            }
            Action::LayerView(line) => {
                self.layer_view.choose(line);
                self.bump();
            }
            Action::PreferencesPage(n) => {
                if let Some(Dialog::Preferences { page, .. }) = self.dialog.as_mut() {
                    *page = n.min(dialog::PREFERENCE_PAGES.len() as u8 - 1);
                }
                // each page opens at its top
                self.scroll.insert(ScrollId::Preferences, 0.0);
                self.bump();
            }
            Action::PreferencesScale(i) => {
                if let Some(Dialog::Preferences { live, .. }) = self.dialog.as_mut() {
                    live.choose_scale(i);
                }
                self.field = None;
                self.bump();
            }
            Action::PreferencesScaleButton(n) => {
                if let Some(Dialog::Preferences { live, .. }) = self.dialog.as_mut() {
                    live.scale_button(n);
                }
                self.bump();
            }
            Action::TextListBackspace => {
                e.type_into_editing_text(None);
                self.sync_canvas_field(e);
            }
            Action::PreviewZoom(batch::QUALITY_POPUP) => {
                if let Some(Dialog::ExportPreview(p)) = self.dialog.as_mut() {
                    p.quality_popup = !p.quality_popup && p.quality().is_some();
                }
            }
            Action::PreviewZoom(k) => {
                let doc = e.document();
                let lift = self.dialog_lift();
                if let Some(Dialog::ExportPreview(p)) = self.dialog.as_mut() {
                    let picture = p.settings.options.out_size(doc.width, doc.height, doc.dpi);
                    let view = batch::preview_view(Dialog::ExportPreview(p.clone()).rect_in(self.area, lift));
                    let now = batch::preview_zoom(p, view, picture, self.density);
                    // measured: 100 % and the third fit both show a 72 dpi picture at 100 % (other
                    // resolutions not measured); the second fits it whole; the first turns on lit,
                    // fitting it, and off keeping the zoom
                    let dpi = p.settings.options.out_dpi(doc.dpi);
                    let steps = &e.prefs().zoom_steps;
                    p.zoom = match k {
                        0 => Some(batch::preview_step(steps, now, false)),
                        1 => Some(batch::preview_step(steps, now, true)),
                        2 => Some(1.0),
                        5 => Some(batch::preview_print_zoom(e.prefs().display_dpi, dpi)),
                        4 if p.fit_lock => Some(now),
                        _ => None,
                    };
                    if k == 4 {
                        p.fit_lock = !p.fit_lock;
                    }
                }
            }
            Action::Preferences => {
                self.dialog = Some(
                    Dialog::preferences(self.theme, self.work.kind, Some(self.size), Some(self.scaling))
                        .with_prefs(e.prefs().clone())
                        .with_fingers(t.settings.finger_drawing)
                        .with_layout(self.layout_pick()),
                )
            }
            Action::About => self.dialog = Some(Dialog::about()),
            Action::Licences => self.dialog = Some(Dialog::Licences),
            Action::ShareLog => self.requests.push(UiRequest::ShareLog),
            Action::LogOffer(share) => {
                self.log_offer = None;
                if share {
                    self.requests.push(UiRequest::ShareLog);
                }
            }
            // (where the system closes the apps, a keyboard's Ctrl+Q leaves this one open)
            Action::Quit if !self.desktop => {}
            Action::Quit => self.quit(e),
            Action::Clear => {
                // the object tool with a perspective ruler's point or guide picked and nothing
                // selected: Delete takes nothing
                let ruler = self.sub_mode(self.mode_sub) == ToolMode::Operation(0) && e.perspective_has_picks();
                // (a 3D layer's picture stays, whichever tool: its picked objects go with the object tool)
                let object = self.sub_mode(self.mode_sub) == ToolMode::Operation(0);
                if (!ruler || e.selection().is_some()) && (object || e.scene().is_none()) {
                    e.clear_layer();
                }
            }
            Action::ToDrawingColour => {
                e.to_drawing_colour();
            }
            Action::BrightnessToOpacity => {
                e.brightness_to_opacity();
            }
            Action::Fill => {
                let c = e.colour();
                e.fill_layer(c);
            }
            Action::Export(kind) if !kind.is_document() => {
                self.requests.push(UiRequest::ChooseExport { name: self.file_name(kind), kind })
            }
            Action::Export(kind) => {
                // File › Save Duplicate: a copy elsewhere, the document's own file unchanged
                self.duplicating = Some(kind);
                self.save_somewhere(e, kind);
            }
            Action::Cut => {
                if e.cut() && self.system_clipboard {
                    self.requests.push(Self::claim_clipboard(e));
                }
            }
            Action::Copy => {
                if e.copy() && self.system_clipboard {
                    self.requests.push(Self::claim_clipboard(e));
                }
            }
            // a picture copied in another app since pastes first (measured: as a new layer)
            Action::Paste if self.system_clipboard => {
                self.requests.push(UiRequest::PasteClipboard { new_document: false, shown: false })
            }
            Action::PasteShown if self.system_clipboard => {
                self.requests.push(UiRequest::PasteClipboard { new_document: false, shown: true })
            }
            Action::Paste => {
                e.paste(false);
            }
            Action::PasteShown => {
                e.paste(true);
            }
            Action::CanvasSize => {
                let (w, h) = e.canvas_size();
                self.dialog =
                    Some(Dialog::CanvasSize(dialog::CanvasSize { from: (w, h), width: w, height: h, anchor: 4 }));
            }
            Action::ImageResolution => {
                let (w, h) = e.canvas_size();
                self.dialog = Some(Dialog::Resolution(dialog::Resolution::new(w, h, e.document().dpi)));
            }
            Action::CanvasProperties => {
                self.dialog = Some(Dialog::canvas_properties(e.document(), e.lapse().mode().index()));
            }
            Action::NewPaperColour => {
                // the swatch opens the colour settings dialog, New (or Canvas Properties) shown again
                // when it closes
                if let Some(Dialog::NewCanvas(n)) = &self.dialog {
                    let start = n.paper_colour;
                    let back = self.dialog.take().map(Box::new);
                    self.dialog = Some(Dialog::ColourPick(Box::new(dialog::ColourPick::new(
                        start,
                        ColourTarget::NewPaper,
                        back,
                    ))));
                }
            }
            Action::PaperColour => self.open_paper_colour(e),
            Action::LapseRecord => self.toggle_lapse(e),
            Action::LapseExport => self.ask_lapse_export(e),
            Action::FoilLayer => self.open_foil(e),
            Action::FoilColour => self.foil_colour(),
            Action::TurnCanvas(i) => {
                // measured: asked first when text layers would become raster layers
                if e.turn_asks() {
                    self.dialog = Some(Dialog::TurnAsk(i));
                } else if let Some(t) = craftstudiopaint_engine::canvas::Turn::ALL.get(usize::from(i)) {
                    e.turn_canvas(*t);
                }
            }
            Action::MatchSource(i) => {
                if let Some(Dialog::Adjust(a)) = self.dialog.as_mut() {
                    a.options[0] = usize::from(i);
                }
                self.adjust_preview(e);
            }
            Action::MatchAdd => self.ask_picture(importing::PictureFor::Match, UiRequest::OpenMatchPicture),
            Action::WatermarkPicture => {
                self.ask_picture(importing::PictureFor::Watermark, UiRequest::OpenPicture);
            }
            Action::Import(from) => self.import_from(from),
            Action::ExportPhoto => self.export_photo(),
            Action::ShareCanvas => self.share_canvas(),
            Action::MatchDelete => {
                let chosen = match self.dialog.as_ref() {
                    Some(Dialog::Adjust(a)) if a.kind == adjust::AdjustKind::ColorMatch => a.options[0],
                    _ => return,
                };
                if self.match_pictures.len() > 1 && chosen < self.match_pictures.len() {
                    self.match_pictures.remove(chosen);
                    let sources = std::sync::Arc::new(self.match_sources(e));
                    if let Some(Dialog::Adjust(a)) = self.dialog.as_mut() {
                        a.options[0] = chosen.min(sources.pictures.len() - 1);
                        a.sources = Some(sources);
                    }
                    self.adjust_preview(e);
                }
            }
            Action::GridSettings => {
                self.dialog = Some(Dialog::GridSettings(dialog::GridSettings::of(e.grid())));
            }
            Action::GridSaveDefault => {
                // measured: nothing asked, the values stay and the button greys again
                if let Some(Dialog::GridSettings(d)) = &mut self.dialog {
                    d.changed = false;
                    self.grid_default = Some(d.clone());
                }
            }
            Action::DivideEqually => {
                if e.document().frame_folder_of(e.layer()).is_some() {
                    self.dialog = Some(Dialog::DivideEqually(dialog::DivideEqually::default()));
                }
            }
            Action::DialogReset => {
                if let Some(Dialog::CanvasSize(c)) = self.dialog.as_mut() {
                    (c.width, c.height, c.anchor) = (c.from.0, c.from.1, 4);
                }
            }
            Action::FlipVertical => e.flip_vertical(),
            Action::FitNavigator => e.fit(),
            Action::SubZoomIn | Action::SubZoomOut => self.sub_view.zoom_step(a == Action::SubZoomIn, None),
            Action::SubFit => {
                self.sub_view.toggle_fit();
                e.mark_settings_changed();
            }
            Action::SubRotateLeft => self.sub_view.turn(-crate::subview::TURN_STEP),
            Action::SubRotateRight => self.sub_view.turn(crate::subview::TURN_STEP),
            Action::SubResetRotation => self.sub_view.reset_turn(),
            Action::SubTurnTo(deg) => {
                let now = self.sub_view.angle;
                self.sub_view.turn(f32::from(deg) - now);
            }
            Action::SubFlipHorizontal | Action::SubFlipVertical => {
                self.sub_view.flip(a == Action::SubFlipHorizontal);
            }
            Action::SubEyedropper => {
                self.sub_view.eyedropper = !self.sub_view.eyedropper;
                e.mark_settings_changed();
            }
            Action::SubPrevious | Action::SubNext => {
                self.sub_view.step(a == Action::SubNext);
                e.mark_settings_changed();
            }
            Action::SubList => {
                self.sub_view.list_open = !self.sub_view.list_open && self.sub_view.picture().is_some();
            }
            Action::SubImport => {
                // read: the Sub View's filter takes .clip documents too
                self.ask_picture(importing::PictureFor::SubView, UiRequest::OpenMatchPicture);
            }
            Action::SubOpen => {
                // measured: the picture opened as a document of its own
                self.open_sub_view_picture = self.sub_view.picture().is_some();
            }
            Action::SubClear => {
                // with the image list's checkboxes showing, the ticked pictures (measured: the foot's
                // Clear); else the one shown
                if self.sub_view.list_open && self.sub_view.checking {
                    self.sub_view.clear_checked();
                } else {
                    self.sub_view.clear();
                }
                e.mark_settings_changed();
            }
            Action::SubChecking => self.sub_view.toggle_checking(),
            Action::PickWay(k) => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    c.way = k.min(4);
                }
            }
            Action::PickAxis(k) => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    c.axis = k.min(8);
                }
            }
            Action::PickDropper => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    c.dropper = !c.dropper;
                }
            }
            Action::PickStepper(k) => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    let steps = dialog::ColourPick::steps(usize::from(k));
                    c.stepper = if steps && c.stepper != Some(k) { Some(k) } else { None };
                }
            }
            Action::PickStepBy(k, by) => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    c.step_number(usize::from(k), i32::from(by));
                }
            }
            Action::SubCheckAll => {
                if self.sub_view.checking {
                    self.sub_view.check_all();
                }
            }
            Action::Zoom200 => {
                let c = e.view_centre();
                e.zoom_to(2.0, c);
            }
            Action::RotateTo(deg) => {
                let now = e.rotation_degrees();
                e.rotate_by(f32::from(deg) - now);
            }
            // the tablet app asks first (measured)
            Action::Layer(LayerAction::Delete) if self.work.app && !self.simple => {
                // unless "Do not show again" was ticked (a preference, kept)
                if e.can_delete_layer() {
                    if e.prefs().ask_delete_layer {
                        self.dialog = Some(Dialog::DeleteLayerAsk { never: false });
                    } else {
                        layers::layer_action(e, LayerAction::Delete);
                    }
                }
            }
            // onto a layer with a mask it asks what becomes of the mask (read)
            Action::Layer(LayerAction::MergeDown) if e.merge_asks_mask() => {
                self.dialog = Some(Dialog::MergeMaskAsk);
            }
            Action::Layer(l) => {
                layers::layer_action(e, l);
                if self.simple && l == LayerAction::Delete {
                    // the settings card goes with its layer
                    self.card = simple::Card::None;
                }
                if l == LayerAction::NewText {
                    // its text is typed in the layer properties
                    if let Some((side, c, b, tab)) = self.work.find(Palette::LayerProperty)
                        && let Some(col) = self.work.column_mut(side, c)
                    {
                        col.collapsed = false;
                        if let Some(booth) = col.booths.get_mut(b as usize) {
                            booth.front = tab as usize;
                        }
                    }
                    self.sync_viewport(e);
                }
            }
            Action::TouchGestures => t.settings.finger_drawing = !t.settings.finger_drawing,
            Action::SwapColours => {
                e.swap_colours();
            }
            Action::ClearColour => {
                let on = !e.clear_colour();
                e.set_clear_colour(on);
            }
            Action::ResetLayout => {
                self.work = self.first_workspace(self.work.kind);
                // (no registered one is shown any more: GUESS)
                self.workspaces.current = None;
                self.sync_viewport(e);
            }
            Action::Theme(k) => {
                self.theme = k;
                e.mark_changed();
            }
            Action::Layout(k) => {
                self.choose_layout(LayoutChoice::showing(k, self.layouts.auto()));
                self.switch_layout(e, k, true);
            }
            Action::SimpleMode(on) => {
                let animates = self.simple_animates && self.card == simple::Card::SwitchAsk;
                self.keep_never_ask();
                self.set_simple(e, on);
                if animates && !on {
                    self.animate_shown(e);
                }
                // the edge keyboard's keys let go with it (ours)
                if on {
                    self.edge.clear();
                    t.set_edge_keys(e, crate::touch::HeldKeys::default());
                }
            }
            Action::SimpleSwitch | Action::SimpleAnimation => {
                self.menu = None;
                self.simple_animates = a == Action::SimpleAnimation;
                if self.simple_switch_asks {
                    self.simple_never_ask = false;
                    self.card = simple::Card::SwitchAsk;
                } else {
                    self.set_simple(e, false);
                    if self.simple_animates {
                        self.animate_shown(e);
                    }
                }
            }
            Action::SimpleNeverAsk => self.simple_never_ask = !self.simple_never_ask,
            Action::SimpleMenu => {
                self.card = simple::Card::None;
                let at = if self.simple_phone() {
                    simple::phone::menu_button(self.area)
                } else {
                    simple::top_right(self.area, 0)
                };
                self.toggle_menu(SIMPLE_MENU, at);
            }
            Action::SimpleLayerMenu => {
                self.toggle_menu(SIMPLE_LAYER_MENU, simple::layer_menu_anchor(self));
            }
            Action::SimpleTool(i) => self.simple_tool(e, t, i),
            Action::SimpleColour(i) => {
                let drawn = if e.clear_colour() { 2 } else { u8::from(self.sub_active) };
                if i == drawn && i < 2 {
                    self.card =
                        if self.card == simple::Card::Colour { simple::Card::None } else { simple::Card::Colour };
                } else {
                    self.card = simple::Card::None;
                    e.set_clear_colour(i == 2);
                    if i < 2 {
                        self.set_sub_active(e, i == 1);
                    }
                }
            }
            Action::SimpleCategory(slot) => {
                self.select_slot(e, t, slot);
                self.scroll.insert(ScrollId::SimpleBrushes, simple::scroll_to_chosen(self, e));
            }
            Action::SimpleSub(group, i) => {
                self.activate(e, t, Hit::Group(group));
                self.activate(e, t, Hit::SubTool(i));
            }
            Action::SimpleFoot(i) => self.simple_foot(e, t, i),
            Action::SimpleSlot(slot) => self.simple_take(e, t, slot),
            Action::SimpleFilters => {
                self.card = simple::Card::None;
                let foot = simple::phone::foot_rect(self.area);
                // (at the foot of the screen, by the thumb: ours)
                self.toggle_menu(simple::FILTER_MENU, R::new(foot.x, self.area.bottom(), 1.0, 1.0));
            }
            Action::SimpleCloseCard => {
                self.keep_never_ask();
                self.card = simple::Card::None;
            }
            Action::SimpleColourTab(i) => self.simple_colour_tab = i.min(1),
            Action::SimpleRgb(on) => self.simple_rgb = on,
            Action::SimpleStart => {
                self.menu = None;
                self.scroll.remove(&ScrollId::SimpleStart);
                self.card = simple::Card::Start;
            }
            Action::SimpleStartTab(i) => self.simple_start_tab = i.min(simple::START_TABS.len() as u8 - 1),
            Action::SimpleTile(i) => self.simple_replace(e, Pending::Tile(i)),
            Action::SimpleFoldLayers => self.simple_layers_folded = !self.simple_layers_folded,
            Action::SelectAll => {
                e.select_all();
            }
            Action::Deselect => {
                e.deselect();
            }
            Action::Reselect => {
                e.reselect();
            }
            Action::InvertSelection => {
                e.invert_selection();
            }
            Action::NewPerspectiveRuler => {
                self.dialog = Some(Dialog::Perspective { points: 3, new_layer: true });
            }
            Action::New3dLayer => {
                e.add_3d_layer();
            }
            Action::AddPrimitive(p) => {
                e.add_primitive(p);
            }
            Action::NewFrameFolder => {
                self.dialog = Some(Dialog::FrameFolder(dialog::FrameFolder {
                    name: e.next_frame_name(),
                    draw: true,
                    width: craftstudiopaint_engine::frames::DEFAULT_WIDTH,
                }));
            }
            Action::ExpandSelection => {
                if e.selection().is_some() {
                    self.dialog = Some(Dialog::Selection(self.selection_dialog(e, false)));
                }
            }
            Action::LinesTones => {
                // measured: the Lines page at first, Preview off
                if e.document().layer(e.layer()).is_some_and(|l| !l.is_folder()) {
                    let mut d = linetone::LinesTones::new(self.line_tone);
                    d.presets = self.line_tone_presets.clone();
                    self.dialog = Some(Dialog::LinesTones(Box::new(d)));
                }
            }
            Action::ColourGamut => {
                self.dialog = Some(Dialog::ColourGamut(dialog::ColourGamut { steps: 0, popup: None, ..self.gamut }));
            }
            Action::ShrinkSelection => {
                if e.selection().is_some() {
                    self.dialog = Some(Dialog::Selection(self.selection_dialog(e, true)));
                }
            }
            Action::OutlineSelection => {
                if e.selection().is_some() {
                    self.dialog = Some(Dialog::Outline(self.outline));
                }
            }
            Action::BlurBorder => {
                if e.selection().is_some() {
                    // read: the kept width shown in the preferences' unit, else the first
                    let unit = e.prefs().length_unit;
                    let dpi = e.document().dpi as f32;
                    let w = self.blur.map_or(dialog::first_selection_width(unit), |(w, kept)| {
                        dialog::kept_selection_width(w, kept, unit, true, dpi)
                    });
                    self.dialog = Some(Dialog::BlurBorder(w, unit, None));
                }
            }
            Action::OutputCurve => {
                if let Some(craftstudiopaint_engine::optools::OpSettings::Fill(f)) = e.tools().op() {
                    self.dialog = Some(Dialog::OutputCurve(output_curve::OutputCurve::new(&f.graph)));
                }
            }
            Action::ClearOutside => {
                e.clear_selected(true);
            }
            Action::CutPaste => {
                e.paste_selected(true);
            }
            Action::CopyPaste => {
                e.paste_selected(false);
            }
            Action::ToneFromSelection => {
                e.tone_from_selection();
            }
            Action::QuickMask => {
                e.toggle_quick_mask();
            }
            Action::ToSelectionLayer => {
                e.to_selection_layer();
            }
            Action::SelectionFromLayer => {
                e.selection_layer_to_selection();
            }
            // read: the object tool taken first, then the lines picked
            Action::SelectVectors(whole) => {
                if e.can_select_vectors() {
                    let object = palettes::SLOTS.iter().position(|s| s.mode == ToolMode::Operation(0));
                    if let Some(i) = object.and_then(|i| u8::try_from(i).ok())
                        && !(self.slot == i && self.mode_sub == 0)
                    {
                        self.select_slot(e, t, i);
                    }
                    e.select_vectors(whole);
                }
            }
            Action::FoldBar => self.bar_folded = !self.bar_folded,
            // the canvas keeps its zoom, its middle staying in the canvas window's (measured: the canvas
            // at 100 %, centred in the wider window; 23.5 px higher without the command bar)
            Action::HidePalettes => {
                self.work.toggle_palettes();
                e.set_viewport_keeping_view(self.viewport());
            }
            Action::CommandBar => {
                self.work.command_bar = !self.work.command_bar;
                e.set_viewport_keeping_view(self.viewport());
            }
            Action::ScrollBar => {
                self.work.scroll_bar = !self.work.scroll_bar;
                e.set_viewport_keeping_view(self.viewport());
            }
            // measured: the title bar hidden, then the menu bar too, then both back (where the system
            // draws the title bar: the menu bar hidden and back)
            Action::HideTitleBar => {
                self.work.bars_hidden = match (self.work.bars_hidden, self.own_title_bar) {
                    (0, true) => 1,
                    (0, false) | (1, _) => 2,
                    _ => 0,
                };
                e.set_viewport_keeping_view(self.viewport());
            }
            Action::WindowMinimise => self.requests.push(UiRequest::Window { op: WindowOp::Minimise }),
            Action::WindowMaximise => self.requests.push(UiRequest::Window { op: WindowOp::ToggleMaximise }),
            Action::WindowClose => self.quit(e),
            Action::SelectionLauncher => self.selection_launcher = !self.selection_launcher,
            Action::SelectionBorder => self.selection_border = !self.selection_border,
            Action::TextLauncher => self.text_launcher = !self.text_launcher,
            Action::ObjectLauncher => self.object_launcher = !self.object_launcher,
            Action::RulerBar => {
                // the canvas window loses the bars' strip, the view keeping its middle (measured)
                self.ruler_bar = !self.ruler_bar;
                e.set_fit_margin(self.fit_margin());
                e.set_viewport_keeping_view(self.viewport());
            }
            Action::AlwaysTabs => {
                self.work.always_tabs = !self.work.always_tabs;
                e.set_viewport_keeping_view(self.viewport());
            }
            Action::CropToSelection => {
                if e.crop_to_selection() {
                    self.images.clear();
                    self.sync_viewport(e);
                    e.fit();
                }
            }
            Action::TextDone => {
                self.field = None;
                e.text_commit();
            }
            Action::TextCancel => {
                self.field = None;
                e.text_cancel();
            }
            // the vector conversion's settings: OK keeps them, Cancel drops them, and Convert
            // Layer shows again
            Action::DialogOk | Action::DialogCancel if matches!(&self.dialog, Some(Dialog::ConvertLayer(c)) if c.vector_open.is_some()) =>
            {
                if let Some(Dialog::ConvertLayer(c)) = self.dialog.as_mut() {
                    if let (Action::DialogOk, Some(v)) = (a, c.vector_open) {
                        c.vector = v;
                        self.vector_conversion = v;
                    }
                    c.vector_open = None;
                }
                self.field = None;
            }
            Action::DialogOk => self.dialog_ok(e),
            Action::ReadingDelete => {
                if matches!(self.dialog, Some(Dialog::Reading { .. })) {
                    self.dialog = None;
                    self.field = None;
                    e.set_editing_reading("");
                }
            }
            Action::DialogCancel => self.close_dialog(e),
            Action::Adjust(kind) => self.adjust(e, kind),
            Action::AdjustReset => {
                if let Some(Dialog::Adjust(a)) = self.dialog.as_mut() {
                    a.reset();
                }
                self.adjust_preview(e);
            }
            Action::MapNode(_) | Action::MapFlip | Action::MapDelete | Action::MapPreset(_) | Action::MapColour(_) => {
                // the node's colour: the main or sub drawing colour as they are, or the one it
                // shows as its own
                let colour = |c: Rgba| {
                    let h = c.rgb_hex();
                    [(h >> 16) as u8, (h >> 8) as u8, h as u8]
                };
                let (main, sub) = (colour(e.colour()), colour(e.sub_colour()));
                if let Some(Dialog::Adjust(d)) = self.dialog.as_mut() {
                    match a {
                        Action::MapNode(next) => d.map_next(next),
                        Action::MapFlip => d.map_flip(),
                        Action::MapDelete => d.map_delete(),
                        Action::MapPreset(i) => d.map_preset(usize::from(i)),
                        Action::MapColour(k) => d.map_colour(k, if k == 1 { sub } else { main }),
                        _ => {}
                    }
                }
                self.adjust_preview(e);
            }
            Action::MapSpecify => {
                // Specified color's swatch: the colour settings dialog on the node's colour, the
                // gradient's dialog shown again when it closes; greyed (nothing) unless the node
                // has a colour of its own
                if matches!(&self.dialog, Some(Dialog::Adjust(d)) if !d.own_colour()) {
                    return;
                }
                if let Some(Dialog::Adjust(d)) = self.dialog.take() {
                    let start = d.map_shown();
                    self.dialog = Some(Dialog::ColourPick(Box::new(dialog::ColourPick::new(
                        start,
                        ColourTarget::GradientNode,
                        Some(Box::new(Dialog::Adjust(d))),
                    ))));
                }
            }
            Action::MapDropper => {
                if let Some(Dialog::Adjust(d)) = self.dialog.as_mut() {
                    d.dropper = !d.dropper && d.own_colour();
                }
            }
            Action::GradientOpen => self.bar_open = !self.bar_open,
            Action::GradientFlip => {
                if let Some(craftstudiopaint_engine::optools::OpSettings::Gradient(g)) = e.tools_mut().op_mut() {
                    g.flip();
                }
            }
            // Advanced Settings...: Edit gradient on the tool's nodes
            Action::GradientEdit => {
                if let Some(craftstudiopaint_engine::optools::OpSettings::Gradient(g)) = e.tools().op() {
                    let d = adjust::AdjustDialog::for_tool(g.clone(), e.colour(), e.sub_colour());
                    self.dialog = Some(Dialog::Adjust(Box::new(d)));
                }
            }
            Action::BorderMainColour => {
                let c = e.colour();
                e.set_border_colour(c);
            }
            Action::ToneReflectOpacity => {
                if let Some(t) = e.document().layer(e.layer()).and_then(|l| l.tone) {
                    e.set_tone_reflects_opacity(!t.reflect_opacity);
                }
            }
            Action::ExpressionShows(k) => {
                e.toggle_expression_shows(k);
            }
            Action::Transform(7) => {
                if !e.transform_begin_mesh() {
                    self.tell("There is nothing to transform on this layer.".to_owned());
                }
            }
            Action::Transform(10) => {
                if !e.transform_begin_puppet() {
                    self.tell("There is nothing to transform on this layer.".to_owned());
                }
            }
            // the canvas's menu's control point and perspective ruler lines, where it was opened
            Action::CanvasPoint(k) => {
                if let Some(at) = self.canvas_at {
                    e.menu_point(at, k);
                }
            }
            Action::CanvasPerspective(k) => {
                if let Some(at) = self.canvas_at {
                    e.menu_perspective(at, k);
                }
            }
            // the canvas's menu while a transform is under way: its mode lines change the mode
            Action::Transform(k @ (0 | 3..=6 | 8 | 9)) if e.transforming() => {
                e.set_transform_mode(crate::editor::transforming::TransformMode::of_menu(k).unwrap_or_default());
            }
            Action::Transform(k) => {
                if !e.transform_begin((k == 1, k == 2)) {
                    self.tell("There is nothing to transform on this layer.".to_owned());
                } else if let Some(mode) = crate::editor::transforming::TransformMode::of_menu(k) {
                    // Scale, Rotate, Free Transform, Distort, Skew, Perspective
                    e.set_transform_mode(mode);
                }
            }
            Action::TransformOk => {
                e.transform_commit();
            }
            Action::TransformCancel => {
                e.transform_cancel();
            }
            Action::TransformReset => e.transform_set(|p, _, _| *p = Placement::new(p.from)),
            Action::TransformFlip(down) => e.transform_flip(down),
            Action::DialogDiscard => {
                // the question whether to save over a preset of New's: its Change name
                if let Some(Dialog::NewCanvas(n)) = self.dialog.as_mut() {
                    if let Some(done) = n.preset_rename() {
                        self.new_preset_done(done);
                    }
                    return;
                }
                match self.dialog.take() {
                    Some(Dialog::SavePrompt { then, .. }) => self.proceed(e, then),
                    Some(Dialog::ChangedOutside { work, .. }) => self.overwrite_changed(e, work),
                    Some(Dialog::MergeMaskAsk) => {
                        e.merge_down_keeping(true);
                    }
                    _ => {}
                }
            }
            Action::DialogSwap => {
                if let Some(d) = self.dialog.as_mut() {
                    d.swap();
                }
            }
            Action::EditText => {
                let text = self.field_text(e, FieldId::LayerText);
                self.field = Some((FieldId::LayerText, text));
            }
            Action::ResetSubTool => e.tools_mut().reset_sub_tool(),
            Action::Advanced => {
                self.advanced = match self.advanced {
                    Some(_) => None,
                    None => Some(advanced::Advanced::new(self.area)),
                };
            }
            Action::AdvancedClose => self.advanced = None,
            Action::PenPressure(a) => self.pen_pressure_act(e, t, a),
            Action::Shortcuts(a) => self.shortcut_act(e, a),
            Action::SnapRulers => e.set_snap_rulers(!e.snap_rulers()),
            Action::SnapSpecial => e.set_snap_special(!e.snap_special()),
            Action::SnapGrid => e.set_snap_grid(!e.snap_grid()),
            Action::SnapGuides => e.set_snap_guides(!e.snap_switches().guides),
            Action::SnapCanvas => e.set_snap_canvas(!e.snap_switches().canvas),
            // measured: with no display resolution set it asks first; with one, an inch of the picture
            // takes an inch of the screen
            Action::PrintSize => match e.prefs().display_dpi {
                Some(dpi) => {
                    let c = e.view_centre();
                    e.zoom_to(dpi / e.document().dpi.max(1) as f32, c);
                }
                None => self.dialog = Some(Dialog::PrintSizeAsk),
            },
            Action::Grid => e.set_grid_shown(!e.grid().shown),
            Action::DynamicsClose => self.dynamics = None,
            Action::TargetsClose => self.targets = false,
            Action::NewCorrection(kind) => {
                let at = self.adjust_at.get(&kind).copied().unwrap_or((0.0, 0.0));
                let dialog = adjust::AdjustDialog::new(kind, at, None);
                if let crate::editor::adjusting::Change::Correction(c) = dialog.change() {
                    if !kind.has_dialog() {
                        e.add_correction_layer(c);
                    } else if e.correction_layer_begin(c) {
                        self.dialog = Some(Dialog::Adjust(Box::new(dialog)));
                        self.adjust_preview(e);
                    }
                }
            }
            Action::AskReset => {
                self.dialog = Some(Dialog::Confirm {
                    delete: false,
                    name: e.tools().sub_tool().name.clone(),
                    several: Vec::new(),
                });
            }
            Action::AskDelete => {
                // with several rows ticked (Select with checkbox) they all go (the official guide:
                // several chosen sub tools are deleted together)
                let ticked = self.ticked_sub_tools(e);
                if self.can_delete_sub_tools(e) {
                    let several = if ticked.len() > 1 { ticked } else { Vec::new() };
                    self.dialog =
                        Some(Dialog::Confirm { delete: true, name: e.tools().sub_tool().name.clone(), several });
                }
            }
            Action::SubToolChecks => {
                let on = !e.prefs().sub_tool_checks;
                e.set_prefs(crate::prefs::Prefs { sub_tool_checks: on, ..e.prefs().clone() });
                e.mark_settings_changed();
                self.sub_ticks.1.clear();
            }
            Action::SaveSubToolDefault => e.tools_mut().save_as_default(),
            Action::ImportSubTool => self.requests.push(UiRequest::ImportSubTool),
            Action::ConvertLayer => {
                // measured: the name the layer's with " 2", a raster layer, colour, normal
                if let Some(l) = e.document().layer(e.layer()).filter(|l| !l.is_folder()) {
                    self.dialog = Some(Dialog::ConvertLayer(dialog::ConvertLayer {
                        name: format!("{} 2", l.name),
                        kind: 0,
                        expression: 0,
                        blend: 0,
                        keep: false,
                        vector: self.vector_conversion,
                        vector_open: None,
                    }));
                    self.field = Some((FieldId::DialogName, self.field_text(e, FieldId::DialogName)));
                }
            }
            Action::ColourName => {
                // measured: opens holding the chosen tile's name; all of it selected, as the layer
                // name's is (ours: not measured here)
                let name = e.colours().chosen.and_then(|i| {
                    let set = e.colours().set()?;
                    (i < set.colours.len()).then(|| set.tile_name(i).unwrap_or_default().to_owned())
                });
                if let Some(name) = name {
                    self.dialog = Some(Dialog::ColourName(name));
                    self.field = Some((FieldId::DialogName, self.field_text(e, FieldId::DialogName)));
                    self.field_selected.clone_from(&self.field);
                }
            }
            Action::LayerName => {
                // measured: opens holding the chosen layer's name, all of it selected
                if let Some(l) = e.document().layer(e.layer()) {
                    self.dialog = Some(Dialog::LayerName(l.name.clone()));
                    self.field = Some((FieldId::DialogName, self.field_text(e, FieldId::DialogName)));
                    self.field_selected.clone_from(&self.field);
                }
            }
            Action::ConvertVectorSettings => {
                if let Some(Dialog::ConvertLayer(c)) = self.dialog.as_mut() {
                    c.vector_open = Some(c.vector);
                    self.field = None;
                }
            }
            Action::ExportToolGroup => {
                if e.tools().op().is_none() {
                    // measured: separate files chosen at first
                    self.dialog = Some(Dialog::ExportTools { as_group: false });
                }
            }
            Action::RenameGroup => {
                // opens holding the group's name, all of it selected (ours, as Change Layer Name)
                if let Some(g) = e.tools().group() {
                    self.dialog = Some(Dialog::GroupName(g.name.clone()));
                    self.field = Some((FieldId::DialogName, self.field_text(e, FieldId::DialogName)));
                    self.field_selected.clone_from(&self.field);
                }
            }
            Action::AskDeleteGroup => {
                if e.tools().can_delete_group()
                    && let Some(g) = e.tools().group()
                {
                    self.dialog = Some(Dialog::DeleteGroupAsk(g.name.clone()));
                }
            }
            Action::LockSubTools => {
                // the ticked rows locked together, or unlocked when they all are (as the line's tick)
                let ticked = self.ticked_sub_tools(e);
                let on = !self.all_ticked_locked(e);
                e.tools_mut().lock_sub_tools(&ticked, on);
            }
            Action::RegisterToolMaterial => {
                if e.tools().op().is_none() {
                    let name = e.tools().sub_tool().name.clone();
                    self.dialog =
                        Some(Dialog::RegisterMaterial(tool_materials::RegisterMaterial { name, picture: None }));
                    self.field = Some((FieldId::DialogName, self.field_text(e, FieldId::DialogName)));
                    self.field_selected.clone_from(&self.field);
                }
            }
            Action::AddTool => {
                let names = self.tool_materials.iter().map(|m| m.name.clone()).collect();
                self.dialog = Some(Dialog::AddTool(tool_materials::AddTool { names, chosen: None }));
            }
            Action::ModifierKeys(tool_page) => {
                let d = modifier_keys::ModifierKeysDialog::open(e, t.mode, tool_page);
                self.menu = None;
                self.dialog = Some(Dialog::ModifierKeys(Box::new(d)));
                self.scroll.insert(ScrollId::ModifierKeys, 0.0);
            }
            Action::LockSubTool => {
                if let Some(i) = e.tools().group().map(|g| g.selected) {
                    let on = !e.tools().sub_tool().is_locked();
                    e.tools_mut().lock_sub_tools(&[i], on);
                }
            }
            Action::AddFromDefault => {
                // the group in hand's default group shown first (ours)
                let groups = e.tools().default_sub_tools();
                let origin = e.tools().group().map(|g| g.origin.clone()).unwrap_or_default();
                let group = groups.iter().position(|g| g.0 == origin).unwrap_or(0);
                if !groups.is_empty() {
                    self.dialog = Some(Dialog::AddDefault(tool_materials::AddDefault { groups, group, chosen: None }));
                }
            }
            Action::DefaultSubTool(i) => {
                if let Some(Dialog::AddDefault(a)) = self.dialog.as_mut()
                    && usize::from(i) < a.names().len()
                {
                    a.chosen = Some(usize::from(i));
                }
            }
            Action::CreateCustomTool => {
                if e.tools().op().is_none() {
                    let mut t = self.tool_props(e, false);
                    t.create = true;
                    t.name = e.tools().free_name(tool_materials::CUSTOM_NAME);
                    t.colour = None;
                    t.output = tool_materials::CUSTOM_OUTPUTS.first().copied().unwrap_or(t.output);
                    self.dialog = Some(Dialog::ToolProps(t));
                    self.field = Some((FieldId::DialogName, self.field_text(e, FieldId::DialogName)));
                    self.field_selected.clone_from(&self.field);
                }
            }
            Action::ModifierKeysPage(tool_page) => {
                if let Some(Dialog::ModifierKeys(m)) = self.dialog.as_mut() {
                    m.tool_page = tool_page;
                }
            }
            Action::ModifierKeysReset => {
                if let Some(Dialog::ModifierKeys(m)) = self.dialog.as_mut() {
                    m.asking = true;
                }
            }
            Action::ModifierKeysRefine(bits) => {
                if let Some(Dialog::ModifierKeys(m)) = self.dialog.as_mut() {
                    m.refine_toggle(bits);
                    // the narrowed list from its top
                    self.scroll.insert(ScrollId::ModifierKeys, 0.0);
                }
            }
            Action::ModifierKeysResetAnswer(reset) => {
                if let Some(Dialog::ModifierKeys(m)) = self.dialog.as_mut() {
                    if reset {
                        m.reset();
                    }
                    m.asking = false;
                }
            }
            Action::ModifierKeysDetail(row) => {
                if let Some(Dialog::ModifierKeys(m)) = self.dialog.as_mut() {
                    if row == modifier_keys::SELECT_TOOL {
                        m.open_detail(None, crate::modkeys::Line::Tool);
                    } else if let Some(keys) = crate::modkeys::ROWS.get(usize::from(row)).copied() {
                        let line = m.line(keys);
                        m.open_detail(Some(row), line);
                    }
                    self.scroll.insert(ScrollId::ModifierKeysTools, 0.0);
                }
            }
            Action::ModifierKeysDetailItem(i) => {
                if let Some(Dialog::ModifierKeys(m)) = self.dialog.as_mut() {
                    m.detail_tick(usize::from(i));
                }
            }
            Action::ModifierKeysDetailOpen(i) => {
                if let Some(Dialog::ModifierKeys(m)) = self.dialog.as_mut() {
                    m.detail_open(usize::from(i));
                }
            }
            Action::ModifierKeysDetailAnswer(ok) => {
                if let Some(Dialog::ModifierKeys(m)) = self.dialog.as_mut() {
                    m.detail_answer(ok);
                }
            }
            Action::ToolMaterial(i) => {
                if let Some(Dialog::AddTool(a)) = self.dialog.as_mut()
                    && usize::from(i) < a.names.len()
                {
                    a.chosen = Some(usize::from(i));
                }
            }
            Action::ExportSubTool => {
                if e.tools().op().is_none() {
                    let name = format!("{}.{}", e.tools().sub_tool().name, crate::sut::EXTENSION);
                    self.requests.push(UiRequest::ExportSubTool { name });
                }
            }
            Action::DuplicateSubTool | Action::ToolProperties => {
                let duplicate = a == Action::DuplicateSubTool;
                self.dialog = Some(Dialog::ToolProps(self.tool_props(e, duplicate)));
                self.field = Some((FieldId::DialogName, self.field_text(e, FieldId::DialogName)));
            }
            Action::ColourAdd => {
                e.edit_colours(|c, main| c.add(main));
            }
            Action::ColourSetImport => self.requests.push(UiRequest::ImportColourSet),
            Action::ColourSetExport => {
                if let Some(s) = e.colours().set() {
                    self.requests
                        .push(UiRequest::ExportColourSet { name: format!("{}.{}", s.name, crate::cls::EXTENSION) });
                }
            }
            Action::ColourReplace => {
                e.edit_colours(|c, main| c.replace(main));
            }
            Action::ColourDelete => {
                e.edit_colours(|c, _| c.delete());
            }
            Action::HistoryToSet => {
                let made = e.edit_colours(|c, _| {
                    let n = (1..).find(|n| !c.sets.iter().any(|s| s.name == format!("Color set {n}"))).unwrap_or(1);
                    c.history_to_set(&format!("Color set {n}"))
                });
                if made {
                    self.show_palette(e, Palette::ColourSet);
                }
            }
            Action::ClearHistory => {
                e.edit_colours(|c, _| c.clear_history());
            }
            Action::ShowColourSet(n) => {
                e.edit_colours(|c, _| c.show_set(usize::from(n)));
            }
            Action::PickScreenColour => {
                self.screen_pick = Some(ScreenPick::default());
                self.tip = None;
                self.tip_shown = false;
                let (x, y) = self.pointer_at;
                self.screen_pick_follow(e, x * self.density, y * self.density);
            }
            Action::WorkspaceRegister
            | Action::WorkspaceManage
            | Action::WorkspaceImportSettings
            | Action::WorkspaceReload
            | Action::WorkspaceLoad(_)
            | Action::WorkspaceImport
            | Action::WorkspaceExport
            | Action::WorkspaceDelete
            | Action::WorkspaceRename => self.workspace_action(e, a),
            Action::ColourSetsDialog => {
                self.dialog = Some(Dialog::ColourSets(dialog::ColourSets { colours: e.colours().clone(), drag: None }));
            }
            Action::ColourSetsNew
            | Action::ColourSetsStandard
            | Action::ColourSetsDuplicate
            | Action::ColourSetsDelete
            | Action::ColourSetsRename => {
                if let Some(Dialog::ColourSets(d)) = self.dialog.as_mut() {
                    let c = &mut d.colours;
                    match a {
                        Action::ColourSetsNew => {
                            let n =
                                (1..).find(|n| !c.sets.iter().any(|s| s.name == format!("Color set {n}"))).unwrap_or(1);
                            c.new_set(&format!("Color set {n}"));
                        }
                        Action::ColourSetsStandard => c.add_basic_set(),
                        Action::ColourSetsDuplicate => {
                            c.duplicate_set();
                        }
                        Action::ColourSetsDelete => {
                            c.delete_set();
                        }
                        _ => {
                            let name = c.set().map_or(String::new(), |s| s.name.clone());
                            self.field = Some((FieldId::DialogName, name));
                        }
                    }
                }
            }
            Action::IconMainColour => {
                // the swatch opens the colour settings dialog (measured), the properties shown
                // again when it closes
                if let Some(Dialog::ToolProps(t)) = self.dialog.take() {
                    let start = t.colour.unwrap_or(t.swatch);
                    let back = Some(Box::new(Dialog::ToolProps(t)));
                    self.dialog = Some(Dialog::ColourPick(Box::new(dialog::ColourPick::new(
                        start,
                        ColourTarget::IconColour,
                        back,
                    ))));
                }
            }
            Action::PrefChecker(k) => {
                // a well opens the colour settings dialog, Preferences shown again when it closes
                if let Some(Dialog::Preferences { live, .. }) = &self.dialog {
                    let start = live.prefs.checker.get(usize::from(k)).copied().unwrap_or(0xFF_FFFF);
                    let back = self.dialog.take().map(Box::new);
                    self.dialog = Some(Dialog::ColourPick(Box::new(dialog::ColourPick::new(
                        start,
                        ColourTarget::Checker(k),
                        back,
                    ))));
                }
            }
            Action::PrefRulerColour(k) => {
                // a well opens the colour settings dialog, Preferences shown again when it closes
                if let Some(Dialog::Preferences { live, .. }) = &self.dialog {
                    let start = live.prefs.ruler_colours.get(usize::from(k)).copied().unwrap_or(0);
                    let back = self.dialog.take().map(Box::new);
                    self.dialog = Some(Dialog::ColourPick(Box::new(dialog::ColourPick::new(
                        start,
                        ColourTarget::RulerColour(k),
                        back,
                    ))));
                }
            }
            Action::PrefMaskColour => {
                // the tile opens the colour settings dialog, Preferences shown again when it closes
                if let Some(Dialog::Preferences { live, .. }) = &self.dialog {
                    let start = live.prefs.mask_colour;
                    let back = self.dialog.take().map(Box::new);
                    self.dialog = Some(Dialog::ColourPick(Box::new(dialog::ColourPick::new(
                        start,
                        ColourTarget::MaskArea,
                        back,
                    ))));
                }
            }
            // a page of the strip shows; one of the menu's comes into the strip as chosen from it
            Action::SliderPage(page) => {
                if self.slider_order.iter().take(2).any(|p| *p == page) {
                    self.slider_page = page;
                } else {
                    self.choose_slider_page(page);
                }
            }
            Action::WheelSpace => self.wheel_hls = !self.wheel_hls,
            Action::ToggleTone => {
                e.toggle_tone();
            }
            Action::Nothing => {}
            Action::BarPalette(i) => self.bar_palette(e, i),
            Action::PhoneBubble(k) => self.phone_bubble(k),
            Action::PhoneStep(k, i) => self.phone_step(e, k, i),
            Action::MainMenuBeside(i) => self.main_menu_beside(e, t, i),
            Action::PinPalette => self.mobile.pinned = !self.mobile.pinned,
            Action::WorkOnly => self.work_only(e),
            Action::MainMenu => self.main_menu(),
            Action::MainMenuRow(i) => self.main_menu_row(e, t, i),
            Action::MainMenuBack => self.main_menu_back(),
            Action::EditTool(k) => self.edit_tool(e, t, k),
            Action::ToolPage(k) => self.tool_page(k),
            Action::ToolSwitch => self.tool_switch(e, t),
            // (over a dialog, its unbuilt parts: the dialog stays under the notice)
            Action::NotYet if self.dialog.is_some() => self.tell_over(NOT_YET.to_owned()),
            Action::NotYet => self.tell(NOT_YET.to_owned()),
            Action::Anim(a) => self.anim_act(e, a),
            Action::BarSettings | Action::LauncherSettings => {
                let bar = if a == Action::LauncherSettings {
                    bar_settings::Bar::Launcher
                } else if self.on_phone() {
                    bar_settings::Bar::Phone
                } else {
                    bar_settings::Bar::Command
                };
                self.dialog = Some(Dialog::BarSettings(bar_settings::BarSettings { bar, ..Default::default() }));
                self.scroll.insert(ScrollId::BarSettings, 0.0);
            }
            // Quick Access Settings' own: the palette's set
            Action::BarAdd | Action::BarDelete | Action::BarSeparator if self.quick_settings(e, a) => {}
            Action::BarDelete | Action::BarSeparator => {
                let Some(Dialog::BarSettings(b)) = self.dialog.as_mut() else { return };
                let Some((g, i)) = b.button.take() else { return };
                // the bar as shown, by its buttons' keys
                let bar = b.bar;
                let mut layout = bar.layout(self.desktop, self.mobile_shown(), e.prefs());
                let (g, i) = (usize::from(g), usize::from(i));
                let changed = if a == Action::BarDelete {
                    bar_settings::delete_button(&mut layout, g, i)
                } else {
                    bar_settings::separate_after(&mut layout, g, i)
                };
                if changed {
                    e.set_prefs(bar.keep(e.prefs(), Some(layout)));
                    e.mark_settings_changed();
                }
            }
            Action::BarTakeOff(g, i) => {
                let mut layout = bar_settings::Bar::Command.layout(self.desktop, self.mobile_shown(), e.prefs());
                if bar_settings::delete_button(&mut layout, usize::from(g), usize::from(i)) {
                    self.keep_bar(e, bar_settings::Bar::Command, layout);
                }
            }
            // (read: a colour is chosen in the color settings dialog, this one shown again when it closes)
            Action::BarAdd if matches!(&self.dialog, Some(Dialog::BarSettings(b)) if bar_lists::chooses(b)) => {
                let back = self.dialog.take().map(Box::new);
                let start = e.colour().rgb_hex();
                self.dialog =
                    Some(Dialog::ColourPick(Box::new(dialog::ColourPick::new(start, ColourTarget::BarButton, back))));
            }
            Action::BarAdd => {
                let Some(Dialog::BarSettings(b)) = self.dialog.as_ref() else { return };
                let Some(key) = bar_settings::adding(self, e, b) else { return };
                self.bar_add(e, key);
            }
            // read: asked first; only Yes puts the bar back (see `dialog_ok`)
            Action::BarRestore => {
                let Some(Dialog::BarSettings(b)) = self.dialog.as_mut() else { return };
                b.button = None;
                b.restore_ask = true;
            }
        }
    }

    /// (called by `dialog_ok`, which a recording and an auto action played listen to)
    fn dialog_ok_now(&mut self, e: &mut Editor) {
        if self.give_back_told_over() {
            return;
        }
        // New's Add to presets or a question over it: their OK
        if let Some(Dialog::NewCanvas(n)) = self.dialog.as_mut()
            && let Some(done) = n.preset_ok()
        {
            self.new_preset_done(done);
            return;
        }
        if self.canvas_too_large(e) {
            return;
        }
        // Shortcut Settings: its question's Yes, or its keys kept
        if matches!(self.dialog, Some(Dialog::Shortcuts(_))) {
            self.shortcut_ok(e);
            return;
        }
        // a preset page open over the export settings: its OK; the watermark's: its OK
        if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut()
            && x.preset_page.is_some()
        {
            x.preset_press(export_presets::PAGE_OK);
            self.export_preset_sync();
            return;
        }
        if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut()
            && x.colour_before.is_some()
        {
            export_colour::press(x, export_colour::OK);
            return;
        }
        if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut()
            && x.watermark_before.is_some()
        {
            export_watermark::press(x, export_watermark::OK);
            return;
        }
        // Restore default layout's Yes: the bar as made, the dialog staying
        if let Some(Dialog::BarSettings(b)) = self.dialog.as_mut()
            && b.restore_ask
        {
            b.restore_ask = false;
            let bar = b.bar;
            if bar == bar_settings::Bar::QuickAccess {
                self.quick.restore();
            } else if let Some(p) = bar.restored(e.prefs()) {
                e.set_prefs(p);
                e.mark_settings_changed();
            }
            return;
        }
        // the watermark on with no picture chosen: asked first whether to export without one
        // (Yes goes on)
        if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut() {
            if x.no_picture_ask {
                x.no_picture_ask = false;
            } else if x.options.watermark.on && x.options.watermark.picture.is_none() {
                x.no_picture_ask = true;
                return;
            }
        }
        let Some(d) = self.dialog.take() else { return };
        match d {
            Dialog::MergeMaskAsk => {
                e.merge_down();
            }
            Dialog::DeleteLayerAsk { never } => {
                if never {
                    e.set_prefs(crate::prefs::Prefs { ask_delete_layer: false, ..e.prefs().clone() });
                }
                layers::layer_action(e, LayerAction::Delete);
            }
            Dialog::ColourPick(c) => match (c.target, c.back) {
                (ColourTarget::IconColour, Some(back)) => {
                    let mut back = *back;
                    if let Dialog::ToolProps(t) = &mut back {
                        t.colour = Some(c.colour);
                    }
                    self.dialog = Some(back);
                }
                (ColourTarget::BarButton, Some(back)) => {
                    self.dialog = Some(*back);
                    if let Some(key) = bar_lists::colour_key(c.colour) {
                        self.bar_add(e, key);
                    }
                }
                (ColourTarget::GradientNode, Some(back)) => {
                    let mut back = *back;
                    if let Dialog::Adjust(d) = &mut back {
                        d.map_specify(c.colour);
                    }
                    self.dialog = Some(back);
                    self.adjust_preview(e);
                }
                (ColourTarget::MaskArea, Some(back)) => {
                    let mut back = *back;
                    if let Dialog::Preferences { live, .. } = &mut back {
                        live.prefs.mask_colour = c.colour & 0xFF_FFFF;
                    }
                    self.dialog = Some(back);
                }
                (ColourTarget::RulerColour(k), Some(back)) => {
                    let mut back = *back;
                    if let Dialog::Preferences { live, .. } = &mut back
                        && let Some(slot) = live.prefs.ruler_colours.get_mut(usize::from(k))
                    {
                        *slot = c.colour & 0xFF_FFFF;
                    }
                    self.dialog = Some(back);
                }
                (ColourTarget::Onion(before), Some(back)) => {
                    let mut back = *back;
                    if let Dialog::Anim(d) = &mut back {
                        d.set_onion_colour(before, c.colour);
                    }
                    self.dialog = Some(back);
                }
                (ColourTarget::Checker(k), Some(back)) => {
                    let mut back = *back;
                    if let Dialog::Preferences { live, .. } = &mut back
                        && let Some(slot) = live.prefs.checker.get_mut(usize::from(k))
                    {
                        *slot = c.colour & 0xFF_FFFF;
                    }
                    self.dialog = Some(back);
                }
                (ColourTarget::Foil, Some(back)) => {
                    let mut back = *back;
                    if let Dialog::Foil(d) = &mut back {
                        d.colour = c.colour & 0xFF_FFFF;
                    }
                    self.dialog = Some(back);
                }
                (ColourTarget::NewPaper, Some(back)) => {
                    let mut back = *back;
                    if let Dialog::NewCanvas(n) = &mut back {
                        n.paper_colour = c.colour & 0xFF_FFFF;
                        // (GUESS: a colour picked for the paper is a paper wanted)
                        n.paper = true;
                    }
                    self.dialog = Some(back);
                }
                (_, back) => {
                    if c.target == ColourTarget::Palette {
                        e.set_palette_colour(Some(c.colour));
                    }
                    if c.target == ColourTarget::Paper {
                        e.set_paper_colour(c.colour);
                    }
                    self.dialog = back.map(|b| *b);
                }
            },
            Dialog::Workspace(d) => self.workspace_ok(e, d),
            Dialog::ColourSets(d) => {
                e.edit_colours(|c, _| {
                    let changed = *c != d.colours;
                    *c = d.colours;
                    changed
                });
            }
            Dialog::NewCanvas(n) if n.properties => {
                let basic = craftstudiopaint_engine::fills::Expression::from_index(n.expression);
                let paper = n.paper.then_some(n.paper_colour);
                e.canvas_properties(n.width, n.height, n.dpi, basic, paper);
                self.record_as(e, LapseMode::from_index(n.timelapse));
            }
            Dialog::LapseExport(x) => self.lapse_export_ok(&x),
            Dialog::Foil(d) => self.foil_ok(e, &d),
            // (it goes on: Cancel alone ends it)
            Dialog::LapseMaking(p) => self.dialog = Some(Dialog::LapseMaking(p)),
            Dialog::LapseOff(_) => e.record_lapse(LapseMode::Off),
            Dialog::Anim(d) => self.anim_ok(e, *d),
            Dialog::NewCanvas(n) if n.animation.is_some() => {
                // an animation work: its canvas, folder, first cel and timeline (measured)
                self.last_new = Some(dialog::NewCanvas { animation: None, ..n.clone() });
                if let Some(l) = self.last_new.as_mut() {
                    l.user.chosen = None;
                }
                let mut w = n.animation.clone().unwrap_or_default();
                w.paper = n.paper;
                w.expression = craftstudiopaint_engine::fills::Expression::from_index(n.expression);
                let doc = w.document();
                self.add_doc(e, doc, &n.file_name(), false, None, FileKind::Project);
                e.lapse_mut().set_mode(LapseMode::from_index(n.timelapse));
                // it starts with its cel 1 chosen (measured)
                if let Some(cel) = crate::editor::animating::first_cel(e.document()) {
                    e.select_layer(cel);
                }
                // (hidden as shipped beside the docks: measured; the phone has nothing else to show it by)
                if self.mobile_shown() {
                    self.timeline_up(e);
                }
            }
            Dialog::NewCanvas(n) => {
                self.last_new = Some(n.clone());
                // its layers expressed as its basic expression colour (the official help)
                let basic = craftstudiopaint_engine::fills::Expression::from_index(n.expression);
                let mut doc = craftstudiopaint_engine::document::Document::expressed(n.width, n.height, n.dpi, basic);
                doc.paper.visible = n.paper;
                doc.paper.colour = craftstudiopaint_engine::colour::Rgba::from_rgb_hex(n.paper_colour);
                if n.illustrated.on {
                    n.illustrated.animate(&mut doc);
                }
                self.add_doc(e, doc, &n.name, false, None, FileKind::Project);
                e.lapse_mut().set_mode(LapseMode::from_index(n.timelapse));
                if n.illustrated.on {
                    // its cel 1 chosen, the timeline to go on with shown
                    if let Some(cel) = crate::editor::animating::first_cel(e.document()) {
                        e.select_layer(cel);
                    }
                    self.timeline_up(e);
                }
            }
            Dialog::Preferences { theme, size, scaling, live, .. } => {
                self.theme = theme;
                let pick = live.layout;
                // (the touches take it at their next event: see `Ui::pointer`)
                self.fingers_asked = live.fingers.or(self.fingers_asked);
                e.set_prefs(live.prefs);
                e.mark_changed();
                self.choose_interface(e, pick, size.unwrap_or(self.size), scaling.unwrap_or(self.scaling));
            }
            Dialog::QuitAsk { .. } => self.confirm_quit(e),
            Dialog::SavePrompt { then, .. } => {
                // saved first (the app asks where when it has no file yet), then on with it
                self.pending = Some(then);
                if !self.save_page(e) {
                    self.request_save(e);
                }
            }
            Dialog::FrameFolder(f) => {
                e.new_frame_folder(&f.name, f.draw, f.width);
            }
            Dialog::Perspective { points, new_layer } => {
                e.create_perspective(points, new_layer);
            }
            Dialog::LayerName(name) => {
                e.rename_layer(&name);
            }
            Dialog::Reading { text, .. } => {
                e.set_editing_reading(&text);
            }
            Dialog::ColourName(name) => {
                e.edit_colours(|c, _| c.name_tile(&name));
            }
            Dialog::ConvertLayer(c) => {
                if c.kind == 0 {
                    let expression = craftstudiopaint_engine::fills::Expression::from_index(c.expression);
                    let blend = craftstudiopaint_engine::document::LAYER_MODES.get(c.blend).map_or(
                        craftstudiopaint_engine::document::LayerBlend::Mode(
                            craftstudiopaint_engine::subtool::BlendMode::Normal,
                        ),
                        |m| craftstudiopaint_engine::document::LayerBlend::Mode(*m),
                    );
                    e.convert_layer(&c.name, expression, blend, c.keep);
                } else if c.kind == 1 {
                    let blend = craftstudiopaint_engine::document::LAYER_MODES.get(c.blend).map_or(
                        craftstudiopaint_engine::document::LayerBlend::Mode(
                            craftstudiopaint_engine::subtool::BlendMode::Normal,
                        ),
                        |m| craftstudiopaint_engine::document::LayerBlend::Mode(*m),
                    );
                    let aa =
                        craftstudiopaint_engine::subtool::AntiAliasing::from_code(i32::from(c.vector.anti_aliasing));
                    e.convert_layer_to_vector(&c.name, blend, c.keep, &c.vector.trace(), aa, c.vector.black);
                } else {
                    let blend = craftstudiopaint_engine::document::LAYER_MODES.get(c.blend).map_or(
                        craftstudiopaint_engine::document::LayerBlend::Mode(
                            craftstudiopaint_engine::subtool::BlendMode::Normal,
                        ),
                        |m| craftstudiopaint_engine::document::LayerBlend::Mode(*m),
                    );
                    if !e.convert_layer_to_image(&c.name, blend, c.keep) {
                        self.tell("There is nothing on this layer to convert.".to_owned());
                    }
                }
            }
            Dialog::ExportSettings(x) => {
                // kept for next time; then the preview when asked (measured: a PDF has none), or
                // written where it was chosen to go
                self.export_options = x.options.clone();
                // (a work's batch shows no preview: the manual)
                let pages = x.batch.is_some() && self.story.batch.is_some();
                if x.options.preview && x.kind != FileKind::Pdf && !pages {
                    self.dialog = Some(Dialog::ExportPreview(Box::new(batch::PreviewDialog::new(*x))));
                } else {
                    self.finish_export(e, *x);
                }
            }
            Dialog::ExportPreview(p) => {
                // the quality set here is what's written, and kept for next time
                self.images.set_export(None);
                self.export_options = p.settings.options.clone();
                self.finish_export(e, p.settings);
            }
            Dialog::Story(d) => self.story_ok(e, *d),
            Dialog::PdfInfo(p) => {
                // the PDF's information kept for next time too
                self.export_options = p.settings.options.clone();
                if let (Some(folder), Some(bp)) = (p.settings.batch.clone(), self.story.batch.take()) {
                    // a work's pages in one PDF
                    self.export_pages(e, &p.settings, folder, bp);
                } else if let Some(folder) = p.settings.batch.clone() {
                    self.batch_document(e, &p.settings, folder);
                }
            }
            Dialog::BatchExport(mut b) => match b.folder.clone() {
                // no folder yet: one is picked first, then it goes on
                None => {
                    b.waiting = true;
                    self.dialog = Some(Dialog::BatchExport(b));
                    self.ask_folder();
                }
                Some(folder) => self.batch_settings(e, &b, folder),
            },
            Dialog::ExportTools { as_group } => {
                if as_group {
                    let name = e.tools().group().map_or_else(|| "Tool group".to_owned(), |g| g.name.clone());
                    self.requests
                        .push(UiRequest::ExportToolGroup { name: format!("{name}.{}", crate::sut::GROUP_EXTENSION) });
                } else {
                    self.requests.push(UiRequest::ExportSubTools);
                }
            }
            Dialog::Resolution(r) => {
                let (width, height) = r.applied();
                e.change_resolution(width, height, r.dpi, r.interp);
            }
            Dialog::CanvasSize(c) => {
                e.resize_canvas(c.width, c.height, (c.anchor % 3, c.anchor / 3));
            }
            Dialog::GridSettings(d) => e.set_grid(d.grid(e.grid())),
            Dialog::DivideEqually(d) => {
                e.divide_frames_equally(if d.cols_on { d.cols } else { 1 }, if d.rows_on { d.rows } else { 1 }, d.mode);
            }
            // measured: OK opens Display resolution settings, at the screen's own resolution at first
            // (ours: 96 until a shell reports its screen)
            Dialog::PrintSizeAsk => {
                let (dpi, unit) = self.screen.unwrap_or((crate::prefs::display_dpi(96.0), 1.0));
                self.dialog = Some(Dialog::DisplayResolution(dialog::DisplayResolution { dpi, unit }));
            }
            // kept with the preferences; the view stays until Print size is chosen again
            Dialog::DisplayResolution(d) => {
                e.set_prefs(crate::prefs::Prefs {
                    display_dpi: Some(crate::prefs::display_dpi(d.dpi)),
                    ..e.prefs().clone()
                });
                e.mark_changed();
            }
            Dialog::SaveElsewhere { kind, .. } => self.save_elsewhere(e, kind),
            Dialog::WorkAsk { then, .. } => self.work_asked(e, then),
            Dialog::ChangedOutside { work, .. } => self.save_changed_elsewhere(e, work),
            Dialog::RevertAsk => {
                if let Some(location) = self.location.clone() {
                    self.reverting = Some((location.clone(), self.doc_id));
                    self.requests.push(UiRequest::OpenLocation { location });
                }
            }
            Dialog::TurnAsk(i) => {
                if let Some(t) = craftstudiopaint_engine::canvas::Turn::ALL.get(usize::from(i)) {
                    e.turn_canvas(*t);
                }
            }
            // the selection stays as the presses left it; the settings are kept for next time
            Dialog::ColourGamut(g) => self.gamut = dialog::ColourGamut { steps: 0, popup: None, ..g },
            Dialog::LinesTones(d) => {
                self.line_tone = d.s;
                e.convert_to_lines_and_tones(&d.s);
            }
            // the values are kept for next time
            Dialog::Outline(o) => {
                self.outline = o;
                e.outline_selection(&o);
            }
            // the width is kept for next time
            Dialog::BlurBorder(w, unit, _) => {
                self.blur = Some((w, unit));
                e.blur_selection(unit.to_px(w, e.document().dpi as f32));
            }
            // the sub tool in hand takes the curve (a change to its settings)
            Dialog::OutputCurve(c) => {
                if let Some(craftstudiopaint_engine::optools::OpSettings::Fill(f)) = e.tools_mut().op_mut() {
                    f.graph = c.curve();
                    e.mark_settings_changed();
                }
            }
            Dialog::Selection(c) => {
                // read: px = mm x dpi / 25.4
                let px = c.unit.to_px(c.width, e.document().dpi as f32);
                if c.shrink {
                    self.shrink = Some(dialog::SelectionChange { popup: None, ..c });
                    e.shrink_selection(px, c.round, c.at_edge);
                } else {
                    self.expand = Some(dialog::SelectionChange { popup: None, ..c });
                    e.expand_selection(px, c.round);
                }
            }
            // Edit gradient: the tool takes the nodes as set
            Dialog::Adjust(a) if a.tool.is_some() => {
                if let (Some(t), Some(craftstudiopaint_engine::optools::OpSettings::Gradient(g))) =
                    (a.tool.as_deref(), e.tools_mut().op_mut())
                {
                    g.nodes.clone_from(&t.g.nodes);
                    g.node = t.g.node;
                    (g.mix, g.correction) = (t.g.mix, t.g.correction);
                }
            }
            Dialog::Adjust(a) => {
                // kept as set (shown first, in case Preview was off)
                self.adjust_at.insert(a.kind, a.at);
                self.adjust_kept(e, a.change());
            }
            // (kept once it is all there: only Cancel ends the wait)
            Dialog::Working(w) => self.dialog = Some(Dialog::Working(w)),
            Dialog::About | Dialog::Licences | Dialog::Message(_) | Dialog::BarSettings(_) | Dialog::Shortcuts(_) => {}
            Dialog::ToolProps(t) if t.create => {
                let kind = match tool_materials::CUSTOM_OUTPUTS.iter().position(|o| *o == t.output) {
                    Some(1) => craftstudiopaint_engine::subtool::ToolKind::Brush,
                    Some(2) => craftstudiopaint_engine::subtool::ToolKind::Eraser,
                    _ => craftstudiopaint_engine::subtool::ToolKind::Pen,
                };
                e.tools_mut().create_sub_tool(&t.name, kind, t.colour);
                self.sub_ticks.1.clear();
            }
            Dialog::AddDefault(a) => match a.chosen.filter(|i| *i < a.names().len()) {
                Some(sub) => {
                    e.tools_mut().add_default_sub_tool(a.group, sub);
                    self.sub_ticks.1.clear();
                }
                // nothing chosen: the dialog stays
                None => self.dialog = Some(Dialog::AddDefault(a)),
            },
            Dialog::ToolProps(t) => {
                if t.duplicate {
                    match t.source {
                        Some(i) => e.tools_mut().duplicate_sub_tool_at(i, &t.name, t.colour),
                        None => e.tools_mut().duplicate_sub_tool(&t.name, t.colour),
                    };
                } else {
                    let names = bar_tools::names_in_hand(e);
                    e.tools_mut().set_properties(&t.name, t.colour);
                    bar_tools::follow_names(e, &names);
                }
            }
            Dialog::GroupName(name) => {
                let names = bar_tools::names_in_hand(e);
                e.tools_mut().rename_group(&name);
                bar_tools::follow_names(e, &names);
            }
            Dialog::ModifierKeys(mut m) => {
                // the question still up: OK waits for its answer; a detail dialog up: OK is its
                if m.asking || m.detail.is_some() {
                    if m.detail.is_some() {
                        m.detail_answer(true);
                    }
                    self.dialog = Some(Dialog::ModifierKeys(m));
                    return;
                }
                let mut p = e.prefs().clone();
                p.modifier_keys = m.keys;
                e.set_prefs(p);
            }
            Dialog::AutoSet { new, name } => self.auto_set_done(e, new, &name),
            Dialog::AutoDelete { set, .. } => self.auto_delete_done(e, set),
            Dialog::CompAsk { save, .. } => self.comp_asked(e, save),
            Dialog::DeleteGroupAsk(_) => {
                e.tools_mut().delete_group();
                self.sub_ticks.1.clear();
            }
            Dialog::RegisterMaterial(m) => match m.picture {
                // Register Image as Material: the chosen layer's picture in that folder
                Some(path) => self.registered_material(e, &m.name, &path),
                None => self.material_jobs.push(tool_materials::MaterialJob::Register { name: m.name }),
            },
            Dialog::AddTool(a) => match a.chosen.filter(|i| *i < a.names.len()) {
                Some(index) => self.material_jobs.push(tool_materials::MaterialJob::Add { index }),
                // nothing chosen: the dialog stays
                None => self.dialog = Some(Dialog::AddTool(a)),
            },
            Dialog::Confirm { delete: true, several, .. } => {
                if several.len() > 1 {
                    e.tools_mut().delete_sub_tools(&several);
                } else {
                    e.tools_mut().delete_sub_tool();
                }
                self.sub_ticks.1.clear();
            }
            Dialog::Confirm { .. } => e.tools_mut().reset_sub_tool(),
        }
    }

    /// The dynamics popup of setting `item` opened.
    pub fn show_dynamics(&mut self, item: u32) {
        self.dynamics = Some(item);
    }

    /// The advanced tool settings show category `c` (when open).
    pub fn show_advanced_category(&mut self, c: u8) {
        if let Some(a) = self.advanced.as_mut() {
            a.category = c.min(crate::detail::CATEGORIES.len() as u8 - 1);
        }
    }

    /// The tool properties dialog for the sub tool in hand (its copy's, `duplicate`: named after
    /// it with the next free number, measured).
    fn tool_props(&self, e: &Editor, duplicate: bool) -> dialog::ToolProps {
        // a copy with several rows ticked (Select with checkbox) is of the first ticked one (what the
        // reference copies then is not documented nor measured: ours)
        let ticked = self.ticked_sub_tools(e);
        let source = if duplicate && ticked.len() > 1 { ticked.first().copied() } else { None };
        let sub = source
            .and_then(|i| e.tools().group().and_then(|g| g.sub_tools.get(i)))
            .unwrap_or_else(|| e.tools().sub_tool());
        let name = if duplicate { e.tools().free_name(&format!("{} 2", sub.name)) } else { sub.name.clone() };
        let (output, input) = match (&sub.op, sub.settings.kind) {
            (Some(_), _) => ("Operation", "Pointer"),
            (None, craftstudiopaint_engine::subtool::ToolKind::Pen) => ("Direct draw", "Pen"),
            (None, craftstudiopaint_engine::subtool::ToolKind::Brush) => ("Brush", "Pen"),
            (None, craftstudiopaint_engine::subtool::ToolKind::Eraser) => ("Eraser", "Pen"),
        };
        let slot = palettes::SLOTS.get(usize::from(self.slot));
        dialog::ToolProps {
            duplicate,
            create: false,
            source,
            name,
            colour: sub.icon_colour,
            swatch: 0x000000,
            output,
            input,
            icon: slot.map_or(icons::Icon::ToolPen, |s| s.icon),
            tool: e.tools().tool().map_or(String::new(), |t| t.name.clone()),
        }
    }

    /// The open dialog closed without its OK: a correction or filter puts the layer back.
    /// Color Match's sources with what they and the chosen layer come to.
    fn match_sources(&self, e: &Editor) -> adjust::MatchSources {
        let layer = e.document().layer(e.layer()).and_then(|l| {
            craftstudiopaint_engine::colormatch::stats(&craftstudiopaint_engine::colormatch::colours_of(&l.pixels))
        });
        adjust::MatchSources::new(self.match_pictures.clone(), layer)
    }

    /// A picture added to Color Match's sources (kept at 256 × 192, as measured), chosen; false
    /// when it couldn't be read.
    /// A picture picked for the Sub View (`Action::SubImport`): added after the last and shown.
    pub fn add_sub_view_picture(&mut self, e: &mut Editor, name: &str, bytes: Vec<u8>) -> bool {
        match crate::subview::Picture::read(name, bytes) {
            Ok(p) => {
                let added = self.sub_view.add(p);
                if added {
                    e.mark_settings_changed();
                }
                self.bump();
                added
            }
            Err(err) => {
                self.tell(err);
                false
            }
        }
    }

    /// The watermark's picture read from `bytes` (a file named `name`) into the export settings
    /// open, placed as a new picture first lies (in the middle, shrunk to cover the output when
    /// larger both ways); one that can't be read is told about over them.
    pub fn watermark_picture(&mut self, name: &str, bytes: &[u8]) -> bool {
        let picture = match crate::watermark::WatermarkPicture::read(name, bytes.to_vec()) {
            Ok(p) => p,
            Err(err) => {
                self.tell_over(err);
                return false;
            }
        };
        let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut() else { return false };
        let out = x.out_size();
        x.options.watermark.picture = Some(picture);
        x.options.watermark.place(out);
        self.bump();
        true
    }

    /// A Color Match picture added (read: its file filter takes PNG, JPEG, TIFF, BMP, Targa and
    /// WebP pictures, and .clip, PSD and PSB documents, taken flattened).
    pub fn add_match_picture(&mut self, e: &mut Editor, name: &str, bytes: &[u8]) -> bool {
        let read = crate::imports::document_picture_rgba(name, bytes)
            .unwrap_or_else(|| crate::imports::any_picture_rgba(name, bytes));
        let (w, h, rgba) = match read {
            Ok(p) => p,
            Err(err) => {
                self.tell(err);
                return false;
            }
        };
        let (kw, kh) = craftstudiopaint_engine::colormatch::KEPT_SIZE;
        self.match_pictures.push(craftstudiopaint_engine::colormatch::Picture {
            name: crate::imports::stem(name),
            width: kw,
            height: kh,
            rgb: craftstudiopaint_engine::colormatch::resized(w, h, &rgba, kw, kh),
        });
        let sources = std::sync::Arc::new(self.match_sources(e));
        if let Some(Dialog::Adjust(a)) = self.dialog.as_mut() {
            a.options[0] = sources.pictures.len() - 1;
            a.sources = Some(sources);
        }
        self.adjust_preview(e);
        self.bump();
        true
    }

    /// (called by `close_dialog`)
    fn close_dialog_now(&mut self, e: &mut Editor) {
        if self.give_back_told_over() {
            return;
        }
        // New's Add to presets or a question over it closes alone
        if let Some(Dialog::NewCanvas(n)) = self.dialog.as_mut()
            && n.preset_cancel()
        {
            return;
        }
        // a preset page open over the export settings closes alone; the watermark's puts the
        // watermark back as it was
        if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut()
            && x.preset_page.is_some()
        {
            x.preset_page = None;
            return;
        }
        if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut()
            && x.colour_before.is_some()
        {
            export_colour::press(x, export_colour::CANCEL);
            return;
        }
        if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut()
            && x.watermark_before.is_some()
        {
            export_watermark::press(x, export_watermark::CANCEL);
            return;
        }
        // Shortcut Settings' question's No: back to the dialog
        if self.shortcut_no() {
            return;
        }
        // Restore default layout's No: back to the dialog, the bar as it is
        if let Some(Dialog::BarSettings(b)) = self.dialog.as_mut()
            && b.restore_ask
        {
            b.restore_ask = false;
            return;
        }
        // the no-picture question's No: back to the settings
        if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut()
            && x.no_picture_ask
        {
            x.no_picture_ask = false;
            return;
        }
        match self.dialog.take() {
            // the save called off: what waited on it stays undone
            Some(Dialog::SaveElsewhere { .. } | Dialog::WorkAsk { .. }) => self.save_cancelled(),
            Some(Dialog::ChangedOutside { .. }) => self.leave_changed(),
            Some(Dialog::LapseMaking(_)) => self.lapse_stop(),
            Some(Dialog::Adjust(a)) if a.tool.is_some() => {}
            Some(Dialog::Adjust(a)) => {
                e.adjust_cancel();
                self.adjust_at.insert(a.kind, a.at);
            }
            Some(Dialog::Working(_)) => e.adjust_cancel(),
            // the colour settings dialog gives the dialog it came from back
            Some(Dialog::ColourPick(c)) => self.dialog = c.back.map(|b| *b),
            // a detail dialog or Reset's question over Modifier Key Settings closes alone
            Some(Dialog::ModifierKeys(mut m)) if m.asking || m.detail.is_some() => {
                if !std::mem::take(&mut m.asking) {
                    m.detail_answer(false);
                }
                self.dialog = Some(Dialog::ModifierKeys(m));
            }
            // the presses' selections taken back
            Some(Dialog::ColourGamut(g)) => {
                for _ in 0..g.steps {
                    e.undo();
                }
            }
            _ => {}
        }
    }

    /// A correction or filter: its dialog opened over the canvas (where it was last moved to), or
    /// worked at once when it has none.
    fn adjust(&mut self, e: &mut Editor, kind: adjust::AdjustKind) {
        let at = self.adjust_at.get(&kind).copied().unwrap_or((0.0, 0.0));
        if !kind.has_dialog() {
            let change = adjust::AdjustDialog::new(kind, at, None).change();
            if e.adjusts_at_once() {
                e.apply_change(&change);
            } else if e.adjust_begin_as(change.several()) {
                self.adjust_kept(e, change);
            }
            return;
        }
        if !e.adjust_begin_as(adjust::AdjustDialog::new(kind, at, None).change().several()) {
            return;
        }
        let histogram = if kind == adjust::AdjustKind::Levels { e.adjust_histogram() } else { None };
        let mut d = adjust::AdjustDialog::new(kind, at, histogram);
        if kind == adjust::AdjustKind::ColorMatch {
            d.sources = Some(std::sync::Arc::new(self.match_sources(e)));
        }
        self.dialog = Some(Dialog::Adjust(Box::new(d)));
        self.adjust_preview(e);
    }

    /// The correction or filter being set shown on the canvas (the layer as it was, with Preview
    /// off).
    fn adjust_preview(&mut self, e: &mut Editor) {
        if let Some(Dialog::Adjust(a)) = &self.dialog
            && a.tool.is_none()
        {
            let change = a.change();
            e.adjust_show(a.preview.then_some(&change));
        }
    }

    /// The colour settings dialog for the open canvas's paper (none, or locked: said so).
    fn open_paper_colour(&mut self, e: &mut Editor) {
        let paper = e.document().paper;
        if !paper.present {
            return;
        }
        if paper.locked {
            self.tell("The paper layer is locked. Unlock it to change its color.".to_owned());
            return;
        }
        let pick = dialog::ColourPick::new(paper.colour.rgb_hex(), ColourTarget::Paper, None);
        self.dialog = Some(Dialog::ColourPick(Box::new(pick)));
    }

    /// Takes in the export preview's file once it is written, with its size; what no preview shows
    /// any more is let go.
    fn collect_export_look(&mut self) {
        let Some(Dialog::ExportPreview(p)) = self.dialog.as_mut() else {
            if self.export_look.picture().is_some() {
                self.export_look = Default::default();
                self.images.set_export(None);
            }
            return;
        };
        let new = self.export_look.collect();
        let size = self.export_look.size();
        if new || p.size != size {
            p.size = size;
            self.bump();
        }
    }

    /// What the system's clipboard does after a copy in the app: takes the copy's picture when
    /// Preferences › Performance › Clipboard asks, else lets go of what it held.
    fn claim_clipboard(e: &Editor) -> UiRequest {
        if e.prefs().copy_picture { UiRequest::CopyPicture } else { UiRequest::ClaimClipboard }
    }

    /// The document's file name with `kind`'s extension.
    fn file_name(&self, kind: FileKind) -> String {
        format!("{}.{}", self.name, kind.extension())
    }

    /// A file was saved as `name` (the app wrote it): the document is clean, and what waited on
    /// the save goes on.
    pub fn saved(&mut self, e: &mut Editor, name: &str, kind: FileKind, location: Option<String>) {
        self.asking = false;
        self.recovered_saved();
        self.overwrite = false;
        if kind.is_document() && self.duplicating.take().is_some() {
            // a duplicate: listed in File › Recent, the document's own file unchanged
            self.writing = None;
            if let Some(l) = location {
                self.remember_file(name, &l);
            }
        } else if kind.is_document() {
            let wrote = match self.wrote(name, kind, location.as_ref()) {
                outside::Wrote::Shown(w) => w,
                // the document it is was put aside while its file was written: what waited is another's
                outside::Wrote::Other => {
                    self.pending = None;
                    if let Some(l) = location {
                        self.remember_file(name, &l);
                    }
                    self.bump();
                    return;
                }
            };
            self.saved = Some(wrote.as_ref().map_or(e.edits(), |w| w.edits));
            self.on_disk = true;
            self.format = kind;
            self.saving_over = false;
            match wrote {
                Some(w) => (self.lost, self.seen) = (w.lost, Some(w.seen)),
                None => self.written_without(e, kind),
            }
            self.set_name(name);
            if let Some(l) = location {
                self.remember_file(name, &l);
                self.location = Some(l);
            }
            // (asked again when something was drawn since the file was made)
            if let Some(then) = self.pending.take() {
                self.close_then(e, then);
            }
        }
        self.bump();
    }

    /// Batch export's OK with a folder chosen: the format's export settings are asked next
    /// (measured).
    fn batch_settings(&mut self, e: &Editor, b: &batch::BatchExport, folder: String) {
        self.batch_folder = Some((folder.clone(), b.shown.clone()));
        // a work's pages: which, for when the settings are done (Split spread pages kept: measured)
        self.story.batch = self.batch_pages(b);
        self.story.batch_comps = b.comps.clone();
        if b.pages.is_some() {
            self.story.split = b.split;
        }
        let d = e.document();
        // a work's: its pages' size (ours: the page's, every page alike)
        let range = self.story.batch.map(|_| self.story.range);
        let doc = self.story.batch.and_then(|bp| self.story.work(bp.work)).map_or((d.width, d.height, d.dpi), |w| {
            let (pw, ph) = w.work.setup.pixels(false);
            (pw, ph, w.work.setup.dpi)
        });
        self.dialog = Some(Dialog::ExportSettings(Box::new(dialog::ExportSettings {
            kind: b.kind,
            name: b.prefix.clone(),
            location: String::new(),
            options: self.export_options.clone(),
            doc,
            batch: Some(folder),
            presets: self.export_presets.clone(),
            preset_page: None,
            watermark_before: None,
            watermark_grab: None,
            strength_popup: false,
            popup: None,
            watermark_image: None,
            scroll: None,
            no_picture_ask: false,
            colour_before: None,
            range,
        })));
    }

    /// An export's settings (and preview) done: a batch's PDF asks its information next; the
    /// rest are written (a batch's into its folder, measured names).
    fn finish_export(&mut self, e: &Editor, x: dialog::ExportSettings) {
        match x.batch.clone() {
            Some(_) if x.kind == FileKind::Pdf => {
                self.dialog = Some(Dialog::PdfInfo(Box::new(batch::PdfDialog { settings: x })));
            }
            Some(folder) => match self.story.batch.take() {
                Some(bp) => self.export_pages(e, &x, folder, bp),
                None => self.batch_document(e, &x, folder),
            },
            None => {
                self.asked_doc = Some(self.doc_id);
                self.requests.push(UiRequest::Save {
                    name: x.name,
                    kind: x.kind,
                    ask: false,
                    location: Some(x.location),
                });
            }
        }
    }

    /// A folder was picked (Batch export's): `location` the system's address for it, `shown` how
    /// it reads. A batch waiting for it goes on.
    pub fn folder_chosen(&mut self, e: &mut Editor, location: &str, shown: &str) {
        self.folder_chosen_now(e, location, shown);
        // (a dialog closed: the phone's unit follows at once)
        self.refresh_dialog_scale();
    }

    fn folder_chosen_now(&mut self, e: &mut Editor, location: &str, shown: &str) {
        if self.anim_folder_chosen(e, location, shown) || self.story_folder_chosen(e, location, shown) {
            return;
        }
        if let Some(Dialog::BatchExport(b)) = self.dialog.as_mut() {
            b.folder = Some(location.to_owned());
            b.shown = shown.to_owned();
            if b.waiting {
                let b = (**b).clone();
                self.batch_settings(e, &b, location.to_owned());
            }
        }
        self.bump();
    }

    /// A batch's file was written (or not): measured, it says so when done.
    pub fn saved_in_folder(&mut self, ok: bool) {
        if self.anim_sequence_saved(ok) {
            return;
        }
        if ok {
            self.dialog = Some(Dialog::Message("The batch export is complete.".to_owned()));
        }
        self.bump();
    }

    /// An export of `kind` is to go to `location` (named `name`): its settings are asked
    /// (measured: after the file is chosen), starting from the last export's.
    pub fn export_chosen(&mut self, e: &Editor, name: &str, location: &str, kind: FileKind) {
        if kind.is_document() {
            return;
        }
        self.place_waits(location);
        // an animation's export: its own settings (measured: after the file is chosen)
        if let Some(format) = animation::anim_format(kind) {
            let settings = crate::animexport::AnimExport::first(format, e.document());
            self.dialog = Some(Dialog::Anim(Box::new(animation::AnimDialog::Export {
                settings,
                kind,
                name: name.to_owned(),
                location: location.to_owned(),
                fps: e.timeline().map_or(30, |t| t.fps),
            })));
            self.bump();
            return;
        }
        let d = e.document();
        self.dialog = Some(Dialog::ExportSettings(Box::new(dialog::ExportSettings {
            kind,
            name: name.to_owned(),
            location: location.to_owned(),
            options: self.export_options.clone(),
            doc: (d.width, d.height, d.dpi),
            batch: None,
            presets: self.export_presets.clone(),
            preset_page: None,
            watermark_before: None,
            watermark_grab: None,
            strength_popup: false,
            popup: None,
            watermark_image: None,
            scroll: None,
            no_picture_ask: false,
            colour_before: None,
            range: None,
        })));
        self.bump();
    }

    /// The save the prompt asked for was called off (its file or folder dialog cancelled): what waited
    /// stays undone.
    pub fn save_cancelled(&mut self) {
        self.asking = false;
        self.saving_over = false;
        self.overwrite = false;
        self.clip_told = None;
        self.clip_place = None;
        self.pending = None;
        self.duplicating = None;
        self.story.placing = None;
        self.story.open_in = None;
        self.story.strip = None;
        // (a dialog that asked for a folder goes on only once its OK is pressed again)
        match self.dialog.as_mut() {
            Some(Dialog::BatchExport(b)) => b.waiting = false,
            Some(Dialog::Story(d)) => match d.as_mut() {
                story::StoryDialog::New(n) => n.waiting = false,
                story::StoryDialog::Webtoon(x) => x.waiting = false,
                _ => {}
            },
            _ => {}
        }
        self.bump();
    }

    /// `then` closes the document: asked first whether to save it when it changed since it was
    /// last saved (measured: an unchanged one closes at once).
    pub fn close_then(&mut self, e: &mut Editor, then: Pending) {
        self.end_work(e);
        self.menu = None;
        self.popup = None;
        if self.unsaved(e) {
            self.dialog = Some(Dialog::save_prompt(&self.name, then));
        } else {
            self.proceed(e, then);
        }
        self.bump();
    }

    /// File › Recent's file `i` opened.
    fn open_recent(&mut self, i: u8) {
        if let Some(r) = self.recent.get(usize::from(i)) {
            self.requests.push(UiRequest::OpenLocation { location: r.location.clone() });
        }
    }

    /// What closed the document goes on.
    fn proceed(&mut self, e: &mut Editor, then: Pending) {
        if matches!(then, Pending::Open | Pending::Tile(_) | Pending::Recent(_)) {
            self.let_go = Some(e.edits());
        }
        match then {
            Pending::New => self.dialog = Some(self.new_dialog()),
            Pending::Open => self.requests.push(UiRequest::Open),
            Pending::Tile(i) => self.simple_tile(e, i),
            Pending::Recent(i) => self.open_recent(i),
            Pending::Quit => self.requests.push(UiRequest::Quit),
            Pending::Close => {
                self.close_shown(e);
            }
            Pending::QuitNext => {
                if self.close_shown(e) {
                    self.quit(e);
                } else {
                    self.requests.push(UiRequest::Quit);
                }
            }
        }
        self.bump();
    }

    /// The document now open is named after `file`.
    pub fn set_name(&mut self, file: &str) {
        let stem = opening::stem(file);
        if !stem.is_empty() {
            self.name = stem.to_owned();
        }
        self.bump();
    }

    /// A document was opened from `file` (our own project file when `ours`: saving goes back to
    /// it; a picture from elsewhere is saved as a project of its own).
    pub fn opened(&mut self, e: &mut Editor, file: &str, ours: bool) {
        self.set_name(file);
        self.saved = Some(e.edits());
        self.on_disk = ours;
        self.images.clear();
        self.sync_viewport(e);
        e.fit();
    }

    /// The open dialog called off before another document shows: what it does is the shown one's (a
    /// notice stays: it may not be read yet).
    pub(super) fn leave_dialog(&mut self, e: &mut Editor) {
        for _ in 0..8 {
            match &self.dialog {
                None => return,
                Some(Dialog::Message(_)) if self.told_over.is_none() => return,
                Some(_) => self.close_dialog(e),
            }
        }
    }

    /// A file was read: its document opens beside the others and shows (measured: a new tab),
    /// with layer `chosen` chosen. Saving goes back to `location` when the file is our own.
    pub fn open_document(
        &mut self,
        e: &mut Editor,
        doc: craftstudiopaint_engine::document::Document,
        chosen: craftstudiopaint_engine::document::LayerId,
        file: &str,
        ours: bool,
        format: FileKind,
        location: Option<String>,
    ) {
        self.leave_dialog(e);
        let stem = opening::stem(file);
        if let Some(l) = &location {
            self.remember_file(file, l);
        }
        let name = if stem.is_empty() { "Illustration" } else { stem };
        // (another document shown by now: it stays, the file opens beside it)
        let revert = self.reverting.take().is_some_and(|(l, id)| location.as_ref() == Some(&l) && id == self.doc_id);
        let old = self.active_tab;
        let replaced = self.add_doc(e, doc, name, ours, location.filter(|_| ours), format);
        e.select_layer(chosen);
        if revert && !replaced {
            self.replace_doc(e, old);
        }
    }

    /// The document just added (the last tab, shown) takes the place of open document `old`,
    /// which goes without being asked about (File › Revert).
    fn replace_doc(&mut self, e: &mut Editor, old: usize) {
        if old + 1 >= self.tabs.len() {
            return;
        }
        self.tabs.remove(old);
        let new = self.tabs.len() - 1;
        let tab = self.tabs.remove(new);
        self.tabs.insert(old, tab);
        self.active_tab = old;
        if self.tabs.len() < 2 {
            self.tabs.clear();
            self.active_tab = 0;
        }
        self.after_doc_change(e, false);
    }

    /// Shows `message` over the open dialog, which comes back as it was when the notice closes.
    pub fn tell_over(&mut self, message: String) {
        let under = self.dialog.take().map(Box::new);
        self.dialog = Some(Dialog::Message(message));
        self.told_over = under;
        self.bump();
    }

    /// A notice shown over a dialog closing: that dialog back. Whether it was one.
    fn give_back_told_over(&mut self) -> bool {
        if !matches!(self.dialog, Some(Dialog::Message(_))) || self.told_over.is_none() {
            return false;
        }
        self.dialog = self.told_over.take().map(|d| *d);
        self.bump();
        true
    }

    /// Whether the document changed since it was saved.
    pub fn unsaved(&self, e: &Editor) -> bool {
        self.saved.unwrap_or(0) != e.edits() || self.work_unsaved(&self.story.shown)
    }

    // ---- tools and colours ----

    fn select_slot(&mut self, e: &mut Editor, t: &mut Touches, i: u8) {
        if e.editing_text().is_some() {
            self.field = None;
            e.text_commit();
        }
        e.cancel_job();
        // leaving the object tool: its lines let go, a layer it put in the transform box kept
        if matches!(t.mode, ToolMode::Operation(_)) {
            e.unpick();
            if e.transforming() {
                e.transform_commit();
            }
        }
        match palettes::SLOTS.get(i as usize) {
            Some(s) if s.mode != ToolMode::Draw => {
                self.slot = i;
                self.mode_sub = 0;
                t.mode = self.sub_mode(0);
            }
            Some(s) => {
                // the tool in hand already (after a view tool or the ruler) takes the slot back too
                if let Some(name) = s.tool {
                    e.select_tool_named(name);
                    if e.tools().tool().is_some_and(|tool| tool.name == name) {
                        self.slot = i;
                        t.mode = ToolMode::Draw;
                    }
                }
            }
            None => {}
        }
        if simple::is_brush(self.slot) {
            self.simple_brush = self.slot;
        }
        e.set_correct_tool(if let ToolMode::Correct(s) = t.mode { Some(s) } else { None });
        e.hold_liquify(t.mode == ToolMode::Liquify);
    }

    /// Notes the tool in hand (each frame): the first one seen is the one the app started with;
    /// once another is in hand a tool has been chosen, for good.
    pub(crate) fn note_tool_in_hand(&mut self, e: &Editor) {
        if self.tool_chosen {
            return;
        }
        let now = palettes::tool_in_hand(self, e);
        match self.start_tool {
            None => self.start_tool = Some(now),
            Some(start) => self.tool_chosen = start != now,
        }
    }

    /// A finger held still on the command bar let go: the menu of what it is on (at its lift, as moved it
    /// drags the button: ours). True when it opened.
    fn bar_held_up(&mut self, e: &mut Editor, p: Press) -> bool {
        let held = simple::held_to_drag(self.now - p.at, p.start, p.last, SCROLL_SLOP);
        if !p.finger || !held || self.bar_tool.is_some() || self.menu.is_some() || !self.on_command_bar(p.start) {
            return false;
        }
        self.press = None;
        self.tip = None;
        self.refresh_tip();
        self.own_menu(e, p.hit, p.start)
    }

    /// Whether a line of Command Bar Settings' tree is being dragged.
    fn bar_dragging(&self) -> bool {
        matches!(&self.dialog, Some(Dialog::BarSettings(b)) if b.drag.is_some())
    }

    /// Command Bar Settings' tree line `i` dragged to (`x`, `y`): a command line our pictures draw and
    /// the bar lacks follows the pointer; false for any other line (it scrolls the tree instead).
    fn bar_drag_move(&mut self, e: &Editor, i: u16, x: f32, y: f32) -> bool {
        // (the phone's page has no bar to drag it to: the tree scrolls)
        if self.on_phone() {
            return false;
        }
        let Some(Dialog::BarSettings(b)) = self.dialog.as_ref() else { return false };
        let picked = match &b.drag {
            Some(d) => Some((d.key, d.label.clone())),
            None => {
                let rows = bar_settings::shown(self, e, b);
                rows.get(usize::from(i))
                    .and_then(|row| bar_settings::line_key(self, e, b, &row.path).map(|k| (k, row.label.clone())))
            }
        };
        let Some((key, label)) = picked else { return false };
        if let Some(Dialog::BarSettings(b)) = self.dialog.as_mut() {
            b.drag = Some(bar_settings::BarDrag { key, label, at: (x, y), from: None });
        }
        true
    }

    /// A command dragged from Command Bar Settings' tree let go at (`x`, `y`): put on the bar where it
    /// lands (see `build::bar_drop_at`), kept in the preferences; nothing elsewhere.
    fn bar_drop(&mut self, e: &mut Editor, key: &'static str, x: f32, y: f32) {
        let Some(d) = self.dialog.as_ref() else { return };
        let Dialog::BarSettings(b) = d else { return };
        let bar = b.bar;
        let dialog = d.rect_on(self.area, self.dialog_lift(), self.work.app);
        let Some((g, i, _)) = build::bar_drop_at(self, e, bar, dialog, x, y) else { return };
        let mut layout = bar.layout(self.desktop, self.mobile_shown(), e.prefs());
        bar_settings::insert_button(&mut layout, key, g, i);
        e.set_prefs(bar.keep(e.prefs(), Some(layout)));
        e.mark_settings_changed();
    }

    /// The tool, group and sub tool in hand (what the ticks of Select with checkbox go with).
    fn sub_hand(e: &Editor) -> [usize; 3] {
        let set = e.tools();
        [set.current(), set.tool().map_or(0, |t| t.selected), set.group().map_or(0, |g| g.selected)]
    }

    /// The tool group palette's ticked rows in list order while Select with checkbox is on (the
    /// sub tool in hand's among them), else the sub tool in hand's alone.
    pub(crate) fn ticked_sub_tools(&self, e: &Editor) -> Vec<usize> {
        let Some(g) = e.tools().group() else { return Vec::new() };
        let mut ticked = vec![g.selected];
        if e.prefs().sub_tool_checks && self.sub_ticks.0 == Self::sub_hand(e) {
            ticked.extend(self.sub_ticks.1.iter().copied().filter(|i| *i < g.sub_tools.len()));
        }
        ticked.sort_unstable();
        ticked.dedup();
        ticked
    }

    /// Whether the ticked sub tools (the one in hand at least) are all locked: Lock's tick.
    pub(crate) fn all_ticked_locked(&self, e: &Editor) -> bool {
        let Some(g) = e.tools().group() else { return false };
        self.ticked_sub_tools(e).iter().all(|i| g.sub_tools.get(*i).is_some_and(|s| s.is_locked()))
    }

    /// The ticked sub tools can be deleted: some of the group's are left (one delete keeps a
    /// group's last sub tool, measured).
    pub(crate) fn can_delete_sub_tools(&self, e: &Editor) -> bool {
        e.tools().op().is_none()
            && e.tools().group().is_some_and(|g| self.ticked_sub_tools(e).len() < g.sub_tools.len())
    }

    /// Row `i`'s checkbox pressed: ticked or unticked (the sub tool in hand's stays ticked: what a
    /// press on its own box does is not measured).
    fn tick_sub_tool(&mut self, e: &Editor, i: usize) {
        let hand = Self::sub_hand(e);
        if self.sub_ticks.0 != hand {
            self.sub_ticks = (hand, Vec::new());
        }
        if i == hand[2] || e.tools().group().is_none_or(|g| i >= g.sub_tools.len()) {
            return;
        }
        match self.sub_ticks.1.iter().position(|t| *t == i) {
            Some(k) => {
                self.sub_ticks.1.remove(k);
            }
            None => self.sub_ticks.1.push(i),
        }
    }

    /// The slot follows the tool in hand (after a key or command picked another).
    pub(crate) fn follow_tool(&mut self, e: &Editor, t: &mut Touches) {
        if let Some(tool) = e.tools().tool() {
            self.slot = palettes::slot_of_tool(&tool.name);
            t.mode = ToolMode::Draw;
            self.bump();
        }
    }

    /// The sub tool in hand came there from outside the palettes (a file brought in, a tool material):
    /// its tool is the one in use, whatever tool was (a view tool, one of another sort).
    pub(crate) fn use_hand(&mut self, e: &mut Editor, t: &mut Touches) {
        let Some(slot) = e.tools().tool().map(|t| palettes::slot_of_tool(&t.name)) else { return };
        if self.slot != slot || t.mode != ToolMode::Draw {
            self.select_slot(e, t, slot);
        }
        self.bump();
    }

    fn set_sub_active(&mut self, e: &mut Editor, sub: bool) {
        if sub != self.sub_active {
            // the colour drawn with is always the editor's main one: the two change places
            e.swap_colours();
            self.sub_active = sub;
        }
    }

    /// The colours as their icons show them: (main, sub).
    pub(crate) fn shown_colours(&self, e: &Editor) -> (Rgba, Rgba) {
        if self.sub_active { (e.sub_colour(), e.colour()) } else { (e.colour(), e.sub_colour()) }
    }

    /// Sets the colour drawn with, keeping the wheel's hue while it is grey.
    /// A page chosen from the colour slider's menu (measured): it heads the strip with the page that
    /// was shown under it, the strip's other page going to the menu's end.
    pub(crate) fn choose_slider_page(&mut self, page: SliderPage) {
        let shown = self.slider_page;
        let [a, b, ..] = self.slider_order;
        let other = if a == shown { b } else { a };
        let mut rest: Vec<SliderPage> =
            self.slider_order.iter().skip(2).copied().filter(|p| *p != page && *p != other && *p != shown).collect();
        if page != shown && other != page {
            rest.push(other);
        }
        let mut order = vec![page];
        if shown != page {
            order.push(shown);
        }
        order.extend(rest);
        for p in SliderPage::FIRST {
            if !order.contains(&p) {
                order.push(p);
            }
        }
        if let [o0, o1, o2, o3, ..] = order.as_slice() {
            self.slider_order = [*o0, *o1, *o2, *o3];
        }
        self.slider_page = page;
    }

    /// The inks the CMYK page shows: those its sliders set while the colour is still the one they
    /// made, else the colour's own.
    pub(crate) fn slider_inks(&self, e: &Editor) -> [f32; 4] {
        let hex = e.colour().rgb_hex() & 0xFF_FFFF;
        match self.slider_cmyk {
            Some((c, inks)) if c == hex => inks,
            _ => crate::spaces::cmyk(hex),
        }
    }

    /// The colour from the CMYK page's inks (each held to 0..1, whole percents).
    fn set_inks(&mut self, e: &mut Editor, inks: [f32; 4]) {
        let inks = inks.map(|v| (v.clamp(0.0, 1.0) * 100.0).round() / 100.0);
        let hex = crate::spaces::cmyk_hex(inks);
        self.set_colour(e, Rgba::from_rgb_hex(hex));
        self.slider_cmyk = Some((hex, inks));
    }

    /// The colour from L*a*b* numbers (whole numbers; L 0..100, a and b -128..127).
    fn set_lab(&mut self, e: &mut Editor, l: f32, a: f32, b: f32) {
        let hex = crate::spaces::lab_hex(
            l.round().clamp(0.0, 100.0),
            a.round().clamp(-128.0, 127.0),
            b.round().clamp(-128.0, 127.0),
        );
        self.set_colour(e, Rgba::from_rgb_hex(hex));
    }

    /// One of the colour slider's numbers moved to `t` of its track (0..1) or by `by` steps.
    fn colour_slider_to(&mut self, e: &mut Editor, s: SliderId, t: Option<f32>, by: f32) {
        let c = e.colour();
        let (_, sat, val) = c.to_hsv();
        let at = |now: f32, most: f32| t.map_or(now + by / most, |t| t.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        match s {
            SliderId::Hue => {
                let h = at(self.hue / 360.0, 360.0) * 360.0;
                self.hue = h.round().min(359.0);
                e.set_colour(Rgba::from_hsv(self.hue, sat, val, 1.0));
            }
            SliderId::Saturation => {
                e.set_colour(Rgba::from_hsv(self.hue, (at(sat, 100.0) * 100.0).round() / 100.0, val, 1.0))
            }
            SliderId::Value => {
                e.set_colour(Rgba::from_hsv(self.hue, sat, (at(val, 100.0) * 100.0).round() / 100.0, 1.0))
            }
            SliderId::Cyan | SliderId::Magenta | SliderId::Yellow | SliderId::Black => {
                let mut inks = self.slider_inks(e);
                let k = match s {
                    SliderId::Cyan => 0,
                    SliderId::Magenta => 1,
                    SliderId::Yellow => 2,
                    _ => 3,
                };
                if let Some(v) = inks.get_mut(k) {
                    *v = at(*v, 100.0);
                }
                self.set_inks(e, inks);
            }
            SliderId::LabL | SliderId::LabA | SliderId::LabB => {
                let (l, a, b) = crate::spaces::lab(c.rgb_hex() & 0xFF_FFFF);
                let ab = |now: f32| at((now + 128.0) / 255.0, 255.0) * 255.0 - 128.0;
                match s {
                    SliderId::LabL => self.set_lab(e, at(l / 100.0, 100.0) * 100.0, a, b),
                    SliderId::LabA => self.set_lab(e, l, ab(a), b),
                    _ => self.set_lab(e, l, a, ab(b)),
                }
            }
            _ => {}
        }
    }

    pub(crate) fn set_colour(&mut self, e: &mut Editor, c: Rgba) {
        let (h, s, v) = c.to_hsv();
        if s > 1e-3 && v > 1e-3 {
            self.hue = h;
        }
        e.set_colour(c);
    }

    /// Pick screen color's pointer at screen pixels (`sx`, `sy`): the canvas's colour shown there
    /// (over the window's surround), the interface's over it added as the frame is drawn.
    fn screen_pick_follow(&mut self, e: &mut Editor, sx: f32, sy: f32) {
        let behind = self.theme.colours().surround & 0xFF_FFFF;
        let canvas = if self.canvas_rect().contains(sx / self.density, sy / self.density) {
            e.colour_shown(Vec2::new(sx, sy), behind)
        } else {
            None
        };
        if let Some(sp) = self.screen_pick.as_mut() {
            sp.at = (sx / self.density, sy / self.density);
            sp.canvas = canvas;
        }
    }

    // ---- dragging ----

    /// Where a sub tool dragged along its list to `y` would land: before the row whose upper half
    /// holds `y`, else after the last; among the phone's cells, before the one whose left half holds
    /// `x` in the line at `y`.
    pub(crate) fn drop_slot(&self, x: f32, y: f32) -> usize {
        if self.tool_cells() {
            return mobile::tool_page::cell_slot(&self.hits, x, y);
        }
        slot_among(&self.hits, y, |h| if let Hit::SubTool(i) = h { Some(*i) } else { None })
    }

    /// Where a layer row dragged to `y` lands: beside the row under it (above in its top half,
    /// below in its bottom half) or, in a folder's middle third, into the folder.
    pub(crate) fn layer_drop(&self, e: &Editor, y: f32) -> Option<(u64, craftstudiopaint_engine::document::Drop)> {
        use craftstudiopaint_engine::document::Drop;
        let mut rows: Vec<(u64, R)> = self
            .hits
            .iter()
            .filter_map(|(r, h)| if let Hit::LayerRow(i) = h { Some((*i, *r)) } else { None })
            .collect();
        rows.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
        let first = rows.first().copied()?;
        if y < first.1.y {
            return Some((first.0, Drop::Above));
        }
        for (id, r) in &rows {
            if y < r.y || y >= r.bottom() + 2.0 {
                continue;
            }
            let folder = e.document().layer(*id).is_some_and(|l| l.is_folder());
            let t = (y - r.y) / r.h.max(1.0);
            return Some(match (folder, t) {
                (true, t) if (1.0 / 3.0..2.0 / 3.0).contains(&t) => (*id, Drop::Into),
                (_, t) if t < 0.5 => (*id, Drop::Above),
                _ => (*id, Drop::Below),
            });
        }
        rows.last().map(|(id, _)| (*id, Drop::Below))
    }

    /// A pointer on the edge keyboard: its button (tapped shows or hides the keys, dragged moves it
    /// up and down) or a key (held, or latched; Esc acts at once). True when it took the event.
    fn edge_pointer(&mut self, e: &mut Editor, t: &mut Touches, ev: &PointerEvent, x: f32, y: f32) -> bool {
        // (in the edge keyboard's own units)
        self.edge_laid();
        let k = self.edge_scale();
        let area = self.edge_area().scaled(1.0 / k);
        let (x, y) = (x / k, y / k);
        match ev.phase {
            Phase::Down => {
                if self.press.is_none() && self.edge.drag.is_none() && self.edge.button(area).contains(x, y) {
                    self.edge.grab(ev.id, y);
                    return true;
                }
                // the key column's ground below its last key takes the press too
                let Some(key) = self.edge.key_at(area, x, y) else {
                    return self.edge.open && x >= area.right() - self.edge.cell;
                };
                if self.edge.press(ev.id, key) == edge::Pressed::Escape {
                    self.key_event(e, t, "Escape", false, false, false);
                }
                t.set_edge_keys(e, self.edge.held_keys());
                true
            }
            Phase::Move => {
                if self.edge.drag.is_some_and(|d| d.id == ev.id) {
                    self.edge.drag_to(area, y);
                    return true;
                }
                self.edge.holds(ev.id)
            }
            Phase::Up | Phase::Cancel => {
                if self.edge.drag.is_some_and(|d| d.id == ev.id) {
                    let was = self.edge.open;
                    self.edge.let_go(ev.phase == Phase::Up);
                    if self.edge.open != was {
                        // the interface laid out again beside the key column, the view keeping its
                        // zoom and middle (measured)
                        self.area = self.interface_area();
                        e.set_viewport_keeping_view(self.viewport());
                        self.bump();
                    }
                    return true;
                }
                if self.edge.release(ev.id) {
                    t.set_edge_keys(e, self.edge.held_keys());
                    return true;
                }
                false
            }
        }
    }

    fn drag(&mut self, e: &mut Editor, t: &mut Touches, x: f32, y: f32) {
        let Some(p) = self.press else { return };
        let r = p.rect;
        let tx = if r.w > 0.0 { ((x - r.x) / r.w).clamp(0.0, 1.0) } else { 0.0 };
        let ty = if r.h > 0.0 { ((y - r.y) / r.h).clamp(0.0, 1.0) } else { 0.0 };
        let (dx, dy) = (x - p.last.0, y - p.last.1);
        let _ = t;
        match p.hit {
            Hit::Slider(SliderId::Watermark(k)) if k < export_watermark::OPACITY_BAR => {
                self.watermark_drag(p.start, (x, y), (t.keys.shift, t.keys.alt), p.finger, self.now - p.at)
            }
            Hit::Slider(s) if s.is_graph() => self.curve_drag(e, s, p, (x, y)),
            Hit::Slider(s) => self.slide(e, s, tx, ty, dx, dy, r),
            Hit::TextHandle(k) => {
                // the handle follows the pointer on the canvas (screen pixels to canvas pixels)
                let d = self.density;
                if let Some(c) = e.screen_to_canvas(Vec2::new(x * d, y * d)) {
                    e.resize_editing_text(k, c);
                }
            }
            Hit::TextArc(k) => {
                // the stretch's start or end follows the pointer round the circle
                let d = self.density;
                if let Some(c) = e.screen_to_canvas(Vec2::new(x * d, y * d)) {
                    e.drag_editing_text_arc(k, c);
                }
            }
            Hit::TextTurn => {
                // turned by how far the pointer has gone round the box's middle since the press
                let d = self.density;
                let (sx, sy) = p.start;
                if let (Some(from), Some(to)) =
                    (e.screen_to_canvas(Vec2::new(sx * d, sy * d)), e.screen_to_canvas(Vec2::new(x * d, y * d)))
                {
                    e.turn_editing_text(from, to);
                }
            }
            Hit::FloatTitle(i) => self.float_moved(i, dx, dy, x, y),
            Hit::MatSplit(k) => self.material_split(k, dx),
            Hit::FloatEdge(i, edge) => self.float_resized(i, edge, dx, dy),
            // Window › Palette dock › Fix the width of palette dock: the columns keep their widths
            Hit::ColumnSplit { .. } if self.work.fixed_width => {}
            // Lock palette height: the booths keep theirs
            Hit::BoothSplit { .. } if self.work.fixed_height => {}
            Hit::ColumnSplit { side, col } => {
                let d = if side == Side::Left { dx } else { -dx };
                if let Some(c) = self.work.column_mut(side, col)
                    && !c.collapsed
                {
                    c.width = (c.width + d).clamp(layout::MIN_COLUMN, 800.0);
                }
                self.sync_viewport(e);
            }
            Hit::PaletteGrab => self.popup_dragged(r, p.start, x, y),
            Hit::ToolDivider => self.divider_dragged(p.start.0, x),
            // the split list's bar: dragged up, the lower pane opens (its room checked as it draws)
            Hit::LayerSplitBar => {
                if let Some(h) = self.layer_split.as_mut() {
                    *h = (*h - dy).max(palettes::LAYER_SPLIT_BAR);
                }
            }
            Hit::BoothSplit { side, col, booth } => {
                let tab = self.work.metrics().tab_row;
                if let Some(c) = self.work.column_mut(side, col) {
                    let n = booth as usize;
                    // the booth under the splitter: the next one shown (one with every palette hidden
                    // takes no room)
                    let next = (n + 1..c.booths.len())
                        .find(|k| c.booths.get(*k).is_some_and(|b| !b.tabs.is_empty()))
                        .unwrap_or(n + 1);
                    if let Some(h) = c.booths.get_mut(n).and_then(|b| b.height.as_mut()) {
                        *h = (*h + dy).max(tab * 2.0);
                    } else if let Some(h) = c.booths.get_mut(next).and_then(|b| b.height.as_mut()) {
                        *h = (*h - dy).max(tab * 2.0);
                    }
                }
            }
            Hit::ColourRing => {
                let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                let hue = images::ring_hue((y - cy).atan2(x - cx).to_degrees());
                self.hue = hue;
                if self.wheel_hls && !self.simple {
                    let (_, l, s) = crate::spaces::to_hls(e.colour());
                    e.set_colour(crate::spaces::from_hls(hue, l, s));
                } else {
                    let (_, s, v) = e.colour().to_hsv();
                    e.set_colour(Rgba::from_hsv(hue, s, v, 1.0));
                }
            }
            // the triangle: lightness down it, saturation across the width it has there
            Hit::ColourSquare if self.wheel_hls && !self.simple => {
                let l = (1.0 - ty).clamp(0.0, 1.0);
                let span = 1.0 - (2.0 * l - 1.0).abs();
                let s = if span > 1e-4 { (tx / span).clamp(0.0, 1.0) } else { 0.0 };
                e.set_colour(crate::spaces::from_hls(self.hue, l, s));
            }
            // the colour wheel's square: the colour whose marker stands at the press
            Hit::ColourSquare if !self.simple => {
                let (s, down) = (palettes::square_share(x - r.x, r.w), palettes::square_share(y - r.y, r.h));
                e.set_colour(Rgba::from_hsv(self.hue, s, 1.0 - down, 1.0));
            }
            Hit::ColourSquare => e.set_colour(Rgba::from_hsv(self.hue, tx, 1.0 - ty, 1.0)),
            Hit::PickSquare => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    // the ring's square is always saturation across and value down; its triangle under
                    // HLS lightness down and saturation across the width it has there
                    if c.way == 1 && c.hls {
                        let l = (1.0 - ty).clamp(0.0, 1.0);
                        let span = 1.0 - (2.0 * l - 1.0).abs();
                        let s = if span > 1e-4 { (tx / span).clamp(0.0, 1.0) } else { 0.0 };
                        c.set_hls(c.hsv.0, l, s);
                    } else if c.way == 1 {
                        c.set_hsv(c.hsv.0, tx, 1.0 - ty);
                    } else {
                        c.press_square(tx, ty);
                    }
                }
            }
            Hit::PickHue => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    c.press_bar(ty);
                }
            }
            Hit::PickScreen => {
                // the eyedropper: the canvas's colour under the press, then it is off again
                let d = self.density;
                let under = e.colour_under(Vec2::new(x * d, y * d));
                let mut preview = false;
                match self.dialog.as_mut() {
                    Some(Dialog::ColourPick(c)) => {
                        if let Some(rgb) = under {
                            c.set_rgb(rgb);
                        }
                        c.dropper = false;
                    }
                    // Select Color Gamut's: the colour picked and selected by at once
                    Some(Dialog::ColourGamut(g)) => {
                        if let Some(at) = e.screen_to_canvas(Vec2::new(x * d, y * d))
                            && e.select_colour_gamut(at, g.margin, g.mode, g.refer())
                        {
                            g.steps += 1;
                        }
                    }
                    // the radial blur's and distortions' centre: the canvas point pressed
                    Some(Dialog::Adjust(a)) if a.kind.takes_centre() && !a.dropper => {
                        if let Some(at) = e.screen_to_canvas(Vec2::new(x * d, y * d)) {
                            a.centre = Some((at.x, at.y));
                            preview = true;
                        }
                    }
                    // the gradient map's: the node worked on takes it as its own
                    Some(Dialog::Adjust(d)) => {
                        if let Some(rgb) = under {
                            d.map_specify(rgb);
                        }
                        d.dropper = false;
                        preview = true;
                    }
                    _ => {}
                }
                if preview {
                    self.adjust_preview(e);
                }
                self.press = None;
            }
            Hit::PickRing | Hit::PickDisc => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    // the hue by the angle round the middle (as the colour wheel's); the disc's
                    // saturation by the distance out
                    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    let hue = images::ring_hue((y - cy).atan2(x - cx).to_degrees());
                    if p.hit == Hit::PickRing && c.hls {
                        let (_, l, s) = c.hls_numbers();
                        c.set_hls(hue, l, s);
                    } else {
                        let s = if p.hit == Hit::PickDisc {
                            ((x - cx).hypot(y - cy) / (r.w / 2.0).max(1e-3)).min(1.0)
                        } else {
                            c.hsv.1
                        };
                        c.set_hsv(hue, s, c.hsv.2);
                    }
                }
            }
            Hit::PickValue => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    c.set_hsv(c.hsv.0, c.hsv.1, 1.0 - ty);
                }
            }
            Hit::PickStep(k) => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    c.slide_number(usize::from(k), 1.0 - ty);
                }
            }
            Hit::SubViewArea => {
                // with the eyedropper (switched on, or the tool in hand) the colour under the
                // pointer, else the picture moves (measured)
                let d = self.density;
                if self.sub_view.eyedropper || matches!(palettes::slot_mode(self.slot), ToolMode::Eyedropper) {
                    if let Some(c) = self.sub_view.colour_at((x - r.x) * d, (y - r.y) * d) {
                        self.set_colour(e, c);
                    }
                } else {
                    self.sub_view.pan_by(dx * d, dy * d);
                }
            }
            Hit::TimelineRuler => self.timeline_drag(e, None, r, x),
            Hit::TimelineTrack(folder) => self.timeline_drag(e, Some(folder), r, x),
            Hit::NavPreview => {
                let (cw, ch) = e.canvas_size();
                let (s, ox, oy) = images::fit(cw, ch, r.w, r.h);
                if s > 0.0 {
                    let canvas = Vec2::new((x - r.x - ox) / s, (y - r.y - oy) / s);
                    let now = e.to_screen().apply(canvas);
                    let centre = e.view_centre();
                    e.gesture(Vec2::ZERO, centre - now, 1.0, 0.0);
                }
            }
            Hit::Scroll(s) => self.scroll_by(s, -dy),
            Hit::DialogMove => {
                if let Some(Dialog::Adjust(a)) = self.dialog.as_mut() {
                    a.at = (a.at.0 + dx, a.at.1 + dy);
                }
            }
            Hit::AdvancedMove => {
                if let Some(a) = self.advanced.as_mut() {
                    a.at = (a.at.0 + dx, a.at.1 + dy);
                }
            }
            Hit::PenPressureMove => {
                if let Some(p) = self.pen_pressure.as_mut() {
                    p.at = (p.at.0 + dx, p.at.1 + dy);
                }
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn slide(&mut self, e: &mut Editor, s: SliderId, tx: f32, ty: f32, dx: f32, dy: f32, r: R) {
        match s {
            SliderId::BrushSize => {
                e.set_tool_size(panels::slider_value(
                    craftstudiopaint_engine::subtool::MIN_SIZE,
                    craftstudiopaint_engine::subtool::MAX_SIZE,
                    0.1,
                    true,
                    1.0 - ty,
                ));
            }
            SliderId::SimpleSize => {
                e.set_tool_size(panels::slider_value(
                    craftstudiopaint_engine::subtool::MIN_SIZE,
                    craftstudiopaint_engine::subtool::MAX_SIZE,
                    0.1,
                    true,
                    tx,
                ));
            }
            SliderId::FoilTurn => self.foil_turn(dx, dy, r),
            SliderId::FoilEdge(k) => self.foil_resize(k, dx, dy),
            // 1 to 100
            SliderId::SimpleOpacity => e.set_opacity(((tx * 100.0).round() / 100.0).max(0.01)),
            SliderId::Opacity => e.set_opacity(((1.0 - ty) * 100.0).round() / 100.0),
            // the Approximate Color palette's spreads, 0 to 100 % along their bars in whole percents
            // (ours: the measured bars' 40 % only)
            SliderId::ApproxV | SliderId::ApproxS => {
                let t = (f64::from(if s == SliderId::ApproxV { tx } else { ty }) * 100.0).round() / 100.0;
                e.edit_colours(|c, _| {
                    let range = if s == SliderId::ApproxV { &mut c.approx.v_range } else { &mut c.approx.s_range };
                    let was = *range;
                    *range = t;
                    (was - t).abs() > 1e-9
                });
            }
            SliderId::LightWay => {
                let row = panels::find_row(e, panels::scene_item::LIGHT_WAY).map(|r| r.control);
                if let Some(Control::Ball { front, .. }) = row {
                    panels::set_light_way(e, 2.0 * tx - 1.0, 1.0 - 2.0 * ty, !front);
                }
            }
            SliderId::GradientBar => {
                // the hit is the bar widened by its inset each side, the wedges and a margin under it
                self.bar_y = if self.bar_grab.is_none() { r.y + ty * r.h } else { self.bar_y + dy };
                let gone = self.bar_y > r.bottom() + palettes::GRADIENT_OFF;
                let span = (r.w - 2.0 * palettes::GRADIENT_INSET).max(1.0);
                let t = ((tx * r.w - palettes::GRADIENT_INSET) / span).clamp(0.0, 1.0);
                let (main, sub) = (e.colour(), e.sub_colour());
                let Some(craftstudiopaint_engine::optools::OpSettings::Gradient(g)) = e.tools_mut().op_mut() else {
                    return;
                };
                match self.bar_grab {
                    None => {
                        let i = g.grab_node(t, palettes::GRADIENT_INSET / span, main, sub);
                        self.bar_grab = Some(Some(i));
                    }
                    Some(Some(i)) if gone && g.delete_node(i) => self.bar_grab = Some(None),
                    Some(Some(i)) => g.move_node(i, t),
                    Some(None) => {}
                }
            }
            SliderId::Prop(item) => {
                if let Some(row) = panels::find_row(e, item)
                    && let Control::Slider { min, max, step, log, .. } = row.control
                {
                    panels::set_property(e, item, panels::slider_value(min, max, step, log, tx));
                }
            }
            SliderId::LayerOpacity => {
                e.set_layer_opacity((tx * 100.0).round() / 100.0);
            }
            SliderId::TargetMin(t) => {
                crate::detail::set_target(e, t, None, Some((tx * 100.0).round()));
            }
            SliderId::Dyn(item, n) => {
                let (lo, hi) = n.range();
                crate::detail::set_dynamics_number(e, item, n, (lo + (hi - lo) * tx).round());
            }
            SliderId::Zoom => {
                let (lo, hi) = (crate::editor::MIN_ZOOM_STEP, crate::editor::MAX_ZOOM_STEP);
                let z = lo * (hi / lo).powf(tx);
                let c = e.view_centre();
                e.zoom_to(z, c);
            }
            SliderId::Angle => {
                // to a tenth of a degree over the whole box (measured: presses at 585 and 650 on the
                // 104 px box from 565 set -110.8 and 114.2)
                let a = (tx * 3600.0 - 1800.0).round() / 10.0;
                let now = e.rotation_degrees();
                e.rotate_by(a - now);
            }
            SliderId::SubZoom => self.sub_view.zoom_slide(tx),
            SliderId::PreviewZoom => {
                if let Some(Dialog::ExportPreview(p)) = self.dialog.as_mut() {
                    p.zoom = Some(batch::preview_slider_zoom(tx));
                }
            }
            // the watermark page's sliders (its handles drag by their own way: `watermark_drag`)
            SliderId::Watermark(k) => {
                if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut() {
                    export_watermark::slide(x, k, tx);
                }
            }
            SliderId::PreviewQuality => {
                if let Some(Dialog::ExportPreview(p)) = self.dialog.as_mut() {
                    p.set_quality(&batch::quality_at(tx).to_string());
                }
            }
            SliderId::PreviewScroll(down) => {
                let doc = e.document();
                let lift = self.dialog_lift();
                if let Some(Dialog::ExportPreview(p)) = self.dialog.as_mut() {
                    let picture = p.settings.options.out_size(doc.width, doc.height, doc.dpi);
                    let outer = batch::preview_view(Dialog::ExportPreview(p.clone()).rect_in(self.area, lift));
                    let (view, _, _) = batch::preview_bars(outer);
                    let zoom = batch::preview_zoom(p, outer, picture, self.density) / self.density;
                    let (pw, ph) = (picture.0 as f32 * zoom, picture.1 as f32 * zoom);
                    if down {
                        p.scroll.1 = batch::preview_scrolled(ph, view.h, p.scroll.1, dy, r.h);
                    } else {
                        p.scroll.0 = batch::preview_scrolled(pw, view.w, p.scroll.0, dx, r.w);
                    }
                }
            }
            SliderId::SubAngle => {
                let a = (tx * 360.0 - 180.0).round();
                let now = self.sub_view.angle;
                self.sub_view.turn(a - now);
            }
            SliderId::HScroll | SliderId::VScroll => {
                let (cw, ch) = e.canvas_size();
                let extent = build::scroll_extent(e, self.canvas_rect(), self.density, cw, ch);
                let d = self.density;
                if s == SliderId::HScroll && r.w > 0.0 {
                    e.gesture(Vec2::ZERO, Vec2::new(-dx * extent.0 / r.w * d, 0.0), 1.0, 0.0);
                } else if r.h > 0.0 {
                    e.gesture(Vec2::ZERO, Vec2::new(0.0, -dy * extent.1 / r.h * d), 1.0, 0.0);
                }
            }
            SliderId::Hue
            | SliderId::Saturation
            | SliderId::Value
            | SliderId::Cyan
            | SliderId::Magenta
            | SliderId::Yellow
            | SliderId::Black
            | SliderId::LabL
            | SliderId::LabA
            | SliderId::LabB => self.colour_slider_to(e, s, Some(tx), 0.0),
            SliderId::Red | SliderId::Green | SliderId::Blue => {
                let c = e.colour();
                let v = (tx * 255.0).round() / 255.0;
                let c = match s {
                    SliderId::Red => Rgba::new(v, c.g, c.b, 1.0),
                    SliderId::Green => Rgba::new(c.r, v, c.b, 1.0),
                    _ => Rgba::new(c.r, c.g, v, 1.0),
                };
                self.set_colour(e, c);
            }
            SliderId::List(list) => {
                let (content, view) = self.extents.get(&list).copied().unwrap_or((0.0, 0.0));
                if r.h > 0.0 {
                    self.scroll_by(list, dy * content.max(view) / r.h);
                }
            }
            SliderId::GamutMargin => {
                if let Some(Dialog::ColourGamut(g)) = self.dialog.as_mut() {
                    g.slide(ty);
                }
            }
            // the box follows the slider (read)
            SliderId::WidthPopup => {
                if let Some(d) = self.dialog.as_mut() {
                    d.slide_width(ty);
                }
            }
            SliderId::ExportPopup => {
                if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut() {
                    export_popup::slide(x, ty);
                }
            }
            SliderId::PageSlider => self.slide_page_slider(ty),
            // the curves' points are dragged by `curve_drag`
            SliderId::PenPressure | SliderId::OutputCurve | SliderId::DynCurve(..) => {}
            SliderId::DisplayDpi => {
                if let Some(Dialog::DisplayResolution(d)) = self.dialog.as_mut() {
                    let (lo, hi) = crate::prefs::DISPLAY_DPI;
                    d.dpi = crate::prefs::display_dpi(lo + tx.clamp(0.0, 1.0) * (hi - lo));
                }
            }
            SliderId::LineTone(i) => {
                if let Some(Dialog::LinesTones(d)) = self.dialog.as_mut() {
                    d.slide(i, if i == linetone::ROWS { ty } else { tx });
                }
            }
            SliderId::Adjust(id) => {
                let (area, lift) = (self.area, self.dialog_lift());
                let (x, y) = (r.x + tx * r.w, r.y + ty * r.h);
                if let Some(Dialog::Adjust(a)) = self.dialog.as_mut() {
                    let t = if (adjust::WEDGE..adjust::CURVE).contains(&id) {
                        // the level wedges along the histogram's width
                        let hb = adjust::AdjustDialog::histogram_track(a.rect(area, lift));
                        if hb.w > 0.0 { (x - hb.x) / hb.w } else { 0.0 }
                    } else if r.w > 8.0 {
                        // the hit is the track widened by 4 units each side
                        (x - r.x - 4.0) / (r.w - 8.0)
                    } else {
                        0.0
                    };
                    let held = a.grab.is_some();
                    a.slide(id, t.clamp(0.0, 1.0));
                    // the gradient tool's node pulled well under the bar goes (as on its palette
                    // bar; the pointer's height followed past the hit)
                    if id == adjust::MAP_BAR {
                        self.bar_y = if held { self.bar_y + dy } else { y };
                        if self.bar_y > r.bottom() + palettes::GRADIENT_OFF {
                            a.map_drop();
                        }
                    }
                }
                self.adjust_preview(e);
            }
            SliderId::LayerProp(i) => {
                let (min, max) = layer_prop_range(i);
                let v = min + ((tx * r.w - 4.0) / (r.w - 8.0).max(1.0)).clamp(0.0, 1.0) * (max - min);
                layer_prop_set(e, i, v.round());
            }
        }
    }

    /// A slider let go.
    /// A handle `k` of the watermark page's preview dragged from `from` (where it went down) to
    /// `to`, units.
    /// The watermark's preview dragged from `from` to `to`: the part of its frame the press took
    /// found where it went down (a finger's grip wider), then moved, scaled or turned by it.
    fn watermark_drag(&mut self, from: (f32, f32), to: (f32, f32), keys: (bool, bool), finger: bool, held: f64) {
        let Some(d @ Dialog::ExportSettings(_)) = self.dialog.as_ref() else { return };
        let view = self.watermark_view(d.rect_in(self.area, self.dialog_lift()));
        let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut() else { return };
        if x.watermark_before.is_none() {
            return;
        }
        let out = x.out_size();
        let pic = export_watermark::picture_rect(view, out);
        let (start, part, started) = x
            .watermark_grab
            .get_or_insert_with(|| {
                let w = x.options.watermark.clone();
                let part = export_watermark::hit(&w, pic, out, from, finger);
                (w, part, false)
            })
            .clone();
        // the press becomes a drag only once the pointer has gone far enough or been held long
        // enough (read); then it drags from the press
        if !started {
            if !export_watermark::drag_starts(from, to, held) {
                return;
            }
            if let Some(g) = x.watermark_grab.as_mut() {
                g.2 = true;
            }
        }
        if let Some(k) = part {
            export_watermark::drag(&mut x.options.watermark, &start, k, (from, to), pic, out, keys);
        }
    }

    /// The graph of `s` as it stands on the screen.
    fn graph_of(&self, s: SliderId) -> Option<R> {
        self.graphs.iter().rev().find(|(id, _)| *id == s).map(|(_, g)| *g)
    }

    /// Whether a finger at `at` on `hit` is on a point of a setting's dynamics curve (the one graph in
    /// a list that scrolls).
    fn on_curve_point(&self, e: &Editor, hit: Hit, at: (f32, f32)) -> bool {
        let Hit::Slider(s @ SliderId::DynCurve(item, input)) = hit else { return false };
        let (Some(g), Some(f)) = (self.graph_of(s), crate::detail::effector(e.settings(), item)) else { return false };
        let spot = curve_edit::Spot::new(g, at, at, true);
        curve_edit::nearest(f.curve(input).points(), spot.down, spot.size, true).is_some()
    }

    /// The press `p` on the graph of `s`, now at `to`: the point it took follows (`curve_edit`).
    fn curve_drag(&mut self, e: &mut Editor, s: SliderId, p: Press, to: (f32, f32)) {
        let Some(g) = self.graph_of(s) else { return };
        let spot = curve_edit::Spot::new(g, p.start, to, p.finger);
        match s {
            SliderId::DynCurve(item, input) => {
                let Some(f) = crate::detail::effector(e.settings(), item) else { return };
                let mut pts = f.curve(input).points().to_vec();
                if curve_edit::follow(&mut pts, &mut self.curve_grab, &spot, curve_edit::DYNAMICS_POINTS) {
                    crate::detail::set_dynamics_curve(e, item, input, &pts);
                }
            }
            SliderId::PenPressure => self.pen_pressure_slide(&spot),
            // the sub tool in hand takes the curve as it changes (read: the popup has no buttons)
            SliderId::OutputCurve => {
                if let Some(Dialog::OutputCurve(c)) = self.dialog.as_mut() {
                    c.slide(&spot);
                    if let Some(craftstudiopaint_engine::optools::OpSettings::Fill(f)) = e.tools_mut().op_mut()
                        && f.graph != c.curve()
                    {
                        f.graph = c.curve();
                        e.mark_settings_changed();
                    }
                }
            }
            SliderId::Adjust(id) => {
                if let Some(Dialog::Adjust(a)) = self.dialog.as_mut() {
                    a.curve_drag(id, &spot);
                }
                self.adjust_preview(e);
            }
            _ => {}
        }
    }

    fn drag_done(&mut self) {
        self.bar_grab = None;
        self.curve_grab = None;
        if let Some(p) = self.pen_pressure.as_mut() {
            p.grab = None;
        }
        // the quality's popup slider closes when let go, the file then sized again
        if let Some(Dialog::ExportPreview(p)) = self.dialog.as_mut()
            && p.quality_popup
        {
            p.quality_popup = false;
        }
        match self.dialog.as_mut() {
            Some(Dialog::ExportSettings(x)) => {
                // the strength's popup slider closes when let go (as the preview's quality's)
                x.watermark_grab = None;
                x.strength_popup = false;
            }
            Some(Dialog::Adjust(a)) => a.grab = None,
            Some(Dialog::OutputCurve(c)) => c.grab = None,
            Some(Dialog::LinesTones(d)) => d.let_go(),
            _ => {}
        }
    }

    /// A setting's spin arrow: a step up or down.
    fn spin(&mut self, e: &mut Editor, s: SliderId, up: bool) {
        let sign = if up { 1.0 } else { -1.0 };
        match s {
            SliderId::Prop(item) => {
                if let Some(row) = panels::find_row(e, item)
                    && let Control::Slider { min, max, step, value, .. } = row.control
                {
                    let step = if item == craftstudiopaint_engine::subtool::item::SIZE {
                        // the brush size goes through its presets
                        let next = if up {
                            commands::SIZE_STEPS.iter().copied().find(|v| *v > value + 1e-3)
                        } else {
                            commands::SIZE_STEPS.iter().rev().copied().find(|v| *v < value - 1e-3)
                        };
                        if let Some(n) = next {
                            panels::set_property(e, item, n);
                        }
                        return;
                    } else {
                        step.max(1e-3)
                    };
                    panels::set_property(e, item, (value + sign * step).clamp(min, max));
                }
            }
            SliderId::LayerOpacity => {
                let now = e.document().layer(e.layer()).map_or(1.0, |l| l.opacity);
                e.set_layer_opacity((now + sign * 0.01).clamp(0.0, 1.0));
            }
            SliderId::GamutMargin => {
                if let Some(Dialog::ColourGamut(g)) = self.dialog.as_mut() {
                    g.step(if up { 1 } else { 2 });
                }
            }
            SliderId::WidthPopup => {
                if let Some(d) = self.dialog.as_mut() {
                    d.step_width(if up { 1 } else { 2 });
                }
            }
            SliderId::ExportPopup => {
                if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut() {
                    export_popup::step(x, if up { 1 } else { 2 });
                }
            }
            SliderId::DisplayDpi => {
                if let Some(Dialog::DisplayResolution(d)) = self.dialog.as_mut() {
                    d.dpi = crate::prefs::display_dpi(d.dpi + sign * crate::prefs::DISPLAY_DPI_STEP);
                }
            }
            SliderId::Watermark(k) => {
                if let Some(Dialog::ExportSettings(x)) = self.dialog.as_mut() {
                    export_watermark::spin(x, k, up);
                }
            }
            SliderId::LineTone(i) => {
                if let Some(Dialog::LinesTones(d)) = self.dialog.as_mut() {
                    d.spin(i, up);
                }
            }
            SliderId::Adjust(i) => {
                if let Some(Dialog::Adjust(a)) = self.dialog.as_mut() {
                    a.spin(usize::from(i), up);
                }
                self.adjust_preview(e);
            }
            SliderId::LayerProp(i) => {
                layer_prop_set(e, i, layer_prop(e, i) + sign);
            }
            SliderId::TargetMin(t) => {
                let now = crate::detail::target_state(e.settings(), t).1;
                crate::detail::set_target(e, t, None, Some(now.round() + sign));
            }
            SliderId::Dyn(item, n) => {
                if let Some(f) = crate::detail::effector(e.settings(), item) {
                    let v = n.value(f).round() + sign;
                    crate::detail::set_dynamics_number(e, item, n, v);
                }
            }
            SliderId::Hue
            | SliderId::Saturation
            | SliderId::Value
            | SliderId::Cyan
            | SliderId::Magenta
            | SliderId::Yellow
            | SliderId::Black
            | SliderId::LabL
            | SliderId::LabA
            | SliderId::LabB => self.colour_slider_to(e, s, None, sign),
            SliderId::Red | SliderId::Green | SliderId::Blue => {
                let c = e.colour();
                let step = |v: f32| ((v * 255.0).round() + sign).clamp(0.0, 255.0) / 255.0;
                let c = match s {
                    SliderId::Red => Rgba::new(step(c.r), c.g, c.b, 1.0),
                    SliderId::Green => Rgba::new(c.r, step(c.g), c.b, 1.0),
                    _ => Rgba::new(c.r, c.g, step(c.b), 1.0),
                };
                self.set_colour(e, c);
            }
            _ => {}
        }
    }

    fn toggle(&mut self, e: &mut Editor, id: ToggleId) {
        match id {
            // the no-picture question's Yes exports without the watermark, its No goes back
            ToggleId::Export(export_watermark::ASK_YES) => self.dialog_ok(e),
            ToggleId::Export(export_watermark::ASK_NO) => self.close_dialog(e),
            // a box's ">": its pop-up slider opens at the release point (read) or closes
            ToggleId::Export(k) if (export_popup::OPEN..export_popup::CLOSE).contains(&k) => {
                let (lift, tablet, (px, py)) = (self.dialog_lift(), !self.desktop, self.release);
                if let Some(d) = self.dialog.as_mut() {
                    let r = d.rect_on(self.area, lift, tablet);
                    if let Dialog::ExportSettings(x) = d {
                        export_popup::flip(x, k - export_popup::OPEN, (px - r.x, py - r.y));
                    }
                }
            }
            ToggleId::ShowCategory => self.show_category = !self.show_category,
            ToggleId::NewPreset(k) => {
                if let Some(Dialog::NewCanvas(n)) = self.dialog.as_mut() {
                    let done = n.preset_press(k);
                    self.new_preset_done(done);
                }
            }
            // a pop-up slider's ">" (or a press beside its open pop-up): the pop-up opens at the
            // release point (read) or closes
            ToggleId::WidthPopup | ToggleId::GamutPopup => {
                let (lift, tablet, (x, y)) = (self.dialog_lift(), !self.desktop, self.release);
                if let Some(d) = self.dialog.as_mut() {
                    let r = d.rect_on(self.area, lift, tablet);
                    d.flip_slider_popup((x - r.x, y - r.y));
                }
            }
            // a phone page's ">" (or a press beside its open pop-up), and the pop-up's step buttons
            ToggleId::PageSlider(id) => self.flip_page_slider(id),
            ToggleId::PageStep(k) => self.step_page_slider(k),
            ToggleId::Target(t) => {
                let on = crate::detail::target_state(e.settings(), t).0;
                crate::detail::set_target(e, t, Some(!on), None);
            }
            ToggleId::DynInput(item, input) => {
                let on = crate::detail::effector(e.settings(), item).is_some_and(|f| f.uses(input));
                crate::detail::set_dynamics_input(e, item, input, !on);
            }
            ToggleId::Prop(item) => {
                if let Some(row) = panels::find_row(e, item)
                    && let Control::Toggle { on } = row.control
                {
                    panels::set_property(e, item, if on { 0.0 } else { 1.0 });
                }
            }
            ToggleId::Check(item) => {
                if let Some(row) = panels::find_row(e, item)
                    && let Some(on) = row.check
                {
                    panels::set_check(e, item, !on);
                }
            }
            ToggleId::Plus(item) => panels::toggle_plus(e, item),
            // the list button: split in two, the bar at the list's foot at first (measured)
            ToggleId::LayerSplit => {
                self.layer_split = if self.layer_split.is_some() { None } else { Some(palettes::LAYER_SPLIT_BAR) };
            }
            ToggleId::DialogPaper
            | ToggleId::DoNotAsk
            | ToggleId::Workspace(_)
            | ToggleId::TabletLayout
            | ToggleId::Pref(_)
            | ToggleId::TouchSize
            | ToggleId::FingerTools
            | ToggleId::DialogEdge
            | ToggleId::DialogRound(_)
            | ToggleId::DialogSmooth
            | ToggleId::DialogPlace(_)
            | ToggleId::Scaling(_)
            | ToggleId::AdjustPreview
            | ToggleId::AdjustCheck
            | ToggleId::AdjustRange(_)
            | ToggleId::IconColour
            | ToggleId::FrameDraw
            | ToggleId::PerspectiveType(_)
            | ToggleId::PerspectiveLayer
            | ToggleId::ExportAsGroup(_)
            | ToggleId::Export(_)
            | ToggleId::ConvertKeep
            | ToggleId::ConvertBlack
            | ToggleId::ConvertWhite
            | ToggleId::KeepPixels
            | ToggleId::Anchor(_)
            | ToggleId::DivideCols
            | ToggleId::DivideRows
            | ToggleId::DivideMode(_)
            | ToggleId::GridOrigin(_)
            | ToggleId::GamutMode(_)
            | ToggleId::GamutRefer
            | ToggleId::GamutReset
            | ToggleId::GamutStep(_)
            | ToggleId::WidthStep(_)
            | ToggleId::LineTone(_)
            | ToggleId::Anim(_) => {
                if let Some(d) = self.dialog.as_mut() {
                    d.toggle(id);
                }
                // Register and Rename preset: the chosen preset's name ready for typing (measured:
                // Register's new name all selected)
                let register = id == ToggleId::LineTone(linetone::REGISTER);
                if let Some(Dialog::LinesTones(d)) = self.dialog.as_mut()
                    && std::mem::take(&mut d.ask_name)
                {
                    let id = FieldId::LineTone(linetone::PRESET_NAME);
                    self.field = Some((id, d.field(linetone::PRESET_NAME)));
                    self.field_selected = if register { self.field.clone() } else { None };
                }
                self.adjust_preview(e);
            }
        }
    }

    /// A dropdown's items and which is chosen.
    fn choices(&self, e: &Editor, id: ChoiceId) -> (Vec<String>, Option<usize>) {
        match id {
            ChoiceId::MaterialTag(k) => materials::tag_choices(self, k),
            ChoiceId::Prop(item) if item == craftstudiopaint_engine::optools::item::FONT => {
                let faces = craftstudiopaint_engine::fonts::faces();
                let now = craftstudiopaint_engine::fonts::chosen(&panels::text_font(e)).info.postscript.clone();
                (faces.iter().map(|f| f.info.display()).collect(), faces.iter().position(|f| f.info.postscript == now))
            }
            ChoiceId::Prop(item) => match panels::find_row(e, item).map(|r| r.control) {
                Some(Control::Choice { options, selected }) => (options, Some(selected as usize)),
                _ => (Vec::new(), None),
            },
            ChoiceId::LayerBlend => {
                let p = layers::layer_panel(e);
                (p.modes, Some(p.mode as usize))
            }
            ChoiceId::LayerPalette => {
                // measured: no colour, the six colours, another colour
                let colours = craftstudiopaint_engine::document::PALETTE_COLOURS;
                let mut items = vec!["No palette color".to_owned()];
                items.extend(colours.iter().map(|(n, _)| (*n).to_owned()));
                items.push("Use other color...".to_owned());
                let now = e.document().layer(e.layer()).and_then(|l| l.palette);
                let selected = match now {
                    None => Some(0),
                    // another colour lights its own line
                    Some(c) => Some(colours.iter().position(|(_, v)| *v == c).map_or(colours.len() + 1, |i| i + 1)),
                };
                (items, selected)
            }
            ChoiceId::PrefsPage => match &self.dialog {
                Some(Dialog::Preferences { page, .. }) => {
                    (dialog::PREFERENCE_PAGES.iter().map(|s| (*s).to_owned()).collect(), Some(usize::from(*page)))
                }
                _ => (Vec::new(), None),
            },
            ChoiceId::DialogSize
            | ChoiceId::DialogDpi
            | ChoiceId::Theme
            | ChoiceId::Pref(_)
            | ChoiceId::AdjustList(_)
            | ChoiceId::BarSource
            | ChoiceId::WorkingProfile
            | ChoiceId::NewExpression
            | ChoiceId::NewUnit
            | ChoiceId::NewTimelapse
            | ChoiceId::NewPreset
            | ChoiceId::Interp => self.dialog.as_ref().map_or((Vec::new(), None), |d| d.choices(id)),
            ChoiceId::NewKinds => self.new_kinds(),
            ChoiceId::CopyValue(_) => (crate::detail::COPY_TO.iter().map(|s| (*s).to_owned()).collect(), None),
            ChoiceId::PickWays => {
                // measured: the five ways by name, the one shown lit
                let way = match self.dialog.as_ref() {
                    Some(Dialog::ColourPick(c)) => Some(usize::from(c.way)),
                    _ => None,
                };
                (dialog::PICK_WAYS.iter().map(|w| (*w).to_owned()).collect(), way)
            }
            ChoiceId::ColourSet => {
                let c = e.colours();
                (c.sets.iter().map(|s| s.name.clone()).collect(), Some(c.current))
            }
            // measured: the pages not in the strip, none lit
            ChoiceId::SliderPage => (self.slider_order.iter().skip(2).map(|p| p.name().to_owned()).collect(), None),
            ChoiceId::PickHueCircle => {
                let hls = matches!(self.dialog.as_ref(), Some(Dialog::ColourPick(c)) if c.hls);
                (vec!["HSV".to_owned(), "HLS".to_owned()], Some(usize::from(hls)))
            }
            // the Timeline palette's list of timelines, else an animation dialog's list
            ChoiceId::Anim(animation::TIMELINE_LIST) => self.timeline_names(e),
            ChoiceId::Anim(animation::KEY_INTERP_LIST) => self.key_interps(e),
            ChoiceId::Anim(_) => self.dialog.as_ref().map_or((Vec::new(), None), |d| d.choices(id)),
            ChoiceId::Expression => {
                let now = e.document().layer(e.layer()).map_or(0, |l| l.expression.index());
                (craftstudiopaint_engine::fills::Expression::NAMES.iter().map(|n| (*n).to_owned()).collect(), Some(now))
            }
        }
    }

    fn choose(&mut self, e: &mut Editor, id: ChoiceId, i: usize) {
        match id {
            ChoiceId::MaterialTag(k) => self.material_tag(k, i),
            ChoiceId::NewKinds => self.choose_new_kind(e, i),
            ChoiceId::SliderPage => {
                if let Some(page) = self.slider_order.iter().skip(2).nth(i).copied() {
                    self.choose_slider_page(page);
                }
            }
            ChoiceId::PickHueCircle => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    c.hls = i == 1;
                }
            }
            ChoiceId::PickWays => {
                if let Some(Dialog::ColourPick(c)) = self.dialog.as_mut() {
                    c.way = (i.min(4)) as u8;
                }
            }
            ChoiceId::Prop(item) if item == craftstudiopaint_engine::optools::item::FONT => {
                if let Some(f) = craftstudiopaint_engine::fonts::faces().get(i) {
                    panels::set_text_font(e, &f.info.postscript);
                }
            }
            ChoiceId::Prop(item) => {
                panels::set_property(e, item, i as f32);
            }
            ChoiceId::LayerBlend => {
                layers::set_layer_mode(e, i as u32);
            }
            ChoiceId::LayerPalette => {
                let colours = craftstudiopaint_engine::document::PALETTE_COLOURS;
                match i {
                    0 => {
                        e.set_palette_colour(None);
                    }
                    _ => match colours.get(i - 1) {
                        Some((_, c)) => {
                            e.set_palette_colour(Some(*c));
                        }
                        // another colour: the colour settings dialog, from the layer's colour (or
                        // black when it has none: measured, whatever the drawing colour)
                        None => {
                            let now = e.document().layer(e.layer()).and_then(|l| l.palette);
                            let start = now.unwrap_or(0x000000);
                            self.dialog = Some(Dialog::ColourPick(Box::new(dialog::ColourPick::new(
                                start,
                                ColourTarget::Palette,
                                None,
                            ))));
                        }
                    },
                }
            }
            ChoiceId::Anim(animation::TIMELINE_LIST) => {
                e.choose_timeline(i);
            }
            ChoiceId::Anim(animation::KEY_INTERP_LIST) => self.choose_key_interp(e, i),
            ChoiceId::Anim(_) => {
                if let Some(d) = self.dialog.as_mut() {
                    d.choose(id, i);
                }
            }
            ChoiceId::PrefsPage => {
                if let Some(Dialog::Preferences { page, .. }) = self.dialog.as_mut() {
                    *page = (i as u8).min(dialog::PREFERENCE_PAGES.len() as u8 - 1);
                }
                // each page opens at its top
                self.scroll.insert(ScrollId::Preferences, 0.0);
            }
            ChoiceId::DialogSize
            | ChoiceId::DialogDpi
            | ChoiceId::Theme
            | ChoiceId::Pref(_)
            | ChoiceId::AdjustList(_)
            | ChoiceId::BarSource
            | ChoiceId::NewExpression
            | ChoiceId::NewUnit
            | ChoiceId::NewTimelapse
            | ChoiceId::NewPreset
            | ChoiceId::Interp => {
                if let Some(d) = self.dialog.as_mut() {
                    d.choose(id, i);
                }
                if id == ChoiceId::BarSource {
                    self.scroll.insert(ScrollId::BarSettings, 0.0);
                }
                self.adjust_preview(e);
            }
            // ours sRGB only: another working profile isn't built (said over the dialog, which stays)
            ChoiceId::WorkingProfile => {
                if i != 0 {
                    self.tell_over(NOT_YET.to_owned());
                }
            }
            ChoiceId::Expression => {
                e.set_expression(craftstudiopaint_engine::fills::Expression::from_index(i));
            }
            ChoiceId::CopyValue(item) => {
                crate::detail::copy_value(e, item, i);
            }
            ChoiceId::ColourSet => {
                e.edit_colours(|c, _| c.show_set(i));
            }
        }
    }
}

/// The layer properties' numbers: 0 the border's thickness, 1 the black and white expression's
/// colour threshold, 2 its opacity threshold.
pub(crate) fn layer_prop(e: &Editor, i: u8) -> f32 {
    use craftstudiopaint_engine::fills::Expression;
    let Some(l) = e.document().layer(e.layer()) else { return 0.0 };
    match (i, l.expression) {
        (0, _) => l.border.thickness,
        (1, Expression::Mono { threshold, .. }) => f32::from(threshold),
        (2, Expression::Mono { alpha, .. }) => f32::from(alpha),
        _ => f32::from(craftstudiopaint_engine::fills::MONO_THRESHOLD),
    }
}

/// A layer properties number's range.
pub(crate) fn layer_prop_range(i: u8) -> (f32, f32) {
    if i == 0 {
        (craftstudiopaint_engine::fills::BORDER_MIN, craftstudiopaint_engine::fills::BORDER_MAX)
    } else {
        (0.0, 255.0)
    }
}

fn layer_prop_set(e: &mut Editor, i: u8, v: f32) {
    use craftstudiopaint_engine::fills::Expression;
    if !v.is_finite() {
        return;
    }
    let (min, max) = layer_prop_range(i);
    let v = v.clamp(min, max);
    if i == 0 {
        e.set_border_thickness(v);
        return;
    }
    let Some(x @ Expression::Mono { .. }) = e.document().layer(e.layer()).map(|l| l.expression) else {
        return;
    };
    let n = v.round() as u8;
    let x = match x {
        Expression::Mono { alpha, black, white, .. } if i == 1 => {
            Expression::Mono { threshold: n, alpha, black, white }
        }
        Expression::Mono { threshold, black, white, .. } => Expression::Mono { threshold, alpha: n, black, white },
        other => other,
    };
    e.set_expression(x);
}

/// Where a tile dragged to (x, y) lands among a grid's tiles (those `pick` numbers): in the row
/// nearest it, before the tile whose left half holds it, else after the row's last.
pub(crate) fn grid_slot(hits: &[(R, Hit)], x: f32, y: f32, pick: impl Fn(&Hit) -> Option<u16>) -> usize {
    let tiles: Vec<(usize, R)> = hits.iter().filter_map(|(r, h)| pick(h).map(|i| (usize::from(i), *r))).collect();
    let off = |r: &R| if y < r.y { r.y - y } else { (y - r.bottom()).max(0.0) };
    let Some(row) = tiles.iter().map(|(_, r)| *r).min_by(|a, b| off(a).total_cmp(&off(b))) else { return 0 };
    let mut in_row: Vec<(usize, R)> = tiles.into_iter().filter(|(_, r)| (r.y - row.y).abs() < 0.5).collect();
    in_row.sort_by_key(|(i, _)| *i);
    in_row
        .iter()
        .find(|(_, r)| x < r.x + r.w / 2.0)
        .map_or_else(|| in_row.last().map_or(0, |(i, _)| i + 1), |(i, _)| *i)
}

/// Where a row dragged along a list to `y` lands, among the rows `pick` numbers: before the row
/// whose upper half holds `y`, else after the last.
fn slot_among(hits: &[(R, Hit)], y: f32, pick: impl Fn(&Hit) -> Option<u16>) -> usize {
    let mut rows: Vec<(u16, R)> = hits.iter().filter_map(|(r, h)| pick(h).map(|i| (i, *r))).collect();
    rows.sort_by_key(|(i, _)| *i);
    for (i, r) in &rows {
        if y < r.y + r.h / 2.0 {
            return usize::from(*i);
        }
    }
    rows.last().map_or(0, |(i, _)| usize::from(*i) + 1)
}

#[cfg(test)]
mod tests;
