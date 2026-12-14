//! The canvas's own menu: what a press set to "Show Menu" (Modifier Key Settings) opens where it
//! was made. The lines depend on what the canvas is busy with: as a rule the edit lines, while a
//! transform is under way its modes and OK / Cancel, and while a mesh is bent only Undo, Redo, OK
//! and Cancel. Each line does what the menu bar's line of the same name does.

use super::hits::Action;
use super::menus::Item;
use crate::commands::Command;
use crate::editor::Editor;
use craftstudiopaint_engine::document::LayerKind;

/// Which of the canvas's menus a press opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasMenu {
    /// Nothing special under way (any tool's own work).
    Plain,
    /// A transform under way (not a mesh).
    Transform,
    /// Mesh Transformation under way.
    Mesh,
}

impl CanvasMenu {
    /// The menu for the editor as it stands.
    pub fn of(e: &Editor) -> CanvasMenu {
        if !e.transforming() {
            CanvasMenu::Plain
        } else if e.transform_mesh().is_some() {
            CanvasMenu::Mesh
        } else {
            CanvasMenu::Transform
        }
    }
}

/// A line's words as the menus show them: the line's access letter in brackets after its name
/// where the name lacks that letter, then "..." for a line that opens more (the menu bar's rule:
/// "Print Settings(D)...", "Convert to drawing color(H)", "Skew(P)...").
pub fn words(name: &str, key: char, more: bool) -> String {
    let has = name.chars().any(|c| c.eq_ignore_ascii_case(&key));
    let mut s = if has { name.to_owned() } else { format!("{name}({})", key.to_ascii_uppercase()) };
    if more {
        s.push_str("...");
    }
    s
}

fn line(name: &str, key: char, more: bool, action: Action, enabled: bool) -> Item {
    Item {
        label: words(name, key, more),
        keys: "",
        action: Some(action),
        enabled,
        checked: false,
        sub: Vec::new(),
        separator: false,
    }
}

fn sep() -> Item {
    Item {
        label: String::new(),
        keys: "",
        action: None,
        enabled: false,
        checked: false,
        sub: Vec::new(),
        separator: true,
    }
}

/// The lines of the canvas's menu for the editor as it stands (lit as the menu bar's are).
pub fn items(e: &Editor) -> Vec<Item> {
    let layer = e.document().layer(e.layer());
    let paintable = layer.is_some_and(|l| l.paintable());
    let raster = layer.is_some_and(|l| l.kind == LayerKind::Raster);
    let adjustable = e.can_adjust() && !e.transforming();
    let undo = line("Undo", 'u', false, Action::Cmd(Command::Undo), e.can_undo());
    let redo = line("Redo", 'r', false, Action::Cmd(Command::Redo), e.can_redo());
    let ok = line("OK", 'f', false, Action::TransformOk, e.transforming());
    let cancel = line("Cancel", 'c', false, Action::TransformCancel, e.transforming());
    match CanvasMenu::of(e) {
        CanvasMenu::Plain => vec![
            undo,
            redo,
            sep(),
            line("Cut", 't', false, Action::Cut, e.selection().is_some() && paintable && raster),
            line("Copy", 'c', false, Action::Copy, e.can_copy()),
            line("Paste", 'p', false, Action::Paste, e.can_paste()),
            line("Paste to shown position", 'w', false, Action::PasteShown, e.can_paste()),
            line("Delete", 'e', false, Action::Clear, paintable),
            line("Fill", 'f', false, Action::Fill, paintable),
            sep(),
            line("Scale/Rotate", 's', true, Action::Transform(0), adjustable),
            line("Free Transform", 'd', true, Action::Transform(3), adjustable),
            sep(),
            line("Select All", 'a', false, Action::SelectAll, true),
        ],
        // the transform's modes (Action::Transform's numbers: while one is under way they change
        // its mode) and its flips
        CanvasMenu::Transform => vec![
            undo,
            redo,
            sep(),
            line("Scale/Rotate", 's', true, Action::Transform(0), true),
            line("Scale", 'e', true, Action::Transform(8), true),
            line("Rotate", 'o', true, Action::Transform(9), true),
            sep(),
            line("Free Transform", 'd', true, Action::Transform(3), true),
            line("Distort", 'i', true, Action::Transform(4), true),
            line("Skew", 'p', true, Action::Transform(5), true),
            line("Perspective", 't', true, Action::Transform(6), true),
            sep(),
            line("Flip Horizontal", 'h', true, Action::TransformFlip(false), true),
            line("Flip Vertical", 'v', true, Action::TransformFlip(true), true),
            sep(),
            ok,
            cancel,
        ],
        CanvasMenu::Mesh => vec![undo, redo, sep(), ok, cancel],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lines_access_letter_shows_only_where_its_name_lacks_it() {
        assert_eq!(words("Undo", 'u', false), "Undo");
        assert_eq!(words("Paste to shown position", 'w', false), "Paste to shown position");
        assert_eq!(words("Scale/Rotate", 's', true), "Scale/Rotate...");
        assert_eq!(words("Free Transform", 'd', true), "Free Transform(D)...");
        assert_eq!(words("Skew", 'p', true), "Skew(P)...");
        assert_eq!(words("OK", 'f', false), "OK(F)");
        assert_eq!(words("Convert to drawing color", 'h', false), "Convert to drawing color(H)");
    }
}
