//! The stand-in layer panel both interfaces draw (until the real layer palette is laid out from
//! its measurements): the layers top first with their folders, each one's opacity and blending
//! mode, its flags, and the buttons that change the chosen layer.
//!
//! The core decides every row and button; the interfaces draw them and hand taps back.

use craftstudiopaint_engine::document::{LAYER_MODES, Layer, LayerBlend, LayerId};

use crate::editor::{Editor, LayerFlag};

/// What a layer panel button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum LayerAction {
    NewLayer,
    NewFolder,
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
}

/// The modes `layer` can take, in the list's order.
fn modes_for(layer: &Layer) -> Vec<LayerBlend> {
    let through = layer.is_folder().then_some(LayerBlend::Through);
    through.into_iter().chain(LAYER_MODES.iter().map(|m| LayerBlend::Mode(*m))).collect()
}

/// A row's opacity and mode, as "100 % Normal".
pub fn summary(layer: &Layer) -> String {
    format!("{} % {}", (layer.opacity * 100.0).round(), layer.blend.name())
}

fn flags(layer: &Layer) -> String {
    let mut out = Vec::new();
    for (on, name) in [
        (layer.clip, "clip"),
        (layer.reference, "ref"),
        (layer.draft, "draft"),
        (layer.locked, "lock"),
        (layer.lock_alpha, "alpha lock"),
        (layer.mask.as_ref().is_some_and(|m| m.enabled), "mask"),
        (layer.mask.as_ref().is_some_and(|m| !m.enabled), "mask off"),
    ] {
        if on {
            out.push(name);
        }
    }
    out.join(" · ")
}

/// The panel for the editor as it stands.
pub fn layer_panel(e: &Editor) -> LayerPanel {
    let d = e.document();
    let chosen = e.layer();
    let rows = d
        .listed()
        .into_iter()
        .map(|(depth, l)| LayerRow {
            id: l.id,
            name: l.name.clone(),
            depth: depth as u32,
            folder: l.is_folder(),
            open: l.open,
            visible: l.visible,
            selected: l.id == chosen,
            summary: summary(l),
            flags: flags(l),
        })
        .collect();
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
    let has_mask = layer.is_some_and(|l| l.mask.is_some());
    let flag = |f: fn(&Layer) -> bool| layer.is_some_and(f);
    let b = |action, label: &str, on, enabled| LayerButton { action, label: label.to_owned(), on, enabled };
    let buttons = vec![
        b(LayerAction::NewLayer, "New layer", false, true),
        b(LayerAction::NewFolder, "New folder", false, true),
        b(LayerAction::Delete, "Delete", false, d.raster_count() > 1 || !raster),
        b(LayerAction::MoveUp, "Up", false, true),
        b(LayerAction::MoveDown, "Down", false, true),
        b(LayerAction::Clip, "Clip", flag(|l| l.clip), true),
        b(LayerAction::Reference, "Reference", flag(|l| l.reference), true),
        b(LayerAction::Draft, "Draft", flag(|l| l.draft), raster),
        b(LayerAction::Lock, "Lock", flag(|l| l.locked), true),
        b(LayerAction::LockAlpha, "Lock transparency", flag(|l| l.lock_alpha), raster),
        b(LayerAction::Mask, if has_mask { "Delete mask" } else { "Add mask" }, has_mask, true),
        b(LayerAction::MaskOnOff, "Mask on", flag(|l| l.mask.as_ref().is_some_and(|m| m.enabled)), has_mask),
        b(LayerAction::EditMask, "Edit mask", e.on_mask(), has_mask && raster),
        b(LayerAction::Paper, "Paper", d.paper.visible, true),
    ];
    LayerPanel { rows, modes, mode, opacity, buttons }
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
        LayerAction::Delete => e.delete_layer(),
        LayerAction::MoveUp => e.move_layer(true),
        LayerAction::MoveDown => e.move_layer(false),
        LayerAction::Clip => e.toggle_layer_flag(LayerFlag::Clip),
        LayerAction::Reference => e.toggle_layer_flag(LayerFlag::Reference),
        LayerAction::Draft => e.toggle_layer_flag(LayerFlag::Draft),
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
    }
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
        // the last raster layer can't be deleted
        let delete = p.buttons.iter().find(|b| b.action == LayerAction::Delete).unwrap();
        assert!(!delete.enabled);
        assert!(layer_action(&mut e, LayerAction::NewFolder));
        assert!(layer_action(&mut e, LayerAction::NewLayer));
        let p = layer_panel(&e);
        let names: Vec<(&str, u32)> = p.rows.iter().map(|r| (r.name.as_str(), r.depth)).collect();
        assert_eq!(names, vec![("Layer 2", 0), ("Folder 1", 0), ("Layer 1", 0)]);
        // a folder's modes start with through
        let folder = p.rows[1].id;
        assert!(select(&mut e, folder));
        let p = layer_panel(&e);
        assert_eq!((p.modes.len(), p.modes[0].as_str(), p.mode), (29, "Through", 0));
        assert!(set_layer_mode(&mut e, 3));
        assert_eq!(layer_panel(&e).rows[1].summary, "100 % Multiply");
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
}
