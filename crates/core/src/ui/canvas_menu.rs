//! The canvas's own menu: what a press set to "Show Menu" (Modifier Key Settings) opens where it
//! was made. The lines depend on what the canvas is busy with: as a rule the edit lines, while a
//! transform is under way its modes and OK / Cancel (the modes greyed while a mesh is bent), while
//! a puppet is warped only Undo, Redo, OK and Cancel, and with the object tool the lines of what it
//! works on (a vector layer's control points, a perspective ruler's points and guides, a balloon, a
//! frame border, focus or speed lines). Each line does what the menu bar's line of the same name
//! does; the control point and ruler lines work where the menu's press was.

use super::hits::Action;
use super::menus::Item;
use crate::commands::Command;
use crate::editor::Editor;
use crate::editor::comic_edit::ComicPick;
use crate::touch::ToolMode;
use craftstudiopaint_engine::document::LayerKind;
use craftstudiopaint_engine::geom::Vec2;

/// Which of the canvas's menus a press opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasMenu {
    /// Nothing special under way (any tool's own work).
    Plain,
    /// A transform under way (Mesh Transformation too: its modes greyed).
    Transform,
    /// Puppet warp under way (no modes to change to).
    Mesh,
    /// The object tool on a vector layer: its lines' control points.
    Lines,
    /// The object tool on a balloon.
    Balloon,
    /// The object tool on a frame folder's border.
    Frame,
    /// The object tool on focus or speed lines.
    Streams,
    /// The object tool on the chosen layer's perspective ruler.
    Perspective,
}

