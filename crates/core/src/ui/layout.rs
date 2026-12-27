//! The window's layout: the menu bar, the command bar over the canvas window, and the docks at
//! either side, each a row of columns of palettes stacked in booths (tabbed frames), as measured
//! (`measurements/ui-measured.md` in the workspace; sizes in interface units).

use super::draw::R;

/// The menu bar's height.
pub const MENU_BAR: f32 = 24.0;
/// The command bar's height and a button's width, and the line under the bar (measured at 150 %: the
/// bar 47 px with its 1 px top line, the line under it 2 px, the canvas window from 85 px).
pub const COMMAND_BAR: f32 = 47.0 / 1.5;
pub const COMMAND_BUTTON: f32 = 42.0;
pub const COMMAND_LINE: f32 = 4.0 / 3.0;
/// The tablet's command bar when its buttons don't all fit at full width (measured): each button
/// 28 units, a 24 unit chevron at the bar's right end for the rest, and the lines between groups in
/// the column it drops 20 units long.
pub const NARROW_COMMAND: f32 = 28.0;
pub const OVERFLOW_BUTTON: f32 = 24.0;
pub const OVERFLOW_LINE: f32 = 20.0;
/// A column's header (collapse button, grip) and the line under it (measured at 150 %: the header
/// 30 px, its line 1 px, the tab rows from 67 px).
pub const HEADER: f32 = 20.0;
pub const HEADER_LINE: f32 = 1.0 / 1.5;
/// A booth's tab row, a tab's height on it and the band of the palette's colour at its foot.
pub const TAB_ROW: f32 = 26.0;
pub const TAB_HEIGHT: f32 = 20.0;
pub const TAB_BAND: f32 = 16.0 / 3.0;
/// Splitters between columns and between booths.
pub const SPLITTER: f32 = 4.0 / 3.0;
/// The desktop window's own lines (measured at 150 %): one pixel down its left edge beside the left
/// dock (the columns' headers drawn across it, the first column after it), and two along its foot
/// under the docks and the canvas window, the splitters' colour then black.
pub const EDGE_LINE: f32 = 1.0 / 1.5;
pub const FOOT: f32 = 2.0 / 1.5;
/// The desktop's right strip and the dock beside it (measured at 150 %: the strip 66 px from its
/// rail to the window's edge, the dock 361 px from the splitter to the rail).
pub const DESKTOP_STRIP: f32 = 66.0 / 1.5;
pub const DESKTOP_DOCK: f32 = 361.0 / 1.5;
/// The desktop's colour wheel and colour set booths with their tab rows (measured at 150 %: both
/// 343 px, from 802 and 1147 px, the foot's lines from 1490).
pub const COLOUR_BOOTH: f32 = 343.0 / 1.5;
/// The tablet app's lines (measured on the tablet, 2.5 px a unit): one device pixel, between the
/// left dock's columns, along its outer edge and beside the right strip, two between the left dock
/// and the canvas window.
pub const DEVICE_LINE: f32 = 0.4;
/// The tablet app's rimmed boxes' corners (measured on its dialogs' buttons, fields, lists and
/// check boxes and on Tool Settings' buttons, 2.5 px a unit: the corner pixel 27 % lit, its two
/// neighbours 84 %, the pixel inside them 60 % fill; our corners light a pixel by how far its middle
/// lies inside, 37 % at a 2 px radius as seen on the tablet): the rim rounded 2.25 px, the fill in it
/// 1.5.
pub const TABLET_CORNER: f32 = 2.25 / 2.5;
pub const TABLET_CORNER_IN: f32 = 1.5 / 2.5;
/// A collapsed column: an icon strip, or (with nothing to show) its header alone.
pub const STRIP: f32 = 45.0;
pub const COLLAPSED: f32 = 14.0;
/// An icon strip's buttons and the gap between their groups.
pub const STRIP_BUTTON: f32 = 38.0;
pub const STRIP_GAP: f32 = 3.0;
/// The canvas window's bottom bar (zoom, angle, scroll bar; measured 27 px at 150 %) and its
/// vertical scroll bar.
pub const BOTTOM_BAR: f32 = 18.0;
pub const SCROLL_BAR: f32 = 12.0;
/// Icons in bars and palettes, and the interface's text.
pub const ICON: f32 = 18.0;
pub const SMALL_ICON: f32 = 14.0;
pub const TEXT: f32 = 12.0;
/// A palette tab's name (measured: "Tool Group" 68 px wide at 150 %, three quarters of the
/// body text).
pub const TAB_TEXT: f32 = 8.8;
/// A sub tool's name in the tool group palette (measured: "Mechanical pencil" 142 px at 150 %).
pub const SUB_TOOL_TEXT: f32 = 11.1;

/// A palette tab's name and the palettes' names (the sub tools', the tool groups', the layers'), by
/// the face they're drawn in. In the system's faces at the measured sizes (at 150 %: the tabs' names in
/// Segoe UI at 14 px, "Tool Group" 68 px of ink, Navigator 59, Layer 32, each tab 47 px wider than its
/// name; the palettes' names in Microsoft Sans Serif at 18 px, its own picture of them to the pixel:
/// Pencil 47, Mechanical pencil 140, Sketch 53, Layer 1 56). In the built-in face, wider, smaller to
/// take the same room ([`TAB_TEXT`], [`SUB_TOOL_TEXT`]).
pub fn tab_text() -> f32 {
    if craftstudiopaint_engine::text::interface_face_is_built_in() { TAB_TEXT } else { SYSTEM_TAB_TEXT }
}
pub fn sub_tool_text() -> f32 {
    words_text(SUB_TOOL_TEXT)
}
/// The size of a word of the palettes or dialogs: in the system's face the interface's own (measured:
/// 18 px at 150 % wherever looked at), in the built-in one `built_in`, fitted to the measured room.
pub fn words_text(built_in: f32) -> f32 {
    if craftstudiopaint_engine::text::words_face_is_built_in() { built_in } else { TEXT }
}
/// A document tab's name (measured at 150 %: Segoe UI at 15 px, "lt_test.png" 66 px of ink; the
/// built-in face as much smaller as the palette tabs').
pub fn doc_tab_text() -> f32 {
    if craftstudiopaint_engine::text::interface_face_is_built_in() { 10.0 * TAB_TEXT / SYSTEM_TAB_TEXT } else { 10.0 }
}
pub const SYSTEM_TAB_TEXT: f32 = 14.0 / 1.5;
/// The gap a fitted canvas keeps from the canvas window's edges, on the side that binds
/// (measured: 10 screen pixels at 150 %).
pub const FIT_MARGIN: f32 = 20.0 / 3.0;
/// The same gap in screen pixels (measured on the tablet too: 10 px at 2.5 px a unit), which the
/// tablet app keeps whatever its density.
pub const FIT_MARGIN_PX: f32 = 10.0;
/// The narrowest a column may be dragged.
pub const MIN_COLUMN: f32 = 30.0;

/// The interface's sizes: made for fingers (the touch option on, as on tablets and touch screens)
/// or for a mouse (measured: smaller bars, slots and rows; see [`Metrics`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Enum)]
pub enum InterfaceSize {
    #[default]
    Touch,
    Mouse,
}

impl InterfaceSize {
    /// The size the interface starts in (the measured rule: the touch sizes on a device with a
    /// touch screen, the mouse sizes on one without).
    pub fn default_for(touch_screen: bool) -> InterfaceSize {
        if touch_screen { InterfaceSize::Touch } else { InterfaceSize::Mouse }
    }
}

/// Preferences > Interface > Interface Scaling (offered with the touch sizes; measured on the
/// desktop: Default and Large, Large drawing the whole interface 4/3 as big; Small, which newer
/// versions list first, 3/4 as big: GUESS, its size not measured).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum Scaling {
    Small,
    #[default]
    Default,
    Large,
}

impl Scaling {
    /// How much bigger the interface is drawn.
    pub fn factor(self) -> f32 {
        match self {
            Scaling::Small => 0.75,
            Scaling::Default => 1.0,
            Scaling::Large => 4.0 / 3.0,
        }
    }

    /// The scalings in the order their buttons stand.
    pub const ALL: [Scaling; 3] = [Scaling::Small, Scaling::Default, Scaling::Large];

