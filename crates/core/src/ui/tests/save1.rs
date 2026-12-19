//! Save over an opened `.clip` file: in place while nothing would be lost, whatever kinds of layers it
//! holds; else a question saying why, in one line, and a new file; what a file was once saved without
//! isn't asked about again, document by document. (The question's words and look are ours.)

use super::*;
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::{Document, LayerId};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::Ruler;
use craftstudiopaint_engine::text::TextBox;

const PLACE: &str = "C:/art/Page.clip";

/// A `.clip` file holding a painted layer and a text, opened from its place (with a ruler put on the
/// painted layer since: `ruled`); the text's layer.
fn open(r: &mut Rig, name: &str, ruled: bool) -> LayerId {
    let mut d = Document::new(120, 80, 72);
    d.layers[0].pixels.set_pixel(5, 5, [255, 0, 0, 255]);
    d.add_text(None, TextBox::new("Words", 20.0, 20.0, 20.0, Rgba::BLACK));
    let bytes = crate::clip::write(&d, d.layers[0].id);
    let (mut doc, chosen, _) = crate::clip::read(&bytes).unwrap();
    if ruled {
        doc.layers[0].rulers.push(Ruler::Line { a: Vec2::ZERO, b: Vec2::new(9.0, 9.0) });
    }
    let text = doc.layers[1].id;
    let ours = doc.kept.is_some();
    r.ui.open_document(&mut r.e, doc, chosen, name, ours, FileKind::Clip, Some(format!("C:/art/{name}")));
    text
}

fn save(r: &mut Rig) -> Vec<UiRequest> {
    r.ui.act(&mut r.e, &mut r.t, Action::Save);
    r.ui.take_requests()
}

/// The save of `name` in its own place.
fn in_place(name: &str) -> Vec<UiRequest> {
    vec![UiRequest::Save {
        name: name.into(),
        kind: FileKind::Clip,
        ask: false,
        location: Some(format!("C:/art/{name}")),
    }]
}

fn asked(r: &Rig) -> Option<(String, FileKind)> {
    match &r.ui.dialog {
        Some(Dialog::SaveElsewhere { why, kind }) => Some((why.clone(), *kind)),
        _ => None,
    }
}

#[test]
fn a_clip_with_a_text_is_saved_in_its_place_edited_or_not() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let text = open(&mut r, "Page.clip", false);
    assert_eq!(save(&mut r), in_place("Page.clip"));
    assert!(r.ui.saving_over());
    r.ui.saved(&mut r.e, "Page.clip", FileKind::Clip, Some(PLACE.into()));
    assert!(!r.ui.saving_over() && !r.ui.unsaved(&r.e));
    r.e.add_layer();
    r.e.select_layer(text);
    r.e.rename_layer("Title");
    assert_eq!(save(&mut r), in_place("Page.clip"));
    assert!(asked(&r).is_none());
    // Save as isn't a save over it
    r.ui.act(&mut r.e, &mut r.t, Action::SaveAs);
    assert!(!r.ui.saving_over());
}

#[test]
fn a_save_that_would_lose_something_asks_why_first_and_goes_to_a_new_file() {
    for layout in [LayoutKind::Desktop, LayoutKind::Tablet] {
        let mut r = Rig::new(layout);
        open(&mut r, "Page.clip", true);
        assert!(save(&mut r).is_empty(), "nothing is written yet");
        let (why, kind) = asked(&r).expect("the question");
        assert!(why.starts_with("A .clip file can't keep rulers") && !why.contains('\n'), "{why}");
        assert_eq!(kind, FileKind::Project, "a project keeps them");
        // its line shows whole, in its box
        let shapes = r.frame().shapes;
        assert!(shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if *text == why)));
        // Cancel: nothing; and what waited on the save stays undone
        r.click(Hit::Act(Action::DialogCancel));
        assert!(r.ui.dialog.is_none() && r.ui.take_requests().is_empty());
        r.e.add_layer();
        r.ui.act(&mut r.e, &mut r.t, Action::Close);
        r.click(Hit::Act(Action::DialogOk));
        assert!(asked(&r).is_some());
        r.click(Hit::Act(Action::DialogCancel));
        assert!(r.ui.take_requests().is_empty() && r.ui.doc_count() == 2, "not closed either");
        // OK: a new file is asked for, the old one's place not named
        save(&mut r);
        r.click(Hit::Act(Action::DialogOk));
        let request = UiRequest::Save { name: "Page.craft".into(), kind: FileKind::Project, ask: true, location: None };
        assert_eq!(r.ui.take_requests(), vec![request]);
        assert!(!r.ui.saving_over());
        // saved as a project, Save goes there
        r.ui.saved(&mut r.e, "Page.craft", FileKind::Project, Some("C:/art/Page.craft".into()));
        r.e.add_layer();
        let there = UiRequest::Save {
            name: "Page.craft".into(),
            kind: FileKind::Project,
            ask: false,
            location: Some("C:/art/Page.craft".into()),
        };
        assert_eq!(save(&mut r), vec![there]);
    }
}

#[test]
fn what_a_file_was_saved_without_isnt_asked_about_again_by_its_own_document() {
    let mut r = Rig::new(LayoutKind::Desktop);
    open(&mut r, "Page.clip", true);
    save(&mut r);
    r.click(Hit::Act(Action::DialogOk));
    r.ui.take_requests();
    // saved as another .clip all the same
    r.ui.saved(&mut r.e, "Other.clip", FileKind::Clip, Some("C:/art/Other.clip".into()));
    r.e.add_layer();
    assert_eq!(save(&mut r), in_place("Other.clip"));
    // another document of the same rulers is asked about, this one not when it shows again
    open(&mut r, "Page.clip", true);
    assert!(save(&mut r).is_empty() && asked(&r).is_some());
    r.click(Hit::Act(Action::DialogCancel));
    let (names, _) = r.ui.doc_names();
    let other = names.iter().position(|n| n == "Other").unwrap();
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(other as u8));
    assert_eq!(save(&mut r), in_place("Other.clip"));
}
