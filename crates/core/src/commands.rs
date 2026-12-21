//! The commands both interfaces offer (from their buttons and the keyboard), and the keyboard's
//! default shortcuts for them.

use crate::editor::Editor;

/// Something to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum Command {
    Pen,
    Eraser,
    Undo,
    Redo,
    /// The brush size one preset step down or up.
    BrushSizeDown,
    BrushSizeUp,
    ZoomIn,
    ZoomOut,
    /// The whole canvas on the screen, turned and mirrored as it is, never past 100 % (measured:
    /// a small canvas stays at its own size).
    Fit,
    /// One canvas pixel a screen pixel.
    ActualSize,
    /// Upright, not mirrored, the whole canvas on the screen.
    ResetDisplay,
    RotateLeft,
    RotateRight,
    /// Upright again; a mirror stays.
    ResetRotation,
    /// The view mirrored left to right (the picture itself doesn't change).
    FlipHorizontal,
}

/// The brush sizes the size steps go through, pixels.
pub const SIZE_STEPS: [f32; 40] = [
    0.7, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0, 15.0, 17.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0,
    70.0, 80.0, 100.0, 120.0, 150.0, 170.0, 200.0, 250.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 1000.0, 1200.0,
    1500.0, 1700.0, 2000.0,
];

/// Does `command`; false when there was nothing to do (nothing to undo, say).
pub fn run(e: &mut Editor, command: Command) -> bool {
    match command {
        Command::Pen => {
            e.select_tool_named("Pen");
        }
        Command::Eraser => {
            e.select_tool_named("Eraser");
        }
        Command::Undo => return e.undo(),
        Command::Redo => return e.redo(),
        Command::BrushSizeDown => {
            let now = e.settings().size_px();
            let next = SIZE_STEPS.iter().rev().copied().find(|s| *s < now - 1e-3);
            let Some(next) = next else { return false };
            e.set_brush_size(next);
        }
        Command::BrushSizeUp => {
            let now = e.settings().size_px();
            let Some(next) = SIZE_STEPS.iter().copied().find(|s| *s > now + 1e-3) else { return false };
            e.set_brush_size(next);
        }
        Command::ZoomIn => e.zoom_in(None),
        Command::ZoomOut => e.zoom_out(None),
        Command::Fit => {
            e.fit();
            if e.zoom() > 1.0 {
                let c = e.view_centre();
                e.zoom_to(1.0, c);
            }
        }
        Command::ActualSize => e.actual_size(),
        Command::ResetDisplay => e.reset_display(),
        Command::RotateLeft => e.rotate_by(-e.prefs().rotation_step),
        Command::RotateRight => e.rotate_by(e.prefs().rotation_step),
        Command::ResetRotation => e.reset_rotation(),
        Command::FlipHorizontal => e.flip_horizontal(),
    }
    true
}

/// A tool's key (a letter, no Ctrl, Shift or Alt) takes the next tool that has it in hand; true
/// when it was one.
pub fn tool_key(e: &mut Editor, key: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return false };
    let c = c.to_ascii_uppercase();
    if ctrl || shift || alt || !c.is_ascii_uppercase() || !e.tools().tools.iter().any(|t| t.key == c) {
        return false;
    }
    e.tools_mut().select_by_key(c);
    true
}

/// A tool's key held down: the key, the tool in hand before it (its place in the tool list) and
/// when it went down (seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolHold {
    pub key: char,
    pub was: usize,
    pub since: f64,
}

/// A tool's key pressed at `now` (seconds): the tool switched as [`tool_key`] does and the press
/// kept in `hold` while the key is down; the key already held pressed again (the system
/// repeating it) is taken and does nothing more. True when the key was a tool's.
pub fn tool_key_down(
    e: &mut Editor,
    hold: &mut Option<ToolHold>,
    key: &str,
    (ctrl, shift, alt): (bool, bool, bool),
    now: f64,
) -> bool {
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return false };
    let c = c.to_ascii_uppercase();
    if !ctrl && !shift && !alt && hold.is_some_and(|h| h.key == c) {
        return true;
    }
    let was = e.tools().current();
    if !tool_key(e, key, ctrl, shift, alt) {
        return false;
    }
    *hold = Some(ToolHold { key: c, was, since: now });
    true
}