    /// Its button's name, and its name in the kept settings.
    pub fn name(self) -> &'static str {
        match self {
            Scaling::Small => "Small",
            Scaling::Default => "Default",
            Scaling::Large => "Large",
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Scaling::Small => "small",
            Scaling::Default => "default",
            Scaling::Large => "large",
        }
    }

    pub(crate) fn named(key: &str) -> Option<Scaling> {
        Scaling::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// The sizes that differ between the touch and mouse interfaces (interface units; measured at
/// 150 %, the mouse sizes as screen pixels / 1.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub command_bar: f32,
    /// The line under the command bar, over the canvas window.
    pub command_line: f32,
    pub command_button: f32,
    /// The command bar's narrow list button and the room round each of its separators.
    pub command_drop: f32,
    pub command_gap: f32,
    pub tab_row: f32,
    /// The desktop's tool palette and tool slider strip.
    pub tool_column: f32,
    pub slider_column: f32,
    /// The tool palette's slot pitch, its chosen square and the separator line's length.
    pub slot: f32,
    pub slot_square: f32,
    pub slot_line: f32,
    /// The room before each of the tool palette's three separator lines, and before its foot.
    pub slot_gaps: [f32; 4],
    /// A tool settings row without a slider, and one with.
    pub settings_row: f32,
    pub settings_slider_row: f32,
    /// The navigator's preview and its control rows.
    pub nav_preview: f32,
    pub nav_row: f32,
    /// The layer palette's rows over the list (mode and opacity, flags, actions).
    pub layer_head_row: f32,
    /// A collapsed column's icon strip and its buttons.
    pub strip: f32,
    pub strip_button: f32,
    /// The canvas window's bottom bar.
    pub bottom_bar: f32,
    /// The colour set's swatches.
    pub swatch: f32,
    /// A menu's item, a sub tool row's pitch, a layer row's pitch.
    pub menu_item: f32,
    pub sub_row: f32,
    pub layer_row: f32,
    /// The lines between the docks' columns, and the room a tool palette separator takes.
    pub split: f32,
    pub slot_separator: f32,
    /// The line under a column's header.
    pub header_line: f32,
    /// The splitter between a column's booths.
    pub booth_split: f32,
    /// The least a booth sharing its column's room keeps, the booths keeping heights giving up
    /// theirs from the last up (none: they all shrink together).
    pub booth_floor: Option<f32>,
}

impl Metrics {
    pub fn of(size: InterfaceSize) -> Metrics {
        match size {
            InterfaceSize::Touch => Metrics {
                command_bar: COMMAND_BAR,
                command_line: COMMAND_LINE,
                command_button: COMMAND_BUTTON,
                command_drop: 20.0,
                command_gap: 8.0,
                tab_row: TAB_ROW,
                // measured at 150 %: the tool palette 64 px wide with the window's edge line (63 after
                // it), its slots 56 px apart, the chosen square 55 px, the separator lines 52 px long
                // with 1, 7 and 3 px before them and 7 px before the foot
                tool_column: 63.0 / 1.5,
                slider_column: 42.0,
                slot: 56.0 / 1.5,
                slot_square: 55.0 / 1.5,
                slot_line: 52.0 / 1.5,
                slot_gaps: [1.0 / 1.5, 7.0 / 1.5, 3.0 / 1.5, 7.0 / 1.5],
                settings_row: 98.0 / 3.0,
                settings_slider_row: 98.0 / 3.0,
                nav_preview: 150.0,
                nav_row: 25.0,
                layer_head_row: 24.0,
                strip: STRIP,
                strip_button: STRIP_BUTTON,
                bottom_bar: BOTTOM_BAR,
                swatch: 24.0,
                menu_item: 22.0,
                sub_row: 36.0,
                layer_row: 34.0,
                split: SPLITTER,
                slot_separator: SLOT_SEPARATOR,
                header_line: HEADER_LINE,
                booth_split: SPLITTER,
                booth_floor: None,
            },
            InterfaceSize::Mouse => Metrics {
                command_bar: 37.0 / 1.5,
                command_line: COMMAND_LINE,
                command_button: 24.0,
                command_drop: 14.0,
                command_gap: 8.0,
                tab_row: TAB_ROW - 4.0,
                // (61 px with the window's edge line)
                tool_column: 60.0 / 1.5,
                slider_column: 52.0 / 1.5,
                slot: 38.2 / 1.5,
                slot_square: 37.0 / 1.5,
                slot_line: 50.0 / 1.5,
                slot_gaps: [0.0; 4],
                settings_row: 43.0 / 1.5,
                settings_slider_row: 98.0 / 3.0,
                nav_preview: 162.0,
                nav_row: 21.0,
                layer_head_row: 31.0 / 1.5,
                strip: STRIP - 4.0,
                strip_button: 47.0 / 1.5,
                bottom_bar: 12.0,
                swatch: 35.0 / 1.5,
                menu_item: 22.0,
                sub_row: 36.0,
                layer_row: 34.0,
                split: SPLITTER,
                slot_separator: SLOT_SEPARATOR,
                header_line: HEADER_LINE,
                booth_split: SPLITTER,
                booth_floor: None,
            },
        }
    }

    /// The sizes under Interface Scaling Large: the window's frame grows 4/3 with everything, but
    /// these parts grow less (measured at 150 %: menu items 42 px, tool settings rows 62, sub
    /// tool rows 64, layer rows 54, the tool slider strip 71, the icon strip's buttons 74, the
    /// canvas's bottom bar 33), so they are kept smaller here by as much.
    pub fn large(self) -> Metrics {
        let unit = |px: f32| px / 1.5 * 0.75;
        Metrics {
            menu_item: unit(42.0),
            settings_row: unit(62.0),
            settings_slider_row: unit(62.0),
            sub_row: unit(64.0),
            layer_row: unit(54.0),
            slider_column: unit(71.0),
            strip_button: unit(74.0),
            bottom_bar: unit(33.0),
            ..self
        }
    }

    /// The tablet app's sizes where they differ from the touch sizes (measured on the tablet, 2.5 px
    /// a unit): its lines one device pixel, the one under a column's header too (at 208 px, the
    /// header from 158, the tab row from 209); the right strip 109 px across; the tool palette's
    /// separators 3 px tall and 83 px long, 0, 3.3 and 0.7 px after the slots above them and 4.3 px
    /// before the foot (lines from 367, 1120 and 1497 px with the slots from 274 px, 93.3 px apart),
    /// the chosen square 92 px; the layer rows 86 px apart (83 px and a 3 px line); the command bar 79
    /// px with its one-pixel top line (158-236 px), the line under it 2 px (237-238), the canvas
    /// window from 239.
    pub fn tablet_app(self) -> Metrics {
        let px = |px: f32| px / 2.5;
        Metrics {
            command_bar: px(79.0),
            command_line: px(2.0),
            split: DEVICE_LINE,
            header_line: DEVICE_LINE,
            strip: px(109.0),
            slot_square: px(92.0),
            slot_line: px(83.0),
            slot_separator: px(3.0),
            slot_gaps: [0.0, px(10.0 / 3.0), px(2.0 / 3.0), px(13.0 / 3.0)],
            layer_row: px(86.0),
            // Tool Settings: slider rows 76 px apart, a list's row 68
            settings_slider_row: px(76.0),
            settings_row: px(68.0),
            // booths: two device pixels between them, a sharing booth keeping 265 px (measured in
            // landscape: the tool group booth 265 px, the colour wheel's 573, the colour set's
            // giving up the rest)
            booth_split: px(2.0),
            booth_floor: Some(px(265.0)),
            ..self
        }
    }
}

impl Metrics {
    /// The phone layout's sizes where they differ from the tablet app's (measured on the phone, 2.57 px
    /// a unit): the layer rows 119 px apart (116 px and a 3 px line).
    pub fn mobile(self) -> Metrics {
        Metrics { layer_row: 119.0 / super::mobile::PX, ..self }
    }
}

/// The room a separator line between the tool palette's groups takes (measured 2 px at 150 %).
pub const SLOT_SEPARATOR: f32 = 4.0 / 3.0;

/// Which of the default workspaces the window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Enum)]
pub enum LayoutKind {
    /// The desktop's: the tool, tool group and colour palettes and the tool slider strip at the
    /// left; the navigator and the layer palette at the right.
    #[default]
    Desktop,
    /// The tablet interface's: the tool palette and the tool slider strip at the left, the tool
    /// group column collapsed to its header; the layer palettes collapsed to an icon strip at the
    /// right.
    Tablet,
    /// The phone's (`super::mobile`): no docks; an edit bar down the left, the palette and command
    /// bars along the foot, the palettes popping up over the canvas.
    Mobile,
}

/// The window's sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

