//! Strokes of a finger or a mouse, which have no pressure, starting and ending as if pressed lightly
//! (Preferences › Tools › Brush/line): whatever of the brush the pressure works (its size, its flow, its
//! density) grows from the pressure's least at the stroke's start and falls to it at its end, as the
//! brush's own starting and ending does it. A brush with a starting and ending of its own keeps that;
//! one the pressure works nothing of is drawn as it is. (GUESS: how long the ends are.)

use craftstudiopaint_engine::dynamics::{Effector, PRESSURE};
use craftstudiopaint_engine::subtool::{BrushSettings, InOutKind, Length, target};

/// The ends' length: so many times the brush's size, kept between these (canvas pixels).
const ENDS: f32 = 4.0;
const ENDS_RANGE: (f32, f32) = (24.0, 240.0);

/// Gives `s` made-up ends, for a stroke without a pressure.
pub(super) fn taper(s: &mut BrushSettings) {
    if s.start_end.any_target() {
        return;
    }
    let least = |e: &Effector| (e.on & PRESSURE != 0).then_some(e.pressure_min.clamp(0.0, 1.0) * 100.0);
    let works = [
        (target::SIZE, least(&s.size_effector)),
        (target::FLOW, least(&s.tip.flow_effector)),
        (target::PAINT_DENSITY, least(&s.ink.paint_density_effector)),
    ];
    for (id, min) in works {
        if let Some(min) = min {
            s.start_end.set_target(id, true, min);
        }
    }
    let long = Length::px((s.size.pixels() * ENDS).clamp(ENDS_RANGE.0, ENDS_RANGE.1));
    let se = &mut s.start_end;
    (se.kind, se.start, se.end, se.by_speed) = (InOutKind::Length, true, true, false);
    (se.start_length, se.end_length) = (long, long);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{Editor, Viewport};
    use crate::touch::{Phase, PointerEvent, PointerKind, Touches};
    use craftstudiopaint_engine::document::Document;

    /// The line a mouse or a pen draws across the canvas with a 12 px brush of `size`'s dynamics: how
    /// thick it is near its start, in its middle and near its end (pixels down a column).
    fn widths(kind: PointerKind, tapered: bool, size: Effector) -> [usize; 3] {
        let mut e = Editor::new(Document::new(400, 100, 72));
        e.set_viewport(Viewport { width: 400.0, height: 100.0, density: 1.0, insets: [0.0; 4] });
        let mut p = e.prefs().clone();
        p.more.taper_ends = tapered;
        p.more.hold_shape = false;
        e.set_prefs(p);
        *e.tools_mut().settings_mut() = BrushSettings { size_effector: size, ..BrushSettings::round(12.0) };
        let m = e.to_screen();
        let mut t = Touches::default();
        for i in 0..=60 {
            let phase = match i {
                0 => Phase::Down,
                60 => Phase::Up,
                _ => Phase::Move,
            };
            let at = m.apply(craftstudiopaint_engine::geom::Vec2::new(50.0 + 5.0 * i as f32, 50.0));
            t.handle(&mut e, PointerEvent::new(1, phase, kind, at.x, at.y, 1.0, 0.0, f64::from(i) * 0.01));
        }
        e.flush();
        let pixels = &e.document().layers[0].pixels;
        [55, 200, 345].map(|x| (0..100).filter(|&y| pixels.pixel(x, y)[3] > 128).count())
    }

    #[test]
    fn a_mouses_line_has_thin_ends_while_asked_and_a_pens_never() {
        let pressed = || Effector { on: PRESSURE, pressure_min: 0.0, ..Effector::off() };
        let [start, middle, end] = widths(PointerKind::Mouse, true, pressed());
        assert!(middle >= 11 && start < middle / 2 && end < middle / 2, "{start} {middle} {end}");
        let even = |w: [usize; 3]| w[0] >= 11 && w[1] >= 11 && w[2] >= 11;
        assert!(even(widths(PointerKind::Mouse, false, pressed())), "as asked: not");
        assert!(even(widths(PointerKind::Pen, true, pressed())), "a pen has its own");
        assert!(even(widths(PointerKind::Mouse, true, Effector::off())), "the pressure works nothing of it");
    }
}
