//! What a press on the interface lands on, and what its buttons do.

use super::layout::{LayoutKind, Side};
use super::theme::ThemeKind;
use crate::commands::Command;
use crate::layers::LayerAction;

/// Something a button, a menu item or a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Cmd(Command),
    /// The animation work's commands (the Animation menu, the Timeline palette).
    Anim(super::animation::AnimAction),
    /// Simple Mode on (or Studio Mode back).
    SimpleMode(bool),
    /// Simple Mode's way back to Studio Mode: asked about first (unless told not to); the
    /// question's "do not show again" switch.
    SimpleSwitch,
    SimpleNeverAsk,
    /// Simple Mode's Create animation.
    SimpleAnimation,
    /// Simple Mode's menu, its layer strip's list, its tool bar's button `n`, its main, sub or
    /// clear colour, a brush category of its brush list, closing its card, folding its layers.
    SimpleMenu,
    SimpleLayerMenu,
    SimpleTool(u8),
    SimpleColour(u8),
    SimpleCategory(u8),
    SimpleCloseCard,
    /// Simple Mode's colour card's tab `n`, its sliders' kind (red, green and blue, or hue,
    /// saturation and value); its start sheet opened, its tab `n`, its tile `n`.
    SimpleColourTab(u8),
    SimpleRgb(bool),
    SimpleStart,
    SimpleStartTab(u8),
    SimpleTile(u8),
    SimpleFoldLayers,
    /// The phone's Simple Mode: its bar's button `n` (pen and eraser changed, the tools, the sub tools,
    /// the colour, the layers), a tool of its tools' card (the tool palette's slot), its filters.
    SimpleFoot(u8),
    SimpleSlot(u8),
    SimpleFilters,
    /// Simple Mode's brush list's sub tool of another group than the one in hand: the group, the sub tool.
    SimpleSub(u16, u16),
    /// The new canvas dialog.
    New,
    Open,
    /// File › Close: the document shown closes (asked first when it changed).
    Close,
    /// File › Recent's line n: that file opened again.
    OpenRecent(u8),
    /// File › Revert: the document shown read again from its file (asked first).
    Revert,
    /// File › Create New from Clipboard: a document of the picture on the system's clipboard.
    NewFromClipboard,
    /// File › Import's pictures and Create new from photo library.
    Import(super::importing::ImportFrom),
    /// File › Export to photo library, File › Quick Share: the canvas as one picture.
    ExportPhoto,
    ShareCanvas,
    /// The tab bar: document n shown, closed, the list of documents opened.
    SwitchDoc(u8),
    CloseDoc(u8),
    DocList,
    /// The question before quitting with documents not saved: go through them, or let them go.
    QuitConfirm,
    QuitDiscard,
    /// View › Print size.
    PrintSize,
    Save,
    SaveAs,
    ExportPng,
    ExportPsd,
    /// File › Export multiple pages › .pdf: Batch export with PDF chosen.
    ExportPdf,
    /// File › Export multiple pages › Batch export.
    BatchExport,
    /// Batch export's folder button: a folder is picked.
    BatchFolder,
    /// The export preview's zoom buttons: 0 out, 1 in, 2 at 100 %, 3 fitted (the second fit),
    /// 4 the first fit's lit toggle, 5 the third fit.
    PreviewZoom(u8),
    /// Watermark settings' Files: a picture asked for, the watermark's.
    WatermarkPicture,
    /// A palette shown (the layer palette's menu's Show lines).
    ShowPalette(super::layout::Palette),
    /// The Window menu's palette line: a palette that shows hidden, another shown.
    TogglePalette(super::layout::Palette),
    /// A palette's menu's Hide line.
    HidePalette(super::layout::Palette),
    /// A right strip's material button: that material palette shown on the dock's page, or put away.
    ShowMaterial(u8),
    /// A tool, tool group or sub tool put on a bar taken in hand, by its button's key
    /// (`super::bar_tools`).
    TakeTool(&'static str),
    /// A pop-up palette's button on a bar: that palette beside it, or closed (`super::bar_lists`).
    PopPalette(super::layout::Palette),
    /// A colour's button on a bar: draw with it, `0xRRGGBB`.
    TakeColour(u32),
    /// Command Bar Settings' Drawing color list's line that chooses a colour in the color settings dialog.
    BarColour,
    /// A material palette's button or menu line (`super::materials`).
    Material(u8, super::materials::MatAction),
    /// The Quick Access palette's item, set tab, menu line or button (`super::quick_access`).
    Quick(super::quick_access::QuickAction),
    /// The Align/Distribute palette's buttons, Edit › Align/Distribute's lines (`super::align`).
    Align(super::align::AlignAction),
    /// The Auto Action palette's rows, buttons and menu (`super::auto_action`).
    Auto(super::auto_action::AutoDo),
    /// The Layer Comps palette's buttons and menu (`super::layer_comps`), the Search Layer palette's buttons
    /// and lists (`super::layer_search`).
    Comps(super::layer_comps::CompDo),
    Search(super::layer_search::SearchDo),
    /// Window › Palette dock's ticks: Fix the width of palette dock (0), Lock palette height (1), Lock
    /// palette position (2).
    PaletteDock(u8),
    /// The icons of the booth holding this palette open their palettes alone, as a pop-up (true), or with
    /// the whole dock (Window › Palette dock, and the icon's own menu).
    PopUp(super::layout::Palette, bool),
    /// The Intermediate Color palette's menu: how its grid is divided.
    BlendGrid(crate::colours::BlendGrid),
    /// The Intermediate Color palette's menu's Show grid.
    BlendLines,
    /// The Approximate Color palette's menu: how its grid is divided, and its Show grid.
    ApproxGrid(crate::colours::BlendGrid),
    ApproxLines,
    /// The Information palette's menu's ticks: its memory use (0), coordinates (1), lengths (2) and
    /// work time (3) shown or not.
    InfoShows(u8),
    /// The layer palette's menu's Thumbnail size.
    ThumbSize(super::layout::ThumbSize),
    /// A line of the layer palette's menu's display part (Thumbnail display settings, the bars).
    LayerView(super::layout::LayerViewLine),
    /// The text list's Backspace: the character before the caret (or the selection) goes.
    TextListBackspace,
    Preferences,
    About,
    /// About's Licenses: the notice and the third-party licences in full.
    Licences,
    /// Help's Share Log: the app's log handed to another app (or saved, on the desktop).
    ShareLog,
    /// The offer of a crashed run's log: taken up, or put away.
    LogOffer(bool),
    /// The Preferences dialog's page `n` shown.
    PreferencesPage(u8),
    /// The Preferences' scale list's row `n` (from its top) chosen.
    PreferencesScale(u8),
    /// The Preferences' scale list's button `n`: Add, Delete, Change, Revert.
    PreferencesScaleButton(u8),
    Quit,
    /// The chosen layer's pixels cleared / filled with the main colour.
    Clear,
    Fill,
    FlipVertical,
    /// The view at 200 %.
    Zoom200,
    /// The whole canvas fitted into the canvas window, at any zoom (the navigator's button; a new
    /// canvas starts so).
    FitNavigator,
    /// The Sub View's buttons (measured): zoom, Fit to Navigator, turns, flips, the eyedropper
    /// switch, the pictures before and after, the image list, Import, Open image on canvas,
    /// Clear.
    SubZoomIn,
    SubZoomOut,
    SubFit,
    SubRotateLeft,
    SubRotateRight,
    SubResetRotation,
    SubFlipHorizontal,
    SubFlipVertical,
    SubEyedropper,
    SubPrevious,
    SubNext,
    SubList,
    SubImport,
    SubOpen,
    SubClear,
    /// The Sub View's picture turned to this many degrees (its menu's Rotate 90, 180 and 270).
    SubTurnTo(i16),
    /// The image list's foot: the checkboxes shown or hidden, every picture ticked.
    SubChecking,
    SubCheckAll,
    /// The colour settings dialog's way of picking (0 the square and bar, 1 the ring, 2 the disc, 3
    /// the colour set's tiles, 4 the history's).
    PickWay(u8),
    /// The colour settings dialog's round button: what its bar shows (0 H, 1 S, 2 V, 3 R, 4 G, 5 B,
    /// 6 L, 7 a, 8 b).
    PickAxis(u8),
    /// The colour settings dialog's eyedropper: the next press on the canvas takes its colour.
    PickDropper,
    /// The colour settings dialog's stepper beside a field (0 H .. 5 B) opened, or closed again
    /// (another number: closed).
    PickStepper(u8),
    /// One of a stepper's four buttons: its field's number moved by this much.
    PickStepBy(u8, i8),
    /// The view turned to this many degrees.
    RotateTo(i16),
    Layer(LayerAction),
    /// Finger drawing on or off (the command bar's touch button).
    TouchGestures,
    SwapColours,
    /// The clear colour in use, or back to the colour before it (C).
    ClearColour,
    /// The workspace back as it starts.
    ResetLayout,
    Theme(ThemeKind),
    Layout(LayoutKind),
    /// The dialog's OK, Cancel, and its width and height swapped.
    DialogOk,
    DialogCancel,
    DialogSwap,
    /// The save prompt's Do Not Save: what was asked for goes on without saving.
    DialogDiscard,
    /// Reading setting's Delete: the selected characters' readings go.
    ReadingDelete,
    /// The text layer's text edited in its field.
    EditText,
    /// The sub tool in hand back to its defaults.
    ResetSubTool,
    /// The colour slider tab's page shown (one of its strip's two tabs pressed).
    SliderPage(SliderPage),
    /// The colour wheel's colour space switch: its triangle of hue, lightness and saturation, or its
    /// square of hue, saturation and value.
    WheelSpace,
    /// The chosen layer's tone effect on or off.
    ToggleTone,
    /// The Select menu's and the selection launcher's commands.
    SelectAll,
    Deselect,
    Reselect,
    InvertSelection,
    /// Layer › New Layer › Frame Border folder (its dialog).
    NewFrameFolder,
    /// Layer › New Layer › 3D layer.
    New3dLayer,
    /// A 3D primitive added to the chosen 3D layer (or a new one).
    AddPrimitive(craftstudiopaint_engine::scene3d::Primitive),
    /// Layer › Ruler/Frame › Create Perspective Ruler (its dialog).
    NewPerspectiveRuler,
    /// The Expand / Shrink selected area dialogs.
    ExpandSelection,
    ShrinkSelection,
    /// Select › Blur border (its dialog).
    BlurBorder,
    /// Select › Color Gamut (its dialog).
    ColourGamut,
    /// Layer › Convert to lines and tones...
    LinesTones,
    /// The chosen layer's pixels outside the selection deleted.
    ClearOutside,
    /// Edit › Convert to drawing color.
    ToDrawingColour,
    /// Edit › Outline Selection's dialog.
    OutlineSelection,
    /// Edit › Convert brightness to opacity.
    BrightnessToOpacity,
    /// The selected pixels onto a new layer, taken off the chosen one (cut) or not.
    CutPaste,
    CopyPaste,
    /// A new tone layer in the selection's shape.
    ToneFromSelection,
    /// Quick Mask on or off.
    QuickMask,
    /// Select › Convert to Selection Layer.
    ToSelectionLayer,
    /// Select › Convert Selection Layer to Selection.
    SelectionFromLayer,
    /// Select › Select Overlapping Vectors (`false`) or Select Vectors Within Area (`true`).
    SelectVectors(bool),
    /// The canvas cut to the selection's bounds.
    CropToSelection,
    /// The canvas window's bottom bar's tools folded away or back (the mouse sizes).
    FoldBar,
    /// Window › Hide All Palettes (Tab): every dock column folded to its bar, or each back as it was.
    HidePalettes,
    /// Window › Command Bar: the command bar hidden or shown.
    CommandBar,
    /// View › Scroll Bar: the canvas window's scroll bars hidden or shown.
    ScrollBar,
    /// View › Selection Border: the selection's marching border hidden or shown.
    SelectionBorder,
    /// Window › Hide Title Bar (Shift+Tab): the title bar hidden, then the menu bar too, then both back.
    HideTitleBar,
    /// The window's own title bar's buttons.
    WindowMinimise,
    WindowMaximise,
    WindowClose,
    /// Window › Always Show Tab in Canvas: the documents' tab bar kept with one document too.
    AlwaysTabs,
    /// View › Selection Launcher / Text launcher: their bars shown or hidden.
    SelectionLauncher,
    TextLauncher,
    ObjectLauncher,
    /// The text typed on the canvas kept, or called off.
    TextDone,
    TextCancel,
    /// A colour correction or filter: its dialog opened, or (with none) worked at once.
    Adjust(super::adjust::AdjustKind),
    /// The tone curve's dialog: its curves back to straight.
    AdjustReset,
    /// The gradient map's dialog: the next (true) or previous node, the gradient flipped, the
    /// node taken away, one of our gradients taken, the node's colour (0 main, 1 sub, 2 its own).
    MapNode(bool),
    MapFlip,
    MapDelete,
    MapPreset(u8),
    MapColour(u8),
    /// The gradient map's Specified color: its swatch (the colour settings dialog on the node's
    /// colour) and its eyedropper (the next press outside the dialog gives the node its colour).
    MapSpecify,
    MapDropper,
    /// The chosen layer's border takes the main colour.
    BorderMainColour,
    /// The chosen layer's tone's Reflect layer opacity tick turned over.
    ToneReflectOpacity,
    /// The chosen black and white layer's Black (0) or White (1) button switched over.
    ExpressionShows(u8),
    /// The gradient tool's bar: its (+) opening the buttons under it (or closing them), Flip, and
    /// Advanced Settings... (the Edit gradient dialog).
    GradientOpen,
    GradientFlip,
    GradientEdit,
    /// Edit › Transform: Scale/Rotate (0), Flip Horizontal (1), Flip Vertical (2), Free Transform to
    /// Perspective (3 to 6), Mesh Transformation (7), Scale (8), Rotate (9); and the
    /// transform under way kept, called off, set back, mirrored across or down.
    Transform(u8),
    TransformOk,
    TransformCancel,
    TransformReset,
    TransformFlip(bool),
    /// The advanced tool settings window opened (or closed again), and closed.
    Advanced,
    AdvancedClose,
    /// Shortcut Settings opened, and its buttons.
    Shortcuts(super::shortcut_settings::ShortcutAction),
    /// Pen Pressure Settings' window opened, and its buttons.
    PenPressure(super::pen_pressure::PressureAction),
    /// The sub tool in hand: back to its defaults (asked first), its settings made its defaults,
    /// a copy made (its dialog first), deleted (asked first), its properties' dialog.
    AskReset,
    SaveSubToolDefault,
    DuplicateSubTool,
    AskDelete,
    ToolProperties,
    /// The tool group palette's "Select with checkbox" turned on or off (its menu's line, its foot's
    /// first button).
    SubToolChecks,
    /// The tool properties dialog's icon colour takes the main colour.
    IconMainColour,
    /// Preferences › Layer/Frame › Mask's area colour: the colour settings dialog.
    PrefMaskColour,
    /// Preferences › Canvas › Transparency's Color 1 (0) or Color 2 (1): the colour settings dialog.
    PrefChecker(u8),
    /// Preferences › Ruler/Unit's colour `k`: the colour settings dialog.
    PrefRulerColour(u8),
    /// The colour set's foot: the main colour added in front of the chosen tile, put in the chosen
    /// tile, or the chosen tile deleted.
    ColourAdd,
    ColourReplace,
    ColourDelete,
    /// The Color Set palette's menu: Import color set... (a swatch file picked) and Export color
    /// set... (the shown set written as one).
    ColourSetImport,
    ColourSetExport,
    /// The colour set's menu: the chosen tile's name changed (its dialog opened).
    ColourName,
    /// The colour history's menu: its colours as a new colour set.
    HistoryToSet,
    /// The colour history's menu: the history emptied.
    ClearHistory,
    /// The colour set's menu › Switch color set: set `n` shown.
    ShowColourSet(u8),
    /// Edit › Pick screen color: the next press picks the colour the window shows under it.
    PickScreenColour,
    /// The Edit color sets dialog, and its buttons.
    ColourSetsDialog,
    ColourSetsNew,
    ColourSetsStandard,
    ColourSetsDuplicate,
    ColourSetsDelete,
    ColourSetsRename,
    /// Window › Workspace: a dialog, a file, or one of its dialogs' buttons (`super::workspaces`).
    WorkspaceRegister,
    WorkspaceManage,
    WorkspaceImportSettings,
    WorkspaceReload,
    WorkspaceLoad(super::workspaces::Which),
    WorkspaceImport,
    WorkspaceExport,
    WorkspaceDelete,
    WorkspaceRename,
    /// View › Snap › Snap to rulers on or off.
    SnapRulers,
    /// View › Snap › Snap to special rulers on or off.
    SnapSpecial,
    /// View › Snap › Snap to grid on or off.
    SnapGrid,
    /// View › Snap › Show guides when snapping, Snap to canvas edge/inner border.
    SnapGuides,
    SnapCanvas,
    /// View › Grid: the document's grid shown or hidden.
    Grid,
    /// View › Ruler Bar shown or hidden.
    RulerBar,
    /// View › Grid/Ruler Bar Settings... (its dialog).
    GridSettings,
    /// The grid settings' Save as default: canvases added afterwards start with the values shown.
    GridSaveDefault,
    /// The dynamics popup closed (a press outside it), and the starting and ending targets'.
    DynamicsClose,
    TargetsClose,
    /// Layer › New Correction Layer: its dialog opened (or the layer made at once).
    NewCorrection(super::adjust::AdjustKind),
    /// Nothing (a control that can't be used yet).
    Nothing,
    /// The phone layout's palette bar button `i`: its palette popped up over the canvas, or put away.
    BarPalette(u8),
    /// The phone layout's size (0) or opacity (1) bubble with the phone on its side: its slider.
    PhoneBubble(u8),
    /// Its slider's four steps (the bubble, the step from the top).
    PhoneStep(u8, u8),
    /// The phone's main menu on its side: row `i` of the list above, beside the one shown.
    MainMenuBeside(u8),
    /// The phone layout's popped up palette's pin.
    PinPalette,
    /// The phone layout's work only button: the bars hidden, or shown again.
    WorkOnly,
    /// The phone layout's main menu button (and its close button).
    MainMenu,
    /// The main menu's row `i` (a line of the list shown), and its back arrow.
    MainMenuRow(u8),
    MainMenuBack,
    /// The phone layout's edit bar's tool `i`.
    EditTool(u8),
    /// The phone layout's tool pages: 0 shut, 1 Select tool, 2 Edit tool properties.
    ToolPage(u8),
    /// The edit bar's switch between the tool in hand and the eraser.
    ToolSwitch,
    /// A button whose work needs an online service we don't have: a plain notice that it isn't
    /// available yet (the companion app, connecting a phone, support).
    NotYet,
    /// The Story menu's page commands, the page manager's buttons, New's comic page's controls.
    Story(super::story::StoryAction),
    /// Command Bar Settings opened (the command bar's last button, the menus' line).
    BarSettings,
    /// Selection Launcher Settings opened (the launcher's last button, View's line): the same
    /// dialog aimed at the launcher.
    LauncherSettings,
    /// The freeform gradient's Output Settings opened (its row's button).
    OutputCurve,
    /// Command Bar Settings' Add: the chosen line's command put on the bar.
    BarAdd,
    /// Command Bar Settings' Delete: the bar's chosen button taken off.
    BarDelete,
    /// Command Bar Settings' Add Separator: a line after the bar's chosen button.
    BarSeparator,
    /// A command bar button's own menu's Delete: the button of this group at this place taken off.
    BarTakeOff(u8, u8),
    /// Command Bar Settings' Restore default layout: the bar as made.
    BarRestore,
    /// Edit › Cut, Copy, Paste and Paste to shown position.
    Cut,
    Copy,
    Paste,
    PasteShown,
    /// Edit › Change Canvas Size... and Change Image Resolution... (their dialogs).
    CanvasSize,
    ImageResolution,
    /// Edit › Canvas Properties... (the project settings dialog for the open canvas).
    CanvasProperties,
    /// The New dialog's paper colour swatch: the colour settings dialog for it.
    NewPaperColour,
    /// The open canvas's paper: the colour settings dialog for its colour.
    PaperColour,
    /// File › Timelapse › Record timelapse (on or off) and Export timelapse.
    LapseRecord,
    LapseExport,
    /// Layer › New Layer › Share › Foil layer: its window; the window's colour.
    FoilLayer,
    FoilColour,
    /// Edit › Rotate/Flip canvas: the turn's place in its list (asked first with text layers).
    TurnCanvas(u8),
    /// The canvas size dialog's Reset.
    DialogReset,
    /// File › Export (Single Layer) as a picture of this kind.
    Export(super::FileKind),
    /// Layer › Ruler/Frame › Divide frame border equally... (its dialog).
    DivideEqually,
    /// Color Match: a source picture chosen, one added from a file, the chosen one deleted.
    MatchSource(u8),
    MatchAdd,
    MatchDelete,
    /// The tool group palette's menu: a sub tool brought in from a file, the one in hand written
    /// to one.
    ImportSubTool,
    ExportSubTool,
    /// Export tool group: asks whether as one group file or as files of their own (measured).
    ExportToolGroup,
    /// The tool group palette's menu: the group in hand renamed (its dialog) or deleted (asked
    /// first); the ticked sub tools locked, or unlocked when they all are.
    RenameGroup,
    AskDeleteGroup,
    LockSubTools,
    /// Register tool as material (the material's dialog) and Add tool (the tool materials' list);
    /// a tool material of that list chosen.
    RegisterToolMaterial,
    AddTool,
    ToolMaterial(u8),
    /// Modifier Key Settings: opened on the general page or on the sub tool in hand's own; its
    /// pages chosen; Reset asked, and its question answered.
    ModifierKeys(bool),
    ModifierKeysPage(bool),
    /// The tool settings palette's padlock and its menu's Lock: the sub tool in hand alone locked,
    /// or unlocked.
    LockSubTool,
    /// The tool group palette's Add from default... (its dialog) and a default sub tool chosen in
    /// it; Create custom tool... (its dialog).
    AddFromDefault,
    DefaultSubTool(u8),
    CreateCustomTool,
    ModifierKeysReset,
    ModifierKeysResetAnswer(bool),
    /// Modifier Key Settings' Refine box of these bits ticked or unticked.
    ModifierKeysRefine(u32),
    /// Modifier Key Settings' detail dialog: opened for a row (its place among the rows' list,
    /// or Select tool's number), a line of it pressed (the tool tree: a row chosen, or opened or
    /// closed), and it answered.
    ModifierKeysDetail(u8),
    ModifierKeysDetailItem(u16),
    ModifierKeysDetailOpen(u16),
    ModifierKeysDetailAnswer(bool),
    /// The canvas menu's lines that work where its press was: the control point tool's
    /// processes (1 add, 2 delete, 3 switch corner, 6 split line) and the perspective ruler's (1
    /// delete vanishing point, 3 delete guide, 4 fix vanishing point, 5 infinitize).
    CanvasPoint(u8),
    CanvasPerspective(u8),
    /// Layer › Convert Layer...: its dialog.
    ConvertLayer,
    /// Layer › Layer Settings › Change Layer Name...: its dialog.
    LayerName,
    /// Convert Layer's "Vector settings...": the vector layer conversion's dialog over it.
    ConvertVectorSettings,
}

