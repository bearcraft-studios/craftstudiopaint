//! The text leftovers driven as the apps drive them: a turned text's caret and selection, the
//! circle a text is set round, and the text list's blocks and scrolling.

use super::*;
use crate::ui::draw::Shape;

/// A text started on the canvas with the text tool's sub tool `sub`, `text` typed in.
fn typed(sub: usize, text: &str) -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Text");
    r.e.tools_mut().select_sub_tool(sub);
    let c = r.ui.canvas_rect();
    r.click_at(c.x + c.w / 2.0, c.y + c.h / 2.0);
    assert!(r.frame().field.is_some());
    r.ui.set_field_text(&mut r.e, text.into());
    r
}

/// The words the frame shows.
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

/// Canvas point `p` on the screen (units).
fn on_screen(r: &Rig, p: Vec2) -> (f32, f32) {
    let s = r.e.to_screen().apply(p);
    (s.x / r.ui.density, s.y / r.ui.density)
}

#[test]
fn a_turned_texts_caret_and_selection_are_drawn_turned_with_it() {
    let mut r = typed(0, "Hello there");
    r.ui.set_field_selection(&mut r.e, 3, 3);
    // upright: the field draws the caret, the selection's bands are rectangles
    let f = r.frame();
    assert_ne!(f.field.as_ref().map(|f| f.caret), Some(0));
    let caret_line = |f: &UiFrame| {
        f.shapes.iter().find_map(|s| match s {
            Shape::Line { x0, y0, x1, y1, colour, width } if *colour == 0xFF00_0000 && *width == 2.0 => {
                Some(((*x0, *y0), (*x1, *y1)))
            }
            _ => None,
        })
    };
    assert!(caret_line(&f).is_none());
    // turned: the field's own caret clear, ours on the canvas where the caret is, turned
    assert!(r.e.style_editing_text(|t| t.angle = 0.6));
    let f = r.frame();
    assert_eq!(f.field.as_ref().map(|f| f.caret), Some(0));
    let (a, b) = caret_line(&f).expect("a caret drawn");
    let (ca, cb) = r.e.editing_text_caret().unwrap();
    let (sa, sb) = (on_screen(&r, ca), on_screen(&r, cb));
    assert!((a.0 - sa.0).hypot(a.1 - sa.1) < 0.01 && (b.0 - sb.0).hypot(b.1 - sb.1) < 0.01, "{a:?} {sa:?}");
    // slanting as the text does
    assert!((b.0 - a.0).abs() > 1.0);
    // characters selected: their band a turned line its height thick, framed
    r.ui.set_field_selection(&mut r.e, 0, 5);
    let f = r.frame();
    let band = f.shapes.iter().find_map(|s| match s {
        Shape::Line { colour, width, x0, y0, x1, y1 } if *colour == 0x0C00_6AFF => {
            Some((*width, (*x1 - *x0, *y1 - *y0)))
        }
        _ => None,
    });
    let (thick, (dx, dy)) = band.expect("a turned band");
    assert!(thick > 5.0 && dy.abs() > 1.0 && dx > 0.0, "{thick} {dx} {dy}");
    assert!(!f.shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if *colour == 0x0C00_6AFF)));
    assert!(caret_line(&f).is_none(), "no caret over a selection");
}

