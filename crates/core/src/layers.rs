//! The stand-in layer panel both interfaces draw (until the real layer palette is laid out from
//! its measurements): the layers top first with their folders, each one's opacity and blending
//! mode, its flags, and the buttons that change the chosen layer.
//!
//! The core decides every row and button; the interfaces draw them and hand taps back.

use craftstudiopaint_engine::document::{LAYER_MODES, Layer, LayerBlend, LayerId, LayerKind};

use crate::editor::{Editor, LayerFlag};

/// What a layer panel button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum LayerAction {
    NewLayer,
    NewFolder,
    NewVector,
    /// A fill layer of the main colour.
    NewFill,
    /// A gradient layer from the main colour to the sub colour.
    NewGradient,
    /// A tone (screentone) layer.
    NewTone,
    /// A text layer ("Text" until its text is typed in the panel's field).
    NewText,
    /// Turns the chosen layer's layer colour on or off.
    LayerColour,
    /// Turns the chosen layer's border effect on or off.
    Border,
    Delete,
    MoveUp,
    MoveDown,
    /// Clips the chosen layer to the one under it (or stops).
    Clip,
    Reference,
    Draft,
    Lock,
    LockAlpha,
    /// Adds a mask to the chosen layer, or takes it away.
    Mask,
    /// Turns the mask on or off.
    MaskOnOff,
    /// Paints on the mask or on the layer.
    EditMask,
    /// Shows or hides the paper.
    Paper,
    /// Merges the chosen layer into the one under it.
    MergeDown,
    /// Merges the layers selected.
    MergeSelected,
    /// Merges every shown layer and the paper.
    MergeVisible,
    /// Makes the chosen layer a raster layer.
    Rasterize,
    /// Works the mask into the layer.
    ApplyMask,
    /// Stores the layer's expression colour for good.
    KeepExpression,
    /// A mask hiding what is outside the selection.
    MaskOutside,
    /// A mask hiding what is selected.
    MaskSelection,
    /// Shows the masked area tinted.
    ShowMaskArea,
    /// Moves the chosen layer's picture into the layer under it.
    TransferDown,
    /// Puts the layers selected into a new folder.
    Group,
    /// A new layer of what every shown layer and the paper show.
    MergeVisibleNew,
    /// Every shown layer and the paper made one layer.
    Flatten,
    /// Links the chosen layer's mask to it, or unlinks it.
    MaskLink,
    /// A copy of the chosen layer right above it.
    Duplicate,
    /// The chosen folder's layers take its place.
    Ungroup,
    /// Deletes the layers with nothing on them, or those hidden.
    DeleteEmpty,
    DeleteHidden,
    /// The chosen layer to the top or the bottom of its list.
    OrderTop,
    OrderBottom,
    /// A selection from the chosen layer's opaque parts: anew, added, taken away, overlapping.
    SelectionNew,
    SelectionAdd,
    SelectionRemove,
    SelectionIntersect,
    /// The layer above or below in the list chosen.
    ChooseAbove,
    ChooseBelow,
    /// Shows or hides the chosen layer.
    ShowLayer,
    /// Hides every draft layer shown, or shows again those it hid.
    HideDrafts,
    /// The chosen layer's palette colour shown on its folder, or over the canvas.
    PaletteInFolder,
    PaletteOnCanvas,
}

/// A button of the panel: its action, label, whether it is on and whether it can be used.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct LayerButton {
    pub action: LayerAction,
    pub label: String,
    pub on: bool,
    pub enabled: bool,
}

/// One layer in the list.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct LayerRow {
    pub id: u64,
    pub name: String,
    /// How deep in folders, 0 at the top level.
    pub depth: u32,
    pub folder: bool,
    /// A folder showing its layers.
    pub open: bool,
    pub visible: bool,
    pub selected: bool,
    /// "100 % Normal": its opacity and blending mode, as the list shows them above the name.
    pub summary: String,
    /// Its flags, shortly: clipped, reference, draft, locked, transparency locked, mask.
    pub flags: String,
    /// The palette colour its row shows (`0xRRGGBB`; none: no colour).
    pub palette: Option<u32>,
}