/// A palette (a tab of a booth).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Palette {
    Tool,
    ToolGroup,
    ToolSettings,
    BrushSize,
    ColourWheel,
    ColourSlider,
    ColourSet,
    ColourHistory,
    ToolSlider,
    Navigator,
    /// A reference picture beside the canvas (not built: shown empty).
    SubView,
    Layer,
    LayerProperty,
    History,
    /// A grid of colours mixed between four corner colours.
    IntermediateColour,
    /// A grid of colours around the colour in use, its value across and its saturation down.
    ApproximateColour,
    /// The memory in use, the pointer's place on the canvas and the work time.
    Information,
    /// One of the ten material palettes (Window › Material ›), each showing a folder of the
    /// materials' tree (`super::materials`).
    Material(u8),
    /// Commands, tools and colours gathered in sets (`super::quick_access`).
    QuickAccess,
    /// The recorded runs of commands (`super::auto_action`).
    AutoAction,
    /// Lining up and sharing out the chosen layers (`super::align`).
    AlignDistribute,
    /// The layers of some kinds and names (`super::layer_search`).
    LayerSearch,
    /// Which layers are shown, kept under names (`super::layer_comps`).
    LayerComps,
    /// The animation work's frames and tracks (`super::timeline`): at the canvas window's foot as shipped, a
    /// palette like the others wherever it is put.
    Timeline,
}

/// The material palettes' names, as Window › Material › lists them (measured), each opening on its
/// own folder.
pub const MATERIAL_PALETTES: [&str; 10] = [
    "Material: Color pattern",
    "Material: Background",
    "Material: Monochromatic pattern",
    "Material: Manga material",
    "Material: Image material",
    "Material: Illustration",
    "Material: 3D",
    "Material: Body type",
    "Material: Head",
    "Material: Pose",
];

/// The material palettes the right strips hold buttons for, in order (measured: Color pattern, then
/// the body type, head and pose palettes).
pub const STRIP_MATERIALS: [u8; 4] = [0, 7, 8, 9];

impl Palette {
    /// The palette's name on its tab.
    pub fn name(self) -> &'static str {
        match self {
            Palette::IntermediateColour => "Intermediate Color",
            Palette::ApproximateColour => "Approximate Color",
            Palette::Information => "Information",
            Palette::Tool => "Tool",
            Palette::ToolGroup => "Tool Group",
            Palette::ToolSettings => "Tool Settings",
            Palette::BrushSize => "Brush Size",
            Palette::ColourWheel => "Color Wheel",
            Palette::ColourSlider => "Color Slider",
            Palette::ColourSet => "Color Set",
            Palette::ColourHistory => "Color History",
            Palette::ToolSlider => "Tool Sliders",
            Palette::Navigator => "Navigator",
            Palette::SubView => "Sub View",
            Palette::Layer => "Layer",
            Palette::LayerProperty => "Layer Properties",
            Palette::History => "History",
            Palette::Material(k) => MATERIAL_PALETTES.get(usize::from(k)).copied().unwrap_or("Material"),
            Palette::QuickAccess => "Quick Access",
            Palette::AutoAction => "Auto Action",
            Palette::AlignDistribute => "Align/Distribute",
            Palette::LayerSearch => "Search Layer",
            Palette::LayerComps => "Layer Comps",
            Palette::Timeline => "Timeline",
        }
    }

    /// Every palette a workspace can hold, in the Window menu's order.
    pub fn all() -> Vec<Palette> {
        let mut v = vec![
            Palette::QuickAccess,
            Palette::Tool,
            Palette::ToolGroup,
            Palette::ToolSettings,
            Palette::ToolSlider,
            Palette::BrushSize,
            Palette::ColourWheel,
            Palette::ColourSlider,
            Palette::ColourSet,
            Palette::IntermediateColour,
            Palette::ApproximateColour,
            Palette::ColourHistory,
            Palette::Layer,
            Palette::LayerSearch,
            Palette::LayerProperty,
            Palette::LayerComps,
            Palette::Navigator,
            Palette::SubView,
            Palette::History,
            Palette::AutoAction,
            Palette::Information,
            Palette::AlignDistribute,
            Palette::Timeline,
        ];
        v.extend((0..MATERIAL_PALETTES.len() as u8).map(Palette::Material));
        v
    }

    /// The palette of a kept name: its own, or the tool sliders' former one, which settings and layouts
    /// kept under it still say.
    pub fn named(name: &str) -> Option<Palette> {
        if name == "Tool Slider" {
            return Some(Palette::ToolSlider);
        }
        Palette::all().into_iter().find(|p| p.name() == name)
    }

    /// It opens in the right dock's column on a page of its own, the others there put aside while it
    /// shows (measured: a material palette and Quick Access shown from the strip or the Window menu
    /// take the whole column).
    pub fn paged(self) -> bool {
        matches!(self, Palette::Material(_) | Palette::QuickAccess)
    }
}

/// Palettes framed together, one in front.
#[derive(Clone, Debug, PartialEq)]
pub struct Booth {
    /// The palettes shown, each a tab.
    pub tabs: Vec<Palette>,
    pub front: usize,
    /// Its height (the tab row with it) when it keeps one; none: it shares what is left.
    pub height: Option<f32>,
    /// Every palette it holds in order, the hidden ones too: a palette shown again from the Window menu
    /// takes its place back among the others (measured: the Color Wheel back before the Color Slider,
    /// Intermediate Color after the Color History).
    pub all: Vec<Palette>,
}

impl Booth {
    fn new(tabs: &[Palette], height: Option<f32>) -> Booth {
        Booth::holding(tabs, &[], height)
    }

    /// A booth showing `tabs` and holding `hidden` after them, hidden.
    fn holding(tabs: &[Palette], hidden: &[Palette], height: Option<f32>) -> Booth {
        Booth { tabs: tabs.to_vec(), front: 0, height, all: [tabs, hidden].concat() }
    }

    pub fn palette(&self) -> Option<Palette> {
        self.tabs.get(self.front).copied()
    }

    /// Whether it holds only palettes that open on a page of their own (the material palettes and Quick
    /// Access).
    pub fn paged(&self) -> bool {
        !self.all.is_empty() && self.all.iter().all(|p| p.paged())
    }
}

/// A column of booths.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub width: f32,
    pub collapsed: bool,
    /// Collapsed, it shows its palettes' icons (else only its header).
    pub strip: bool,
    /// Its icon strip stays at its outer edge while it is open too (the tablet's right dock: an
    /// icon opens and closes the column beside the strip).
    pub pinned_strip: bool,
    pub booths: Vec<Booth>,
    /// The booth shown alone, the others put aside (the right dock's page of a material palette or
    /// Quick Access, measured: the column shows it alone); none: every booth.
    pub page: Option<u8>,
}

impl Column {
    pub(crate) fn new(width: f32, booths: Vec<Booth>) -> Column {
        Column { width, collapsed: false, strip: true, pinned_strip: false, booths, page: None }
    }

    /// Whether booth `i` takes room: it shows a palette and is on the page shown.
    pub fn booth_shown(&self, i: usize) -> bool {
        let Some(b) = self.booths.get(i).filter(|b| !b.tabs.is_empty()) else { return false };
        match self.page {
            Some(p) => usize::from(p) == i,
            // a page booth beside the column's own booths shows only as its page (measured: the dock's
            // own booths back, the material palette put aside)
            None => !b.paged() || self.booths.iter().all(Booth::paged),
        }
    }

    /// Every palette it holds is hidden (measured: the Tool palette hidden from the Window menu, its
    /// column gone and the next one at the window's edge).
    pub fn hides_all(&self) -> bool {
        !self.booths.is_empty() && self.booths.iter().all(|b| b.tabs.is_empty())
    }

    /// Its width as it shows with the sizes `m`.
    pub fn shown_width(&self, m: &Metrics) -> f32 {
        if self.hides_all() {
            return 0.0;
        }
        match (self.collapsed, self.strip) {
            (false, _) if self.pinned_strip => self.width + m.strip,
            // the desktop's empty strip at the window's edge keeps its own width
            (true, true) if self.booths.is_empty() => self.width,
            (false, _) => self.width,
            (true, true) => m.strip,
            (true, false) => COLLAPSED,
        }
    }
}

