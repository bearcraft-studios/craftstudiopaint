//! The menu bar's menus: what each holds (only what the app can do), its keys and its state.

use super::FileKind;
use super::adjust::AdjustKind;
use super::hits::Action;
use super::layout::LayoutKind;
use crate::commands::Command;
use crate::editor::Editor;
use crate::layers::LayerAction;

/// The menu bar's titles, left to right.
pub const TITLES: [&str; 10] =
    ["File", "Edit", "Story(P)", "Animation", "Layer", "Select", "View", "Filter", "Window", "Help"];

/// One line of a menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub label: String,
    pub keys: &'static str,
    pub action: Option<Action>,
    pub enabled: bool,
    /// Shows a tick.
    pub checked: bool,
    /// A submenu's lines.
    pub sub: Vec<Item>,
    /// A separator line (nothing else of it shows).
    pub separator: bool,
}

fn item(label: &str, keys: &'static str, action: Action, enabled: bool) -> Item {
    Item {
        label: label.to_owned(),
        keys,
        action: Some(action),
        enabled,
        checked: false,
        sub: Vec::new(),
        separator: false,
    }
}

fn checked(label: &str, keys: &'static str, action: Action, enabled: bool, on: bool) -> Item {
    Item { checked: on, ..item(label, keys, action, enabled) }
}

fn sub(label: &str, items: Vec<Item>) -> Item {
    let enabled = items.iter().any(|i| i.enabled);
    Item { label: label.to_owned(), keys: "", action: None, enabled, checked: false, sub: items, separator: false }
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

/// A menu with nothing the app can do yet.
fn nothing_yet() -> Vec<Item> {
    vec![item("(Nothing here yet)", "", Action::Nothing, false)]
}

/// What the File menu shows of the open documents and the files used lately.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileInfo {
    /// How many documents are open (Close needs another one).
    pub docs: usize,
    /// Files opened or saved lately, newest first: name and location.
    pub recent: Vec<(String, String)>,
}

/// File › Recent's lines (measured: numbered, the name, then the file's place in brackets;
/// "None" greyed when there are none).
fn recent_items(recent: &[(String, String)]) -> Vec<Item> {
    if recent.is_empty() {
        return vec![item("None", "", Action::Nothing, false)];
    }
    recent
        .iter()
        .enumerate()
        .map(|(i, (name, location))| {
            item(&format!("{} {name}  [{location}]", i + 1), "", Action::OpenRecent(i as u8), true)
        })
        .collect()
}