/// A value dragged along a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SliderId {
    /// The tool slider strip's brush size and opacity.
    BrushSize,
    /// Simple Mode's bottom sliders (across).
    SimpleSize,
    SimpleOpacity,
    Opacity,
    /// A tool setting's row.
    Prop(u32),
    /// The gradient tool's bar: its nodes added, moved and dragged off.
    GradientBar,
    /// The ball a 3D light's direction is dragged on.
    LightWay,
    LayerOpacity,
    /// The navigator's zoom and angle wedges, and the canvas window's.
    Zoom,
    Angle,
    /// The Sub View's zoom and angle sliders.
    SubZoom,
    SubAngle,
    /// The export preview's scroll bars (false across, true down).
    PreviewScroll(bool),
    /// The foil window's picture, turned; its sides (1 left, 2 right, 4 top, 8 foot), dragged.
    FoilTurn,
    FoilEdge(u8),
    /// The export preview's zoom slider.
    PreviewZoom,
    /// The export preview's quality popup slider.
    PreviewQuality,
    /// The export settings' open pop-up slider's track (`export_popup`).
    ExportPopup,
    /// The watermark page's preview: the watermark's frame and handles (`export_watermark::MOVE`..).
    Watermark(u8),
    /// The canvas window's scroll bars.
    HScroll,
    VScroll,
    /// The colour slider tab's hue, saturation and value.
    Hue,
    Saturation,
    Value,
    Red,
    Green,
    Blue,
    /// Its CMYK page's inks and its L*a*b* page's numbers.
    Cyan,
    Magenta,
    Yellow,
    Black,
    LabL,
    LabA,
    LabB,
    /// The scroll bar of a list.
    List(ScrollId),
    /// A correction or filter dialog's slider (its numbers by index, the level wedges, the tone
    /// curve's graph: see `adjust`).
    Adjust(u8),
    /// The Select Color Gamut margin popup's upright track.
    GamutMargin,
    /// The selection dialogs' width pop-up slider's track (Blur border, Expand, Shrink).
    WidthPopup,
    /// The phone layout's pages' pop-up slider's track (`mobile::slider`).
    PageSlider,
    /// Display resolution settings' track.
    DisplayDpi,
    /// The freeform gradient's Output Settings graph (`ui::output_curve`).
    OutputCurve,
    /// Pen Pressure Settings' graph (`ui::pen_pressure`).
    PenPressure,
    /// Convert to lines and tones' numbers (`ui::linetone`).
    LineTone(u8),
    /// The layer properties' sliders: the border's thickness, the black and white expression's
    /// thresholds.
    LayerProp(u8),
    /// A setting's dynamics number (its item, which number).
    Dyn(u32, crate::detail::DynNumber),
    /// A setting's dynamics curve's graph (its item, the input it is for).
    DynCurve(u32, u32),
    /// A starting and ending target's minimum.
    TargetMin(u32),
    /// The Approximate Color palette's value spread (across) and saturation spread (down).
    ApproxV,
    ApproxS,
}

