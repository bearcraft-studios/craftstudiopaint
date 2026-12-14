//! Edit › Transform's words, driven as the apps drive the menus.

use super::*;
use crate::ui::canvas_menu::words;

/// Edit › Transform's lines as the desktop's menus hold them: each line's name, its access letter
/// and whether it opens more ("..."); `None` a separator.
const TRANSFORM_LINES: [Option<(&str, char, bool)>; 18] = [
    Some(("Scale/Rotate", 's', true)),
    Some(("Scale", 'e', true)),
    Some(("Rotate", 'r', true)),
    None,
    Some(("Free Transform", 'd', true)),
    Some(("Distort", 'i', true)),
    Some(("Skew", 'p', true)),
    Some(("Perspective", 't', true)),
    None,
    Some(("Flip Horizontal", 'h', true)),
    Some(("Flip Vertical", 'v', true)),
    None,
    Some(("Mesh Transformation", 'm', true)),
    None,
    Some(("Puppet warp", 'p', true)),
    None,
    Some(("OK", 'f', true)),
    Some(("Cancel", 'c', true)),
];

/// Edit › Transform's lines as shown (separators as "-"), and whether each is lit.
fn transform_lines(e: &Editor, desktop: bool) -> Vec<(String, bool)> {
    let edit = menus::items(1, e, LayoutKind::Desktop, desktop, &menus::FileInfo::default());
    let transform = edit.into_iter().find(|i| i.label == "Transform").expect("Edit › Transform");
    transform
        .sub
        .into_iter()
        .map(|i| if i.separator { ("-".to_owned(), false) } else { (i.label, i.enabled) })
        .collect()
}

#[test]
fn tools7_edit_transforms_lines_read_with_their_letters_and_dots() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.fill_layer(Rgba::BLACK);
    let want: Vec<String> =
        TRANSFORM_LINES.iter().map(|l| l.map_or("-".to_owned(), |(name, key, more)| words(name, key, more))).collect();
    let shown: Vec<String> = transform_lines(&r.e, true).into_iter().map(|(l, _)| l).collect();
    assert_eq!(shown, want);
    // the four that differ from their names
    for l in ["Free Transform(D)...", "Skew(P)...", "OK(F)...", "Cancel..."] {
        assert!(shown.iter().any(|s| s == l), "{l}");
    }
    // OK and Cancel are greyed until a transform is under way, and lit while it is
    let lit = |r: &Rig, l: &str| transform_lines(&r.e, true).into_iter().find(|(s, _)| s == l).map(|(_, on)| on);
    assert_eq!((lit(&r, "OK(F)..."), lit(&r, "Cancel...")), (Some(false), Some(false)));
    r.ui.act(&mut r.e, &mut r.t, Action::Transform(3));
    assert!(r.e.transforming());
    assert_eq!((lit(&r, "OK(F)..."), lit(&r, "Cancel...")), (Some(true), Some(true)));
    assert_eq!(lit(&r, "Free Transform(D)..."), Some(false));
    // they still keep and call off
    let edit = menus::items(1, &r.e, LayoutKind::Desktop, true, &menus::FileInfo::default());
    let ok = edit.iter().flat_map(|i| i.sub.iter()).find(|i| i.label == "OK(F)...").and_then(|i| i.action);
    assert_eq!(ok, Some(Action::TransformOk));
    r.ui.act(&mut r.e, &mut r.t, Action::TransformCancel);
    assert!(!r.e.transforming());
    // the tablet app's words leave the letters out
    let tablet: Vec<String> = transform_lines(&r.e, false).into_iter().map(|(l, _)| l).collect();
    assert!(tablet.iter().all(|l| !l.contains('(')), "{tablet:?}");
    for l in ["Free Transform...", "Skew...", "OK...", "Cancel...", "Puppet warp..."] {
        assert!(tablet.iter().any(|s| s == l), "{l}: {tablet:?}");
    }
}
