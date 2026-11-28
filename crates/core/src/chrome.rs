//! The interface's layout and colours, as both apps draw them.
//!
//! For now this is a stand-in: one bar across the top with the first commands, until the real
//! window (the menu, the command bar, the tool and sub tool palettes, the panels) is laid out
//! from its measurements. Both interfaces draw exactly this.

use crate::commands::Command;
use crate::editor::Editor;

/// The bar's height, interface units.
pub const BAR_HEIGHT: f32 = 44.0;
/// A button's width and the gap between groups of buttons, interface units.
pub const BUTTON_WIDTH: f32 = 64.0;
pub const GROUP_GAP: f32 = 12.0;
/// Its text's size, interface units.
pub const TEXT_SIZE: f32 = 13.0;

/// The colours, `0xRRGGBB` (the bar's as the dark theme's bars, sampled roughly; the surround a
/// stand-in until measured).
pub const SURROUND: u32 = 0x3C3C3C;
pub const BAR: u32 = 0x4E4E4E;
pub const BUTTON_ON: u32 = 0x4A6EA8;
pub const TEXT: u32 = 0xE6E6E6;
pub const TEXT_DISABLED: u32 = 0x7A7A7A;

/// The bar's buttons in groups, left to right.
pub const GROUPS: [&[Command]; 4] = [
    &[Command::Pen, Command::Eraser],
    &[Command::Undo, Command::Redo],
    &[Command::BrushSizeDown, Command::BrushSizeUp],
    &[
        Command::ZoomOut,
        Command::ZoomIn,
        Command::Fit,
        Command::ResetDisplay,
        Command::RotateLeft,
        Command::RotateRight,
        Command::ResetRotation,
        Command::FlipHorizontal,
    ],
];

/// The layout's numbers and colours, for an interface to read once.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct ChromeLayout {
    pub bar_height: f32,
    pub text_size: f32,
    pub surround: u32,
    pub bar: u32,
    pub button_on: u32,
    pub text: u32,
    pub text_disabled: u32,
}

/// The layout's numbers and colours.
#[uniffi::export]
pub fn chrome_layout() -> ChromeLayout {
    ChromeLayout {
        bar_height: BAR_HEIGHT,
        text_size: TEXT_SIZE,
        surround: SURROUND,
        bar: BAR,
        button_on: BUTTON_ON,
        text: TEXT,
        text_disabled: TEXT_DISABLED,
    }
}

/// A button of the bar as it shows now.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BarButton {
    pub command: Command,
    pub label: String,
    /// Left edge and width, interface units from the bar's left.
    pub x: f32,
    pub width: f32,
    /// Lit: the tool in hand, or the mirror on.
    pub on: bool,
    pub enabled: bool,
}

/// A command's short label.
pub fn label(command: Command) -> &'static str {
    match command {
        Command::Pen => "Pen",
        Command::Eraser => "Eraser",
        Command::Undo => "Undo",
        Command::Redo => "Redo",
        Command::BrushSizeDown => "Size −",
        Command::BrushSizeUp => "Size +",
        Command::ZoomIn => "Zoom +",
        Command::ZoomOut => "Zoom −",
        Command::Fit => "Fit",
        Command::ActualSize => "100%",
        Command::ResetDisplay => "Reset",
        Command::RotateLeft => "Turn ↺",
        Command::RotateRight => "Turn ↻",
        Command::ResetRotation => "Upright",
        Command::FlipHorizontal => "Flip",
    }
}

/// The bar's buttons, where they sit and how they show.
pub fn bar(e: &Editor) -> Vec<BarButton> {
    let mut out = Vec::new();
    let mut x = GROUP_GAP;
    for group in GROUPS {
        for &command in group {
            let on = match command {
                Command::Pen => e.tool() == crate::Tool::Pen,
                Command::Eraser => e.tool() == crate::Tool::Eraser,
                Command::FlipHorizontal => e.flipped(),
                _ => false,
            };
            let enabled = match command {
                Command::Undo => e.can_undo(),
                Command::Redo => e.can_redo(),
                _ => true,
            };
            out.push(BarButton { command, label: label(command).to_owned(), x, width: BUTTON_WIDTH, on, enabled });
            x += BUTTON_WIDTH;
        }
        x += GROUP_GAP;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    #[test]
    fn the_bar_lights_the_tool_and_greys_what_cant_be_done() {
        let mut e = Editor::new(Document::new(100, 100, 72));
        let b = bar(&e);
        assert_eq!(b.len(), 14);
        assert_eq!((b[0].command, b[0].on, b[0].x), (Command::Pen, true, GROUP_GAP));
        assert!(!b[1].on);
        assert_eq!((b[2].command, b[2].enabled, b[2].x), (Command::Undo, false, GROUP_GAP * 2.0 + 2.0 * BUTTON_WIDTH));
        crate::commands::run(&mut e, Command::Eraser);
        crate::commands::run(&mut e, Command::FlipHorizontal);
        let b = bar(&e);
        assert!(!b[0].on && b[1].on && b.iter().any(|b| b.command == Command::FlipHorizontal && b.on));
    }
}