impl SliderId {
    /// Whether this is a curve's graph, its points edited as `ui::curve_edit` has it.
    pub fn is_graph(self) -> bool {
        use super::adjust::{CURVE, MIX_GRAPH};
        matches!(
            self,
            SliderId::DynCurve(..)
                | SliderId::OutputCurve
                | SliderId::PenPressure
                | SliderId::Adjust(CURVE | MIX_GRAPH)
        )
    }
}

/// A list that scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollId {
    /// The phone's main menu's list above, beside the one shown on its side.
    MenuBeside,
    Tools,
    SubTools,
    Settings,
    /// Simple Mode's layer settings card and its colour card's slider tab.
    SimpleLayer,
    /// Simple Mode's brush list's sub tools.
    SimpleBrushes,
    SimpleSliders,
    /// Simple Mode's colour set's tiles, its layer strip's thumbnails and the phone's New canvas page.
    SimpleTiles,
    /// The phone's Simple Mode's brush categories and its colour card, where they don't fit.
    SimpleCategories,
    SimpleColours,
    SimpleThumbs,
    SimpleStart,
    BrushSizes,
    ColourSet,
    ColourHistory,
    Layers,
    /// The split layer list's lower pane.
    LayersLower,
    /// The Search Layer palette's rows, and the Layer Comps palette's.
    LayerSearch,
    LayerComps,
    History,
    /// The font list.
    Fonts,
    /// The advanced tool settings' rows, and on a small screen their categories, the dynamics popup and
    /// the starting and ending targets.
    Advanced,
    AdvancedCategories,
    Dynamics,
    Targets,
    /// The Preferences dialog's page.
    Preferences,
    /// The Preferences' scale list (the canvas page).
    PreferencesScales,
    /// Command Bar Settings' tree.
    BarSettings,
    /// Modifier Key Settings' rows.
    ModifierKeys,
    /// Modifier Key Settings' tool list.
    ModifierKeysTools,
    /// The text list's grid (a whole row at a time) and its blocks' list.
    TextList,
    TextBlocks,
    /// About › Licenses' page.
    Licences,
    /// The phone layout's main menu's list.
    MainMenu,
    /// The Timeline palette's frames (across) and its tracks (down).
    TimelineFrames,
    TimelineTracks,
    /// The page manager's cells, and New's comic page's body.
    Pages,
    StoryDialog,
    /// A material palette's tree and list, and the Quick Access palette's items.
    MaterialTree(u8),
    MaterialList(u8),
    QuickAccess,
    /// The Auto Action palette's list, the Align/Distribute palette on a short booth.
    AutoAction,
    Align,
    /// A full page's body in the phone layout (`mobile::page`'s: its own, the page over it, the colour
    /// settings'), and its open list.
    Page(u8),
    PageList,
    /// An open dropdown's list, and a dialog's body, taller than the screen.
    Popup,
    Dialog,
}