/// The lines of menu `index` for the editor as it stands; `desktop` adds Quit.
pub fn items(index: usize, e: &Editor, kind: LayoutKind, desktop: bool, files: &FileInfo) -> Vec<Item> {
    let doc = e.document();
    let layer = doc.layer(e.layer());
    let raster = layer.is_some_and(|l| !l.is_folder());
    let folder = layer.is_some_and(|l| l.is_folder());
    let paintable = layer.is_some_and(|l| l.paintable());
    let has_mask = layer.is_some_and(|l| l.mask.is_some());
    let adjustable = e.can_adjust();
    let flag = |f: fn(&craftstudiopaint_engine::document::Layer) -> bool| layer.is_some_and(f);
    let selected = e.selection().is_some();
    let editable = layer.is_some_and(|l| !l.locked);
    let raster_kind = layer.is_some_and(|l| l.kind == craftstudiopaint_engine::document::LayerKind::Raster);
    match index {
        0 => {
            let mut v = vec![
                item("New...", "Ctrl+N", Action::New, true),
                item("Create New from Clipboard", "", Action::NewFromClipboard, true),
                item("Open...", "Ctrl+O", Action::Open, true),
                sub("Recent", recent_items(&files.recent)),
                sep(),
                item("Close", "Ctrl+W", Action::Close, files.docs > 1),
                item("Save", "Ctrl+S", Action::Save, true),
                item("Save as...", "Shift+Alt+S", Action::SaveAs, true),
                sub(
                    "Save Duplicate",
                    vec![
                        item(".craft...", "", Action::Export(FileKind::Project), true),
                        item(".clip...", "", Action::Export(FileKind::Clip), true),
                    ],
                ),
                sep(),
                sub(
                    "Export (Single Layer)",
                    vec![
                        item(".bmp (BMP)...", "", Action::Export(FileKind::Bmp), true),
                        item(".jpg (JPEG)...", "", Action::Export(FileKind::Jpeg), true),
                        item(".png (PNG)...", "", Action::ExportPng, true),
                        item(".tif (TIFF)...", "", Action::Export(FileKind::Tiff), true),
                        item(".tga (Targa)...", "", Action::Export(FileKind::Tga), true),
                        item(".webp (WebP)...", "", Action::Export(FileKind::Webp), true),
                        item(".psb(Photoshop Big Document)...", "", Action::Export(FileKind::Psb), true),
                        item(".psd (Photoshop Document)...", "", Action::ExportPsd, true),
                    ],
                ),
                sub(
                    "Export multiple pages",
                    vec![
                        item(".pdf(PDF format)...", "", Action::ExportPdf, true),
                        item("Batch export...", "", Action::BatchExport, true),
                    ],
                ),
                sep(),
                item("Preferences...", "Ctrl+K", Action::Preferences, true),
            ];
            if desktop {
                v.push(sep());
                v.push(item("Quit", "Ctrl+Q", Action::Quit, true));
            }
            v
        }
        1 => vec![
            item("Undo", "Ctrl+Z", Action::Cmd(Command::Undo), e.can_undo()),
            item("Redo", "Ctrl+Y", Action::Cmd(Command::Redo), e.can_redo()),
            sep(),
            item("Cut", "Ctrl+X", Action::Cut, e.selection().is_some() && paintable && raster_kind),
            item("Copy", "Ctrl+C", Action::Copy, e.can_copy()),
            item("Paste", "Ctrl+V", Action::Paste, e.can_paste()),
            item("Paste to shown position", "Ctrl+Shift+V", Action::PasteShown, e.can_paste()),
            sep(),
            item("Delete", "Del", Action::Clear, paintable),
            item("Delete Outside Selection", "Shift+Del", Action::ClearOutside, selected && paintable && raster_kind),
            item("Fill", "Alt+Del", Action::Fill, paintable),
            sep(),
            sub(
                "Tonal Correction",
                vec![
                    item("Brightness/Contrast...", "", Action::Adjust(AdjustKind::BrightnessContrast), adjustable),
                    item(
                        "Hue/Saturation/Luminosity...",
                        "Ctrl+U",
                        Action::Adjust(AdjustKind::HueSaturation),
                        adjustable,
                    ),
                    item("Posterization...", "", Action::Adjust(AdjustKind::Posterize), adjustable),
                    item("Reverse Gradient", "Ctrl+I", Action::Adjust(AdjustKind::Reverse), adjustable),
                    item("Level Correction...", "", Action::Adjust(AdjustKind::Levels), adjustable),
                    item("Tone Curve...", "", Action::Adjust(AdjustKind::ToneCurve), adjustable),
                    item("Color balance...", "", Action::Adjust(AdjustKind::ColourBalance), adjustable),
                    item("Binarization...", "", Action::Adjust(AdjustKind::Binarize), adjustable),
                    item("Gradient map...", "", Action::Adjust(AdjustKind::GradientMap), adjustable),
                    sep(),
                    item("Color Match...", "", Action::Adjust(AdjustKind::ColorMatch), adjustable),
                ],
            ),
            sub(
                "Transform",
                vec![
                    item("Scale/Rotate...", "Ctrl+T", Action::Transform(0), adjustable && !e.transforming()),
                    sep(),
                    item("Free Transform...", "Ctrl+Shift+T", Action::Transform(3), adjustable && !e.transforming()),
                    item("Distort...", "", Action::Transform(4), adjustable && !e.transforming()),
                    item("Skew...", "", Action::Transform(5), adjustable && !e.transforming()),
                    item("Perspective...", "", Action::Transform(6), adjustable && !e.transforming()),
                    sep(),
                    item("Flip Horizontal...", "", Action::Transform(1), adjustable && !e.transforming()),
                    item("Flip Vertical...", "", Action::Transform(2), adjustable && !e.transforming()),
                    sep(),
                    item("Mesh Transformation...", "", Action::Transform(7), adjustable && !e.transforming()),
                    sep(),
                    item("OK", "", Action::TransformOk, e.transforming()),
                    item("Cancel", "", Action::TransformCancel, e.transforming()),
                ],
            ),
            sep(),
            item("Change Image Resolution...", "", Action::ImageResolution, !e.transforming()),
            item("Change Canvas Size...", "", Action::CanvasSize, !e.transforming()),
            item("Crop", "", Action::CropToSelection, selected && !e.transforming()),
            sub(
                "Rotate/Flip canvas",
                craftstudiopaint_engine::canvas::Turn::ALL
                    .iter()
                    .enumerate()
                    .map(|(i, t)| item(t.label(), "", Action::TurnCanvas(i as u8), !e.transforming()))
                    .collect(),
            ),
        ],
        4 => vec![
            item("New Raster Layer", "Shift+Ctrl+N", Action::Layer(LayerAction::NewLayer), true),
            sub(
                "New Layer",
                vec![
                    item("Raster Layer", "", Action::Layer(LayerAction::NewLayer), true),
                    item("Vector Layer", "", Action::Layer(LayerAction::NewVector), true),
                    item("Gradient", "", Action::Layer(LayerAction::NewGradient), true),
                    item("Fill", "", Action::Layer(LayerAction::NewFill), true),
                    item("Tone", "", Action::Layer(LayerAction::NewTone), true),
                    item("Text", "", Action::Layer(LayerAction::NewText), true),
                    item("Frame Border folder...", "", Action::NewFrameFolder, true),
                ],
            ),
            sub(
                "New Correction Layer",
                vec![
                    item("Brightness/Contrast...", "", Action::NewCorrection(AdjustKind::BrightnessContrast), true),
                    item("Hue/Saturation/Luminosity...", "", Action::NewCorrection(AdjustKind::HueSaturation), true),
                    item("Posterization...", "", Action::NewCorrection(AdjustKind::Posterize), true),
                    item("Reverse Gradient", "", Action::NewCorrection(AdjustKind::Reverse), true),
                    item("Level Correction...", "", Action::NewCorrection(AdjustKind::Levels), true),
                    item("Tone Curve...", "", Action::NewCorrection(AdjustKind::ToneCurve), true),
                    item("Color balance...", "", Action::NewCorrection(AdjustKind::ColourBalance), true),
                    item("Binarization...", "", Action::NewCorrection(AdjustKind::Binarize), true),
                    item("Gradient map...", "", Action::NewCorrection(AdjustKind::GradientMap), true),
                ],
            ),
            item("New Layer Folder", "", Action::Layer(LayerAction::NewFolder), true),
            item("Create folder and insert layer", "Ctrl+G", Action::Layer(LayerAction::Group), true),
            item("Ungroup Layer Folder", "Ctrl+Shift+G", Action::Layer(LayerAction::Ungroup), e.can_ungroup()),
            item("Duplicate Layer", "", Action::Layer(LayerAction::Duplicate), layer.is_some()),
            item("Delete Layer", "", Action::Layer(LayerAction::Delete), doc.raster_count() > 1 || !raster),
            sub(
                "Delete layers",
                vec![
                    item("Empty layers", "", Action::Layer(LayerAction::DeleteEmpty), true),
                    item("Hidden layers", "", Action::Layer(LayerAction::DeleteHidden), true),
                ],
            ),
            sep(),
            sub(
                "Layer Mask",
                vec![
                    item("Mask Outside Selection", "", Action::Layer(LayerAction::MaskOutside), selected && editable),
                    item("Mask Selection", "", Action::Layer(LayerAction::MaskSelection), selected && editable),
                    sep(),
                    item("Create Layer Mask", "", Action::Layer(LayerAction::Mask), !has_mask && editable),
                    item("Delete Mask", "", Action::Layer(LayerAction::Mask), has_mask),
                    item("Apply Mask to Layer", "", Action::Layer(LayerAction::ApplyMask), has_mask && editable),
                    sep(),
                    checked(
                        "Enable Mask",
                        "",
                        Action::Layer(LayerAction::MaskOnOff),
                        has_mask,
                        flag(|l| l.mask.as_ref().is_some_and(|m| m.enabled)),
                    ),
                    checked(
                        "Show Mask Area",
                        "",
                        Action::Layer(LayerAction::ShowMaskArea),
                        has_mask,
                        e.show_mask_area(),
                    ),
                    checked(
                        "Link Mask to Layer",
                        "",
                        Action::Layer(LayerAction::MaskLink),
                        has_mask,
                        flag(|l| l.mask.as_ref().is_some_and(|m| m.linked)),
                    ),
                    checked("Edit Mask", "", Action::Layer(LayerAction::EditMask), has_mask && paintable, e.on_mask()),
                ],
            ),
            sub(
                "Ruler/Frame",
                vec![
                    item("Create Perspective Ruler...", "", Action::NewPerspectiveRuler, true),
                    sep(),
                    item(
                        "Divide frame border equally...",
                        "",
                        Action::DivideEqually,
                        doc.frame_folder_of(e.layer()).is_some(),
                    ),
                ],
            ),
            sub(
                "Layer Settings",
                vec![
                    checked(
                        "Set as Reference Layer",
                        "",
                        Action::Layer(LayerAction::Reference),
                        true,
                        flag(|l| l.reference),
                    ),
                    checked("Set as Draft Layer", "", Action::Layer(LayerAction::Draft), raster, flag(|l| l.draft)),
                    checked(
                        "Clip to Layer Below",
                        "Ctrl+Alt+G",
                        Action::Layer(LayerAction::Clip),
                        true,
                        flag(|l| l.clip),
                    ),
                    checked("Lock Layer", "", Action::Layer(LayerAction::Lock), true, flag(|l| l.locked)),
                    checked(
                        "Lock transparent pixels",
                        "",
                        Action::Layer(LayerAction::LockAlpha),
                        raster,
                        flag(|l| l.lock_alpha),
                    ),
                    sep(),
                    checked(
                        "Show Layer",
                        "",
                        Action::Layer(LayerAction::ShowLayer),
                        layer.is_some(),
                        flag(|l| l.visible),
                    ),
                ],
            ),
            sub(
                "Selection from Layer",
                vec![
                    item("Create Selection", "", Action::Layer(LayerAction::SelectionNew), !folder),
                    item("Add Selection", "", Action::Layer(LayerAction::SelectionAdd), selected && !folder),
                    item("Delete Selection", "", Action::Layer(LayerAction::SelectionRemove), selected && !folder),
                    item(
                        "Select Overlapping Area",
                        "",
                        Action::Layer(LayerAction::SelectionIntersect),
                        selected && !folder,
                    ),
                ],
            ),
            item("Rasterize", "", Action::Layer(LayerAction::Rasterize), e.can_rasterize()),
            item("Convert Layer...", "", Action::ConvertLayer, layer.is_some() && !folder),
            sep(),
            item("Transfer To Lower Layer", "", Action::Layer(LayerAction::TransferDown), e.can_transfer_down()),
            item("Merge with layer below", "Ctrl+E", Action::Layer(LayerAction::MergeDown), e.can_merge_down()),
            item(
                "Merge selected layers",
                "Shift+Alt+E",
                Action::Layer(LayerAction::MergeSelected),
                e.can_merge_selected(),
            ),
            item("Merge visible layers", "Ctrl+Shift+E", Action::Layer(LayerAction::MergeVisible), true),
            item("Merge visible to new layer", "", Action::Layer(LayerAction::MergeVisibleNew), true),
            item("Flatten image", "", Action::Layer(LayerAction::Flatten), true),
            sep(),
            sub(
                "Layer Order",
                vec![
                    item("Top", "", Action::Layer(LayerAction::OrderTop), e.can_order(true)),
                    item("Up", "", Action::Layer(LayerAction::MoveUp), e.can_order(true)),
                    item("Down", "", Action::Layer(LayerAction::MoveDown), e.can_order(false)),
                    item("Bottom", "", Action::Layer(LayerAction::OrderBottom), e.can_order(false)),
                ],
            ),
            sub(
                "Change Selected Layer",
                vec![
                    item("Layer Above", "Alt+]", Action::Layer(LayerAction::ChooseAbove), true),
                    item("Layer Below", "Alt+[", Action::Layer(LayerAction::ChooseBelow), true),
                ],
            ),
        ],
        5 => {
            let selected = e.selection().is_some();
            vec![
                item("Select All", "Ctrl+A", Action::SelectAll, true),
                item("Deselect", "Ctrl+D", Action::Deselect, selected),
                item("Reselect", "Ctrl+Shift+D", Action::Reselect, e.can_reselect()),
                item("Invert selected area", "Ctrl+Shift+I", Action::InvertSelection, true),
                sep(),
                item("Expand selected area...", "", Action::ExpandSelection, selected),
                item("Shrink selected area...", "", Action::ShrinkSelection, selected),
                sep(),
                checked("Quick Mask", "", Action::QuickMask, true, e.quick_mask_on()),
            ]
        }
        6 => vec![
            item("Zoom In", "Ctrl+;", Action::Cmd(Command::ZoomIn), true),
            item("Zoom Out", "Ctrl+-", Action::Cmd(Command::ZoomOut), true),
            item("100%", "Ctrl+Alt+0", Action::Cmd(Command::ActualSize), true),
            item("200%", "", Action::Zoom200, true),
            item("Fit To Screen", "Ctrl+0", Action::Cmd(Command::Fit), true),
            item("Reset Display", "Ctrl+@", Action::Cmd(Command::ResetDisplay), true),
            sep(),
            sub("Snap", vec![checked("Snap to rulers", "Ctrl+1", Action::SnapRulers, true, e.snap_rulers())]),
            sep(),
            sub(
                "Rotate/Flip",
                vec![
                    item("Rotate Left", "-", Action::Cmd(Command::RotateLeft), true),
                    item("Rotate Right", "^", Action::Cmd(Command::RotateRight), true),
                    item("Reset rotation", "", Action::Cmd(Command::ResetRotation), true),
                    item("Rotate 90", "", Action::RotateTo(90), true),
                    item("Rotate 180", "", Action::RotateTo(180), true),
                    item("Rotate 270", "", Action::RotateTo(270), true),
                    sep(),
                    checked("Flip Horizontal", "", Action::Cmd(Command::FlipHorizontal), true, e.flipped()),
                    item("Flip Vertical", "", Action::FlipVertical, true),
                ],
            ),
        ],
        7 => vec![
            sub(
                "Blur",
                vec![
                    item("Blur", "", Action::Adjust(AdjustKind::Blur), adjustable),
                    item("Blur (strong)", "", Action::Adjust(AdjustKind::BlurStrong), adjustable),
                    item("Gaussian blur...", "", Action::Adjust(AdjustKind::Gaussian), adjustable),
                    item("Motion blur...", "", Action::Adjust(AdjustKind::Motion), adjustable),
                    item("Radial blur...", "", Action::Adjust(AdjustKind::Radial), adjustable),
                ],
            ),
            sub(
                "Correction",
                vec![item("Adjust line width...", "", Action::Adjust(AdjustKind::LineWidth), adjustable)],
            ),
            sub(
                "Sharpen",
                vec![
                    item("Sharpen", "", Action::Adjust(AdjustKind::Sharpen), adjustable),
                    item("Sharpen more", "", Action::Adjust(AdjustKind::SharpenMore), adjustable),
                    item("Unsharp mask...", "", Action::Adjust(AdjustKind::UnsharpMask), adjustable),
                ],
            ),
        ],
        8 => vec![sub(
            "Workspace",
            vec![
                item("Reset to Default", "", Action::ResetLayout, true),
                sep(),
                checked("Desktop layout", "", Action::Layout(LayoutKind::Desktop), true, kind == LayoutKind::Desktop),
                checked("Tablet layout", "", Action::Layout(LayoutKind::Tablet), true, kind == LayoutKind::Tablet),
            ],
        )],
        9 => vec![item("About...", "", Action::About, true)],
        _ => nothing_yet(),
    }
}