/// The docks.
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub kind: LayoutKind,
    /// Touch or mouse sizes.
    pub size: InterfaceSize,
    /// Left to right from the window's left edge.
    pub left: Vec<Column>,
    /// Right to left from the window's right edge.
    pub right: Vec<Column>,
    /// Interface Scaling Large is in effect on the desktop (its inner rows grow less than the frame).
    pub large: bool,
    /// The command bar shows (Window › Command Bar).
    pub command_bar: bool,
    /// The canvas window's scroll bars show (View › Scroll Bar; on at first, measured).
    pub scroll_bar: bool,
    /// The canvas window's bottom bar and scroll bars at all (measured: the tablet app has neither,
    /// its canvas window reaching the screen's foot; ours: in the desktop layout it has them).
    pub canvas_bars: bool,
    /// The tablet app's ([`Metrics::tablet_app`]): its lines a device pixel, its columns as measured.
    pub app: bool,
    /// Window › Hide Title Bar (Shift+Tab): 0 the title and menu bars shown, 1 the title bar hidden,
    /// 2 the menu bar hidden too (measured).
    pub bars_hidden: u8,
    /// The documents' tab bar shows with one document open too (Window › Always Show Tab in Canvas).
    pub always_tabs: bool,
    /// Window › Hide All Palettes is in effect: every column folded to its bar, each one's folding
    /// before it (left, then right) kept to put back.
    pub hidden: Option<Vec<(bool, bool)>>,
    /// The booth at the foot of the canvas window's column, which holds the Timeline palette as shipped
    /// (measured: hidden as shipped, shown there when chosen). It holds nothing once the palette has
    /// been put elsewhere (a booth, a floating window); Reset to Default brings it back.
    pub foot: Booth,
    /// Palettes floating in windows of their own (`super::docking`), back to front.
    pub floats: Vec<Float>,
    /// Window › Palette dock: Lock palette position (no palette dragged out or docked), Fix the width
    /// of palette dock (the columns' splitters still), Lock palette height (the booths' splitters
    /// still). All off as shipped (measured).
    pub locked: bool,
    pub fixed_width: bool,
    pub fixed_height: bool,
    /// The material palettes with a button of their own on the right strip (their numbers): the four
    /// shipped, less the ones hidden from the Window menu or by their own menu.
    pub strip_materials: Vec<u8>,
    /// The palettes whose icon in a folded dock opens them alone, as a pop-up, instead of the whole dock
    /// (a booth's together; none as shipped, measured).
    pub as_pop_up: Vec<Palette>,
    /// The palette open as a pop-up now (not kept).
    pub pop: Option<Palette>,
}

/// A palette (or palettes framed together) floating in a window of its own (measured: the window's
/// content as big as the palette was in its booth, its own title bar and frame).
#[derive(Clone, Debug, PartialEq)]
pub struct Float {
    /// Its palettes; a float whose palettes are all hidden keeps its place and size to show them again
    /// there (measured).
    pub booth: Booth,
    /// The window's top left in the interface's area, units.
    pub x: f32,
    pub y: f32,
    /// Its content's size (the palette's room), units.
    pub w: f32,
    pub h: f32,
    /// Folded to its title bar (its fold button).
    pub folded: bool,
}

/// The tablet app's tool group column open (measured on the tablet, 2.5 px a unit: its panel 103 to
/// 602 px between two-pixel lines, 500 px).
pub const TABLET_GROUP_COLUMN: f32 = 500.0 / 2.5;

/// The tablet app's colour wheel and colour set booths in the tool group column (measured upright:
/// both 573 px, from 1411 and 1986 px, the tool group booth 209 to 1408).
pub const TABLET_COLOUR_BOOTH: f32 = 573.0 / 2.5;

/// The tool group column's booths (as measured: the colour wheel and colour set booths keep
/// their heights, the tool group booth takes the rest).
fn tool_group_column(width: f32) -> Column {
    let mut c = Column::new(
        width,
        vec![
            Booth::new(&[Palette::ToolGroup, Palette::ToolSettings, Palette::BrushSize], None),
            Booth::new(&[Palette::ColourWheel, Palette::ColourSlider], Some(COLOUR_BOOTH)),
            // measured: Intermediate Color and Approximate Color shown from the Window menu come in as
            // this booth's tabs after the others
            Booth::holding(
                &[Palette::ColourSet, Palette::ColourHistory],
                &[Palette::IntermediateColour, Palette::ApproximateColour],
                Some(COLOUR_BOOTH),
            ),
        ],
    );
    // collapsed, only its header shows (measured in the tablet interface)
    c.strip = false;
    c
}

/// The right dock's booth for the palettes that open on a page of their own (the material palettes and
/// Quick Access), all hidden at first (measured: none shows as shipped).
fn paged_booth() -> Booth {
    let mut paged: Vec<Palette> = (0..MATERIAL_PALETTES.len() as u8).map(Palette::Material).collect();
    paged.push(Palette::QuickAccess);
    Booth::holding(&[], &paged, None)
}

/// The Navigator's booth in the tablet's dock: over the layers' (read: the shipped tablet workspaces have it
/// there), its palettes hidden at first (measured: none on the strip), as tall as the desktop's (GUESS).
fn look_booth() -> Booth {
    let hidden = [Palette::Navigator, Palette::SubView, Palette::Information, Palette::LayerComps];
    Booth::holding(&[], &hidden, Some(228.0))
}

/// The layer palettes' booth: Auto Action, Align/Distribute and Search Layer hidden in it at first (read: the
/// shipped workspaces have Auto Action in the history's booth, Search Layer in Layer Property's or Layer's;
/// ours there for all).
fn layer_booth() -> Booth {
    Booth::holding(
        &[Palette::Layer, Palette::LayerProperty, Palette::History],
        &[Palette::AutoAction, Palette::AlignDistribute, Palette::LayerSearch],
        None,
    )
}

/// The canvas window's foot booth as shipped: the Timeline palette in it, hidden.
fn foot_booth() -> Booth {
    Booth::holding(&[], &[Palette::Timeline], None)
}

/// The tool palette's column (measured: its double chevron folds it to its header alone, a 21 px bar
/// with a double chevron pointing in).
fn tool_column(width: f32) -> Column {
    let mut c = Column::new(width, vec![Booth::new(&[Palette::Tool], None)]);
    c.strip = false;
    c
}

impl Workspace {
    pub fn new(kind: LayoutKind) -> Workspace {
        Workspace::sized(kind, InterfaceSize::Touch)
    }

    /// The workspace `kind` in the sizes `size` as the desktop app or (not `desktop`) the tablet app
    /// starts it: the tablet app without the canvas window's bars (the desktop layout chosen there has
    /// them, ours: it is the desktop's window), its tablet layout's tool palette
    /// 100 px across, its tool slider strip 85 px and the layer palette beside the right strip 720 px
    /// (measured on the tablet, 2.5 px a unit).
    pub fn for_app(kind: LayoutKind, size: InterfaceSize, desktop: bool) -> Workspace {
        // (the phone layout's canvas window never has them, measured)
        let canvas_bars = kind != LayoutKind::Mobile && (desktop || kind == LayoutKind::Desktop);
        let mut w = Workspace { canvas_bars, app: !desktop, ..Workspace::sized(kind, size) };
        if w.app && kind == LayoutKind::Tablet {
            // the tool group's column between them, folded to its bar, opens narrower than the
            // desktop's (measured: Tool Settings' panel to its line at 603 px, the slider strip
            // after it 605-689, the canvas window from 692), its colour booths as measured
            for (k, width) in [(0, 40.0), (1, TABLET_GROUP_COLUMN), (2, 34.0)] {
                if let Some(c) = w.left.get_mut(k) {
                    c.width = width;
                }
            }
            if let Some(c) = w.left.get_mut(1) {
                for b in c.booths.iter_mut().skip(1) {
                    b.height = b.height.map(|_| TABLET_COLOUR_BOOTH);
                }
            }
            if let Some(c) = w.right.first_mut() {
                c.width = 288.0;
            }
        }
        w
    }