/// A dropdown that opens a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChoiceId {
    Prop(u32),
    LayerBlend,
    /// The new canvas dialog's size and resolution lists.
    DialogSize,
    DialogDpi,
    Theme,
    /// The narrow Preferences dialog's pages.
    PrefsPage,
    /// A correction or filter dialog's list (the channel, the direction, the mode, the process).
    AdjustList(u8),
    /// The layer properties' expression colour.
    Expression,
    /// An advanced setting's ▶ menu: where its value is copied to.
    CopyValue(u32),
    /// The colour set shown.
    ColourSet,
    /// The image resolution dialog's interpolation method.
    Interp,
    /// The layer palette's palette colour.
    LayerPalette,
    /// The colour settings dialog's list of its ways of picking.
    PickWays,
    /// The colour slider tab's menu arrow: the pages not in its strip.
    SliderPage,
    /// The colour settings dialog's hue circle list (HSV, HLS).
    PickHueCircle,
    /// A list on a Preferences page (see `dialog::PREF_PNG_LEVEL`).
    Pref(u8),
    /// Command Bar Settings' list source.
    BarSource,
    /// The New dialog's working profile list.
    WorkingProfile,
    /// The New dialog's basic expression colour.
    NewExpression,
    /// The New dialog's Unit list.
    NewUnit,
    /// The New dialog's Record timelapse list.
    NewTimelapse,
    /// The New dialog's Preset list.
    NewPreset,
    /// New's project kinds on a phone (`mobile::new_page`).
    NewKinds,
    /// An animation dialog's list, or the Timeline palette's (see `ui::animation`).
    Anim(u8),
    /// A material palette's tag filter.
    MaterialTag(u8),
}