/// The menu action a key gives (Ctrl stands for Command on a Mac), checked before the tools'
/// keys and the view's.
pub fn shortcut(key: &str, ctrl: bool, shift: bool, alt: bool) -> Option<Action> {
    let k = key.to_ascii_uppercase();
    Some(match (ctrl, shift, alt, k.as_str()) {
        (true, false, false, "N") => Action::New,
        (true, false, false, "O") => Action::Open,
        (true, false, false, "W") => Action::Close,
        (true, false, false, "S") => Action::Save,
        (false, true, true, "S") | (true, true, false, "S") | (true, false, true, "S") => Action::SaveAs,
        (true, false, false, "K") => Action::Preferences,
        (true, false, false, "Q") => Action::Quit,
        (true, true, false, "N") => Action::Layer(LayerAction::NewLayer),
        (true, false, true, "G") => Action::Layer(LayerAction::Clip),
        (true, false, false, "G") => Action::Layer(LayerAction::Group),
        (true, true, false, "G") => Action::Layer(LayerAction::Ungroup),
        (false, false, true, "BRACKETRIGHT") => Action::Layer(LayerAction::ChooseAbove),
        (false, false, true, "BRACKETLEFT") => Action::Layer(LayerAction::ChooseBelow),
        (true, false, false, "B") => Action::Layer(LayerAction::LayerColour),
        (true, false, false, "E") => Action::Layer(LayerAction::MergeDown),
        (false, true, true, "E") => Action::Layer(LayerAction::MergeSelected),
        (true, true, false, "E") => Action::Layer(LayerAction::MergeVisible),
        (false, false, false, "DELETE" | "BACKSPACE") | (true, false, false, "DELETE" | "BACKSPACE") => Action::Clear,
        (false, false, true, "DELETE" | "BACKSPACE") => Action::Fill,
        (false, true, false, "DELETE" | "BACKSPACE") => Action::ClearOutside,
        (true, false, false, "X") => Action::Cut,
        (true, false, false, "C") => Action::Copy,
        (true, false, false, "V") => Action::Paste,
        (true, true, false, "V") => Action::PasteShown,
        (false, false, false, "X") => Action::SwapColours,
        (true, false, false, "A") => Action::SelectAll,
        (true, false, false, "D") => Action::Deselect,
        (true, true, false, "D") => Action::Reselect,
        (true, true, false, "I") => Action::InvertSelection,
        (true, false, false, "U") => Action::Adjust(AdjustKind::HueSaturation),
        (true, false, false, "T") => Action::Transform(0),
        (true, false, false, "1") => Action::SnapRulers,
        (true, true, false, "T") => Action::Transform(3),
        (true, false, false, "I") => Action::Adjust(AdjustKind::Reverse),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    #[test]
    fn menus_hold_what_can_be_done_with_its_state() {
        let e = Editor::new(Document::new(100, 100, 72));
        let file = items(0, &e, LayoutKind::Desktop, true, &FileInfo::default());
        assert_eq!(file.first().map(|i| i.label.as_str()), Some("New..."));
        assert!(file.iter().any(|i| i.action == Some(Action::Quit)));
        assert!(
            !items(0, &e, LayoutKind::Tablet, false, &FileInfo::default())
                .iter()
                .any(|i| i.action == Some(Action::Quit))
        );
        // nothing to undo yet
        let edit = items(1, &e, LayoutKind::Desktop, true, &FileInfo::default());
        assert!(!edit[0].enabled && !edit[1].enabled);
        // the one layer can't be deleted
        let layer = items(4, &e, LayoutKind::Desktop, true, &FileInfo::default());
        assert!(layer.iter().any(|i| i.label == "Delete Layer" && !i.enabled));
        // a menu the app has nothing for yet says so, greyed
        assert!(items(2, &e, LayoutKind::Desktop, true, &FileInfo::default()).iter().all(|i| !i.enabled));
        // the corrections and filters as measured, usable on the raster layer
        let tonal = edit.iter().find(|i| i.label == "Tonal Correction").expect("tonal");
        let labels: Vec<&str> = tonal.sub.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(
            labels[..4],
            ["Brightness/Contrast...", "Hue/Saturation/Luminosity...", "Posterization...", "Reverse Gradient"]
        );
        assert!(tonal.enabled);
        let filter = items(7, &e, LayoutKind::Desktop, true, &FileInfo::default());
        assert_eq!(filter.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), ["Blur", "Correction", "Sharpen"]);
        // the Select menu: nothing selected yet, so nothing to let go or grow
        let select = items(5, &e, LayoutKind::Desktop, true, &FileInfo::default());
        let labels: Vec<&str> = select.iter().filter(|i| !i.separator).map(|i| i.label.as_str()).collect();
        assert_eq!(labels[..4], ["Select All", "Deselect", "Reselect", "Invert selected area"]);
        assert!(select[0].enabled && !select[1].enabled && !select[2].enabled);
        assert_eq!(TITLES.len(), 10);
    }

    #[test]
    fn menu_keys_give_their_actions() {
        assert_eq!(shortcut("n", true, false, false), Some(Action::New));
        assert_eq!(shortcut("S", false, true, true), Some(Action::SaveAs));
        assert_eq!(shortcut("Delete", false, false, false), Some(Action::Clear));
        assert_eq!(shortcut("Delete", false, false, true), Some(Action::Fill));
        assert_eq!(shortcut("N", true, true, false), Some(Action::Layer(LayerAction::NewLayer)));
        assert_eq!(shortcut("Z", true, false, false), None);
        assert_eq!(shortcut("a", true, false, false), Some(Action::SelectAll));
        assert_eq!(shortcut("D", true, false, false), Some(Action::Deselect));
        assert_eq!(shortcut("D", true, true, false), Some(Action::Reselect));
        assert_eq!(shortcut("I", true, true, false), Some(Action::InvertSelection));
        assert_eq!(shortcut("U", true, false, false), Some(Action::Adjust(AdjustKind::HueSaturation)));
        assert_eq!(shortcut("I", true, false, false), Some(Action::Adjust(AdjustKind::Reverse)));
    }
}
