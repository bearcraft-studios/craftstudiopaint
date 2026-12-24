//! The phone layout's tool pages: Select tool from the tool in hand, Edit tool properties from the
//! sub tool in hand pressed again (measured on the phone, 2.57 px a unit, the app from 85 px down).

use super::super::mobile::{self, tool_page::ToolPage};
use super::*;

const PHONE: (f32, f32, f32) = (1080.0, 2156.0, 2.056);

fn phone() -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(1080, 2340, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    let (w, h, d) = PHONE;
    r.ui.set_window(&mut r.e, w, h, d, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.frame();
    r
}

/// Where the hit is in the screen's pixels: the last one laid with it (the one on top), or the one
/// `pick` chooses.
fn place(r: &mut Rig, hit: Hit, pick: &dyn Fn(&[f32; 4]) -> bool) -> [f32; 4] {
    r.frame();
    let d = r.ui.density;
    let all: Vec<[f32; 4]> =
        r.ui.hits.iter().filter(|(_, h)| *h == hit).map(|(b, _)| [b.x * d, b.y * d, b.w * d, b.h * d]).collect();
    *all.iter().rev().find(|b| pick(b)).unwrap_or_else(|| panic!("{hit:?} isn't shown: {all:?}"))
}

fn tap(r: &mut Rig, hit: Hit) {
    let [x, y, w, h] = place(r, hit, &|_| true);
    let at = (x + w / 2.0, y + h / 2.0);
    for (k, phase) in [Phase::Down, Phase::Up].into_iter().enumerate() {
        r.clock += 0.05;
        let ev = PointerEvent::new(3, phase, PointerKind::Touch, at.0, at.1, 1.0, 0.0, r.clock);
        let took = r.ui.pointer(&mut r.e, &mut r.t, &ev);
        assert!(took || k > 0, "{hit:?} not taken");
    }
    r.frame();
}

#[track_caller]
fn near(got: [f32; 4], want: [f32; 4], by: f32) {
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() <= by), "got {got:?}, measured {want:?}");
}

/// The tool in hand's edit bar button.
fn in_hand(r: &Rig) -> u8 {
    mobile::edit_tools(&r.ui).iter().position(|s| *s == r.ui.slot).expect("the tool in hand is on the edit bar") as u8
}

/// The sub tool in hand's row.
fn sub_in_hand(r: &Rig) -> u16 {
    let tool = r.e.tools().tool().expect("a drawing tool in hand");
    tool.groups.get(tool.selected).map(|g| g.selected).expect("a group") as u16
}

#[test]
fn the_tool_in_hand_pressed_opens_select_tool_where_a_tool_pressed_is_taken_and_the_page_stays() {
    let mut r = phone();
    assert_eq!(r.ui.mobile.tool_page, None);
    let k = in_hand(&r);
    tap(&mut r, Hit::Act(Action::EditTool(k)));
    assert_eq!(r.ui.mobile.tool_page, Some(ToolPage::Select), "the tool in hand opens Select tool");
    // measured (039): Close 39 px in from the sides and the foot, 72 px tall with its rims
    let (w, h, _) = PHONE;
    let close = place(&mut r, Hit::Act(Action::ToolPage(0)), &|b| b[2] > w / 2.0);
    near(close, [39.0, h - 39.0 - 72.0, w - 78.0, 72.0], 1.5);
    // the tools two across from 40 px in, 78 x 75.5 px cells, a 3 px line after each group: the
    // selection's row 485 px down (570 on the screen), the eraser's at the right of the second row
    let selection = palettes::SLOTS.iter().position(|s| s.name == "Selection area").expect("selection") as u8;
    near(place(&mut r, Hit::Tool(selection), &|_| true), [40.0, 485.0, 78.0, 75.5], 1.5);
    let eraser = mobile::eraser_slot();
    near(place(&mut r, Hit::Tool(eraser), &|_| true), [118.0, 102.0 + 75.5 + 3.0 + 75.5, 78.0, 75.5], 1.5);
    // downloads isn't built: no press
    r.frame();
    assert!(r.ui.hit_pixels(Hit::Tool(0)).is_none(), "downloads takes no press");
    // a tool pressed is taken and the page stays, the sub tools now the eraser's
    tap(&mut r, Hit::Tool(eraser));
    assert_eq!(r.ui.slot, eraser);
    assert_eq!(r.ui.mobile.tool_page, Some(ToolPage::Select));
    assert_eq!(r.e.tools().tool().map(|t| t.name.as_str()), Some("Eraser"));
    // the sub tools' panel from 247 px to 40 px from the right (measured), its rows taking presses
    let row = place(&mut r, Hit::SubTool(0), &|_| true);
    assert!(row[0] >= 246.0 && row[0] + row[2] <= w - 39.0, "the sub tools at the right: {row:?}");
    // Close shuts it
    tap(&mut r, Hit::Act(Action::ToolPage(0)));
    assert_eq!(r.ui.mobile.tool_page, None);
}

