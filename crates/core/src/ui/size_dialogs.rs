//! Edit › Change Image Resolution... and Change Canvas Size...: their forms as measured at 150 %,
//! in the pixels they were measured in, from the dialog's top left corner (its frame and title bar
//! included). Boxes and buttons are 38 px tall with a 1 px rim, the number boxes' and lists' fill
//! the buttons' grey; the default button blue.

use super::dialog::{CanvasSize, INTERPS, Resolution};
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;

/// The boxes' and buttons' height.
pub const ROW_H: f32 = 38.0;
/// From one row of boxes to the next.
pub const ROW_STEP: f32 = 45.0;
/// The buttons' width.
pub const BUTTON_W: f32 = 120.0;

/// Change Canvas Size: Width's box (Height's a row lower), OK's top left (Cancel and Reset under
/// it), the unit's list, and the reference point's grid: its first box's left and top, the step
/// between boxes and a box's side.
pub const SIZE_FIELD: [f32; 4] = [116.0, 51.0, 97.0, ROW_H];
pub const SIZE_BUTTONS: [f32; 2] = [483.0, 51.0];
pub const SIZE_UNIT: [f32; 4] = [356.0, 96.0, 105.0, ROW_H];
pub const SIZE_GRID: [f32; 4] = [183.0, 149.0, 48.0, 24.0];
/// Its labels' ink's right ends (Width and Height, Unit, Reference point) and the › marks' tips.
pub const SIZE_LABELS: [f32; 3] = [106.0, 346.0, 166.0];
pub const SIZE_MORE_TIP: f32 = 242.5;

/// Change Image Resolution: Width's box (Height's and Scale's a row and two lower), OK's top left
/// (Cancel under it), the interpolation method's list, the check box, Resolution's box and its list
/// button, and the unit's list.
pub const RES_FIELD: [f32; 4] = [123.0, 51.0, 98.0, ROW_H];
pub const RES_BUTTONS: [f32; 2] = [333.0, 51.0];
pub const RES_INTERP: [f32; 4] = [123.0, 186.0, 330.0, ROW_H];
pub const RES_CHECK: [f32; 3] = [18.0, 239.0, 24.0];
pub const RES_DPI: [f32; 4] = [123.0, 276.0, 105.0, ROW_H];
pub const RES_DPI_LIST: [f32; 4] = [228.0, 276.0, 38.0, ROW_H];
pub const RES_UNIT: [f32; 4] = [123.0, 321.0, 330.0, ROW_H];
/// Its labels' ink's right end, the › marks' tips, where the interpolation method's words start
/// and are cut off, and where the check box's words start and are cut off (the words longer than
/// their room, as measured).
pub const RES_LABELS: f32 = 110.0;
pub const RES_MORE_TIP: f32 = 249.5;
pub const RES_INTERP_WORDS: [f32; 2] = [18.0, 106.0];
pub const RES_CHECK_WORDS: [f32; 2] = [46.0, 200.0];

/// The ˅ mark of a list: its tip this far in from the box's right (a box with no words: half a
/// pixel left of its middle) and down from its top, its arms as far across and up.
pub const LIST_MARK: [f32; 3] = [13.5, 22.5, 7.0];
/// The › mark after a number box: its arms as far across and up or down from its tip.
pub const MORE_MARK: f32 = 6.0;
/// The words in a list: centred in the box less this much at its right (the mark's room).
pub const LIST_WORDS_IN: f32 = 22.5;

/// The dialog's measured pixels, from its top left corner set on a whole 150 % pixel.
struct Px {
    x: f32,
    y: f32,
}

impl Px {
    fn new(r: R) -> Px {
        Px { x: (r.x * 1.5).round() / 1.5, y: (r.y * 1.5).round() / 1.5 }
    }

    fn at(&self, [x, y, w, h]: [f32; 4]) -> R {
        R::new(self.x + x / 1.5, self.y + y / 1.5, w / 1.5, h / 1.5)
    }

