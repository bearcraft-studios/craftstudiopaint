//! The Search Layer palette: its kinds, words and conditions, and its rows, which work as the Layer palette's.

use super::super::hits::FieldId;
use super::super::layer_search::SearchDo;
use super::super::layout::Palette as P;
use super::super::{SEARCH_EXCLUDE_MENU, SEARCH_INCLUDE_MENU, SEARCH_KIND_MENU, SEARCH_WORDS_MENU};
use super::*;
use crate::layers::LayerAction;
use craftstudiopaint_engine::document::{LayerId, LayerKind};

fn act(r: &mut Rig, a: Action) {
    r.ui.act(&mut r.e, &mut r.t, a);
}

/// Presses the open list's line `label`.
fn line(r: &mut Rig, label: &str) {
    let menu = r.ui.menu.expect("a list").menu;
    let i = build::menu_items(&r.ui, &r.e, menu).iter().position(|i| i.label == label);
    r.click(Hit::MenuItem(i.unwrap_or_else(|| panic!("{label}")) as u8, None));
}

/// The layers found, by name, from the top.
fn found(r: &mut Rig) -> Vec<String> {
    r.frame();
    let rows = r.ui.hits.iter().filter_map(|h| if let Hit::FoundRow(id) = h.1 { Some((h.0.y, id)) } else { None });
    let mut rows: Vec<(f32, LayerId)> = rows.collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.dedup_by_key(|r| r.1);
    rows.iter().map(|(_, id)| r.e.document().layer(*id).unwrap().name.clone()).collect()
}

/// "Layer 1", over it the shut folder "Sketches" with the vector layer "Ink lines", over that "Sky"; the palette
/// shown.
fn filled(mut r: Rig) -> Rig {
    let mut d = Document::new(1600, 1200, 72);
    let folder = d.add_above(d.layers.last().map(|l| l.id), LayerKind::Folder);
    let ink = d.add_above(Some(folder), LayerKind::Vector);
    let sky = d.add_above(Some(folder), LayerKind::Raster);
    for (id, name) in [(folder, "Sketches"), (ink, "Ink lines"), (sky, "Sky")] {
        d.layer_mut(id).unwrap().name = name.into();
    }
    let at = d.layers.iter().position(|l| l.id == ink).unwrap();
    let ink = d.layers.remove(at);
    let f = d.layer_mut(folder).unwrap();
    f.children = vec![ink];
    f.open = false;
    r.e = Editor::new(d);
    act(&mut r, Action::TogglePalette(P::LayerSearch));
    r
}

#[test]
fn the_kinds_list_stays_open_and_the_layers_follow_each_tick() {
    let mut r = filled(Rig::new(LayoutKind::Desktop));
    assert_eq!(found(&mut r).len(), r.e.document().all().len(), "all, those in folders too");
    r.click(Hit::MenuTitle(SEARCH_KIND_MENU));
    line(&mut r, "Vector layer");
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(SEARCH_KIND_MENU), "still open");
    assert_eq!(found(&mut r), ["Ink lines"]);
    line(&mut r, "Layer folder");
    assert_eq!(found(&mut r), ["Sketches", "Ink lines"]);
    line(&mut r, "All layers");
    assert!(r.ui.menu.is_none());
    assert_eq!(found(&mut r).len(), r.e.document().all().len());
}

#[test]
fn words_are_searched_as_they_are_typed_and_kept_for_the_next_time() {
    let mut r = filled(Rig::new(LayoutKind::Desktop));
    r.click(Hit::Field(FieldId::LayerSearch));
    r.ui.set_field_text(&mut r.e, "SK".into());
    assert!(found(&mut r).contains(&"Sketches".to_owned()), "before Enter");
    assert!(!found(&mut r).contains(&"Ink lines".to_owned()));
    r.ui.set_field_text(&mut r.e, "lines ink".into());
    r.ui.field_done(&mut r.e, true);
    assert_eq!(found(&mut r), ["Ink lines"]);
    r.click(Hit::Act(Action::Search(SearchDo::NoWords)));
    assert_eq!(found(&mut r).len(), r.e.document().all().len());
    r.click(Hit::MenuTitle(SEARCH_WORDS_MENU));
    line(&mut r, "lines ink");
    assert_eq!(found(&mut r), ["Ink lines"]);
}

#[test]
fn a_layer_found_is_chosen_hidden_and_deleted_from_its_row() {
    let mut r = filled(Rig::new(LayoutKind::Desktop));
    r.click(Hit::MenuTitle(SEARCH_KIND_MENU));
    line(&mut r, "Vector layer");
    r.ui.menu = None;
    let all = r.e.document().all();
    let ink = all.iter().find(|l| l.name == "Ink lines").unwrap().id;
    r.click(Hit::FoundRow(ink));
    assert_eq!(r.e.layer(), ink);
    r.click(Hit::LayerEye(ink));
    assert!(!r.e.document().layer(ink).unwrap().visible);
    r.click(Hit::MenuTitle(SEARCH_INCLUDE_MENU));
    line(&mut r, "Visible layer");
    assert!(found(&mut r).is_empty());
    line(&mut r, "Visible layer");
    r.ui.menu = None;
    r.click(Hit::MenuTitle(SEARCH_EXCLUDE_MENU));
    line(&mut r, "Visible layer");
    r.ui.menu = None;
    assert_eq!(found(&mut r), ["Ink lines"]);
    // the bar's own Delete, under the rows' list or over it
    let list = r.rect(Hit::FoundRow(ink)).y;
    let delete = Hit::Act(Action::Layer(LayerAction::Delete));
    let bars = |r: &mut Rig| {
        r.frame();
        r.ui.hits.iter().filter(|h| h.1 == delete).map(|h| h.0.y).collect::<Vec<_>>()
    };
    assert!(bars(&mut r).iter().any(|y| *y < list));
    act(&mut r, Action::Search(SearchDo::BarBelow));
    let below = r.rect(Hit::FoundRow(ink)).y;
    assert!(below < list, "the bar out of the way");
    act(&mut r, Action::Layer(LayerAction::Delete));
    assert!(r.e.document().layer(ink).is_none() && found(&mut r).is_empty());
}

#[test]
fn one_kind_alone_has_its_new_layers_on_the_bar() {
    let mut r = filled(Rig::tablet(1366.0, 1024.0));
    let at = |r: &mut Rig, a: Action| r.find(Hit::Act(a)).is_some();
    let tone = Action::Layer(LayerAction::NewGradient);
    let before = at(&mut r, tone);
    act(&mut r, Action::Search(SearchDo::Kind(5)));
    assert!(!before && at(&mut r, tone));
    act(&mut r, Action::Search(SearchDo::Kind(1)));
    assert!(!at(&mut r, tone), "none with two kinds");
    r.ui.search.set_words("x");
    // the kinds are kept with the settings, the words aren't
    let mut m = serde_json::Map::new();
    super::super::layer_search::keep(&r.ui, &mut m);
    let mut back = Rig::tablet(1366.0, 1024.0);
    super::super::layer_search::put_back(&mut back.ui, &serde_json::Value::Object(m));
    let labels = |r: &Rig| -> Vec<String> {
        let ticked = build::menu_items(&r.ui, &r.e, SEARCH_KIND_MENU).into_iter().filter(|i| i.checked);
        ticked.map(|i| i.label).collect()
    };
    assert_eq!(labels(&back), ["Vector layer", "Gradient layer"]);
}
