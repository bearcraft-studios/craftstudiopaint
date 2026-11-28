//! The interface's layout and colours, as both apps draw them.
//!
//! For now this is a stand-in: one bar across the top with the first commands, wrapped into more
//! rows on a narrow screen, until the real window (the menu, the command bar, the tool and sub tool
//! palettes, the docks) is laid out from its measurements. Both interfaces draw exactly this, and
//! the canvas is fitted below it.

use crate::commands::Command;
use crate::editor::Editor;

/// A row of the bar: its height, interface units.
pub const ROW_HEIGHT: f32 = 44.0;
/// A button's width and the gap between groups of buttons (and at the bar's ends), interface
/// units.
pub const BUTTON_WIDTH: f32 = 72.0;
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

/// The layout's fixed numbers and colours, for an interface to read once.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct ChromeLayout {
    pub row_height: f32,
    pub text_size: f32,
    pub surround: u32,
    pub bar: u32,
    pub button_on: u32,
    pub text: u32,
    pub text_disabled: u32,
}

/// The layout's fixed numbers and colours.
#[uniffi::export]
pub fn chrome_layout() -> ChromeLayout {
    ChromeLayout {
        row_height: ROW_HEIGHT,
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
    /// Its row's top-left corner and its size, interface units from the bar's top left.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Lit: the tool in hand, or the mirror on.
    pub on: bool,
    pub enabled: bool,
}

/// The bar as it shows now: its height (interface units) and its buttons.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Bar {
    pub height: f32,
    pub buttons: Vec<BarButton>,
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
        Command::RotateLeft => "Turn left",
        Command::RotateRight => "Turn right",
        Command::ResetRotation => "Upright",
        Command::FlipHorizontal => "Flip",
    }
}

/// Where each button sits (its row's top-left corner) in a bar `width` interface units wide, and
/// the bar's height: a group goes on to a new row when it doesn't fit whole on this one, and a
/// group wider than a row wraps between its buttons.
pub fn placements(width: f32) -> (Vec<(Command, f32, f32)>, f32) {
    let right = if width.is_finite() { width - GROUP_GAP } else { 0.0 };
    let (mut x, mut y) = (GROUP_GAP, 0.0);
    let mut out = Vec::new();
    for group in GROUPS {
        let whole = group.len() as f32 * BUTTON_WIDTH;
        if x > GROUP_GAP && x + whole > right {
            (x, y) = (GROUP_GAP, y + ROW_HEIGHT);
        }
        for &command in group {
            if x > GROUP_GAP && x + BUTTON_WIDTH > right {
                (x, y) = (GROUP_GAP, y + ROW_HEIGHT);
            }
            out.push((command, x, y));
            x += BUTTON_WIDTH;
        }
        x += GROUP_GAP;
    }
    (out, y + ROW_HEIGHT)
}

/// The bar's height in a screen `width` interface units wide.
pub fn bar_height(width: f32) -> f32 {
    placements(width).1
}

/// The bar as it shows on the editor's screen now.
pub fn bar(e: &Editor) -> Bar {
    let vp = e.viewport();
    let (placed, height) = placements(vp.width / vp.density);
    let buttons = placed
        .into_iter()
        .map(|(command, x, y)| {
            let on = match command {
                Command::Pen => e.tools().tool().is_some_and(|t| t.name == "Pen"),
                Command::Eraser => e.tools().tool().is_some_and(|t| t.name == "Eraser"),
                Command::FlipHorizontal => e.flipped(),
                _ => false,
            };
            let enabled = match command {
                Command::Undo => e.can_undo(),
                Command::Redo => e.can_redo(),
                _ => true,
            };
            BarButton {
                command,
                label: label(command).to_owned(),
                x,
                y,
                width: BUTTON_WIDTH,
                height: ROW_HEIGHT,
                on,
                enabled,
            }
        })
        .collect();
    Bar { height, buttons }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Viewport;
    use craftstudiopaint_engine::document::Document;

    fn editor(width: f32, density: f32) -> Editor {
        let mut e = Editor::new(Document::new(100, 100, 72));
        e.set_viewport(Viewport { width: width * density, height: 800.0 * density, density, insets: [0.0; 4] });
        e
    }

    #[test]
    fn the_bar_lights_the_tool_and_greys_what_cant_be_done() {
        let mut e = editor(1280.0, 1.0);
        crate::commands::run(&mut e, Command::Pen);
        let b = bar(&e);
        assert_eq!((b.buttons.len(), b.height), (14, ROW_HEIGHT));
        let b = b.buttons;
        assert_eq!((b[0].command, b[0].on, b[0].x, b[0].y), (Command::Pen, true, GROUP_GAP, 0.0));
        assert!(!b[1].on);
        assert_eq!((b[2].command, b[2].enabled, b[2].x), (Command::Undo, false, GROUP_GAP * 2.0 + 2.0 * BUTTON_WIDTH));
        crate::commands::run(&mut e, Command::Eraser);
        crate::commands::run(&mut e, Command::FlipHorizontal);
        let b = bar(&e).buttons;
        assert!(!b[0].on && b[1].on && b.iter().any(|b| b.command == Command::FlipHorizontal && b.on));
        // labels only in characters every interface font has: ASCII and the minus sign
        assert!(b.iter().all(|b| b.label.chars().all(|c| c.is_ascii() || c == '\u{2212}')), "{b:?}");
    }

    #[test]
    fn a_narrow_screen_wraps_the_bar_into_rows_that_fit() {
        // a tablet held upright: 640 units wide (at 2.5 pixels a unit)
        let b = bar(&editor(640.0, 2.5));
        assert_eq!(b.height, 2.0 * ROW_HEIGHT);
        assert!(b.buttons.iter().all(|b| b.x >= GROUP_GAP && b.x + b.width <= 640.0 - GROUP_GAP + 1e-3));
        // the first three groups share the first row; the view's group, whole, the second
        let row = |c: Command| b.buttons.iter().find(|b| b.command == c).map(|b| b.y);
        assert_eq!((row(Command::BrushSizeUp), row(Command::ZoomOut)), (Some(0.0), Some(ROW_HEIGHT)));
        assert_eq!(row(Command::FlipHorizontal), Some(ROW_HEIGHT));
        // narrower still, the view's group wraps between its buttons
        let (placed, height) = placements(400.0);
        assert_eq!(height, 4.0 * ROW_HEIGHT);
        assert!(placed.iter().all(|&(_, x, _)| x + BUTTON_WIDTH <= 400.0 - GROUP_GAP + 1e-3));
        // wide enough for one row, and nonsense widths still lay every button out
        assert_eq!(bar_height(1280.0), ROW_HEIGHT);
        assert_eq!(placements(f32::NAN).0.len(), 14);
        assert_eq!(placements(0.0).1, 14.0 * ROW_HEIGHT);
    }
}
