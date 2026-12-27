//! An image material's rows in the tool settings: a slider dragged there is one step.

use super::*;
use crate::panels::operation_item::{ROTATION, SCALE_W};
use craftstudiopaint_engine::raster::Raster;

#[test]
fn a_slider_of_a_pictures_placing_dragged_is_one_step_and_the_picture_whole_after_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut p = Raster::new(300, 200);
    for (x, y) in (0..300 * 200).map(|i| (i % 300, i / 300)).filter(|(x, y)| (x / 3 + y / 5) % 2 == 0) {
        p.set_pixel(x, y, [200, x as u8, y as u8, 255]);
    }
    assert!(r.e.import_picture("Picture", p, false));
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Operation").expect("the operation tool") as u8;
    r.ui.take_slot(&mut r.e, &mut r.t, slot);
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    for item in [SCALE_W, ROTATION] {
        let slider = Hit::Slider(SliderId::Prop(item));
        for _ in 0..12 {
            if r.find(slider).is_some() {
                break;
            }
            r.ui.scroll_by(ScrollId::Settings, 40.0);
        }
        let (before, steps) = (r.e.document().clone(), r.e.history_done());
        let q = r.rect(slider);
        let y = q.y + q.h / 2.0;
        r.drag((q.x + q.w * 0.5, y), (q.x + q.w * 0.7, y));
        let whole = |e: &Editor| {
            e.document().layer(e.layer()).unwrap().pixels == e.image_material().unwrap().render(1600, 1200)
        };
        assert!(*r.e.document() != before && whole(&r.e));
        assert_eq!(r.e.history_done(), steps + 1);
        // called off in the middle, it stays where it got to, drawn in full
        r.ev(Phase::Down, q.x + q.w * 0.2, y);
        r.ev(Phase::Move, q.x + q.w * 0.3, y);
        r.e.flush();
        r.ev(Phase::Cancel, q.x + q.w * 0.3, y);
        assert!(whole(&r.e));
        assert_eq!(r.e.history_done(), steps + 2);
        assert!(r.e.undo() && r.e.undo() && *r.e.document() == before);
    }
}