/// The panel as it stands.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct LayerPanel {
    pub rows: Vec<LayerRow>,
    /// The blending modes the chosen layer can take (a folder's start with "Through") and which
    /// it has.
    pub modes: Vec<String>,
    pub mode: u32,
    /// The chosen layer's opacity, percent.
    pub opacity: f32,
    pub buttons: Vec<LayerButton>,
    /// The chosen text layer's text, for the panel's text field (none: not a text layer).
    pub text: Option<String>,
    /// The chosen layer's own palette colour (`0xRRGGBB`; none: no colour).
    pub palette: Option<u32>,
    /// The paper is chosen (no layer: no mode or opacity to show).
    pub paper: bool,
}

/// The modes `layer` can take, in the list's order: none for a selection layer (measured: the
/// Quick Mask's mode box empty; GUESS: every selection layer's, the same kind of layer, never
/// blended into the picture).
fn modes_for(layer: &Layer) -> Vec<LayerBlend> {
    if layer.selection {
        return Vec::new();
    }
    let through = layer.is_folder().then_some(LayerBlend::Through);
    through.into_iter().chain(LAYER_MODES.iter().map(|m| LayerBlend::Mode(*m))).collect()
}

/// A row's opacity and mode, as "100 % Normal"; a selection layer's opacity alone (measured: the
/// Quick Mask's "50 %", no mode; GUESS: every selection layer's, having no mode list).
pub fn summary(layer: &Layer) -> String {
    let opacity = (layer.opacity * 100.0).round();
    if layer.selection { format!("{opacity} %") } else { format!("{opacity} % {}", layer.blend.name()) }
}

fn flags(layer: &Layer) -> String {
    // what the layer is, unless a plain raster layer or a folder
    let mut out: Vec<&str> =
        (!matches!(layer.kind, LayerKind::Raster | LayerKind::Folder)).then(|| layer.kind.name()).into_iter().collect();
    if layer.selection {
        out.push("selection");
    }
    if layer.tone.is_some() {
        out.push("tone");
    }
    for (on, name) in [
        (layer.clip, "clip"),
        (layer.reference, "ref"),
        (layer.draft, "draft"),
        (layer.locked, "lock"),
        (layer.lock_alpha, "alpha lock"),
        (layer.mask.as_ref().is_some_and(|m| m.enabled), "mask"),
        (layer.mask.as_ref().is_some_and(|m| !m.enabled), "mask off"),
        (layer.colour.on && !layer.selection, "layer colour"),
    ] {
        if on {
            out.push(name);
        }
    }
    out.join(" · ")
}

/// Layer `l`'s row, `depth` folders in.
pub(crate) fn layer_row(e: &Editor, depth: u32, l: &Layer) -> LayerRow {
    LayerRow {
        id: l.id,
        // an animation folder's row names the cel it shows (measured: "Animation folder : 1")
        name: if l.anim_folder {
            format!("{} : {}", l.name, e.document().shown_cel(l.id).unwrap_or_default())
        } else {
            l.name.clone()
        },
        depth,
        folder: l.is_folder(),
        open: l.open,
        visible: l.visible,
        selected: l.id == e.layer(),
        summary: summary(l),
        flags: flags(l),
        palette: l.shown_palette(),
    }
}