    fn pt(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x / 1.5, self.y + y / 1.5)
    }
}

/// A box with its 1 px rim.
fn boxed(out: &mut Out, b: R, fill: u32, th: &Theme) {
    out.rect(b, th.button_rim);
    out.rect(b.inset(1.0 / 1.5), fill);
}

/// A number box: its words from the left (measured: set a little higher than the labels'), not
/// drawn while they are being typed.
fn number(out: &mut Out, b: R, text: String, id: FieldId, typing: Option<FieldId>, th: &Theme) {
    boxed(out, b, th.field, th);
    if typing != Some(id) {
        out.text(R::new(b.x + 3.0, b.y - 2.0 / 1.5, b.w - 5.0, b.h), text, TEXT, th.text, Align::Left);
    }
    out.hit(b, Hit::Field(id));
}

/// A label whose ink ends at `right` px, in the row `top` px down (`drop` px lower than the row's
/// middle, as measured).
fn label(out: &mut Out, p: &Px, right: f32, top: f32, drop: f32, text: &str, th: &Theme) {
    let w = super::build::text_width(text, TEXT) + 8.0;
    // (the ink ends a pixel short of where the words are set)
    let (x, y) = p.pt(right + 1.0, top + drop);
    out.text(R::new(x - w, y, w, ROW_H / 1.5), text, TEXT, th.text, Align::Right);
}

/// Words from `room`'s left squeezed across to fit it, though to no less than three quarters of their
/// width (the caller's clip cuts what is left over): measured, "Interpolation" 72 px of ink where its
/// letters set 96, the whole label needing little over half. (The measured words fade out over their
/// last 20 px or so; ours are cut.)
fn cut_words(out: &mut Out, room: R, text: &str, th: &Theme) {
    let least = LEAST_ACROSS * super::build::text_width(text, TEXT);
    out.text_fitted(room, text, TEXT, th.text, Align::Left, room.w.max(least));
}

/// The least of their width words are squeezed to.
const LEAST_ACROSS: f32 = 0.75;

/// The › after a number box, its tip at `tip`, `cy` px (measured: on the pixel row over the box's
/// middle; drawn as the list's ˅).
fn more(out: &mut Out, p: &Px, tip: f32, cy: f32, th: &Theme) {
    let t = p.pt(tip, cy);
    for side in [-1.0, 1.0] {
        let (x0, y0) = p.pt(tip - MORE_MARK, cy + side * MORE_MARK);
        out.line(x0, y0, t.0, t.1, th.text, 1.0 / 1.5);
    }
}

/// A list's box with its words and ˅ mark (`press` None: greyed words, not built).
fn list(out: &mut Out, p: &Px, at: [f32; 4], text: &str, press: Option<Hit>, th: &Theme) {
    let b = p.at(at);
    boxed(out, b, th.field, th);
    let colour = if press.is_some() { th.text } else { th.text_disabled };
    if !text.is_empty() {
        out.text(R::new(b.x, b.y, b.w - LIST_WORDS_IN / 1.5, b.h), text, TEXT, colour, Align::Centre);
    }
    let [x, y, w, _] = at;
    let tip = if text.is_empty() { x + w / 2.0 - 0.5 } else { x + w - LIST_MARK[0] };
    list_mark(out, p, tip, y + LIST_MARK[1], th);
    out.hit(b, press.unwrap_or(Hit::Block));
}

/// A list's ˅, its tip at (`x`, `y`) px, a pixel wide in the words' colour (measured: #BFBFBF at
/// its middle over the box's grey, as such a line comes out).
fn list_mark(out: &mut Out, p: &Px, x: f32, y: f32, th: &Theme) {
    let [_, _, arm] = LIST_MARK;
    let t = p.pt(x, y);
    for side in [-1.0, 1.0] {
        let (x0, y0) = p.pt(x + side * arm, y - arm);
        out.line(x0, y0, t.0, t.1, th.text, 1.0 / 1.5);
    }
}