    /// The workspace `kind` in the sizes `size` (the tablet's and the phone's always in the touch
    /// sizes, as measured).
    pub fn sized(kind: LayoutKind, size: InterfaceSize) -> Workspace {
        let size = if kind == LayoutKind::Desktop { size } else { InterfaceSize::Touch };
        let m = Metrics::of(size);
        match kind {
            LayoutKind::Desktop => Workspace {
                kind,
                size,
                left: vec![
                    tool_column(m.tool_column),
                    // measured at 150 %: 313 px (from 66 px beside the tool palette, from 1 px with it
                    // hidden)
                    tool_group_column(if size == InterfaceSize::Touch { 313.0 / 1.5 } else { 209.0 }),
                    Column::new(m.slider_column, vec![Booth::new(&[Palette::ToolSlider], None)]),
                ],
                right: vec![
                    // the collapsed strip at the window's edge (its palettes aren't built yet)
                    Column {
                        width: if size == InterfaceSize::Touch { DESKTOP_STRIP } else { m.strip },
                        collapsed: true,
                        strip: true,
                        pinned_strip: false,
                        booths: Vec::new(),
                        page: None,
                    },
                    Column::new(
                        DESKTOP_DOCK,
                        vec![
                            // measured: Information shown from the Window menu comes in as this booth's
                            // third tab
                            Booth::holding(
                                &[Palette::Navigator, Palette::SubView],
                                &[Palette::Information, Palette::LayerComps],
                                Some(228.0),
                            ),
                            layer_booth(),
                            paged_booth(),
                        ],
                    ),
                ],
                large: false,
                command_bar: true,
                scroll_bar: true,
                canvas_bars: true,
                app: false,
                bars_hidden: 0,
                always_tabs: false,
                hidden: None,
                foot: foot_booth(),
                floats: Vec::new(),
                locked: false,
                fixed_width: false,
                fixed_height: false,
                strip_materials: STRIP_MATERIALS.to_vec(),
                as_pop_up: Vec::new(),
                pop: None,
            },
            LayoutKind::Tablet => {
                let mut group = tool_group_column(209.0);
                group.collapsed = true;
                Workspace {
                    kind,
                    size,
                    left: vec![
                        tool_column(41.0),
                        group,
                        Column::new(35.0, vec![Booth::new(&[Palette::ToolSlider], None)]),
                    ],
                    right: vec![Column {
                        width: 300.0,
                        collapsed: true,
                        strip: true,
                        pinned_strip: true,
                        booths: vec![look_booth(), layer_booth(), paged_booth()],
                        page: None,
                    }],
                    large: false,
                    command_bar: true,
                    scroll_bar: true,
                    canvas_bars: true,
                    app: false,
                    bars_hidden: 0,
                    always_tabs: false,
                    hidden: None,
                    foot: foot_booth(),
                    floats: Vec::new(),
                    locked: false,
                    fixed_width: false,
                    fixed_height: false,
                    strip_materials: STRIP_MATERIALS.to_vec(),
                    as_pop_up: Vec::new(),
                    pop: None,
                }
            }
            // its bars are its own (`super::mobile`), its palettes pop up one at a time
            LayoutKind::Mobile => Workspace {
                kind,
                size,
                left: Vec::new(),
                right: Vec::new(),
                large: false,
                command_bar: true,
                scroll_bar: true,
                canvas_bars: false,
                app: false,
                bars_hidden: 0,
                always_tabs: false,
                hidden: None,
                foot: foot_booth(),
                floats: Vec::new(),
                locked: false,
                fixed_width: false,
                fixed_height: false,
                strip_materials: STRIP_MATERIALS.to_vec(),
                as_pop_up: Vec::new(),
                pop: None,
            },
        }
    }

    /// Window › Hide All Palettes (Tab): every column folds to its bar as its double chevron folds
    /// it (measured: the three left columns three 21 px bars, the right strip one at the window's
    /// edge with the dock beside it gone, the command bar and the canvas window's bars staying);
    /// again, each one as it was.
    pub fn toggle_palettes(&mut self) {
        let columns = self.left.iter_mut().chain(self.right.iter_mut());
        match self.hidden.take() {
            Some(kept) => {
                for (c, (collapsed, strip)) in columns.zip(kept) {
                    c.collapsed = collapsed;
                    c.strip = strip;
                }
            }
            None => {
                let mut kept = Vec::new();
                for c in columns {
                    kept.push((c.collapsed, c.strip));
                    c.collapsed = true;
                    c.strip = false;
                }
                self.hidden = Some(kept);
            }
        }
    }

    /// The sizes this workspace is laid out in.
    pub fn metrics(&self) -> Metrics {
        if self.kind == LayoutKind::Mobile {
            return Metrics::of(InterfaceSize::Touch).tablet_app().mobile();
        }
        let m = Metrics::of(self.size);
        let m = if self.large { m.large() } else { m };
        match (self.app, self.size) {
            (true, InterfaceSize::Touch) => m.tablet_app(),
            // ours: the mouse sizes' parts as on the desktop, between the tablet's thin lines
            (true, InterfaceSize::Mouse) => {
                let t = m.tablet_app();
                Metrics { split: t.split, header_line: t.header_line, booth_split: t.booth_split, ..m }
            }
            (false, _) => m,
        }
    }

    /// Interface Scaling Large on or off: the tool slider strip takes its width for it.
    pub fn set_large(&mut self, large: bool) {
        if self.large == large {
            return;
        }
        self.large = large;
        let w = self.metrics().slider_column;
        for c in self.left.iter_mut().chain(self.right.iter_mut()) {
            if c.booths.iter().any(|b| b.tabs.contains(&Palette::ToolSlider)) {
                c.width = w;
            }
        }
    }

    /// Whether the right strip has material palette `k`'s own button: not taken off, and the palette
    /// still on a right dock's page (one moved into another booth, the left dock or a window of its own
    /// has its tab there instead).
    pub fn strip_material(&self, k: u8) -> bool {
        let holds = |b: &Booth| b.paged() && b.all.contains(&Palette::Material(k));
        self.strip_materials.contains(&k) && self.right.iter().any(|c| c.booths.iter().any(holds))
    }

    /// Material palette `k`'s own button on the right strip: put back in its place among the shipped
    /// ones, or taken off.
    pub fn keep_strip_material(&mut self, k: u8, on: bool) {
        let kept = std::mem::take(&mut self.strip_materials);
        self.strip_materials =
            STRIP_MATERIALS.into_iter().filter(|m| if *m == k { on } else { kept.contains(m) }).collect();
    }

    /// Whether a right strip has nothing left to show: no palette of its docks and no material button.
    fn strip_bare(&self) -> bool {
        let shows = |c: &Column| !c.booths.is_empty() && !c.hides_all();
        !self.right.iter().any(shows) && !STRIP_MATERIALS.into_iter().any(|k| self.strip_material(k))
    }

    /// Whether the column has gone from the window: every palette it holds is hidden (measured); a
    /// right strip stays while it still has a button, and goes with its last one.
    pub fn gone(&self, side: Side, col: &Column) -> bool {
        let strip = side == Side::Right && (col.pinned_strip || col.booths.is_empty());
        if strip { (col.booths.is_empty() || col.hides_all()) && self.strip_bare() } else { col.hides_all() }
    }

    /// The width column `col` of `side` takes in the sizes `m`.
    fn column_width(&self, side: Side, col: &Column, m: &Metrics) -> f32 {
        match () {
            _ if self.gone(side, col) => 0.0,
            // (its palettes hidden, the strip's material buttons left)
            _ if col.hides_all() && col.strip => m.strip,
            _ if col.hides_all() => COLLAPSED,
            _ => col.shown_width(m),
        }
    }

    pub fn column(&self, side: Side, col: u8) -> Option<&Column> {
        match side {
            Side::Left => self.left.get(col as usize),
            Side::Right => self.right.get(col as usize),
        }
    }

    pub fn column_mut(&mut self, side: Side, col: u8) -> Option<&mut Column> {
        match side {
            Side::Left => self.left.get_mut(col as usize),
            Side::Right => self.right.get_mut(col as usize),
        }
    }

    /// Where `palette` is: its side, column and booth, and its tab.
    pub fn find(&self, palette: Palette) -> Option<(Side, u8, u8, u8)> {
        for (side, cols) in [(Side::Left, &self.left), (Side::Right, &self.right)] {
            for (c, col) in cols.iter().enumerate() {
                for (b, booth) in col.booths.iter().enumerate() {
                    if let Some(t) = booth.tabs.iter().position(|p| *p == palette) {
                        return Some((side, c as u8, b as u8, t as u8));
                    }
                }
            }
        }
        None
    }

