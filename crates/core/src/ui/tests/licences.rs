//! About's Licenses page: the notice and every third-party licence the app carries, shown in full.

use super::*;

/// The words shown.
fn texts(r: &mut Rig) -> Vec<String> {
    r.frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn about_opens_the_licenses_page_which_scrolls_through_every_licence_in_full() {
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1024.0, 640.0)] {
        r.ui.act(&mut r.e, &mut r.t, Action::About);
        r.click(Hit::Act(Action::Licences));
        assert!(matches!(r.ui.dialog, Some(Dialog::Licences)), "{:?}", r.ui.dialog);
        // its first lines: the app's licence and the notice
        let shown = texts(&mut r);
        assert!(shown.iter().any(|t| t.contains("MIT License or the Apache License")), "{shown:?}");
        // every line of the page, in order, is the paragraphs wrapped: each icon set's licence among
        // them line by line (the long ones wrapped, every word kept)
        let d = r.ui.dialog.as_ref().map(|d| d.rect_in(r.ui.area, r.ui.dialog_lift())).expect("open");
        let lines = licences_dialog::lines_in(d);
        let words = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        let all: Vec<String> = lines.iter().flat_map(|l| words(l)).collect();
        for l in crate::licences::THIRD_PARTY {
            let want = words(l.text);
            assert!(all.windows(want.len()).any(|w| w == want.as_slice()), "{}'s licence isn't shown whole", l.name);
        }
        // the page scrolls to its end: the last licence's last words shown
        let wide = |t: &str| build::text_width(t, layout::TEXT) <= d.w - 60.0;
        assert!(lines.iter().all(|l| wide(l)), "a line wider than the page");
        r.ui.scroll.insert(ScrollId::Licences, 1.0e6);
        let shown = texts(&mut r);
        let last = lines.iter().rev().find(|l| !l.is_empty()).expect("a last line");
        assert!(shown.contains(last), "{last} not shown at the end");
        // OK closes it
        r.click(Hit::Act(Action::DialogOk));
        assert!(r.ui.dialog.is_none());
    }
}