#[test]
fn a_circular_text_shows_its_circle_and_the_ends_of_its_stretch_to_drag() {
    let mut r = typed(1, "round");
    let (mid, radius, start, end) = r.e.editing_text_circle().expect("round a circle");
    assert_eq!(radius, 100.0);
    // the circle drawn round its middle at the view's zoom, in the frame's blue
    let zoom = r.e.zoom() / r.ui.density;
    let (cx, cy) = on_screen(&r, mid);
    let f = r.frame();
    let ring = f.shapes.iter().any(|s| {
        matches!(s, Shape::Ring { x, y, r: rr, colour, .. }
            if (*x - cx).abs() < 0.01 && (*y - cy).abs() < 0.01 && (*rr - 100.0 * zoom).abs() < 0.01 && *colour == 0xFF00_97FF)
    });
    assert!(ring);
    // its two ends 330 degrees apart, the gap under the middle (clockwise, centred on the top)
    let low = mid.y + 100.0 * 15f32.to_radians().cos();
    assert!((start.y - low).abs() < 1e-2 && (end.y - low).abs() < 1e-2, "{start:?} {end:?} {mid:?}");
    assert!(start.x < mid.x && end.x > mid.x && (start.distance(end) - 200.0 * 15f32.to_radians().sin()).abs() < 1e-2);
    assert!(r.find(Hit::TextArc(0)).is_some() && r.find(Hit::TextArc(1)).is_some());
    // the field draws no caret: ours does, on the circle
    assert_eq!(r.frame().field.map(|f| f.caret), Some(0));
    // the start dragged to the circle's right: a quarter round from the top
    let from = r.find(Hit::TextArc(0)).unwrap();
    r.drag(from, (cx + 100.0 * zoom, cy));
    let c = r.e.editing_text_box().unwrap().circle.unwrap();
    assert_eq!((c.start, c.end), (90.0, 165.0));
}

#[test]
fn the_text_list_scrolls_through_its_blocks_and_names_the_one_in_sight() {
    use craftstudiopaint_engine::optools::item;
    let mut r = typed(0, "Hi");
    r.ui.show_palette(&mut r.e, crate::ui::Palette::ToolSettings);
    r.click(Hit::Choice(ChoiceId::Prop(item::TEXT_LIST)));
    // Basic Latin first, nine rows from 0x0020 (measured)
    let t = texts(&mut r);
    assert!(t.iter().any(|s| s == "Basic Latin") && t.iter().any(|s| s == "Unicode: 0x0020 - 0x00AF"), "{t:?}");
    // the blocks' field opens their list: the basic plane's 153 in the reference's order
    assert_eq!(build::TEXT_BLOCKS.len(), 153);
    assert_eq!(build::TEXT_BLOCKS.last().map(|b| b.0), Some("Specials"));
    assert!(build::TEXT_BLOCKS.windows(2).all(|w| w[0].1 < w[1].1));
    r.click(Hit::TextListBlocks);
    assert!(r.ui.text_blocks);
    assert!(r.find(Hit::TextListBlock(0)).is_some());
    // a block chosen: the grid scrolled to it, the list shut
    r.click(Hit::TextListBlock(1));
    assert!(!r.ui.text_blocks);
    let t = texts(&mut r);
    assert!(t.iter().any(|s| s == "Latin-1 Supplement") && t.iter().any(|s| s == "Unicode: 0x0080 - 0x010F"), "{t:?}");
    // the wheel over the grid scrolls it a row at a time
    let g = r.rect(Hit::Scroll(ScrollId::TextList));
    assert!(r.ui.wheel(g.x + 20.0, g.y + 20.0, -1.0));
    let t = texts(&mut r);
    assert!(t.iter().any(|s| s == "Unicode: 0x0090 - 0x011F"), "{t:?}");
    // a block far down the list
    let k = build::TEXT_BLOCKS.iter().position(|b| b.0 == "Hiragana").unwrap();
    r.click(Hit::TextListBlocks);
    r.ui.scroll_to(ScrollId::TextBlocks, k as f32 * build::TEXT_BLOCK_ROW);
    r.click(Hit::TextListBlock(k as u8));
    let t = texts(&mut r);
    assert!(t.iter().any(|s| s == "Hiragana") && t.iter().any(|s| s == "Unicode: 0x3040 - 0x30CF"), "{t:?}");
    // its end: the last nine rows of the plane
    r.ui.scroll_to(ScrollId::TextList, 1.0e9);
    let t = texts(&mut r);
    assert!(
        t.iter().any(|s| s == "Halfwidth and Fullwidth Forms") && t.iter().any(|s| s == "Unicode: 0xFF70 - 0xFFFF"),
        "{t:?}"
    );
    // a character pressed there types it
    r.ui.set_field_selection(&mut r.e, 2, 2);
    r.click(Hit::TextListChar(0xFF71));
    assert_eq!(r.e.editing_text_box().map(|t| t.text.as_str()), Some("Hi\u{FF71}"));
}