/// Which edge or corner of the window a press resizes it from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum WindowEdge {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

/// The colour slider tab's pages (measured: RGB, HSV, CMYK and L*a*b*, two in the strip at its left
/// and the others under its menu arrow).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SliderPage {
    Rgb,
    Hsv,
    Cmyk,
    Lab,
}

impl SliderPage {
    /// The pages in their first order: the strip's two, then the menu's.
    pub const FIRST: [SliderPage; 4] = [SliderPage::Rgb, SliderPage::Hsv, SliderPage::Cmyk, SliderPage::Lab];

    /// Its name as the strip and the menu show it.
    pub fn name(self) -> &'static str {
        match self {
            SliderPage::Rgb => "RGB",
            SliderPage::Hsv => "HSV",
            SliderPage::Cmyk => "CMYK",
            SliderPage::Lab => "Lab",
        }
    }

    /// The page of a name (as kept).
    pub fn named(name: &str) -> Option<SliderPage> {
        SliderPage::FIRST.into_iter().find(|p| p.name() == name)
    }
}

/// A checkbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToggleId {
    Prop(u32),
    /// The tablet app's layer list button: the list split in two panes, or one again.
    LayerSplit,
    /// A tool setting row's checkbox (the setting on or off).
    Check(u32),
    /// A tool setting row's "+" (the rows under it shown or not).
    Plus(u32),
    DialogPaper,
    /// The tablet's Delete question's "Do not show again".
    DoNotAsk,
    /// A tick of Workspace import settings (`super::workspaces::TICK_BAR` and on).
    Workspace(u8),
    TabletLayout,
    /// A check on a Preferences page (see `dialog::PREF_FOLDERS_THROUGH`).
    Pref(u8),
    /// Preferences: the interface in the touch sizes.
    TouchSize,
    /// Preferences › Touch gestures: whether fingers use the tools.
    FingerTools,
    /// The Shrink dialog's "at the canvas's edge", and either dialog's corner shape.
    DialogEdge,
    DialogRound(bool),
    /// Outline Selection's anti-aliasing and where its line goes (`BorderPlace::ALL`).
    DialogSmooth,
    DialogPlace(u8),
    /// The Select Color Gamut dialog's selection type (0 new, 1 add, 2 remove), its Refer
    /// multiple and its Reset.
    GamutMode(u8),
    GamutRefer,
    GamutReset,
    /// Its margin's ">" popup opened or closed, and the popup's step buttons (0 double up, 1 up,
    /// 2 down, 3 double down).
    GamutPopup,
    GamutStep(u8),
    /// The selection dialogs' width ">": its pop-up slider opened or closed, and the pop-up's step
    /// buttons (0 up by the big step, 1 up by the small one, 2 down by the small one, 3 down by the
    /// big one).
    WidthPopup,
    WidthStep(u8),
    /// Convert to lines and tones' toggles (`ui::linetone`).
    LineTone(u8),
    /// Preferences: an Interface Scaling button.
    Scaling(super::layout::Scaling),
    /// A correction or filter dialog's Preview, its own check box, the colour balance's range.
    AdjustPreview,
    AdjustCheck,
    AdjustRange(u8),
    /// The advanced settings' "Show category": the tool settings palette heads its rows with
    /// their categories.
    ShowCategory,
    /// The tool properties dialog's icon colour on or off.
    IconColour,
    /// A setting's dynamics input on or off (its item, the input's bit).
    DynInput(u32, u32),
    /// A starting and ending target on or off.
    Target(u32),
    /// The new frame folder dialog's "Draw border".
    FrameDraw,
    /// The perspective ruler dialog's type (1, 2 or 3 points) and "Create new layer".
    PerspectiveType(u8),
    PerspectiveLayer,
    /// The export tool(s) question: as one group file (else files of their own).
    ExportAsGroup(bool),
    /// The export settings' checkboxes and choices (see `dialog::EXPORT_*`).
    Export(u8),
    /// Convert Layer's "Keep original layer".
    ConvertKeep,
    /// The vector conversion's "Export all in black" and "Include white in conversion".
    ConvertBlack,
    ConvertWhite,
    /// The image resolution dialog's "Don't change number of pixels".
    KeepPixels,
    /// The canvas size dialog's reference point (0–8, row by row).
    Anchor(u8),
    /// Divide frame border equally's two ticks and its folder choice.
    DivideCols,
    DivideRows,
    DivideMode(u8),
    /// The grid settings' start point (its place in `GridOrigin::ALL`).
    GridOrigin(u8),
    /// The phone layout's pages' pop-up slider (`mobile::slider`): the ">" of a number's box (or a press
    /// beside the open pop-up), and its step buttons (as [`ToggleId::WidthStep`]'s).
    PageSlider(FieldId),
    PageStep(u8),
    /// New's preset buttons and Add to presets' checks (`new_presets::ADD`, `DELETE`, `TICK`).
    NewPreset(u8),
    /// An animation dialog's check (see `ui::animation`).
    Anim(u8),
}