/// A key let go at `now` (seconds): the tool key held, held at least the preferences' hold time
/// with the temporary switch on, gives back the tool in hand before it. True when it did.
pub fn tool_key_up(e: &mut Editor, hold: &mut Option<ToolHold>, key: &str, now: f64) -> bool {
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return false };
    let Some(h) = hold.filter(|h| h.key == c.to_ascii_uppercase()) else { return false };
    *hold = None;
    let p = e.prefs();
    if !p.tool_hold || now - h.since < f64::from(p.tool_hold_ms) / 1000.0 {
        return false;
    }
    e.tools_mut().select_tool(h.was)
}

/// The command a key gives by default, if any. `key` is the key's name as the interfaces send it:
/// a letter or digit as itself ("Z", "0"), else "Plus" (the number pad's), "Minus", "Semicolon",
/// "BracketLeft", "BracketRight", "Caret", "At". Ctrl stands for Command on a Mac.
pub fn shortcut(key: &str, ctrl: bool, shift: bool, alt: bool) -> Option<Command> {
    let k = key.to_ascii_uppercase();
    match (ctrl, shift, alt, k.as_str()) {
        (true, false, false, "Z") => Some(Command::Undo),
        (true, false, false, "Y") | (true, true, false, "Z") => Some(Command::Redo),
        // Ctrl+Shift+= is the plus on most keyboards
        (true, _, false, "PLUS" | "SEMICOLON") => Some(Command::ZoomIn),
        (true, false, false, "MINUS") => Some(Command::ZoomOut),
        (true, false, false, "0") => Some(Command::Fit),
        (true, false, true, "0") => Some(Command::ActualSize),
        (true, false, false, "AT") => Some(Command::ResetDisplay),
        (false, false, false, "P") => Some(Command::Pen),
        (false, false, false, "E") => Some(Command::Eraser),
        (false, false, false, "BRACKETLEFT") => Some(Command::BrushSizeDown),
        (false, false, false, "BRACKETRIGHT") => Some(Command::BrushSizeUp),
        (false, false, false, "MINUS") => Some(Command::RotateLeft),
        (false, false, false, "CARET") => Some(Command::RotateRight),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Viewport;
    use craftstudiopaint_engine::document::Document;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(200, 100, 72));
        e.set_viewport(Viewport { width: 232.0, height: 132.0, density: 1.0, insets: [0.0; 4] });
        e
    }

    #[test]
    fn keys_give_their_commands() {
        assert_eq!(shortcut("z", true, false, false), Some(Command::Undo));
        assert_eq!(shortcut("Y", true, false, false), Some(Command::Redo));
        assert_eq!(shortcut("Z", true, true, false), Some(Command::Redo));
        assert_eq!(shortcut("Semicolon", true, false, false), Some(Command::ZoomIn));
        assert_eq!(shortcut("Plus", true, false, false), Some(Command::ZoomIn));
        assert_eq!(shortcut("Plus", true, true, false), Some(Command::ZoomIn), "Ctrl+Shift+= is the plus");
        assert_eq!(shortcut("0", true, false, false), Some(Command::Fit));
        assert_eq!(shortcut("At", true, false, false), Some(Command::ResetDisplay));
        assert_eq!(shortcut("Caret", false, false, false), Some(Command::RotateRight));
        assert_eq!(shortcut("P", false, false, false), Some(Command::Pen));
        assert_eq!(shortcut("E", false, false, false), Some(Command::Eraser));
        assert_eq!(shortcut("0", true, false, true), Some(Command::ActualSize));
        assert_eq!(shortcut("Minus", false, false, false), Some(Command::RotateLeft));
        assert_eq!(shortcut("Minus", true, false, false), Some(Command::ZoomOut));
        assert_eq!(shortcut("Z", false, false, false), None);
        assert_eq!(shortcut("Q", true, true, true), None);
    }

    #[test]
    fn a_tool_key_held_switches_for_a_moment_and_a_tap_for_good() {
        let mut e = editor();
        let mut hold = None;
        let plain = (false, false, false);
        let name = |e: &Editor| e.tools().tool().map(|t| t.name.clone()).unwrap_or_default();
        assert!(run(&mut e, Command::Eraser));
        // a tap (shorter than the 500 ms measured): the pen stays in hand
        assert!(tool_key_down(&mut e, &mut hold, "p", plain, 10.0));
        assert_eq!(name(&e), "Pen");
        assert!(!tool_key_up(&mut e, &mut hold, "p", 10.3));
        assert_eq!((name(&e), hold), ("Pen".to_owned(), None));
        // held: the key's repeats don't go round its tools; let go, the pen comes back
        assert!(tool_key_down(&mut e, &mut hold, "J", plain, 20.0));
        assert!(tool_key_down(&mut e, &mut hold, "J", plain, 20.5));
        assert_eq!(name(&e), "Blend");
        assert!(!tool_key_up(&mut e, &mut hold, "E", 20.9));
        assert!(tool_key_up(&mut e, &mut hold, "J", 21.0));
        assert_eq!((name(&e), hold), ("Pen".to_owned(), None));
        // the switch turned off, or a longer hold time: it stays
        e.set_prefs(crate::prefs::Prefs { tool_hold: false, ..e.prefs().clone() });
        assert!(tool_key_down(&mut e, &mut hold, "J", plain, 30.0));
        assert!(!tool_key_up(&mut e, &mut hold, "J", 35.0));
        assert_eq!(name(&e), "Blend");
        e.set_prefs(crate::prefs::Prefs { tool_hold: true, tool_hold_ms: 2000, ..e.prefs().clone() });
        assert!(tool_key_down(&mut e, &mut hold, "P", plain, 40.0));
        let held = name(&e);
        assert_ne!(held, "Blend");
        assert!(!tool_key_up(&mut e, &mut hold, "P", 41.5));
        assert_eq!(name(&e), held);
        // keys with Ctrl and other keys aren't tools'
        assert!(!tool_key_down(&mut e, &mut hold, "P", (true, false, false), 50.0));
        assert!(!tool_key_down(&mut e, &mut hold, "Plus", plain, 50.0) && hold.is_none());
    }

    #[test]
    fn size_steps_go_through_the_presets_and_stop_at_the_ends() {
        let mut e = editor();
        // the pencil's 10 px (our defaults sit within 3 % of the facts)
        assert!((e.settings().size_px() / 10.0 - 1.0).abs() <= 0.03);
        assert!(run(&mut e, Command::BrushSizeUp));
        assert_eq!(e.settings().size_px(), 12.0);
        e.set_brush_size(11.0);
        assert!(run(&mut e, Command::BrushSizeDown));
        assert_eq!(e.settings().size_px(), 10.0);
        e.set_brush_size(0.7);
        assert!(!run(&mut e, Command::BrushSizeDown));
        e.set_brush_size(2000.0);
        assert!(!run(&mut e, Command::BrushSizeUp));
    }

    #[test]
    fn commands_pick_tools_undo_and_move_the_view() {
        let mut e = editor();
        assert!(run(&mut e, Command::Eraser));
        assert_eq!(e.tools().tool().unwrap().name, "Eraser");
        // the tools' keys: P goes round the pen and the pencil
        assert!(tool_key(&mut e, "p", false, false, false));
        assert_eq!(e.tools().tool().unwrap().name, "Pen");
        assert!(tool_key(&mut e, "P", false, false, false));
        assert_eq!(e.tools().tool().unwrap().name, "Sketch");
        assert!(tool_key(&mut e, "J", false, false, false));
        assert_eq!(e.tools().tool().unwrap().name, "Blend");
        assert!(!tool_key(&mut e, "P", true, false, false) && !tool_key(&mut e, "Q", false, false, false));
        assert!(!tool_key(&mut e, "Plus", false, false, false));
        run(&mut e, Command::Eraser);
        assert!(!run(&mut e, Command::Undo) && !run(&mut e, Command::Redo));
        run(&mut e, Command::RotateRight);
        assert!((e.rotation_degrees() - crate::editor::ROTATION_STEP).abs() < 1e-3);
        run(&mut e, Command::RotateLeft);
        run(&mut e, Command::RotateLeft);
        assert!((e.rotation_degrees() + crate::editor::ROTATION_STEP).abs() < 1e-3);
        run(&mut e, Command::ResetRotation);
        assert!(e.rotation_degrees().abs() < 1e-3);
        run(&mut e, Command::ZoomIn);
        assert!(e.zoom() > 1.0);
        run(&mut e, Command::ActualSize);
        assert!((e.zoom() - 1.0).abs() < 1e-4);
        run(&mut e, Command::ZoomOut);
        assert!(e.zoom() < 1.0);
        run(&mut e, Command::FlipHorizontal);
        assert!(e.flipped());
        run(&mut e, Command::Fit);
        assert!((e.zoom() - 1.0).abs() < 1e-4 && e.flipped());
        run(&mut e, Command::RotateRight);
        run(&mut e, Command::ResetDisplay);
        assert!(!e.flipped() && e.rotation_degrees().abs() < 1e-3);
    }
}
