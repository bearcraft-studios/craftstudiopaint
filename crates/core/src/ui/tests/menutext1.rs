//! The words the system's menus set, as the apps are told where they are.

use super::*;

/// The frame's texts in order, each with whether it is marked as the system's.
fn texts(f: &UiFrame) -> Vec<(String, bool)> {
    let marked = |i: usize| u32::try_from(i).is_ok_and(|i| f.system_text.contains(&i));
    f.shapes
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match s {
            Shape::Text { text, .. } => Some((text.clone(), marked(i))),
            _ => None,
        })
        .collect()
}

fn system(f: &UiFrame) -> Vec<String> {
    texts(f).into_iter().filter(|(_, s)| *s).map(|(t, _)| t).collect()
}

#[test]
fn the_menu_bars_titles_and_the_open_menus_lines_are_the_systems_words_and_nothing_else() {
    let mut r = Rig::new(LayoutKind::Desktop);
    // no menu open: the bar's ten titles, in order, each place a text's
    let f = r.frame();
    assert_eq!(system(&f), menus::TITLES.map(str::to_owned));
    assert!(f.system_text.windows(2).all(|w| w[0] < w[1]), "{:?}", f.system_text);
    assert!(texts(&f).iter().any(|(t, s)| t == "Layer 1" && !s), "the layer palette's words are the app's own");
    // View open with its Rotate/Flip submenu: every line's words and keys too
    r.click(Hit::MenuTitle(6));
    let items = build::menu_items(&r.ui, &r.e, 6);
    let i = items.iter().position(|it| it.label == "Rotate/Flip(V)").expect("rotate menu");
    r.click(Hit::MenuItem(i as u8, None));
    let f = r.frame();
    let mut want: Vec<String> = menus::TITLES.map(str::to_owned).to_vec();
    for it in items.iter().chain(items.get(i).map_or(&[][..], |it| &it.sub[..])) {
        if !it.separator {
            want.push(it.label.clone());
            if !it.keys.is_empty() {
                want.push(it.keys.to_owned());
            }
        }
    }
    assert!(want.len() > 30 && want.iter().any(|w| w == "Rotate 90"), "{want:?}");
    let mut got = system(&f);
    want.sort();
    got.sort();
    assert_eq!(got, want);
    assert!(texts(&f).iter().any(|(t, s)| t == "Layer 1" && !s), "under the menus, still the app's own");
}