/// A text field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldId {
    DialogName,
    DialogWidth,
    DialogHeight,
    DialogDpi,
    Zoom,
    Angle,
    LayerText,
    /// The Expand / Shrink selected area dialog's width.
    DialogAmount,
    /// Convert to lines and tones' numbers (`ui::linetone`).
    LineTone(u8),
    /// A tool setting's number typed (the close gap's).
    Prop(u32),
    /// The text being typed on the canvas.
    CanvasText,
    /// A correction or filter dialog's number.
    Adjust(u8),
    /// The layer properties' numbers (see `SliderId::LayerProp`).
    LayerProp(u8),
    /// The font list's search: the faces whose names hold it are listed.
    FontSearch,
    /// A number typed on a Preferences page (see `dialog::PREF_ROTATION_STEP`).
    Pref(u8),
    /// An animation dialog's field (see `ui::animation`).
    Anim(u8),
    /// A material palette's search, and Quick Access's.
    MaterialSearch(u8),
    QuickSearch,
    /// An auto action's name, typed on its row.
    AutoName,
    /// A layer comp's name, typed on its row, and the Search Layer palette's words.
    CompName,
    LayerSearch,
}

/// What a rectangle of the interface does when pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    /// A palette's or bar's background: takes the pointer, does nothing.
    Block,
    /// A handle of the text box being typed in: its corners and sides, clockwise from the top
    /// left (0..8); dragged, it resizes the box.
    TextHandle(u8),
    /// The turning handle over the text box being typed in: dragged, it turns the text.
    TextTurn,
    /// The start (0) or end (1) of the stretch of the circle the text being typed is set round:
    /// dragged, it moves round the circle.
    TextArc(u8),
    MenuTitle(u8),
    /// An item of the open menu: its index, and the index in its submenu (or none).
    MenuItem(u8, Option<u8>),
    /// An item of a submenu's own submenu: the open menu's item, the submenu's, its own.
    MenuDeep(u8, u8, u8),
    /// A menu taller than the window: its arrow at the foot (true) or the top scrolls it a line.
    MenuScroll(bool),
    /// Round an open menu or list: closes it.
    Backdrop,
    /// A page of the page manager (its file's place in the work): pressed, it is chosen; pressed
    /// twice, opened; dragged, the chosen pages move.
    Page(u16),
    /// The page manager's ground: a press chooses nothing.
    PageArea,
    Act(Action),
    /// A slot of the tool palette.
    Tool(u8),
    MainColour,
    SubColour,
    /// The clear colour's chip under the main and sub colours.
    ClearColour,
    Group(u16),
    SubTool(u16),
    /// Sub tool row `n`'s checkbox (Select with checkbox on).
    SubToolCheck(u16),
    Tab {
        side: Side,
        col: u8,
        booth: u8,
        tab: u8,
    },
    /// A column header's collapse or expand button.
    Collapse {
        side: Side,
        col: u8,
    },
    /// The tool group's column's single chevron: the column folded into a strip of its palettes'
    /// icons, or opened again (measured).
    Fold {
        side: Side,
        col: u8,
    },
    /// A booth's tab row's empty part: dragged, it takes the booth whole (`super::docking`).
    BoothGrip {
        side: Side,
        col: u8,
        booth: u8,
    },
    /// A floating window's title bar (dragged, it moves the window), its fold and close buttons, its
    /// frame (dragged, it resizes the window) and its tabs.
    FloatTitle(u8),
    FloatFold(u8),
    FloatClose(u8),
    FloatEdge(u8, WindowEdge),
    FloatTab(u8, u8),
    /// The Timeline palette's tab at the canvas window's foot (it drags the palette out).
    FootTab,
    /// A material palette's tree line (its folder shown), its opener, a material of its list (chosen;
    /// dragged onto the canvas, pasted there), its check box, the splitter beside the tree (dragged).
    MatFolder(u8, u16),
    MatOpen(u8, u16),
    MatItem(u8, u64),
    MatCheck(u8, u64),
    MatSplit(u8),
    /// A Quick Access item (by its place in the set shown): pressed, it does what it holds; dragged, it
    /// moves along the set.
    QuickItem(u16),
    /// A row of the Auto Action palette, by its place in the list; the boxes before its name (whether it
    /// runs, whether its settings box shows) and its chevron.
    AutoRow(u16),
    AutoTick(u16),
    AutoAsk(u16),
    AutoOpen(u16),
    /// A row of the Layer Comps palette, by its place in the list, its eye, its tick and its grip.
    CompRow(u16),
    CompEye(u16),
    CompTick(u16),
    CompGrip(u16),
    /// A layer the Search Layer palette found.
    FoundRow(u64),
    /// A collapsed column's icon: opens it with that palette in front.
    StripIcon {
        side: Side,
        col: u8,
        booth: u8,
        tab: u8,
    },
    /// The splitter beside a column (its width) or under a booth (its height).
    ColumnSplit {
        side: Side,
        col: u8,
    },
    BoothSplit {
        side: Side,
        col: u8,
        booth: u8,
    },
    /// The movement manipulator's button over a 3D layer: pressed, its mode is on or off; dragged, it
    /// works at once.
    Move3d(u8),
    Slider(SliderId),
    /// A setting's spin arrows.
    Spin(SliderId, bool),
    /// A tool setting row's button (one of a row of icon buttons, a level cell, a swatch).
    PropButton(u32, u8),
    Toggle(ToggleId),
    Choice(ChoiceId),
    /// An item of the open list.
    PopupItem(u16),
    /// The text list's character (its code point): typed at the caret.
    TextListChar(u32),
    /// A block of the text list's blocks: the grid scrolled to it.
    TextListBlock(u8),
    /// The text list's block field: opens or closes the blocks' list.
    TextListBlocks,
    BrushPreset(u8),
    Swatch(u16),
    /// A tile of the colour history.
    HistorySwatch(u16),
    /// A tile of the Intermediate Color palette's grid (row by row from its top left).
    BlendCell(u16),
    /// A corner of the Intermediate Color palette: top left, top right, bottom left, bottom right.
    BlendCorner(u8),
    /// A tile of the Approximate Color palette's grid (row by row from its top left).
    ApproxCell(u16),
    /// A set's row in the Edit color sets dialog.
    ColourSetRow(u8),
    /// A workspace's row in the Manage Workspace dialog.
    WorkspaceRow(u8),
    /// A row of Command Bar Settings' tree, by its place among the rows shown.
    BarRow(u16),
    /// A command bar button while Command Bar Settings shows (it chooses the button), by its group
    /// and its place in it.
    BarButton(u8, u8),
    /// The ≡ handle at a set's row's right: dragged, it moves the set along the list.
    ColourSetHandle(u8),
    ColourRing,
    ColourSquare,
    /// The window's own title bar: a press moves the window (two quickly maximise or restore it).
    TitleBar,
    /// The edge of a window drawing its own frame: a press resizes it from there.
    WindowEdge(WindowEdge),
    LayerRow(u64),
    /// A row of the History palette: the state after that many steps.
    HistoryRow(u16),
    LayerEye(u64),
    /// The tick box of a row: the layer joins the layers selected, or leaves them.
    LayerTick(u64),
    /// A row's thumbnail: the layer's picture (false) or its mask (true) is worked on.
    LayerThumb(u64, bool),
    /// The mark between a layer's thumbnail and its mask's: the link turned on or off.
    LayerLink(u64),
    LayerFolder(u64),
    /// The bar between the split layer list's panes: dragged, it moves.
    LayerSplitBar,
    /// A phone's popped up palette's strip with its grab bar: dragged, the palette grows or shrinks.
    PaletteGrab,
    /// A phone's Select tool's divider: dragged, the tools' column and the sub tools' list share the width anew.
    ToolDivider,
    PaperEye,
    /// The paper's row: the paper chosen (nothing paints on it).
    PaperRow,
    /// The paper's thumbnail in a layer list: the paper chosen, a double press opens the colour
    /// settings dialog for its colour.
    PaperThumb,
    /// The navigator's preview: the view goes where it is pressed.
    NavPreview,
    /// The Sub View's picture: dragged it moves; with the eyedropper it gives its colour.
    SubViewArea,
    /// A thumbnail in the Sub View's image list: that picture shown.
    SubThumb(u8),
    /// A thumbnail's checkbox in the image list (while the checkboxes show): ticked or not.
    SubCheck(u8),
    Field(FieldId),
    /// A list's area (dragged by a finger, scrolled by the wheel).
    Scroll(ScrollId),
    /// A dialog's title bar: dragged, it moves the dialog.
    DialogMove,
    /// The advanced tool settings' title bar (dragged, it moves the window), a category, a
    /// row's eye.
    AdvancedMove,
    /// Pen Pressure Settings' title bar: dragged, it moves the window.
    PenPressureMove,
    AdvancedCategory(u8),
    AdvancedEye(u32),
    /// A setting's dynamics button: its popup opened.
    DynamicsButton(u32),
    /// The colour settings dialog's square (saturation across, value down) and its hue bar.
    PickSquare,
    PickHue,
    /// The colour settings dialog's other ways of picking: the hue ring round its square, the disc
    /// (hue round it, saturation outward) and its value bar, a colour set's or the history's tile.
    PickRing,
    PickDisc,
    PickValue,
    PickTile(u16),
    /// A stepper's slider (its field, 0 H .. 5 B): its number from the least at the foot to the most
    /// at the top.
    PickStep(u8),
    /// Anywhere outside the colour settings dialog while its eyedropper is on.
    PickScreen,
    /// The Timeline palette's ruler (the frame under the pointer shown) and a track's frames (that
    /// frame shown, the track's layer chosen).
    TimelineRuler,
    TimelineTrack(u64),
}

impl Hit {
    /// Whether a press here follows the pointer (a slider, a splitter, the wheel), rather than
    /// acting when it lifts.
    pub fn drags(&self) -> bool {
        matches!(
            self,
            Hit::Slider(_)
                | Hit::TextHandle(_)
                | Hit::TextTurn
                | Hit::TextArc(_)
                | Hit::ColumnSplit { .. }
                | Hit::BoothSplit { .. }
                | Hit::FloatTitle(_)
                | Hit::FloatEdge(..)
                | Hit::MatSplit(_)
                | Hit::LayerSplitBar
                | Hit::PaletteGrab
                | Hit::ToolDivider
                | Hit::ColourRing
                | Hit::ColourSquare
                | Hit::NavPreview
                | Hit::SubViewArea
                | Hit::Scroll(_)
                | Hit::DialogMove
                | Hit::AdvancedMove
                | Hit::PenPressureMove
                | Hit::PickSquare
                | Hit::PickHue
                | Hit::PickRing
                | Hit::PickDisc
                | Hit::PickValue
                | Hit::PickStep(_)
                | Hit::PickScreen
                | Hit::TimelineRuler
                | Hit::TimelineTrack(_)
        )
    }
}