impl CanvasMenu {
    /// The menu for the editor as it stands, with tool mode `mode` in hand and the menu's press at
    /// screen point `at` (screen pixels).
    pub fn of(e: &Editor, mode: ToolMode, at: Option<Vec2>) -> CanvasMenu {
        if e.transforming() {
            return if e.transform_puppet().is_some() { CanvasMenu::Mesh } else { CanvasMenu::Transform };
        }
        if mode != ToolMode::Operation(0) {
            return CanvasMenu::Plain;
        }
        let vector = e.document().layer(e.layer()).is_some_and(|l| l.kind == LayerKind::Vector);
        match e.comic_pick() {
            _ if at.is_some_and(|a| e.menu_on_perspective(a)) => CanvasMenu::Perspective,
            // the ruler's points or guides picked: the object tool works on the ruler
            _ if !e.perspective_picked_points().is_empty() => CanvasMenu::Perspective,
            Some(ComicPick::Balloon { .. }) => CanvasMenu::Balloon,
            Some(ComicPick::Streams { .. }) => CanvasMenu::Streams,
            Some(ComicPick::Image { .. }) => CanvasMenu::Plain,
            None if e.chosen_frame().is_some() => CanvasMenu::Frame,
            None if e.picked().is_some() || vector => CanvasMenu::Lines,
            None => CanvasMenu::Plain,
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

/// The edit lines every menu has after Undo and Redo: Cut, Copy, Paste, Paste to shown position and
/// Delete (lit as the menu bar's are).
fn edit_lines(e: &Editor) -> Vec<Item> {
    let layer = e.document().layer(e.layer());
    let paintable = layer.is_some_and(|l| l.paintable());
    let raster = layer.is_some_and(|l| l.kind == LayerKind::Raster);
    vec![
        line("Cut", 't', false, Action::Cut, e.selection().is_some() && paintable && raster),
        line("Copy", 'c', false, Action::Copy, e.can_copy()),
        line("Paste", 'p', false, Action::Paste, e.can_paste()),
        line("Paste to shown position", 'w', false, Action::PasteShown, e.can_paste()),
        line("Delete", 'e', false, Action::Clear, paintable),
    ]
}

/// The control point lines (Split line where `split`), each lit when it would change the line
/// under the menu's press at `at` (none: greyed).
fn point_lines(e: &Editor, at: Option<Vec2>, split: bool) -> Vec<Item> {
    let can = |k: u8| at.is_some_and(|a| e.menu_point_can(a, k));
    let mut v = vec![
        line("Add control point", 'a', false, Action::CanvasPoint(1), can(1)),
        line("Delete control point", 'v', false, Action::CanvasPoint(2), can(2)),
        line("Switch corner", 'o', false, Action::CanvasPoint(3), can(3)),
    ];
    if split {
        v.push(line("Split line", 'd', false, Action::CanvasPoint(6), can(6)));
    }
    v
}

/// The lines of the canvas's menu for the editor as it stands, with tool mode `mode` in hand and
/// the menu's press at screen point `at` (lit as the menu bar's are).
pub fn items(e: &Editor, mode: ToolMode, at: Option<Vec2>) -> Vec<Item> {
    let layer = e.document().layer(e.layer());
    let paintable = layer.is_some_and(|l| l.paintable());
    let adjustable = e.can_adjust() && !e.transforming();
    let undo = line("Undo", 'u', false, Action::Cmd(Command::Undo), e.can_undo());
    let redo = line("Redo", 'r', false, Action::Cmd(Command::Redo), e.can_redo());
    let ok = line("OK", 'f', false, Action::TransformOk, e.transforming());
    let cancel = line("Cancel", 'c', false, Action::TransformCancel, e.transforming());
    // the object tool's lines, then Undo, Redo and the edit lines
    let head = |mut v: Vec<Item>, undo: Item, redo: Item| -> Vec<Item> {
        v.extend([sep(), undo, redo, sep()]);
        v.extend(edit_lines(e));
        v
    };
    match CanvasMenu::of(e, mode, at) {
        CanvasMenu::Plain => {
            let mut v = vec![undo, redo, sep()];
            v.extend(edit_lines(e));
            v.extend([
                line("Fill", 'f', false, Action::Fill, paintable),
                sep(),
                line("Scale/Rotate", 's', true, Action::Transform(0), adjustable),
                line("Free Transform", 'd', true, Action::Transform(3), adjustable),
                sep(),
                line("Select All", 'a', false, Action::SelectAll, true),
            ]);
            v
        }
        // the transform's modes (Action::Transform's numbers: while one is under way they change
        // its mode) and its flips; greyed while a mesh is bent (leaving the mesh not built)
        CanvasMenu::Transform => {
            let m = e.transform_mesh().is_none();
            vec![
                undo,
                redo,
                sep(),
                line("Scale/Rotate", 's', true, Action::Transform(0), m),
                line("Scale", 'e', true, Action::Transform(8), m),
                line("Rotate", 'o', true, Action::Transform(9), m),
                sep(),
                line("Free Transform", 'd', true, Action::Transform(3), m),
                line("Distort", 'i', true, Action::Transform(4), m),
                line("Skew", 'p', true, Action::Transform(5), m),
                line("Perspective", 't', true, Action::Transform(6), m),
                sep(),
                line("Flip Horizontal", 'h', true, Action::TransformFlip(false), m),
                line("Flip Vertical", 'v', true, Action::TransformFlip(true), m),
                sep(),
                ok,
                cancel,
            ]
        }
        CanvasMenu::Mesh => vec![undo, redo, sep(), ok, cancel],
        CanvasMenu::Lines => head(point_lines(e, at, true), undo, redo),
        // a balloon's and a frame border's points: not editable this way here (greyed)
        CanvasMenu::Balloon | CanvasMenu::Frame => head(point_lines(e, None, false), undo, redo),
        CanvasMenu::Streams => {
            let mut v = head(point_lines(e, None, false), undo, redo);
            v.extend([sep(), line("Selection from Ruler", 's', false, Action::Nothing, false)]);
            v
        }
        // Add vanishing point (an extra point at the press, not built) greyed; Enable snapping and
        // Fix eye level ticked as they stand
        CanvasMenu::Perspective => {
            let can = |k: u8| at.is_some_and(|a| e.menu_perspective_can(a, k));
            let tick = |mut i: Item, on: bool| {
                i.checked = on;
                i
            };
            head(
                vec![
                    line("Add vanishing point", 'a', false, Action::Nothing, false),
                    line("Delete vanishing point", 'v', false, Action::CanvasPerspective(1), can(1)),
                    line("Add guide", 'g', false, Action::CanvasPerspective(2), can(2)),
                    line("Delete guide", 'm', false, Action::CanvasPerspective(3), can(3)),
                    line("Fix vanishing point", 'k', false, Action::CanvasPerspective(4), can(4)),
                    line("Infinitize", 'l', false, Action::CanvasPerspective(5), can(5)),
                    tick(
                        line("Enable snapping to vanishing point", 's', false, Action::CanvasPerspective(6), can(6)),
                        e.perspective_snap_state() == Some(true),
                    ),
                    sep(),
                    tick(
                        line("Fix eye level", 'f', false, Action::CanvasPerspective(7), can(7)),
                        e.perspective_level_fixed() == Some(true),
                    ),
                    line("Horizontalize eye level", 'h', false, Action::CanvasPerspective(8), can(8)),
                ],
                undo,
                redo,
            )
        }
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
