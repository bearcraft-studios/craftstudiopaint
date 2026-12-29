//! What the modifier keys' settings make of a press beyond the selections' and the object tool's
//! Shift and Alt: a drawing sub tool's straight line, the control point tool's processes, a fill's
//! "refer multiple" switched, the layer picker's layers added or taken out, the eraser taken for
//! the moment.

use craftstudiopaint_engine::document::LayerKind;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::Ruler;
use craftstudiopaint_engine::vector;

use super::Editor;
use super::figures::IN_HAND;
use super::rulers::LINEAR;
use crate::modkeys::ToolRef;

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

    /// The eraser taken in hand for the moment (a pen's tail switch, as shipped): what to go back
    /// to (none: the eraser already was, or there is none).
    pub fn eraser_for_now(&mut self) -> Option<ToolBack> {
        self.tool_for_now(&ToolRef { tool: "Eraser".to_owned(), group: None, sub: None })
    }

    /// The tool set's tool, group or sub tool `r` taken in hand for the moment (Modifier Key
    /// Settings' "Change tool temporarily"): a tool with the group and sub tool it last had, a
    /// group with its sub tool. What to go back to; none when there is no such tool, group or sub
    /// tool, or it already is in hand.
    pub fn tool_for_now(&mut self, r: &ToolRef) -> Option<ToolBack> {
        let target = self.tools.find(&r.tool)?;
        let t = self.tools.tools.get(target)?;
        let (group, sub) = match (r.group.as_deref(), r.sub.as_deref()) {
            (Some(group), Some(sub)) => t.place_of(group, sub).map(|(g, s)| (Some(g), Some(s)))?,
            (Some(group), None) => (Some(t.groups.iter().position(|g| g.name == group)?), None),
            (None, _) => (None, None),
        };
        let now_group = group.unwrap_or(t.selected);
        let back = ToolBack {
            tool: self.tools.current(),
            target,
            group: t.selected,
            sub: t.groups.get(now_group).map(|g| (now_group, g.selected)),
        };
        let unchanged = back.tool == target
            && now_group == back.group
            && sub.is_none_or(|s| back.sub.is_some_and(|(_, was)| was == s));
        if unchanged {
            return None;
        }
        let tools = self.tools_mut();
        tools.select_tool(target);
        if let Some(g) = group {
            tools.select_group(g);
        }
        if let Some(s) = sub {
            tools.select_sub_tool(s);
        }
        Some(back)
    }

    /// Back to the tool in hand before a tool taken for the moment, the tool taken left with the
    /// group and sub tool it had (GUESS: the reference's palettes after it not read).
    pub fn tool_back(&mut self, back: ToolBack) {
        if let Some(t) = self.tools.tools.get_mut(back.target) {
            if back.group < t.groups.len() {
                t.selected = back.group;
            }
            if let Some((g, s)) = back.sub
                && let Some(g) = t.groups.get_mut(g)
                && s < g.sub_tools.len()
            {
                g.selected = s;
            }
        }
        if back.tool != self.tools.current() {
            self.tools_mut().select_tool(back.tool);
        } else {
            self.changed();
        }
    }
}

/// What a tool taken for the moment changed, to go back to: the tool in hand, and the tool taken's
/// group and that group's sub tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolBack {
    tool: usize,
    target: usize,
    group: usize,
    sub: Option<(usize, usize)>,
}

impl Editor {
    /// A selection tool's extra "Interlock selection and image" (the selection tools' Ctrl as
    /// shipped) pressed at screen point `at`: with something selected the drag moves the selection
    /// with the chosen layer's pixels under it (the pixels lifted as a transform lifts them),
    /// wherever it starts (read: the move is started without the press's place). Returns the
    /// press's canvas point; none when the tool in hand isn't a selection tool, nothing is selected
    /// or the layer can't be moved (a new selection is then made as usual).
    pub fn interlock_begin(&mut self, at: Vec2) -> Option<Vec2> {
        use craftstudiopaint_engine::optools::{FillKind, OpSettings};
        let selecting = match self.tools.op() {
            Some(OpSettings::Select(_)) => true,
            Some(OpSettings::Fill(f)) => f.kind == FillKind::Select,
            _ => false,
        };
        if !selecting || self.transform.is_some() {
            return None;
        }
        let p = self.screen_to_canvas(at)?;
        (self.selection.is_some() && self.transform_begin((false, false))).then_some(p)
    }