/// The panel for the editor as it stands.
pub fn layer_panel(e: &Editor) -> LayerPanel {
    let d = e.document();
    let chosen = e.layer();
    let rows = d.listed().into_iter().map(|(depth, l)| layer_row(e, depth as u32, l)).collect();
    let layer = d.layer(chosen);
    let (modes, mode, opacity) = match layer {
        Some(l) => {
            let list = modes_for(l);
            let at = list.iter().position(|m| *m == l.blend).unwrap_or(0) as u32;
            (list.iter().map(|m| m.name().to_owned()).collect(), at, (l.opacity * 100.0).round())
        }
        None => (Vec::new(), 0, 100.0),
    };
    let raster = layer.is_some_and(|l| !l.is_folder());
    let paintable = layer.is_some_and(|l| l.paintable());
    let has_mask = layer.is_some_and(|l| l.mask.is_some());
    let flag = |f: fn(&Layer) -> bool| layer.is_some_and(f);
    // the paper chosen: only the new layers and Delete (measured)
    let any = layer.is_some();
    let b = |action, label: &str, on, enabled| LayerButton { action, label: label.to_owned(), on, enabled };
    let buttons = vec![
        b(LayerAction::NewLayer, "New layer", false, true),
        b(LayerAction::NewVector, "New vector", false, true),
        b(LayerAction::NewFill, "New fill", false, true),
        b(LayerAction::NewGradient, "New gradient", false, true),
        b(LayerAction::NewTone, "New tone", false, true),
        b(LayerAction::NewText, "New text", false, true),
        b(LayerAction::NewFolder, "New folder", false, true),
        b(LayerAction::Delete, "Delete", false, e.can_delete_layer()),
        b(LayerAction::MoveUp, "Up", false, any),
        b(LayerAction::MoveDown, "Down", false, any),
        b(LayerAction::Clip, "Clip", flag(|l| l.clip), any),
        b(LayerAction::Reference, "Reference", flag(|l| l.reference), any),
        b(LayerAction::Draft, "Draft", flag(|l| l.draft), raster),
        // the paper chosen: its own lock (measured: lit, and lit while on)
        b(
            LayerAction::Lock,
            "Lock",
            flag(|l| l.locked) || (e.paper_chosen() && d.paper.locked),
            any || e.paper_chosen(),
        ),
        b(LayerAction::LockAlpha, "Lock transparency", flag(|l| l.lock_alpha), raster),
        b(LayerAction::Mask, if has_mask { "Delete mask" } else { "Add mask" }, has_mask, any),
        b(LayerAction::MaskOnOff, "Mask on", flag(|l| l.mask.as_ref().is_some_and(|m| m.enabled)), has_mask),
        b(LayerAction::EditMask, "Edit mask", e.on_mask(), has_mask && paintable),
        b(LayerAction::LayerColour, "Layer colour", flag(|l| l.colour.on), any),
        b(LayerAction::Paper, "Paper", d.paper.visible, d.paper.present),
        b(LayerAction::MergeDown, "Merge with layer below", false, e.can_merge_down()),
        b(LayerAction::TransferDown, "Transfer To Lower Layer", false, e.can_transfer_down()),
        b(LayerAction::ApplyMask, "Apply mask to layer", false, has_mask && !layer.is_some_and(|l| l.locked)),
    ];
    let text = layer.and_then(|l| l.text.as_ref()).map(|t| t.text.clone());
    let palette = layer.and_then(|l| l.palette);
    LayerPanel { rows, modes, mode, opacity, buttons, text, palette, paper: e.paper_chosen() }
}

