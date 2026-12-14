//! What the modifier keys' settings make of a press beyond the selections' and the object tool's
//! Shift and Alt: a drawing sub tool's straight line, the control point tool's processes, a fill's
//! "refer multiple" switched, the layer picker's layers added or taken out, the eraser taken for
//! the moment.

use craftstudiopaint_engine::geom::Vec2;

use super::Editor;
use super::figures::IN_HAND;
use super::rulers::LINEAR;

impl Editor {
    /// The extra "Straight line" pressed at screen point `at` with a drawing sub tool in hand: a
    /// line dragged out from the press (shown as the figure tool's is), laid at the release with
    /// the sub tool in hand's brush as one stroke (`ruler_to` / `ruler_end`). False when the sub
    /// tool in hand lays no strokes or the chosen layer can't be drawn on.
    pub fn straight_line_begin(&mut self, at: Vec2) -> bool {
        let paintable = self
            .document
            .layer(self.layer)
            .is_some_and(|l| if self.on_mask && l.mask.is_some() { l.mask_paintable() } else { l.paintable() });
        if !paintable || self.tools.op().is_some() || self.transform.is_some() {
            return false;
        }
        self.ruler_begin_as(at, LINEAR, Some(IN_HAND))
    }

    /// The control point tool pressed at screen point `at` with process `process` for this press
    /// (a modifier key's extra), else with the sub tool's own.
    pub fn point_press_as(&mut self, at: Vec2, process: Option<u8>) -> bool {
        let Some(p) = process else { return self.point_press(at) };
        // the drag keeps the press's process in its own record
        let own = std::mem::replace(&mut self.point_process, p);
        let took = self.point_press(at);
        self.point_process = own;
        took
    }

    /// Whether the keys held switch a fill's "refer multiple" for the next press (the extra
    /// "Switch referring multiple layers").
    pub fn set_refer_switch(&mut self, on: bool) {
        self.refer_switch = on;
    }

    /// Whether a fill looks at the other layers: its setting, switched while the keys say so.
    pub(super) fn refers_multiple(&self, setting: bool) -> bool {
        setting != self.refer_switch
    }

    /// The layer picker pressed at canvas point `at` with extra `extra` (Modifier Key Settings; as
    /// shipped Shift is "Toggle selection (add to selection by dragging)", Alt "Deselect"): the
    /// layer drawn there added to the layers selected (318, Add to selection), added or taken out
    /// (319, 320) or taken out (321); with no extra, chosen alone. False when nothing changed.
    /// GUESS: a press works on the one layer under it (the reference's pickers by rectangle and
    /// lasso, which drag, aren't built).
    pub fn pick_layer_with(&mut self, at: Vec2, extra: Option<u16>) -> bool {
        let Some(extra @ 318..=321) = extra else { return self.pick_layer_at(at) };
        if !at.is_finite() {
            return false;
        }
        let Some(id) = self.document.layer_at(at.x.floor() as i32, at.y.floor() as i32) else { return false };
        let selected = self.is_selected(id);
        match extra {
            318 if selected => false,
            321 if !selected => false,
            _ => self.toggle_selected(id),
        }
    }

    /// The eraser taken in hand for the moment (a pen's tail switch, as shipped): the tool in hand
    /// before, to go back to (none: the eraser already was, or there is none).
    pub fn eraser_for_now(&mut self) -> Option<usize> {
        let was = self.tools.current();
        self.select_tool_named("Eraser").then_some(was)
    }

    /// Back to tool `was` after a tool taken for the moment.
    pub fn tool_back(&mut self, was: usize) {
        if was != self.tools.current() {
            self.tools_mut().select_tool(was);
        }
    }
}

#[cfg(test)]
mod tests {
    use craftstudiopaint_engine::document::Document;
    use craftstudiopaint_engine::geom::Vec2;