    /// Hides `palette` (the Window menu's line of a palette that shows): its tab leaves its booth, the
    /// booth's first palette coming forward when it was the front one, as measured (the Color Wheel
    /// hidden: the Color Slider in front; Intermediate Color hidden: the Color Set). A booth left with
    /// nothing gives its room to the others and a column left with nothing goes (measured: the Tool
    /// palette's). False when it wasn't shown.
    pub fn hide(&mut self, palette: Palette) -> bool {
        if self.pop == Some(palette) {
            self.pop = None;
        }
        if let Some(t) = self.find_foot(palette) {
            self.foot.tabs.remove(t);
            self.foot.front = 0;
            return true;
        }
        if let Some((f, t)) = self.find_float(palette) {
            let Some(booth) = self.floats.get_mut(f).map(|f| &mut f.booth) else { return false };
            booth.tabs.remove(t);
            booth.front = booth.front.min(booth.tabs.len().saturating_sub(1));
            return true;
        }
        let Some((side, c, b, t)) = self.find(palette) else { return false };
        let Some(booth) = self.column_mut(side, c).and_then(|col| col.booths.get_mut(b as usize)) else {
            return false;
        };
        let t = t as usize;
        if t >= booth.tabs.len() {
            return false;
        }
        booth.tabs.remove(t);
        booth.front = match booth.front {
            f if f == t => 0,
            f if f > t => f - 1,
            f => f,
        };
        let emptied = booth.tabs.is_empty();
        // nothing left to show beside the tablet's strip: the dock shuts, its buttons stay
        if let Some(col) = self.column_mut(side, c)
            && col.pinned_strip
            && col.hides_all()
        {
            col.collapsed = true;
        }
        // the page's last palette hidden: the column's own booths come back
        if emptied
            && let Some(col) = self.column_mut(side, c)
            && col.page == Some(b)
        {
            col.page = None;
        }
        true
    }

    /// Puts a hidden `palette`'s tab back in its booth, in its place among the others shown (false when
    /// it shows already or no booth holds it).
    pub fn restore(&mut self, palette: Palette) -> bool {
        if self.find(palette).is_some() || self.find_float(palette).is_some() || self.find_foot(palette).is_some() {
            return false;
        }
        let docked = self.left.iter_mut().chain(self.right.iter_mut()).flat_map(|c| c.booths.iter_mut());
        let loose = self.floats.iter_mut().map(|f| &mut f.booth).chain(std::iter::once(&mut self.foot));
        for booth in docked.chain(loose) {
            if !booth.all.contains(&palette) {
                continue;
            }
            let at = booth.all.iter().take_while(|p| **p != palette).filter(|p| booth.tabs.contains(p)).count();
            booth.tabs.insert(at.min(booth.tabs.len()), palette);
            if booth.tabs.len() > 1 && booth.front >= at {
                booth.front += 1;
            }
            return true;
        }
        false
    }

    /// Whether `palette` shows now (its column open, its booth on the page shown and it in front; or
    /// floating in front of its window).
    pub fn shows(&self, palette: Palette) -> bool {
        if self.pop == Some(palette) {
            return true;
        }
        if let Some(t) = self.find_foot(palette) {
            return self.foot.front == t;
        }
        if let Some((f, t)) = self.find_float(palette) {
            return self.floats.get(f).is_some_and(|f| f.booth.front == t);
        }
        self.find(palette).is_some_and(|(side, c, b, t)| {
            self.column(side, c).is_some_and(|col| {
                !col.collapsed
                    && col.booth_shown(b as usize)
                    && col.booths.get(b as usize).is_some_and(|booth| booth.front == t as usize)
            })
        })
    }

    /// Where `palette` stands at the canvas window's foot: its tab in the foot booth.
    pub fn find_foot(&self, palette: Palette) -> Option<usize> {
        self.foot.tabs.iter().position(|p| *p == palette)
    }

    /// Where `palette` floats: its window and its tab.
    pub fn find_float(&self, palette: Palette) -> Option<(usize, usize)> {
        self.floats
            .iter()
            .enumerate()
            .find_map(|(i, f)| f.booth.tabs.iter().position(|p| *p == palette).map(|t| (i, t)))
    }
}

/// The layer palette's thumbnails (its menu's Thumbnail size; Small at first, measured).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThumbSize {
    /// No picture: the layer's kind in a white box, the row one line (its name).
    None,
    Smallest,
    Small,
    Medium,
    Large,
    Largest,
}

impl ThumbSize {
    /// The menu's choices in its order.
    pub const ALL: [ThumbSize; 6] = [
        ThumbSize::None,
        ThumbSize::Smallest,
        ThumbSize::Small,
        ThumbSize::Medium,
        ThumbSize::Large,
        ThumbSize::Largest,
    ];

    /// Its name in the menu (and as it is kept).
    pub fn name(self) -> &'static str {
        match self {
            ThumbSize::None => "None",
            ThumbSize::Smallest => "Smallest",
            ThumbSize::Small => "Small",
            ThumbSize::Medium => "Medium",
            ThumbSize::Large => "Large",
            ThumbSize::Largest => "Largest",
        }
    }

    pub fn named(name: &str) -> Option<ThumbSize> {
        ThumbSize::ALL.into_iter().find(|t| t.name() == name)
    }

    /// The thumbnail's box with its rim, across and down, and how far under its row's top it stands,
    /// with a `canvas` of that size (measured at 150 %, px: 27 x 27 7 down for None's white box with its
    /// 1 px rim; 26 x 26 and 34 x 26 for Smallest and Small, 12 down, on a 1200 x 800 canvas and a
    /// 1600 x 1200 one alike; Medium 50 and Large 66 across, down the canvas's shape (50 x 34 and 66 x 44
    /// on the 1200 x 800 canvas, 50 x 38 and 66 x 50 on the 1600 x 1200 one), and Largest's
    /// [`largest_box_px`]; each centred in its row, Large's and Largest's 5 down).
    pub fn box_px(self, canvas: (u32, u32)) -> (f32, f32, f32) {
        let centred = |across: f32, down: f32| (across, down, (SMALL_ROW_FILL_PX.max(down + 10.0) - down) / 2.0);
        match self {
            ThumbSize::None => (27.0, 27.0, 7.0),
            ThumbSize::Smallest => (26.0, 26.0, 12.0),
            ThumbSize::Small => (34.0, 26.0, 12.0),
            ThumbSize::Medium => centred(MEDIUM_ACROSS_PX as f32, shaped_down_px(MEDIUM_ACROSS_PX, canvas)),
            ThumbSize::Large => centred(LARGE_ACROSS_PX as f32, shaped_down_px(LARGE_ACROSS_PX, canvas)),
            ThumbSize::Largest => (LARGEST_ACROSS_PX as f32, largest_box_px(canvas), 5.0),
        }
    }

    /// How much taller its rows are than Small's with a `canvas` of that size (measured at 150 %, px:
    /// the rows 41, 51, 51 and 51 px apart with their 2 px line for None, Smallest, Small and Medium;
    /// under Large and Largest the thumbnail and 5 px either side when that is taller, so Large's rows 55
    /// px apart on a 1200 x 800 canvas and 61 on a 1600 x 1200 one, Largest's 99 and 109).
    pub fn taller_px(self, canvas: (u32, u32)) -> f32 {
        let around = |down: f32| (down + 10.0 - SMALL_ROW_FILL_PX).max(0.0);
        match self {
            ThumbSize::None => -10.0,
            ThumbSize::Smallest | ThumbSize::Small => 0.0,
            ThumbSize::Medium => around(shaped_down_px(MEDIUM_ACROSS_PX, canvas)),
            ThumbSize::Large => around(shaped_down_px(LARGE_ACROSS_PX, canvas)),
            ThumbSize::Largest => largest_box_px(canvas) + 10.0 - SMALL_ROW_FILL_PX,
        }
    }
}

/// The layer palette's display options (its menu, read): Thumbnail display settings' two ways of
/// showing a layer and whether clear pixels show as a checker, and which of its bars show and
/// where the command bar stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerView {
    /// Show only layer area: a thumbnail shows the box round the layer's drawn pixels, else the
    /// whole canvas (Show whole canvas: at first, as the reset and the stock workspaces have it).
    pub area_only: bool,
    /// Display transparent area: clear pixels over a checker (on at first, read), else white.
    pub transparent: bool,
    /// Show properties bar: the blend mode and opacity row and the flags' row (on at first, read).
    pub property_bar: bool,
    /// Show command bar: the actions' row (on at first, read).
    pub command_bar: bool,
    /// Set command bar below list: the actions' row under the list (off at first, read).
    pub command_below: bool,
}

impl Default for LayerView {
    fn default() -> Self {
        LayerView { area_only: false, transparent: true, property_bar: true, command_bar: true, command_below: false }
    }
}

/// A line of the layer palette's menu's display part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerViewLine {
    WholeCanvas,
    LayerArea,
    Transparent,
    PropertyBar,
    CommandBar,
    CommandBelow,
}

impl LayerView {
    /// `line` chosen: the two ways of showing a layer take the place of each other, the rest turn.
    pub fn choose(&mut self, line: LayerViewLine) {
        match line {
            LayerViewLine::WholeCanvas => self.area_only = false,
            LayerViewLine::LayerArea => self.area_only = true,
            LayerViewLine::Transparent => self.transparent = !self.transparent,
            LayerViewLine::PropertyBar => self.property_bar = !self.property_bar,
            LayerViewLine::CommandBar => self.command_bar = !self.command_bar,
            LayerViewLine::CommandBelow => self.command_below = !self.command_below,
        }
    }