/// Runs a panel button on the chosen layer; false when nothing changed.
pub fn layer_action(e: &mut Editor, action: LayerAction) -> bool {
    let has_mask = e.document().layer(e.layer()).is_some_and(|l| l.mask.is_some());
    match action {
        LayerAction::NewLayer => {
            e.add_layer();
            true
        }
        LayerAction::NewFolder => {
            e.add_folder();
            true
        }
        LayerAction::NewVector => {
            e.add_vector_layer();
            true
        }
        LayerAction::NewFill => {
            e.add_fill_layer();
            true
        }
        LayerAction::NewGradient => {
            e.add_gradient_layer();
            true
        }
        LayerAction::NewTone => {
            e.add_tone_layer();
            true
        }
        LayerAction::NewText => {
            e.add_text_layer(NEW_TEXT);
            true
        }
        LayerAction::LayerColour => e.toggle_layer_colour(),
        LayerAction::Border => e.toggle_border(),
        LayerAction::Delete => e.delete_layer(),
        LayerAction::MoveUp => e.move_layer(true),
        LayerAction::MoveDown => e.move_layer(false),
        LayerAction::Clip => e.toggle_layer_flag(LayerFlag::Clip),
        LayerAction::Reference => e.toggle_layer_flag(LayerFlag::Reference),
        LayerAction::Draft => e.toggle_layer_flag(LayerFlag::Draft),
        LayerAction::Lock if e.paper_chosen() => e.toggle_paper_lock(),
        LayerAction::Lock => e.toggle_layer_flag(LayerFlag::Lock),
        LayerAction::LockAlpha => e.toggle_layer_flag(LayerFlag::LockAlpha),
        LayerAction::Mask if has_mask => e.delete_mask(),
        LayerAction::Mask => e.add_mask(),
        LayerAction::MaskOnOff => e.toggle_mask(),
        LayerAction::EditMask => {
            let on = !e.on_mask();
            e.edit_mask(on)
        }
        LayerAction::Paper => {
            let shown = e.document().paper.visible;
            e.set_paper_visible(!shown)
        }
        LayerAction::MergeDown => e.merge_down(),
        LayerAction::MergeSelected => e.merge_selected(),
        LayerAction::MergeVisible => e.merge_visible(),
        LayerAction::Rasterize => e.rasterize_layer(),
        LayerAction::ApplyMask => e.apply_mask(),
        LayerAction::KeepExpression => e.keep_expression(),
        LayerAction::MaskOutside => e.mask_selection(true),
        LayerAction::MaskSelection => e.mask_selection(false),
        LayerAction::ShowMaskArea => {
            let on = !e.show_mask_area();
            e.set_show_mask_area(on);
            true
        }
        LayerAction::TransferDown => e.transfer_down(),
        LayerAction::Group => e.group_selected(),
        LayerAction::MergeVisibleNew => e.merge_visible_to_new(),
        LayerAction::Flatten => e.flatten(),
        LayerAction::Duplicate => e.duplicate_layer(),
        LayerAction::Ungroup => e.ungroup_folder(),
        LayerAction::DeleteEmpty => e.delete_layers(true),
        LayerAction::DeleteHidden => e.delete_layers(false),
        LayerAction::OrderTop => e.layer_to_end(true),
        LayerAction::OrderBottom => e.layer_to_end(false),
        LayerAction::SelectionNew => e.selection_from_layer(craftstudiopaint_engine::selection::SelectMode::New),
        LayerAction::SelectionAdd => e.selection_from_layer(craftstudiopaint_engine::selection::SelectMode::Add),
        LayerAction::SelectionRemove => e.selection_from_layer(craftstudiopaint_engine::selection::SelectMode::Remove),
        LayerAction::SelectionIntersect => {
            e.selection_from_layer(craftstudiopaint_engine::selection::SelectMode::Intersect)
        }
        LayerAction::ChooseAbove => e.choose_next_layer(true),
        LayerAction::ChooseBelow => e.choose_next_layer(false),
        LayerAction::ShowLayer => {
            let id = e.layer();
            let shown = e.document().layer(id).is_some_and(|l| l.visible);
            e.set_layer_visible(id, !shown)
        }
        LayerAction::HideDrafts => e.hide_visible_drafts(),
        LayerAction::PaletteInFolder => e.toggle_palette_display(false),
        LayerAction::PaletteOnCanvas => e.toggle_palette_display(true),
        LayerAction::MaskLink => {
            let id = e.layer();
            e.toggle_mask_link(id)
        }
    }
}

/// What a new text layer says until its text is typed.
pub const NEW_TEXT: &str = "Text";

/// The chosen text layer's text becomes `text`.
pub fn set_text(e: &mut Editor, text: &str) -> bool {
    e.set_layer_text(text)
}

/// Gives the chosen layer the mode at `index` of its list of modes.
pub fn set_layer_mode(e: &mut Editor, index: u32) -> bool {
    let Some(mode) = e.document().layer(e.layer()).and_then(|l| modes_for(l).get(index as usize).copied()) else {
        return false;
    };
    e.set_layer_blend(mode)
}