/// The buttons at the right, one under another from `at` px (the first the default).
fn buttons(out: &mut Out, p: &Px, [x, y]: [f32; 2], lines: &[(&str, Action)], th: &Theme) {
    for (i, (name, action)) in lines.iter().enumerate() {
        let b = p.at([x, y + i as f32 * ROW_STEP, BUTTON_W, ROW_H]);
        super::adjust::button(out, b, name, Some(*action), i == 0, th);
    }
}

/// Change Canvas Size's form (measured): Width and Height with their › marks, Unit px (other units
/// not built: greyed), the reference point's nine boxes with lines joining the outer eight (the
/// middle one stands alone, the chosen one filled), OK, Cancel and Reset.
pub fn canvas_size(out: &mut Out, r: R, cs: &CanvasSize, th: &Theme, typing: Option<FieldId>) {
    let p = Px::new(r);
    let actions = [("OK", Action::DialogOk), ("Cancel", Action::DialogCancel), ("Reset", Action::DialogReset)];
    buttons(out, &p, SIZE_BUTTONS, &actions, th);
    let [x, y, w, h] = SIZE_FIELD;
    let [words, unit_words, point_words] = SIZE_LABELS;
    for (i, (name, value, id)) in [
        ("Width:", cs.width.to_string(), FieldId::DialogWidth),
        ("Height:", cs.height.to_string(), FieldId::DialogHeight),
    ]
    .into_iter()
    .enumerate()
    {
        let top = y + i as f32 * ROW_STEP;
        label(out, &p, words, top, 1.0, name, th);
        number(out, p.at([x, top, w, h]), value, id, typing, th);
        more(out, &p, SIZE_MORE_TIP, top + h / 2.0 - 0.5, th);
    }
    label(out, &p, unit_words, SIZE_UNIT[1], 1.0, "Unit:", th);
    list(out, &p, SIZE_UNIT, "px", None, th);
    let [gx, gy, step, side] = SIZE_GRID;
    label(out, &p, point_words, gy + step + side / 2.0 - ROW_H / 2.0, 0.0, "Reference point:", th);
    let half = (side / 2.0).floor();
    for k in 0..9u8 {
        let (col, row) = (f32::from(k % 3), f32::from(k / 3));
        let (bx, by) = (gx + col * step, gy + row * step);
        // the lines along the outer ring, a pixel wide through the boxes' middles
        if k % 3 < 2 && k / 3 != 1 {
            out.rect(p.at([bx + side, by + half, step - side, 1.0]), th.text);
        }
        if k / 3 < 2 && k % 3 != 1 {
            out.rect(p.at([bx + half, by + side, 1.0, step - side]), th.text);
        }
        let b = p.at([bx, by, side, side]);
        if cs.anchor == k {
            out.rect(b, th.text);
        } else {
            out.outline(b, th.text, 1.0 / 1.5, 0.0);
        }
        let reach = p.at([bx + side / 2.0 - step / 2.0, by + side / 2.0 - step / 2.0, step, step]);
        out.hit(reach, Hit::Toggle(ToggleId::Anchor(k)));
    }
}

