//! The Align/Distribute palette and its lines in the menus.

use super::super::align::AlignAction;
use super::super::layout::Palette as P;
use super::*;
use crate::editor::aligning::{AlignBase, Arrange, Edge};

fn act(a: AlignAction) -> Action {
    Action::Align(a)
}

/// Two layers with a square each, both chosen.
fn two(r: &mut Rig) -> [u64; 2] {
    let ids = [r.e.add_layer(), r.e.add_layer()];
    for (id, x) in ids.into_iter().zip([100, 400]) {
        r.e.select_layer(id);
        let area = craftstudiopaint_engine::selection::Selection::rectangle(
            1600,
            1200,
            craftstudiopaint_engine::geom::Vec2::new(x as f32, 100.0),
            craftstudiopaint_engine::geom::Vec2::new(x as f32 + 50.0, 150.0),
            false,
        );
        r.e.set_selection_for_test(area);
        r.e.fill_layer(Rgba::BLACK);
        r.e.deselect();
    }
    r.e.toggle_selected(ids[0]);
    ids
}

fn left(r: &Rig, id: u64) -> i32 {
    r.e.document().layer(id).unwrap().pixels.painted_bounds().x0
}

#[test]
fn the_palette_lines_layers_up_at_a_press() {
    for kind in [LayoutKind::Desktop, LayoutKind::Tablet] {
        let mut r = Rig::new(kind);
        assert!(!r.ui.work.shows(P::AlignDistribute), "hidden as shipped");
        r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(P::AlignDistribute));
        assert!(r.ui.work.shows(P::AlignDistribute));
        let ids = two(&mut r);
        // Auto goes by the two themselves, and says so
        let words =
            |r: &mut Rig, s: &str| r.frame().shapes.iter().any(|x| matches!(x, Shape::Text { text, .. } if text == s));
        assert!(words(&mut r, "Auto: Alignment object"));
        r.click(Hit::Act(act(AlignAction::Do(Arrange::Align(Edge::Left)))));
        assert_eq!((left(&r, ids[0]), left(&r, ids[1])), (100, 100));
        // the base chosen in the strip, then from its list
        r.click(Hit::Act(act(AlignAction::Base(AlignBase::Canvas))));
        assert!(words(&mut r, "Canvas"));
        r.click(Hit::Act(act(AlignAction::Do(Arrange::Align(Edge::Right)))));
        assert_eq!((left(&r, ids[0]), left(&r, ids[1])), (1550, 1550));
        r.click(Hit::MenuTitle(super::super::ALIGN_BASE_MENU));
        r.click(Hit::MenuItem(2, None));
        assert_eq!(r.e.align_settings().base, AlignBase::Selection);
        // no selection: told why
        r.click(Hit::Act(act(AlignAction::Do(Arrange::Align(Edge::Left)))));
        assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m.contains("no selection")));
        r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
        // the ticks
        let was = r.e.align_settings();
        r.click(Hit::Act(act(AlignAction::Paths)));
        r.click(Hit::Act(act(AlignAction::TextPixels)));
        assert_eq!((r.e.align_settings().paths, r.e.align_settings().text_pixels), (!was.paths, !was.text_pixels));
    }
}

#[test]
fn the_menu_lists_its_lines_and_ticks_the_base() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let edit = menus::TITLES.iter().position(|t| t.starts_with("Edit")).unwrap() as u8;
    let sub = |r: &Rig| {
        let lines = build::menu_items(&r.ui, &r.e, edit);
        lines.into_iter().find(|l| l.label.starts_with("Align/Distribute")).expect("its line").sub
    };
    let lines = sub(&r);
    assert_eq!(lines.iter().filter(|l| !l.separator).count(), 14 + 5 + 2);
    assert!(lines.iter().filter(|l| !l.separator).all(|l| l.enabled && l.action.is_some()));
    let ticked = |l: &[menus::Item]| l.iter().filter(|l| l.checked).map(|l| l.label.clone()).collect::<Vec<_>>();
    assert_eq!(ticked(&lines).len(), 2, "Auto and the text's pixels: {:?}", ticked(&lines));
    r.ui.act(&mut r.e, &mut r.t, act(AlignAction::Base(AlignBase::Guide)));
    assert!(ticked(&sub(&r))[0].contains("uide"));
    // each has a button with a picture of its own for the bars, and a tip from its line
    for l in lines.iter().filter(|l| !l.separator) {
        let a = l.action.unwrap();
        assert!(build::button_key(a).is_some(), "{}", l.label);
        assert!(tips::text(&r.ui, &r.e, Hit::Act(a)).is_some_and(|t| !t.is_empty()));
    }
}

#[test]
fn a_narrow_or_low_palette_keeps_its_buttons_apart() {
    let mut r = Rig::tablet(900.0, 420.0);
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(P::AlignDistribute));
    r.frame();
    let of: Vec<R> =
        r.ui.hits
            .iter()
            .filter(|(_, h)| matches!(h, Hit::Act(Action::Align(AlignAction::Do(Arrange::Align(_))))))
            .map(|(x, _)| *x)
            .collect();
    for (i, a) in of.iter().enumerate() {
        assert!(a.w >= 0.0);
        for b in &of[i + 1..] {
            assert!(a.right() <= b.x + 0.01 || b.right() <= a.x + 0.01, "{a:?} over {b:?}");
        }
    }
}