/// Chooses layer `id` from the list.
pub fn select(e: &mut Editor, id: LayerId) -> bool {
    e.select_layer(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    #[test]
    fn the_panel_lists_layers_top_first_with_their_summaries() {
        let mut e = Editor::new(Document::new(100, 100, 72));
        let p = layer_panel(&e);
        assert_eq!(p.rows.len(), 1);
        assert_eq!(
            (p.rows[0].name.as_str(), p.rows[0].summary.as_str(), p.rows[0].selected),
            ("Layer 1", "100 % Normal", true)
        );
        assert_eq!((p.modes.len(), p.modes[0].as_str(), p.mode, p.opacity), (28, "Normal", 0, 100.0));
        // the one layer over the paper can be deleted (measured: Delete lit with Layer 1 and the
        // paper), and the paper isn't chosen
        let delete = p.buttons.iter().find(|b| b.action == LayerAction::Delete).unwrap();
        assert!(delete.enabled && !p.paper);
        assert!(layer_action(&mut e, LayerAction::NewFolder));
        assert!(layer_action(&mut e, LayerAction::NewLayer));
        let p = layer_panel(&e);
        let names: Vec<(&str, u32)> = p.rows.iter().map(|r| (r.name.as_str(), r.depth)).collect();
        assert_eq!(names, vec![("Layer 2", 0), ("Folder 1", 0), ("Layer 1", 0)]);
        // a folder's modes start with through; a new folder is normal (measured)
        let folder = p.rows[1].id;
        assert!(select(&mut e, folder));
        let p = layer_panel(&e);
        assert_eq!((p.modes.len(), p.modes[0].as_str(), p.mode), (29, "Through", 1));
        assert!(set_layer_mode(&mut e, 3));
        assert_eq!(layer_panel(&e).rows[1].summary, "100 % Multiply");
    }

    #[test]
    fn a_selection_layers_row_shows_its_opacity_alone_and_it_has_no_modes() {
        // measured: the Quick Mask's row "50 %" with no mode's name, its mode box empty
        let mut e = Editor::new(Document::new(100, 100, 72));
        e.select_all();
        assert!(e.toggle_quick_mask());
        let p = layer_panel(&e);
        assert_eq!((p.rows[0].name.as_str(), p.rows[0].summary.as_str()), ("Quick Mask", "50 %"));
        assert!(p.modes.is_empty() && p.rows[1].summary == "100 % Normal", "{:?}", p.modes);
        assert!(!set_layer_mode(&mut e, 3));
        // an ordinary selection layer alike (GUESS)
        assert!(e.toggle_quick_mask());
        assert!(e.to_selection_layer());
        let p = layer_panel(&e);
        let row = p.rows.iter().find(|r| r.selected).expect("the new selection layer");
        assert_eq!(row.summary, "50 %");
        assert!(p.modes.is_empty());
    }

    #[test]
    fn buttons_change_the_chosen_layer() {
        let mut e = Editor::new(Document::new(100, 100, 72));
        for a in
            [LayerAction::Clip, LayerAction::Reference, LayerAction::Draft, LayerAction::LockAlpha, LayerAction::Mask]
        {
            assert!(layer_action(&mut e, a), "{a:?}");
        }
        let p = layer_panel(&e);
        assert_eq!(p.rows[0].flags, "clip · ref · draft · alpha lock · mask");
        let on = |p: &LayerPanel, a| p.buttons.iter().find(|b| b.action == a).unwrap().on;
        assert!(on(&p, LayerAction::EditMask) && on(&p, LayerAction::MaskOnOff));
        assert!(layer_action(&mut e, LayerAction::MaskOnOff));
        assert_eq!(layer_panel(&e).rows[0].flags, "clip · ref · draft · alpha lock · mask off");
        assert!(layer_action(&mut e, LayerAction::Mask));
        assert!(!layer_panel(&e).rows[0].flags.contains("mask"));
        assert!(layer_action(&mut e, LayerAction::Paper) && !e.document().paper.visible);
    }

    #[test]
    fn the_other_layer_kinds_come_from_their_buttons() {
        let mut e = Editor::new(Document::new(100, 100, 72));
        for a in [LayerAction::NewVector, LayerAction::NewFill, LayerAction::NewGradient, LayerAction::NewTone] {
            assert!(layer_action(&mut e, a), "{a:?}");
        }
        let p = layer_panel(&e);
        let rows: Vec<(&str, &str)> = p.rows.iter().map(|r| (r.name.as_str(), r.flags.as_str())).collect();
        assert_eq!(
            rows,
            vec![
                ("Fill 2", "fill · tone · mask"),
                ("Gradient 1", "gradient · mask"),
                ("Fill 1", "fill · mask"),
                ("Layer 2", "vector"),
                ("Layer 1", ""),
            ]
        );
        // a fill's mask is painted on; the layer colour turns on and off
        assert!(e.on_mask() && p.text.is_none());
        assert!(layer_action(&mut e, LayerAction::LayerColour));
        assert!(layer_panel(&e).rows[0].flags.ends_with("layer colour"));
        // a text layer: named by its text, which the panel's field changes
        assert!(layer_action(&mut e, LayerAction::NewText));
        let p = layer_panel(&e);
        assert_eq!((p.rows[0].name.as_str(), p.text.as_deref()), ("Text", Some("Text")));
        assert!(set_text(&mut e, "Hello"));
        let p = layer_panel(&e);
        assert_eq!((p.rows[0].name.as_str(), p.text.as_deref()), ("Hello", Some("Hello")));
        assert!(!set_text(&mut e, "Hello"));
        assert!(e.undo());
        assert_eq!(layer_panel(&e).rows[0].name, "Text");
    }
}