/// Change Image Resolution's form (measured): Width, Height and Scale with their › marks, OK and
/// Cancel; the interpolation method's list and Don't change number of pixels, their words cut off
/// where their room ends; Resolution with its list button, Unit px (other units not built: greyed).
pub fn resolution(out: &mut Out, r: R, rs: &Resolution, th: &Theme, typing: Option<FieldId>) {
    let p = Px::new(r);
    buttons(out, &p, RES_BUTTONS, &[("OK", Action::DialogOk), ("Cancel", Action::DialogCancel)], th);
    let [x, y, w, h] = RES_FIELD;
    let rows: [(&str, String, FieldId); 3] = [
        ("Width:", rs.width.to_string(), FieldId::DialogWidth),
        ("Height:", rs.height.to_string(), FieldId::DialogHeight),
        ("Scale:", format!("{:.2}", rs.scale()), FieldId::DialogAmount),
    ];
    for (i, (name, value, id)) in rows.into_iter().enumerate() {
        let top = y + i as f32 * ROW_STEP;
        label(out, &p, RES_LABELS, top, 0.0, name, th);
        number(out, p.at([x, top, w, h]), value, id, typing, th);
        more(out, &p, RES_MORE_TIP, top + h / 2.0 - 0.5, th);
    }
    // the interpolation method: its words from the left, cut off before the list
    let [from, to] = RES_INTERP_WORDS;
    let room = p.at([from, RES_INTERP[1], to - from, ROW_H]);
    out.clip(room);
    cut_words(out, room, "Interpolation method:", th);
    out.unclip();
    let name = INTERPS.iter().find(|(m, _)| *m == rs.interp).map_or("", |(_, n)| n);
    list(out, &p, RES_INTERP, name, Some(Hit::Choice(ChoiceId::Interp)), th);
    // Don't change number of pixels
    let [cx, cy, side] = RES_CHECK;
    let b = p.at([cx, cy, side, side]);
    boxed(out, b, th.field, th);
    if rs.keep_pixels {
        out.icon(b, Icon::Check, 14.0, th.text);
    }
    let [from, to] = RES_CHECK_WORDS;
    let room = p.at([from, cy, to - from, side]);
    out.clip(room);
    cut_words(out, room, "Don't change number of pixels", th);
    out.unclip();
    out.hit(p.at([cx, cy, to - cx, side]), Hit::Toggle(ToggleId::KeepPixels));
    // Resolution, its box and list button joined
    label(out, &p, RES_LABELS, RES_DPI[1], 0.0, "Resolution:", th);
    number(out, p.at(RES_DPI), rs.dpi.to_string(), FieldId::DialogDpi, typing, th);
    list(out, &p, RES_DPI_LIST, "", Some(Hit::Choice(ChoiceId::DialogDpi)), th);
    label(out, &p, RES_LABELS, RES_UNIT[1], 0.0, "Unit:", th);
    list(out, &p, RES_UNIT, "px", None, th);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::dialog::Dialog;
    use crate::ui::draw::{Shape, colour_at};
    use crate::ui::theme::DARK;

    /// `d` drawn in the desktop's window at 150 % (as the snapshots are): its shapes and hits, and
    /// a pixel's colour or a hit's place in px from the dialog's corner.
    struct Drawn {
        out: Out,
        p: Px,
    }

    impl Drawn {
        fn new(d: &Dialog) -> Drawn {
            let area = R::new(0.0, 0.0, 2560.0 / 1.5, 1492.0 / 1.5);
            let mut out = Out::default();
            d.draw(&mut out, area, 0.0, &DARK, None, false);
            Drawn { out, p: Px::new(d.rect_on(area, 0.0, false)) }
        }

        fn at(&self, x: f32, y: f32) -> u32 {
            let (x, y) = self.p.pt(x + 0.5, y + 0.5);
            colour_at(&self.out.shapes, x, y, 0xFF00FF) & 0xFF_FFFF
        }

        fn hit(&self, hit: Hit) -> [f32; 4] {
            let (b, _) = self.out.hits.iter().rev().find(|(_, h)| *h == hit).unwrap_or_else(|| panic!("{hit:?}"));
            let px = |v: f32, o: f32| ((v - o) * 1.5 * 100.0).round() / 100.0;
            [px(b.x, self.p.x), px(b.y, self.p.y), px(b.w, 0.0), px(b.h, 0.0)]
        }

        /// The right end of the box `text` is set in, px from the corner.
        fn words_end(&self, text: &str) -> f32 {
            let x = self
                .out
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { x, w, text: t, .. } if t == text => Some(x + w),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{text}"));
            ((x - self.p.x) * 1.5 * 100.0).round() / 100.0
        }
    }

    #[test]
    fn the_canvas_size_dialogs_boxes_buttons_and_reference_point_stand_as_measured() {
        // measured (`c_ed0_size`, 621 x 294 px at 150 %, from the frame's corner): Width's box 116-212
        // and 51-88 px, Height's 45 px lower, #676767 in a #8A8A8A rim; OK, Cancel and Reset 483-602
        // px, 45 apart, OK #6879A0 in #8B8F99; Unit's list 356-460, its ˅'s tip on (447, 118); the
        // › marks' tips on (242, 69) and (242, 114); the labels' ink ending at 106, 346 and 166 px
        let d =
            Drawn::new(&Dialog::CanvasSize(CanvasSize { from: (1600, 1200), width: 1600, height: 1200, anchor: 4 }));
        assert_eq!(d.hit(Hit::Field(FieldId::DialogWidth)), [116.0, 51.0, 97.0, 38.0]);
        assert_eq!(d.hit(Hit::Field(FieldId::DialogHeight)), [116.0, 96.0, 97.0, 38.0]);
        assert_eq!(d.hit(Hit::Act(Action::DialogOk)), [483.0, 51.0, 120.0, 38.0]);
        assert_eq!(d.hit(Hit::Act(Action::DialogCancel)), [483.0, 96.0, 120.0, 38.0]);
        assert_eq!(d.hit(Hit::Act(Action::DialogReset)), [483.0, 141.0, 120.0, 38.0]);
        assert_eq!((d.at(116.0, 60.0), d.at(120.0, 60.0)), (0x8A8A8A, 0x676767), "a number box");
        assert_eq!((d.at(483.0, 60.0), d.at(500.0, 60.0)), (0x8B8F99, 0x6879A0), "OK");
        assert_eq!((d.at(483.0, 150.0), d.at(500.0, 150.0)), (0x8A8A8A, 0x676767), "Reset");
        assert_eq!((d.at(356.0, 100.0), d.at(380.0, 100.0)), (0x8A8A8A, 0x676767), "the unit's list");
        assert_eq!((d.at(447.0, 118.0), d.at(447.0, 114.0)), (DARK.text, 0x676767), "its mark");
        assert_eq!((d.at(241.0, 68.0), d.at(241.0, 113.0)), (DARK.text, DARK.text), "the › marks");
        assert_eq!((d.at(242.0, 60.0), d.at(236.0, 69.0)), (DARK.bar, DARK.bar), "inside the ›");
        for (text, end) in [("Width:", 107.0), ("Height:", 107.0), ("Unit:", 347.0), ("Reference point:", 167.0)] {
            assert_eq!(d.words_end(text), end, "{text} (its ink a pixel short)");
        }
        // the reference point: 24 px boxes 48 px apart from (183, 149), a 1 px rim; lines a pixel wide
        // through the outer boxes' middles join the outer eight, the middle box alone and filled
        let bar = DARK.bar;
        assert_eq!((d.at(183.0, 160.0), d.at(190.0, 160.0), d.at(206.0, 172.0)), (DARK.text, bar, DARK.text));
        assert_eq!((d.at(215.0, 160.0), d.at(215.0, 161.0), d.at(215.0, 162.0)), (bar, DARK.text, bar), "top");
        assert_eq!((d.at(215.0, 257.0), d.at(263.0, 257.0)), (DARK.text, DARK.text), "foot");
        assert_eq!((d.at(195.0, 185.0), d.at(291.0, 233.0), d.at(196.0, 185.0)), (DARK.text, DARK.text, bar));
        assert_eq!(
            (d.at(215.0, 209.0), d.at(263.0, 209.0), d.at(243.0, 185.0), d.at(243.0, 233.0)),
            (bar, bar, bar, bar),
            "no lines to the middle"
        );
        assert_eq!((d.at(231.0, 197.0), d.at(254.0, 220.0), d.at(230.0, 197.0)), (DARK.text, DARK.text, bar), "chosen");
        assert_eq!(d.hit(Hit::Toggle(ToggleId::Anchor(0))), [171.0, 137.0, 48.0, 48.0]);
        assert_eq!(d.hit(Hit::Toggle(ToggleId::Anchor(8))), [267.0, 233.0, 48.0, 48.0]);
    }

    #[test]
    fn the_image_resolution_dialogs_boxes_lists_and_cut_off_words_stand_as_measured() {
        // measured (`c_ed0_res`, 471 x 377 px at 150 %): Width's, Height's and Scale's boxes 123-220 px,
        // 45 apart from 51; OK and Cancel 333-452; the interpolation method's list 123-452 and
        // 186-223; the check box 18-41 and 239-262, its words cut off at 200 and the method's at 106;
        // Resolution's box 123-227 and its list button 228-265 (their rims side by side), 276-313;
        // Unit's list 321-358; the labels' ink ending at 110
        let d = Drawn::new(&Dialog::Resolution(Resolution::new(1600, 1200, 72)));
        assert_eq!(d.hit(Hit::Field(FieldId::DialogWidth)), [123.0, 51.0, 98.0, 38.0]);
        assert_eq!(d.hit(Hit::Field(FieldId::DialogAmount)), [123.0, 141.0, 98.0, 38.0]);
        assert_eq!(d.hit(Hit::Act(Action::DialogOk)), [333.0, 51.0, 120.0, 38.0]);
        assert_eq!(d.hit(Hit::Act(Action::DialogCancel)), [333.0, 96.0, 120.0, 38.0]);
        assert_eq!(d.hit(Hit::Choice(ChoiceId::Interp)), [123.0, 186.0, 330.0, 38.0]);
        assert_eq!(d.hit(Hit::Toggle(ToggleId::KeepPixels)), [18.0, 239.0, 182.0, 24.0]);
        assert_eq!(d.hit(Hit::Field(FieldId::DialogDpi)), [123.0, 276.0, 105.0, 38.0]);
        assert_eq!(d.hit(Hit::Choice(ChoiceId::DialogDpi)), [228.0, 276.0, 38.0, 38.0]);
        assert_eq!((d.at(227.0, 290.0), d.at(228.0, 290.0), d.at(240.0, 290.0)), (0x8A8A8A, 0x8A8A8A, 0x676767));
        assert_eq!((d.at(18.0, 250.0), d.at(25.0, 250.0)), (0x8A8A8A, 0x676767), "the check box");
        // the ˅ marks' tips: the lists' 13.5 px in from their right, the list button's in its middle
        assert_eq!((d.at(439.0, 208.0), d.at(246.0, 298.0), d.at(439.0, 343.0)), (DARK.text, DARK.text, DARK.text));
        assert_eq!((d.at(248.0, 70.0), d.at(248.0, 68.0)), (DARK.text, DARK.text), "the ›");
        for text in ["Width:", "Height:", "Scale:", "Resolution:", "Unit:"] {
            assert_eq!(d.words_end(text), 111.0, "{text}");
        }
        // the words longer than their room are cut off where it ends
        let clipped = |text: &str| {
            let at = d.out.shapes.iter().position(|s| matches!(s, Shape::Text { text: t, .. } if t == text));
            match at.and_then(|i| i.checked_sub(1)).and_then(|i| d.out.shapes.get(i)) {
                Some(Shape::Clip { x, w, .. }) => ((x + w - d.p.x) * 1.5 * 100.0).round() / 100.0,
                other => panic!("{text}: {other:?}"),
            }
        };
        assert_eq!(clipped("Interpolation method:"), 106.0);
        assert_eq!(clipped("Don't change number of pixels"), 200.0);
        // and squeezed across to three quarters of their width, no further
        for words in ["Interpolation method:", "Don't change number of pixels"] {
            let scale = d.out.shapes.iter().find_map(|s| match s {
                Shape::Text { text, scale_x, .. } if text == words => Some(*scale_x),
                _ => None,
            });
            assert!(scale.flatten().is_some_and(|k| (k - 0.75).abs() < 1e-4), "{words}: {scale:?}");
        }
    }
}