    /// Whether `line` is ticked.
    pub fn ticked(self, line: LayerViewLine) -> bool {
        match line {
            LayerViewLine::WholeCanvas => !self.area_only,
            LayerViewLine::LayerArea => self.area_only,
            LayerViewLine::Transparent => self.transparent,
            LayerViewLine::PropertyBar => self.property_bar,
            LayerViewLine::CommandBar => self.command_bar,
            LayerViewLine::CommandBelow => self.command_below,
        }
    }

    /// As kept in the settings: its lines' names with their ticks.
    pub fn to_json(self) -> serde_json::Value {
        serde_json::json!({
            "areaOnly": self.area_only,
            "transparent": self.transparent,
            "propertyBar": self.property_bar,
            "commandBar": self.command_bar,
            "commandBelow": self.command_below,
        })
    }

    /// Read back from the settings, what is missing as it was.
    pub fn read(&mut self, v: &serde_json::Value) {
        let flag = |k: &str, now: bool| v.get(k).and_then(serde_json::Value::as_bool).unwrap_or(now);
        self.area_only = flag("areaOnly", self.area_only);
        self.transparent = flag("transparent", self.transparent);
        self.property_bar = flag("propertyBar", self.property_bar);
        self.command_bar = flag("commandBar", self.command_bar);
        self.command_below = flag("commandBelow", self.command_below);
    }
}

/// Medium's and Large's thumbnail boxes across, with their rims (measured at 150 %).
const MEDIUM_ACROSS_PX: u32 = 50;
const LARGE_ACROSS_PX: u32 = 66;

/// A thumbnail box `across` px wide's height for a `canvas` of that size: the canvas's shape over the
/// box, rounded up to a whole pixel, as Largest's (measured: Medium's 34 and 38, Large's 44 and 50 on
/// 1200 x 800 and 1600 x 1200 canvases). Not measured past these: an upright canvas stops at a square
/// box.
fn shaped_down_px(across: u32, canvas: (u32, u32)) -> f32 {
    let (w, h) = (u64::from(canvas.0.max(1)), u64::from(canvas.1.max(1)));
    (u64::from(across) * h).div_ceil(w).clamp(1, u64::from(across)) as f32
}

/// Largest's thumbnail box across, with its rim (measured at 150 %: 130 px, 126 of picture).
const LARGEST_ACROSS_PX: u32 = 130;

/// Small's rows' fill under their line (measured at 150 %: 50 px, 51 apart).
const SMALL_ROW_FILL_PX: f32 = 50.0;

/// Largest's thumbnail box down, with its rim, for a `canvas` of that size: the canvas's shape over
/// the box's 130 px across, rounded up to a whole pixel (measured at 150 %: 98 px for a 1600 x 1200
/// canvas, 97.5 over, and 87 for a 1200 x 800 one, 86.67 over, its picture 83 inside the 2 px rim).
/// Worked in whole numbers so an exact share stays exact. Not measured past these: an upright canvas
/// stops at a square box, and a very wide one keeps its row as tall as Small's.
pub fn largest_box_px(canvas: (u32, u32)) -> f32 {
    let (w, h) = (u64::from(canvas.0.max(1)), u64::from(canvas.1.max(1)));
    let down = (u64::from(LARGEST_ACROSS_PX) * h).div_ceil(w);
    let least = (SMALL_ROW_FILL_PX - 10.0) as u64;
    down.clamp(least, u64::from(LARGEST_ACROSS_PX)) as f32
}

/// Where the window's parts are.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The window's own title bar (no height where the system draws it, or hidden).
    pub title_bar: R,
    pub menu_bar: R,
    pub command_bar: R,
    /// The documents' tab bar over the canvas window (no height with one document open).
    pub tab_bar: R,
    /// The Timeline palette at the foot of the canvas window's column (no height when hidden).
    pub timeline: R,
    /// The canvas window: the canvas's place (without its bars).
    pub canvas: R,
    pub bottom_bar: R,
    pub vscroll: R,
    /// Each column's rectangle (header included) and the splitter beside it (towards the canvas).
    pub left: Vec<(R, R)>,
    pub right: Vec<(R, R)>,
    /// The line along the left dock's outer edge (the desktop's and the tablet app's).
    pub edge: R,
    /// The desktop window's lines along its foot (no height in the tablet app).
    pub foot: R,
}

/// The tab bar over the canvas window while several documents are open (measured: 30 px at
/// 150 %, its tabs from the second pixel down).
pub const TAB_BAR: f32 = 20.0;

/// The window's own title bar (measured: 36 px at 150 %, the title in the middle, the window's three
/// buttons at its right).
pub const TITLE_BAR: f32 = 24.0;

/// The window's parts in `area`; `tabs`: several documents are open (their tab bar shows); `title`:
/// the window draws its own title bar at its top.
pub fn frame(w: &Workspace, area: R, tabs: bool, title: bool) -> Frame {
    let m = w.metrics();
    let (title_bar, area) = area.split_top(if title { TITLE_BAR } else { 0.0 });
    // measured: Shift+Tab's second state hides the menu bar too, the command bar at the top
    let (menu_bar, body) = area.split_top(if w.bars_hidden >= 2 { 0.0 } else { MENU_BAR });
    // the desktop window's lines along its foot and down its left edge (measured)
    let (foot, body) = body.split_bottom(if w.app { 0.0 } else { FOOT });
    let edge = match () {
        _ if w.left.is_empty() => 0.0,
        _ if w.app => m.split,
        _ => EDGE_LINE,
    };
    let (edge, mut rest) = body.split_left(edge);
    let mut left = Vec::new();
    for (k, col) in w.left.iter().enumerate() {
        let (c, r) = rest.split_left(w.column_width(Side::Left, col, &m));
        let last = w.app && k + 1 == w.left.len();
        // the tablet app's line between two open columns is two device pixels too (measured: 101-102
        // and 603-604 px either side of the open tool group column, one beside its folded bar)
        let open_pair = w.app && !col.collapsed && w.left.get(k + 1).is_some_and(|n| !n.collapsed);
        let split = match () {
            // a column with every palette hidden goes with its splitter (measured)
            _ if w.gone(Side::Left, col) => 0.0,
            _ if last || open_pair => 2.0 * m.split,
            _ => m.split,
        };
        let (s, r) = r.split_left(split);
        left.push((c, s));
        rest = r;
    }
    let mut right = Vec::new();
    // the desktop's right strip folded to its bar by its double chevron hides the docks beside it too
    // (measured: a 21 px bar at the window's edge, the canvas widening to it)
    let hidden = w.right.first().is_some_and(|c| c.booths.is_empty() && c.collapsed && !c.strip);
    for (k, col) in w.right.iter().enumerate() {
        if hidden && k > 0 {
            right.push((R::new(rest.right(), rest.y, 0.0, rest.h), R::new(rest.right(), rest.y, 0.0, rest.h)));
            continue;
        }
        let (c, r) = rest.split_right(w.column_width(Side::Right, col, &m));
        // measured: no splitter beside the desktop's empty strip, the column next to it straight on
        let gap = if (col.collapsed && col.booths.is_empty()) || w.gone(Side::Right, col) { 0.0 } else { m.split };
        let (s, r) = r.split_right(gap);
        right.push((c, s));
        rest = r;
    }
    // measured: the command bar gone (Window › Command Bar), the docks and canvas window move up to
    // the line under the menu bar
    let (command_bar, r) = rest.split_top(if w.command_bar { m.command_bar } else { 0.0 });
    let (_, window) = r.split_top(m.command_line);
    let (tab_bar, window) = window.split_top(if tabs { TAB_BAR } else { 0.0 });
    // the Timeline palette under the canvas window, across its column (measured at 150 %: 301 px tall
    // with the 2 px line over it, the canvas window's whole width with its scroll bar)
    let shown = if !w.foot.tabs.is_empty() { super::timeline::BOOTH_HEIGHT.min(window.h * 0.6) } else { 0.0 };
    let (timeline, window) = window.split_bottom(shown);
    let (bottom_bar, r) = window.split_bottom(if w.canvas_bars { m.bottom_bar } else { 0.0 });
    // View › Scroll Bar off: the canvas window takes the vertical bar's strip too (ours, not measured)
    let (vscroll, canvas) = r.split_right(if w.scroll_bar && w.canvas_bars { SCROLL_BAR } else { 0.0 });
    Frame { title_bar, menu_bar, command_bar, tab_bar, timeline, canvas, bottom_bar, vscroll, left, right, edge, foot }
}