    use crate::editor::{Editor, PenState, Viewport};
    use crate::modkeys::{self, Kind, Process, TempTool};
    use crate::touch::{HeldKeys, Phase, PointerEvent, PointerKind, ToolMode, Touches};

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(400, 300, 72));
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e
    }

    fn alpha(e: &Editor, x: u32, y: u32) -> u8 {
        e.document().layer(e.layer()).map_or(0, |l| l.pixels.pixel(x, y)[3])
    }

    /// A pointer of kind `kind` pressed at canvas point `from`, moved through `via` and lifted at
    /// `to`.
    fn stroke(e: &mut Editor, t: &mut Touches, kind: PointerKind, from: Vec2, via: &[Vec2], to: Vec2) {
        let m = e.to_screen();
        let mut time = 0.0;
        let mut send = |e: &mut Editor, phase: Phase, p: Vec2| {
            time += 0.01;
            let s = m.apply(p);
            t.handle(e, PointerEvent::new(1, phase, kind, s.x, s.y, 1.0, 0.0, time));
        };
        send(e, Phase::Down, from);
        let mut last = from;
        for p in via.iter().copied().chain(std::iter::once(to)) {
            for k in 1..=10 {
                send(e, Phase::Move, last.lerp(p, k as f32 / 10.0));
            }
            last = p;
        }
        send(e, Phase::Up, to);
    }

    fn keys(shift: bool, alt: bool) -> HeldKeys {
        HeldKeys { shift, alt, ..HeldKeys::default() }
    }

    #[test]
    fn shift_lays_a_straight_line_with_the_drawing_sub_tool_in_hand() {
        let mut e = editor();
        let mut t = Touches::default();
        let steps = e.history_done();
        // Shift (the pencil's extra "Straight line"): the drag's detour isn't drawn, the line from
        // the press to the lift is, as one step named as the pencil's strokes
        t.set_keys(&mut e, keys(true, false));
        let (a, b) = (Vec2::new(50.0, 150.0), Vec2::new(350.0, 150.0));
        stroke(&mut e, &mut t, PointerKind::Pen, a, &[Vec2::new(150.0, 40.0)], b);
        assert_eq!(e.history_done(), steps + 1);
        assert!(alpha(&e, 200, 150) > 0 && alpha(&e, 340, 150) > 0, "the straight line");
        assert_eq!(alpha(&e, 150, 42), 0, "not the detour");
        assert_eq!(e.history_names().0.last().cloned(), Some(e.tool_step_name()));
        // without Shift the detour is drawn
        t.set_keys(&mut e, HeldKeys::default());
        stroke(&mut e, &mut t, PointerKind::Pen, Vec2::new(50.0, 250.0), &[Vec2::new(150.0, 200.0)], b);
        assert!(alpha(&e, 100, 225) > 0);
        // Shift set to nothing for the pencil's kind: a stroke through the detour again
        let pencil = modkeys::kind_in_hand(&e, ToolMode::Draw);
        let mut p = e.prefs().clone();
        p.modifier_keys.replace(pencil, modkeys::SHIFT, &[Process::Off]);
        e.set_prefs(p);
        t.set_keys(&mut e, keys(true, false));
        stroke(&mut e, &mut t, PointerKind::Pen, Vec2::new(20.0, 20.0), &[Vec2::new(100.0, 100.0)], a);
        assert!(alpha(&e, 60, 60) > 0);
    }

    #[test]
    fn the_control_point_tools_processes_follow_the_keys() {
        let mut e = editor();
        e.add_vector_layer();
        e.select_tool_named("Pen");
        let m = e.to_screen();
        let (a, b) = (m.apply(Vec2::new(40.0, 150.0)), m.apply(Vec2::new(360.0, 150.0)));
        e.stroke_begin_as(a, PenState::new(1.0, 0.0), false);
        for k in 1..=40 {
            e.stroke_to(a.lerp(b, k as f32 / 40.0), PenState::new(1.0, f64::from(k) * 0.01));
        }
        e.stroke_end();
        e.set_point_tool(true);
        let id = e.layer();
        let count = |e: &Editor| e.document().layer(id).map_or(0, |l| l.strokes[0].controls().len());
        let lines = |e: &Editor| e.document().layer(id).map_or(0, |l| l.strokes.len());
        let mut t = Touches::default();
        t.mode = ToolMode::Correct(0);
        let press = |e: &mut Editor, t: &mut Touches, x: f32| {
            stroke(e, t, PointerKind::Pen, Vec2::new(x, 150.5), &[], Vec2::new(x, 150.5));
        };
        // as shipped the sub tool adds a point; with Alt held it deletes one, with Shift adds one
        let n = count(&e);
        press(&mut e, &mut t, 204.0);
        assert_eq!(count(&e), n + 1);
        t.set_keys(&mut e, keys(false, true));
        press(&mut e, &mut t, 120.0);
        assert_eq!(count(&e), n, "Alt: Delete control point");
        t.set_keys(&mut e, keys(true, false));
        press(&mut e, &mut t, 261.0);
        assert_eq!(count(&e), n + 1, "Shift: Add control point");
        // Alt given Split line for the tool's kind: two lines
        let mut p = e.prefs().clone();
        p.modifier_keys.replace(Some(Kind { input: 80, output: 80, range: 0 }), modkeys::ALT, &[Process::Aux(506)]);
        e.set_prefs(p);
        t.set_keys(&mut e, keys(false, true));
        press(&mut e, &mut t, 200.3);
        assert_eq!(lines(&e), 2);
        // the sub tool's own process is untouched
        assert_eq!(e.point_process(), crate::editor::correct::POINT_PROCESS_DEFAULT);
    }

    #[test]
    fn a_fills_shift_switches_referring_to_the_other_layers() {
        let mut e = editor();
        // a closed box drawn on the first layer, filled from inside on a second, empty one
        let corners =
            [Vec2::new(100.0, 100.0), Vec2::new(300.0, 100.0), Vec2::new(300.0, 200.0), Vec2::new(100.0, 200.0)];
        let mut t = Touches::default();
        for i in 0..4 {
            stroke(&mut e, &mut t, PointerKind::Pen, corners[i], &[], corners[(i + 1) % 4]);
        }
        e.add_layer();
        assert!(e.select_tool_named("Fill"));
        // "Refer only to editing layer": the empty layer fills everywhere
        assert!(e.tools_mut().select_sub_tool(1));
        let inside = Vec2::new(200.0, 150.0);
        let fill = |e: &mut Editor, t: &mut Touches, shift: bool| {
            t.set_keys(e, keys(shift, false));
            stroke(e, t, PointerKind::Pen, inside, &[], inside);
        };
        fill(&mut e, &mut t, false);
        assert!(alpha(&e, 20, 20) > 0 && alpha(&e, 200, 150) > 0);
        assert!(e.undo());
        // with Shift (its extra "Switch referring multiple layers") the box stops it
        fill(&mut e, &mut t, true);
        assert!(alpha(&e, 200, 150) > 0);
        assert_eq!(alpha(&e, 20, 20), 0);
        // the setting itself unchanged
        assert!(matches!(
            e.tools().sub_tool().op,
            Some(craftstudiopaint_engine::optools::OpSettings::Fill(ref f)) if !f.refer_multiple
        ));
    }

    #[test]
    fn the_pointers_buttons_do_what_the_settings_say() {
        let mut e = editor();
        let mut t = Touches::default();
        let ink = craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x102030);
        // the right button: the eyedropper (as shipped), nothing drawn
        e.set_colour(ink);
        t.buttons = modkeys::RIGHT_CLICK;
        stroke(&mut e, &mut t, PointerKind::Mouse, Vec2::new(50.0, 50.0), &[], Vec2::new(90.0, 50.0));
        assert!(!e.can_undo());
        assert_ne!(e.colour().rgb_hex(), 0x102030, "the colour under it taken");
        // the middle button: nothing (no general setting)
        e.set_colour(ink);
        t.buttons = modkeys::MIDDLE_CLICK;
        stroke(&mut e, &mut t, PointerKind::Mouse, Vec2::new(50.0, 80.0), &[], Vec2::new(90.0, 80.0));
        assert!(!e.can_undo());
        assert_eq!(e.colour().rgb_hex(), 0x102030);
        // a line, then the pen's eraser end over it: rubbed out, the pencil in hand again
        t.buttons = 0;
        let pencil = e.tools().current();
        stroke(&mut e, &mut t, PointerKind::Pen, Vec2::new(50.0, 150.0), &[], Vec2::new(350.0, 150.0));
        assert!(alpha(&e, 200, 150) > 0);
        t.buttons = modkeys::TAIL_SWITCH;
        stroke(&mut e, &mut t, PointerKind::Pen, Vec2::new(200.0, 120.0), &[], Vec2::new(200.0, 180.0));
        assert_eq!(alpha(&e, 200, 150), 0, "erased");
        assert!(alpha(&e, 300, 150) > 0);
        assert_eq!(e.tools().current(), pencil);
        // the right button given the hand: a drag moves the canvas
        let mut p = e.prefs().clone();
        p.modifier_keys.replace(None, modkeys::RIGHT_CLICK, &[Process::Tool(TempTool::Hand)]);
        e.set_prefs(p);
        t.buttons = modkeys::RIGHT_CLICK;
        let before = e.to_screen().apply(Vec2::ZERO);
        stroke(&mut e, &mut t, PointerKind::Mouse, Vec2::new(50.0, 250.0), &[], Vec2::new(90.0, 250.0));
        assert!((e.to_screen().apply(Vec2::ZERO).x - before.x - 40.0).abs() < 1.0);
    }

    #[test]
    fn the_wheel_does_what_the_settings_say() {
        let mut e = editor();
        let mut t = Touches::default();
        let at = Vec2::new(200.0, 150.0);
        // as shipped: a notch away zooms in, with Shift turns the canvas
        let z = e.zoom();
        t.wheel(&mut e, at, 1.0, false);
        assert!(e.zoom() > z);
        t.wheel(&mut e, at, 1.0, true);
        assert!(e.rotation_degrees().abs() > 0.5);
        // with Ctrl held: no setting, nothing
        let z = e.zoom();
        t.set_keys(&mut e, HeldKeys { ctrl: true, ..HeldKeys::default() });
        t.wheel(&mut e, at, 1.0, false);
        assert_eq!(e.zoom(), z);
        t.set_keys(&mut e, HeldKeys::default());
        // set to scroll up and down: the canvas moves a notch's way, the zoom stays
        let mut p = e.prefs().clone();
        p.modifier_keys.replace(None, modkeys::WHEEL, &[Process::View(3)]);
        e.set_prefs(p);
        let before = e.to_screen().apply(Vec2::ZERO);
        t.wheel(&mut e, at, 1.0, false);
        let after = e.to_screen().apply(Vec2::ZERO);
        assert_eq!(e.zoom(), z);
        assert!((after.y - before.y - crate::touch::WHEEL_SCROLL).abs() < 0.5 && (after.x - before.x).abs() < 0.5);
        // set to zoom out turned away
        let mut p = e.prefs().clone();
        p.modifier_keys.replace(None, modkeys::WHEEL, &[Process::View(5)]);
        e.set_prefs(p);
        t.wheel(&mut e, at, 1.0, false);
        assert!(e.zoom() < z);
    }

    #[test]
    fn the_layer_pickers_shift_and_alt_add_and_take_layers_out() {
        let mut e = editor();
        let mut t = Touches::default();
        t.mode = ToolMode::Operation(1);
        // three layers, a dot on the first two
        let one = e.layer();
        let two = e.add_layer();
        let three = e.add_layer();
        for (id, at) in [(one, 10), (two, 50)] {
            if let Some(l) = e.document.layer_mut(id) {
                l.pixels.set_pixel(at, at, [0, 0, 0, 255]);
            }
        }
        let press = |e: &mut Editor, t: &mut Touches, keys: HeldKeys, at: u32| {
            t.set_keys(e, keys);
            let s = e.to_screen().apply(Vec2::new(at as f32 + 0.5, at as f32 + 0.5));
            t.handle(e, PointerEvent::new(1, Phase::Down, PointerKind::Mouse, s.x, s.y, 1.0, 0.0, 0.0));
            t.handle(e, PointerEvent::new(1, Phase::Up, PointerKind::Mouse, s.x, s.y, 1.0, 0.0, 0.01));
        };
        // a plain press: the layer drawn there alone
        press(&mut e, &mut t, HeldKeys::default(), 10);
        assert_eq!(e.selected_layers(), vec![one]);
        // Shift (its extra "Toggle selection (add to selection by dragging)"): added, then out again
        press(&mut e, &mut t, keys(true, false), 50);
        assert_eq!(e.selected_layers(), vec![one, two]);
        assert_eq!(e.layer(), one, "the chosen layer stays chosen");
        press(&mut e, &mut t, keys(true, false), 50);
        assert_eq!(e.selected_layers(), vec![one]);
        // Alt ("Deselect"): taken out; one not selected stays out, the last one stays
        press(&mut e, &mut t, keys(true, false), 50);
        press(&mut e, &mut t, keys(false, true), 10);
        assert_eq!(e.selected_layers(), vec![two]);
        press(&mut e, &mut t, keys(false, true), 10);
        press(&mut e, &mut t, keys(false, true), 50);
        assert_eq!(e.selected_layers(), vec![two]);
        assert!(!e.is_selected(three));
        // Shift set to "Add to selection": a layer selected stays selected
        let picker = modkeys::kind_in_hand(&e, ToolMode::Operation(1));
        let mut p = e.prefs().clone();
        p.modifier_keys.replace(picker, modkeys::SHIFT, &[Process::Aux(318)]);
        e.set_prefs(p);
        press(&mut e, &mut t, keys(true, false), 10);
        press(&mut e, &mut t, keys(true, false), 10);
        assert_eq!(e.selected_layers(), vec![one, two]);
        // Shift set to nothing: a plain press
        let mut p = e.prefs().clone();
        p.modifier_keys.replace(picker, modkeys::SHIFT, &[Process::Off]);
        e.set_prefs(p);
        press(&mut e, &mut t, keys(true, false), 50);
        assert_eq!(e.selected_layers(), vec![two]);
    }
}
