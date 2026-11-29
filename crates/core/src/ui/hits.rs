//! What a press on the interface lands on, and what its buttons do.

use super::layout::{LayoutKind, Side};
use super::theme::ThemeKind;
use crate::commands::Command;
use crate::layers::LayerAction;

/// Something a button, a menu item or a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Cmd(Command),
    /// The new canvas dialog.
    New,
    Open,
    Save,
    SaveAs,
    ExportPng,
    ExportPsd,
    Preferences,
    About,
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
    /// The view turned to this many degrees.
    RotateTo(i16),
    Layer(LayerAction),
    /// Finger drawing on or off (the command bar's touch button).
    TouchGestures,
    SwapColours,
    /// The workspace back as it starts.
    ResetLayout,
    Theme(ThemeKind),
    Layout(LayoutKind),
    /// The dialog's OK, Cancel, and its width and height swapped.
    DialogOk,
    DialogCancel,
    DialogSwap,
    /// The text layer's text edited in its field.
    EditText,
    /// The sub tool in hand back to its defaults.
    ResetSubTool,
    /// The colour slider tab shows hue, saturation and value (else red, green and blue).
    SliderHsv(bool),
    /// The chosen layer's tone effect on or off.
    ToggleTone,
    /// Nothing (a control that can't be used yet).
    Nothing,
}

/// A value dragged along a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SliderId {
    /// The tool slider strip's brush size and opacity.
    BrushSize,
    Opacity,
    /// A tool setting's row.
    Prop(u32),
    LayerOpacity,
    /// The navigator's zoom and angle wedges, and the canvas window's.
    Zoom,
    Angle,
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
    /// The scroll bar of a list.
    List(ScrollId),
}

/// A list that scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollId {
    Tools,
    SubTools,
    Settings,
    BrushSizes,
    ColourSet,
    Layers,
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
}

/// A checkbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToggleId {
    Prop(u32),
    DialogPaper,
    TabletLayout,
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
}

/// What a rectangle of the interface does when pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    /// A palette's or bar's background: takes the pointer, does nothing.
    Block,
    MenuTitle(u8),
    /// An item of the open menu: its index, and the index in its submenu (or none).
    MenuItem(u8, Option<u8>),
    /// Round an open menu or list: closes it.
    Backdrop,
    Act(Action),
    /// A slot of the tool palette.
    Tool(u8),
    MainColour,
    SubColour,
    Group(u8),
    SubTool(u8),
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
    Slider(SliderId),
    /// A setting's spin arrows.
    Spin(SliderId, bool),
    Toggle(ToggleId),
    Choice(ChoiceId),
    /// An item of the open list.
    PopupItem(u16),
    BrushPreset(u8),
    Swatch(u8),
    ColourRing,
    ColourSquare,
    LayerRow(u64),
    LayerEye(u64),
    LayerFolder(u64),
    PaperEye,
    /// The navigator's preview: the view goes where it is pressed.
    NavPreview,
    Field(FieldId),
    /// A list's area (dragged by a finger, scrolled by the wheel).
    Scroll(ScrollId),
}

impl Hit {
    /// Whether a press here follows the pointer (a slider, a splitter, the wheel), rather than
    /// acting when it lifts.
    pub fn drags(&self) -> bool {
        matches!(
            self,
            Hit::Slider(_)
                | Hit::ColumnSplit { .. }
                | Hit::BoothSplit { .. }
                | Hit::ColourRing
                | Hit::ColourSquare
                | Hit::NavPreview
                | Hit::Scroll(_)
        )
    }
}