/// A column's booths in `r` (under its header): each booth's rectangle and the splitter under it.
pub fn booths(col: &Column, r: R, m: &Metrics) -> Vec<(R, R)> {
    let (_, body) = r.split_top(HEADER + m.header_line);
    if col.booths.is_empty() {
        return Vec::new();
    }
    // a booth with every palette hidden takes no room and no splitter (the others share it)
    let shown: Vec<usize> = (0..col.booths.len()).filter(|i| col.booth_shown(*i)).collect();
    let laid = shown_booths(col, &shown, body, m);
    let mut out = Vec::new();
    let mut at = body.y;
    for i in 0..col.booths.len() {
        match shown.iter().position(|k| *k == i).and_then(|k| laid.get(k)) {
            Some(&(booth, split)) => {
                at = split.bottom();
                out.push((booth, split));
            }
            None => out.push((R::new(body.x, at, body.w, 0.0), R::new(body.x, at, body.w, 0.0))),
        }
    }
    out
}

/// The booths `shown` (their places in the column) laid out down `body`.
fn shown_booths(col: &Column, shown: &[usize], body: R, m: &Metrics) -> Vec<(R, R)> {
    let n = shown.len();
    if n == 0 {
        return Vec::new();
    }
    let splitters = m.booth_split * (n.saturating_sub(1)) as f32;
    let room = (body.h - splitters).max(0.0);
    let mut heights: Vec<Option<f32>> = shown.iter().filter_map(|i| col.booths.get(*i)).map(|b| b.height).collect();
    let fixed: f32 = heights.iter().flatten().sum();
    let flexible = heights.iter().filter(|h| h.is_none()).count();
    let scale = match m.booth_floor {
        // the tablet app's: the sharing booths keep their floor, the booths keeping heights give up
        // the room from the last up, each keeping its tab row and as much again
        Some(floor) if flexible > 0 => {
            let mut short = fixed - (room - floor * flexible as f32);
            for h in heights.iter_mut().rev().flatten() {
                let give = short.min(*h - m.tab_row * 2.0).max(0.0);
                *h -= give;
                short -= give;
            }
            1.0
        }
        // the booths keeping heights shrink together when there isn't room for them and the rest
        _ => {
            let min_rest = if flexible > 0 { m.tab_row * 2.0 * flexible as f32 } else { 0.0 };
            if fixed > 0.0 && fixed > room - min_rest { ((room - min_rest).max(0.0) / fixed).min(1.0) } else { 1.0 }
        }
    };
    let kept: f32 = heights.iter().flatten().sum();
    let shared = if flexible > 0 { ((room - kept * scale) / flexible as f32).max(0.0) } else { 0.0 };
    let mut y = body.y;
    let mut out = Vec::new();
    for (i, h) in heights.into_iter().enumerate() {
        let mut h = h.map_or(shared, |h| h * scale);
        // with no booth sharing, the last takes what is left
        if flexible == 0 && i + 1 == n {
            h = (body.bottom() - y).max(0.0);
        }
        let booth = R::new(body.x, y, body.w, h);
        let split = R::new(body.x, y + h, body.w, if i + 1 < n { m.booth_split } else { 0.0 });
        out.push((booth, split));
        y += h + split.h;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_layout_keeps_the_measured_columns() {
        let w = Workspace::new(LayoutKind::Desktop);
        let f = frame(&w, R::new(0.0, 0.0, 1707.0, 1019.0), false, false);
        assert_eq!(f.menu_bar, R::new(0.0, 0.0, 1707.0, MENU_BAR));
        // tool palette, tool group column, tool slider strip
        let widths: Vec<f32> = f.left.iter().map(|(c, _)| c.w * 1.5).collect();
        for (got, want) in widths.iter().zip([63.0, 313.0, 63.0]) {
            assert!((got - want).abs() < 1e-3, "{widths:?}");
        }
        // the canvas column starts after the edge line, them and their splitters, under the command bar
        assert!((f.command_bar.x * 1.5 - 446.0).abs() < 1e-3, "{}", f.command_bar.x * 1.5);
        assert_eq!((f.command_bar.y, f.command_bar.h), (MENU_BAR, COMMAND_BAR));
        assert_eq!(f.canvas.y, MENU_BAR + COMMAND_BAR + COMMAND_LINE);
        // the strip at the right edge, then the dock
        assert!((f.right[0].0.x - (1707.0 - DESKTOP_STRIP)).abs() < 1e-3 && f.right[0].0.w == DESKTOP_STRIP);
        assert_eq!(f.right[1].0.w, DESKTOP_DOCK);
        // (no splitter beside the empty strip: measured)
        assert!((f.vscroll.right() - (1707.0 - DESKTOP_STRIP - DESKTOP_DOCK - SPLITTER)).abs() < 1e-3);
        assert!((f.bottom_bar.bottom() - (1019.0 - FOOT)).abs() < 1e-3);
        assert!(w.shows(Palette::Navigator) && w.shows(Palette::ToolGroup) && !w.shows(Palette::ToolSettings));
    }

    #[test]
    fn the_tablet_layout_collapses_the_tool_group_and_the_layers() {
        let w = Workspace::new(LayoutKind::Tablet);
        let f = frame(&w, R::new(0.0, 0.0, 1280.0, 800.0), false, false);
        let widths: Vec<f32> = f.left.iter().map(|(c, _)| c.w).collect();
        assert_eq!(widths, vec![41.0, COLLAPSED, 35.0]);
        assert_eq!(f.right[0].0.w, STRIP);
        assert!(!w.shows(Palette::Layer) && !w.shows(Palette::Navigator) && w.shows(Palette::Tool));
        assert_eq!(w.find(Palette::Layer), Some((Side::Right, 0, 1, 0)));
    }

    #[test]
    fn the_mouse_sizes_are_smaller_where_measured_and_the_tablet_stays_touch_sized() {
        let w = Workspace::sized(LayoutKind::Desktop, InterfaceSize::Mouse);
        let f = frame(&w, R::new(0.0, 0.0, 1707.0, 1019.0), false, false);
        // measured at 150 %: tool palette 61 px, slider strip 52 px, command bar 37 px, bottom bar 18 px
        let widths: Vec<f32> = f.left.iter().map(|(c, _)| (c.w * 1.5).round()).collect();
        assert_eq!(widths, vec![60.0, 314.0, 52.0]);
        assert_eq!(((f.command_bar.h * 1.5).round(), (f.bottom_bar.h * 1.5).round()), (37.0, 18.0));
        let touch = Workspace::sized(LayoutKind::Desktop, InterfaceSize::Touch);
        assert_eq!(touch, Workspace::new(LayoutKind::Desktop));
        let (m, t) = (Metrics::of(InterfaceSize::Mouse), Metrics::of(InterfaceSize::Touch));
        assert!(m.slot < t.slot && m.settings_row < t.settings_row && m.settings_slider_row == t.settings_slider_row);
        assert!(m.tab_row < t.tab_row && m.strip < t.strip && m.command_button < t.command_button);
        assert_eq!(Workspace::sized(LayoutKind::Tablet, InterfaceSize::Mouse).size, InterfaceSize::Touch);
        assert_eq!(
            (InterfaceSize::default_for(true), InterfaceSize::default_for(false)),
            (InterfaceSize::Touch, InterfaceSize::Mouse)
        );
    }

    #[test]
    fn booths_keep_their_heights_and_share_the_rest() {
        let col = tool_group_column(209.0);
        let m = Metrics::of(InterfaceSize::Touch);
        let b = booths(&col, R::new(0.0, 24.0, 209.0, 995.0), &m);
        assert_eq!(b.len(), 3);
        assert!((b[1].0.h - COLOUR_BOOTH).abs() < 1e-3 && (b[2].0.h - COLOUR_BOOTH).abs() < 1e-3);
        let top = 24.0 + HEADER + HEADER_LINE;
        assert!((b[0].0.y - top).abs() < 1e-3);
        assert!((b[2].0.bottom() - 1019.0).abs() < 1e-3);
        // too short a column squeezes the fixed booths, never below nothing
        let squeezed = booths(&col, R::new(0.0, 0.0, 209.0, 300.0), &m);
        assert!(squeezed.iter().all(|(r, _)| r.h >= 0.0));
        assert!(squeezed[0].0.h >= TAB_ROW * 2.0 - 1e-3);
    }
}