    /// The interlocked drag at screen point `at`, from canvas point `from` (its press): the
    /// selection and its pixels follow the pointer by whole pixels (GUESS: kept crisp, as a layer
    /// moved).
    pub fn interlock_to(&mut self, from: Vec2, at: Vec2) {
        if let Some(p) = self.screen_to_canvas(at) {
            let d = p - from;
            self.transform_set(|placement, _, _| placement.offset = Vec2::new(d.x.round(), d.y.round()));
        }
    }

    /// The interlocked drag let go: the pixels laid where they were dragged and the selection with
    /// them, as one undo step (nothing when they weren't moved).
    pub fn interlock_end(&mut self) {
        self.transform_commit();
    }

    /// The interlocked drag called off: the layer as it was.
    pub fn interlock_cancel(&mut self) {
        self.transform_cancel();
    }
}

/// The canvas menu's lines that work where its press was (the object tool's menus): a line's
/// control points and the perspective ruler's points and guides, within the object tool's reach.
impl Editor {
    /// The chosen vector layer's line under screen point `at` and, if any, its control point
    /// there.
    fn menu_line_at(&self, at: Vec2) -> Option<(usize, Option<usize>)> {
        let p = self.screen_to_canvas(at)?;
        let screen = self.handle_reach();
        let l = self.document.layer(self.layer).filter(|l| l.kind == LayerKind::Vector && l.visible && !l.fixed())?;
        let line = vector::line_at(&l.strokes, p.x, p.y, screen / self.zoom().max(1e-3))?;
        let s = l.strokes.get(line)?;
        let m = self.to_screen();
        let k = s
            .controls()
            .into_iter()
            .enumerate()
            .filter_map(|(k, c)| s.path.get(c).map(|q| (k, m.apply(Vec2::new(q.x, q.y)).distance(at))))
            .filter(|(_, d)| *d <= screen)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k);
        Some((line, k))
    }

    /// Whether control point process `process` (1 add, 2 delete, 3 switch corner, 6 split line:
    /// the control point tool's numbers) would change the line under screen point `at`.
    pub fn menu_point_can(&self, at: Vec2, process: u8) -> bool {
        let Some((line, k)) = self.menu_line_at(at) else { return false };
        let Some(s) = self.document.layer(self.layer).and_then(|l| l.strokes.get(line)) else { return false };
        match process {
            1 => self.screen_to_canvas(at).is_some_and(|p| s.with_control_added(p.x, p.y).is_some()),
            2 => k.is_some_and(|k| s.with_control_removed(k).is_some()),
            3 => k.is_some_and(|k| s.with_corner_switched(k) != **s),
            6 => k.is_some_and(|k| s.split_at(k).is_some()),
            _ => false,
        }
    }

    /// Control point process `process` done at screen point `at`, as the control point tool's
    /// press with it does (one step); the lines picked stay on the same lines, a split line's two
    /// parts both picked.
    pub fn menu_point(&mut self, at: Vec2, process: u8) -> bool {
        if !self.menu_point_can(at, process) {
            return false;
        }
        let Some((line, _)) = self.menu_line_at(at) else { return false };
        let count = |e: &Editor| e.document.layer(e.layer).map_or(0, |l| l.strokes.len());
        let before = count(self);
        if !self.point_press_as(at, Some(process)) {
            return false;
        }
        let added = count(self).saturating_sub(before);
        let layer = self.layer;
        if let Some(p) = self.picked.as_mut().filter(|p| p.layer == layer) {
            let had = p.lines.contains(&line);
            for i in &mut p.lines {
                if *i > line {
                    *i += added;
                }
            }
            if had && added > 0 {
                p.lines.extend((1..=added).map(|k| line + k));
            }
            p.point = None;
        }
        true
    }

    /// The chosen layer's perspective ruler's vanishing point and guide under screen point `at`.
    fn menu_perspective_at(&self, at: Vec2) -> (Option<usize>, Option<usize>) {
        let reach = self.handle_reach();
        let m = self.to_screen();
        let Some(Ruler::Perspective { points, guides, .. }) = self
            .document
            .layer(self.layer)
            .and_then(|l| l.rulers.iter().find(|r| matches!(r, Ruler::Perspective { .. })))
        else {
            return (None, None);
        };
        let point = points.iter().position(|q| m.apply(*q).distance(at) <= reach);
        // on a guide's ray from its vanishing point (a press on the point is the point's)
        let guide = guides.iter().position(|(k, g)| {
            let Some(vp) = points.get(usize::from(*k)) else { return false };
            let (a, b) = (m.apply(*vp), m.apply(*g));
            let d = b - a;
            let len2 = d.x * d.x + d.y * d.y;
            let t = ((at - a).x * d.x + (at - a).y * d.y) / len2.max(1e-6);
            len2 >= 1e-6 && t >= 0.0 && (a + d * t).distance(at) <= reach
        });
        (point, guide.filter(|_| point.is_none()))
    }

    /// Whether a press at screen point `at` is on the chosen layer's perspective ruler: a
    /// vanishing point, a guide or one of the object tool's handles for it.
    pub fn menu_on_perspective(&self, at: Vec2) -> bool {
        let reach = self.handle_reach();
        let near = |q: &Vec2| q.distance(at) <= reach;
        let h = self.perspective_handles();
        let (point, guide) = self.menu_perspective_at(at);
        point.is_some()
            || guide.is_some()
            || h.points.iter().any(near)
            || h.mover.as_ref().is_some_and(near)
            || h.guides.iter().any(|(c, dots, diamond)| near(c) || dots.iter().any(near) || near(diamond))
            || h.level.as_ref().is_some_and(|(c, dots)| near(c) || dots.iter().any(near))
    }

    /// Whether perspective ruler process `process` (1 delete vanishing point, 2 add guide, 3
    /// delete guide, 4 fix vanishing point, 5 infinitize: the ruler tool's numbers; then the
    /// menu's own: 6 enable snapping to vanishing point, 7 fix eye level, 8 horizontalize eye
    /// level, 9 add vanishing point) has something to act on: under screen point `at`, the picked
    /// points (2, 6) or the ruler (7 to 9).
    pub fn menu_perspective_can(&self, at: Vec2, process: u8) -> bool {
        let (point, guide) = self.menu_perspective_at(at);
        match process {
            1 | 4 | 5 => point.is_some(),
            3 => guide.is_some(),
            2 => !self.perspective_picked_points().is_empty(),
            6 => self.perspective_snap_state().is_some(),
            7..=9 => self.perspective_level_fixed().is_some(),
            _ => false,
        }
    }

    /// Perspective ruler process `process` done at screen point `at`, as the ruler tool's press
    /// with it does, or the menu's own line (one step "Perspective ruler").
    pub fn menu_perspective(&mut self, at: Vec2, process: u8) -> bool {
        if !self.menu_perspective_can(at, process) {
            return false;
        }
        match process {
            1 | 3 => self.perspective_take_away(at, process == 1),
            2 => self.perspective_add_guide(at),
            6 => self.perspective_snap_switch(),
            7 => self.perspective_fix_level(),
            8 => self.perspective_horizontalize(),
            9 => self.perspective_add_point(at),
            _ => self.perspective_point_switch(at, process == 4),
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
        // (a finger's press as a pen's: the edge keyboard's keys)
        for kind in [PointerKind::Pen, PointerKind::Touch, PointerKind::Mouse] {
            let mut e = editor();
            // a closed box drawn on the first layer, filled from inside on a second, empty one
            let corners =
                [Vec2::new(100.0, 100.0), Vec2::new(300.0, 100.0), Vec2::new(300.0, 200.0), Vec2::new(100.0, 200.0)];
            let mut t = Touches::default();
            for i in 0..4 {
                stroke(&mut e, &mut t, kind, corners[i], &[], corners[(i + 1) % 4]);
            }
            e.add_layer();
            assert!(e.select_tool_named("Fill"));
            // "Refer only to editing layer": the empty layer fills everywhere
            assert!(e.tools_mut().select_sub_tool(1));
            let inside = Vec2::new(200.0, 150.0);
            let fill = |e: &mut Editor, t: &mut Touches, shift: bool| {
                t.set_keys(e, keys(shift, false));
                stroke(e, t, kind, inside, &[], inside);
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
    fn a_tool_sets_sub_tool_taken_for_the_moment_draws_and_everything_goes_back() {
        let mut e = editor();
        let mut t = Touches::default();
        // a line with the pencil in hand
        let pencil = e.tools().current();
        let group = e.tools().tool().map_or(0, |t| t.selected);
        let sub = e.tools().group().map_or(0, |g| g.selected);
        stroke(&mut e, &mut t, PointerKind::Pen, Vec2::new(50.0, 150.0), &[], Vec2::new(350.0, 150.0));
        assert!(alpha(&e, 200, 150) > 0);
        // the eraser tool's second sub tool chosen in it; Alt given its first, the hard one (read:
        // any sub tool), for the pencil's kind
        let eraser = e.tools().find("Eraser").expect("the eraser tool");
        e.tools_mut().tools[eraser].groups[0].selected = 1;
        let (g, s) = {
            let g = &e.tools().tools[eraser].groups[0];
            (g.name.clone(), g.sub_tools[0].name.clone())
        };
        let was = (e.tools().tools[eraser].selected, 1);
        let mut p = e.prefs().clone();
        let r = crate::modkeys::ToolRef { tool: "Eraser".into(), group: Some(g), sub: Some(s.clone()) };
        let named = p.modifier_keys.intern(r).expect("kept");
        let kind = modkeys::kind_in_hand(&e, ToolMode::Draw);
        p.modifier_keys.replace(kind, modkeys::ALT, &[Process::Tool(named)]);
        e.set_prefs(p);
        // Alt and a stroke across the line: rubbed out with it, then the pencil in hand again, the
        // eraser's own choice as it was
        t.set_keys(&mut e, keys(false, true));
        let s0 = Vec2::new(200.0, 120.0);
        let m = e.to_screen();
        let down = m.apply(s0);
        t.handle(&mut e, PointerEvent::new(1, Phase::Down, PointerKind::Pen, down.x, down.y, 1.0, 0.0, 0.0));
        assert_eq!(e.tools().current(), eraser);
        assert_eq!(e.tools().sub_tool().name, s, "the sub tool taken");
        for k in 1..=20 {
            let p = m.apply(s0.lerp(Vec2::new(200.0, 180.0), k as f32 / 20.0));
            t.handle(&mut e, PointerEvent::new(1, Phase::Move, PointerKind::Pen, p.x, p.y, 1.0, 0.0, 0.01 * k as f64));
        }
        let up = m.apply(Vec2::new(200.0, 180.0));
        t.handle(&mut e, PointerEvent::new(1, Phase::Up, PointerKind::Pen, up.x, up.y, 1.0, 0.0, 0.3));
        assert_eq!(alpha(&e, 200, 150), 0, "erased");
        assert!(alpha(&e, 300, 150) > 0);
        assert_eq!(e.tools().current(), pencil);
        assert_eq!(
            (e.tools().tool().map(|t| t.selected), e.tools().group().map(|g| g.selected)),
            (Some(group), Some(sub))
        );
        assert_eq!((e.tools().tools[eraser].selected, e.tools().tools[eraser].groups[0].selected), was);
        // a sub tool of the tool in hand: taken and given back the same way
        let other = (sub + 1) % e.tools().group().map_or(1, |g| g.sub_tools.len());
        let mine = crate::modkeys::ToolRef {
            tool: e.tools().tool().map(|t| t.name.clone()).unwrap_or_default(),
            group: e.tools().group().map(|g| g.name.clone()),
            sub: e.tools().group().map(|g| g.sub_tools[other].name.clone()),
        };
        let back = e.tool_for_now(&mine).expect("changed");
        assert_eq!(e.tools().group().map(|g| g.selected), Some(other));
        e.tool_back(back);
        assert_eq!(e.tools().group().map(|g| g.selected), Some(sub));
        // one that isn't there: nothing taken, the press the tool in hand's
        let gone = crate::modkeys::ToolRef { tool: "Eraser".into(), group: Some("No such group".into()), sub: None };
        assert_eq!(e.tool_for_now(&gone), None);
        assert_eq!(e.tool_for_now(&crate::modkeys::ToolRef { tool: "Nothing".into(), group: None, sub: None }), None);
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