#[test]
fn the_sub_tool_in_hand_pressed_again_opens_edit_tool_properties_and_back_goes_back_a_page() {
    let mut r = phone();
    let k = in_hand(&r);
    tap(&mut r, Hit::Act(Action::EditTool(k)));
    // another sub tool is taken and the page stays
    let held = sub_in_hand(&r);
    let other = if held == 0 { 1 } else { 0 };
    tap(&mut r, Hit::SubTool(other));
    assert_eq!(sub_in_hand(&r), other);
    assert_eq!(r.ui.mobile.tool_page, Some(ToolPage::Select));
    // the one in hand pressed again: its settings over the whole width inside the sides
    tap(&mut r, Hit::SubTool(other));
    assert_eq!(r.ui.mobile.tool_page, Some(ToolPage::Properties));
    assert_eq!(sub_in_hand(&r), other, "the press changes no sub tool");
    r.frame();
    assert!(r.ui.hit_pixels(Hit::SubTool(0)).is_none(), "the sub tools are under it");
    // the system's back: Select tool, then shut
    assert!(r.ui.key(&mut r.e, &mut r.t, "ESCAPE", false, false, false));
    assert_eq!(r.ui.mobile.tool_page, Some(ToolPage::Select));
    assert!(r.ui.key(&mut r.e, &mut r.t, "ESCAPE", false, false, false));
    assert_eq!(r.ui.mobile.tool_page, None);
    // the canvas takes presses again
    r.frame();
    assert!(r.ui.hit_pixels(Hit::Act(Action::ToolPage(0))).is_none());
}

#[test]
fn select_tool_fades_in_as_the_main_menu_does() {
    let mut r = phone();
    let k = in_hand(&r);
    tap(&mut r, Hit::Act(Action::EditTool(k)));
    let (from, to, come) = r.ui.fading(r.clock);
    assert!(to > from && come < 1.0, "the page's shapes fade in: {from}..{to} at {come}");
}

/// The sub tools' names of the group in hand.
fn sub_names(r: &Rig) -> Vec<String> {
    let tool = r.e.tools().tool().expect("a drawing tool in hand");
    let group = tool.groups.get(tool.selected).expect("a group");
    group.sub_tools.iter().map(|s| s.name.clone()).collect()
}

#[test]
fn select_tools_sub_tools_stand_in_cells_two_across_and_the_palette_keeps_its_rows() {
    let mut r = phone();
    r.ui.act(&mut r.e, &mut r.t, Action::Theme(ThemeKind::Light));
    let k = in_hand(&r);
    tap(&mut r, Hit::Act(Action::EditTool(k)));
    let any: &dyn Fn(&[f32; 4]) -> bool = &|_| true;
    // measured (039): from 256 px on the screen (171 here), 396 px wide, 93 px apart
    for (i, x, line) in [(0, 248.0, 0.0), (1, 644.0, 0.0), (2, 248.0, 1.0), (3, 644.0, 1.0)] {
        near(place(&mut r, Hit::SubTool(i), any), [x, 171.0 + 93.0 * line, 396.0, 92.0], 2.0);
    }
    // the chosen cell's name on the list's grey at half (measured #CED8E2 over #B8CADE)
    let grey = super::super::theme::with_alpha(0xE6E6E6, 0.5);
    let shapes = r.frame().shapes;
    let chips = shapes.iter().filter(|s| matches!(s, Shape::Rect { colour, .. } if *colour == grey)).count();
    assert_eq!(chips, 1, "one name's box, in the light interface's grey");
}

#[test]
fn a_pen_drags_a_sub_tool_to_any_place_among_the_cells() {
    let mut r = phone();
    let k = in_hand(&r);
    tap(&mut r, Hit::Act(Action::EditTool(k)));
    let was = sub_names(&r);
    assert!(was.len() >= 4, "{was:?}");
    let drag = |r: &mut Rig, from: u16, over: u16, part: f32| {
        let [x, y, w, h] = place(r, Hit::SubTool(from), &|_| true);
        let [tx, ty, tw, th] = place(r, Hit::SubTool(over), &|_| true);
        let (a, b) = ((x + w / 2.0, y + h / 2.0), (tx + tw * part, ty + th / 2.0));
        let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        for (at, phase) in [(a, Phase::Down), (mid, Phase::Move), (b, Phase::Move), (b, Phase::Up)] {
            r.clock += 0.05;
            let ev = PointerEvent::new(4, phase, PointerKind::Pen, at.0, at.1, 0.5, 0.0, r.clock);
            r.ui.pointer(&mut r.e, &mut r.t, &ev);
            r.frame();
        }
    };
    let order = |names: &[usize]| names.iter().map(|i| was[*i].clone()).collect::<Vec<_>>();
    // along its line only, past the middle of the cell beside it: the two trade places
    drag(&mut r, 0, 1, 0.75);
    assert_eq!(sub_names(&r)[..4], order(&[1, 0, 2, 3])[..]);
    // to the left half of the second line's right cell: between the two there
    drag(&mut r, 0, 3, 0.25);
    assert_eq!(sub_names(&r)[..4], order(&[0, 2, 1, 3])[..]);
    assert_eq!(r.ui.mobile.tool_page, Some(ToolPage::Select), "the page stays");
}
