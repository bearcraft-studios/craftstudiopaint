//! The object tool's picks on a perspective ruler, and the canvas menu's lines that act on the
//! ruler as a whole or on what is picked: Add guide (a guide through the menu's press to each
//! picked vanishing point), Add vanishing point (an extra point at the press), Enable snapping to
//! vanishing point (the picked points' snapping switched), Fix eye level (a switch) and
//! Horizontalize eye level.

use craftstudiopaint_engine::document::LayerId;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::Ruler;

use super::Editor;

/// The vanishing points and guides of a layer's perspective ruler the object tool picked (their
/// places in the ruler).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PerspectivePicks {
    layer: LayerId,
    points: Vec<usize>,
    guides: Vec<usize>,
}

/// What an object tool press on a perspective ruler landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PerspectivePick {
    Point(usize),
    Guide(usize),
}

/// The undo step's name for the ruler's changes made from the menu (ours, as the ruler tool's).
const STEP: &str = "Perspective ruler";

impl Editor {
    /// The chosen layer's perspective ruler.
    fn chosen_perspective(&self) -> Option<&Ruler> {
        self.document.layer(self.layer).and_then(|l| l.rulers.iter().find(|r| matches!(r, Ruler::Perspective { .. })))
    }

    /// An object tool press on a vanishing point or a guide picks it: alone, unless it is picked
    /// already (the others stay picked) or Shift is held (it is added).
    pub(super) fn perspective_pick(&mut self, what: PerspectivePick) {
        let layer = self.layer;
        let shift = self.held.0;
        let picks = self.perspective_picks.get_or_insert_with(|| PerspectivePicks {
            layer,
            points: Vec::new(),
            guides: Vec::new(),
        });
        if picks.layer != layer {
            *picks = PerspectivePicks { layer, points: Vec::new(), guides: Vec::new() };
        }
        let (list, i) = match what {
            PerspectivePick::Point(k) => (&picks.points, k),
            PerspectivePick::Guide(g) => (&picks.guides, g),
        };
        let had = list.contains(&i);
        if !had && !shift {
            picks.points.clear();
            picks.guides.clear();
        }
        let list = match what {
            PerspectivePick::Point(_) => &mut picks.points,
            PerspectivePick::Guide(_) => &mut picks.guides,
        };
        if !list.contains(&i) {
            list.push(i);
        }
        self.mark_changed();
    }

    /// The perspective ruler's picks let go (a press with the object tool elsewhere).
    pub(super) fn perspective_unpick(&mut self) {
        if self.perspective_picks.take().is_some() {
            self.mark_changed();
        }
    }

    /// The chosen layer's perspective ruler's picked vanishing points and guides (those still
    /// there).
    pub fn perspective_picked(&self) -> (Vec<usize>, Vec<usize>) {
        let (Some(p), Some(Ruler::Perspective { points, guides, .. })) =
            (self.perspective_picks.as_ref().filter(|p| p.layer == self.layer), self.chosen_perspective())
        else {
            return (Vec::new(), Vec::new());
        };
        let mut pts: Vec<usize> = p.points.iter().copied().filter(|k| *k < points.len()).collect();
        let gds: Vec<usize> = p.guides.iter().copied().filter(|g| *g < guides.len()).collect();
        pts.sort_unstable();
        (pts, gds)
    }

    /// The vanishing points the picks reach: those picked and those whose guides are picked.
    pub fn perspective_picked_points(&self) -> Vec<usize> {
        let (mut pts, gds) = self.perspective_picked();
        if let Some(Ruler::Perspective { points, guides, .. }) = self.chosen_perspective() {
            pts.extend(
                gds.iter().filter_map(|g| guides.get(*g)).map(|(k, _)| usize::from(*k)).filter(|k| *k < points.len()),
            );
        }
        pts.sort_unstable();
        pts.dedup();
        pts
    }

    /// Enable snapping to vanishing point's state: none with no point picked (the line greyed),
    /// else whether every picked point snaps (the line ticked).
    pub fn perspective_snap_state(&self) -> Option<bool> {
        let r = self.chosen_perspective()?;
        let pts = self.perspective_picked_points();
        (!pts.is_empty()).then(|| pts.iter().all(|k| r.point_flags(*k).is_some_and(|f| f.snap)))
    }

    /// Enable snapping to vanishing point: the picked points' snapping switched (all on, unless
    /// all were on: then all off); one step.
    pub fn perspective_snap_switch(&mut self) -> bool {
        let (Some(state), Some(r)) = (self.perspective_snap_state(), self.chosen_perspective().cloned()) else {
            return false;
        };
        let changed =
            self.perspective_picked_points().into_iter().fold(r, |r, k| r.with_point_flags(k, |f| f.snap = !state));
        self.perspective_replace(changed, STEP)
    }

    /// Add guide from the canvas menu opened at screen point `at`: a guide through that point to
    /// each picked vanishing point; one step.
    pub fn perspective_add_guide(&mut self, at: Vec2) -> bool {
        let pts = self.perspective_picked_points();
        let (Some(p), Some(r)) = (self.screen_to_canvas(at), self.chosen_perspective().cloned()) else { return false };
        if pts.is_empty() {
            return false;
        }
        let mut out = r;
        if let Ruler::Perspective { guides, .. } = &mut out {
            guides.extend(pts.iter().map(|k| (*k as u8, p)));
        }
        self.perspective_replace(out, STEP)
    }

    /// Fix eye level's state: none without a perspective ruler on the chosen layer.
    pub fn perspective_level_fixed(&self) -> Option<bool> {
        self.chosen_perspective().map(Ruler::level_fixed)
    }

    /// Fix eye level switched; one step.
    pub fn perspective_fix_level(&mut self) -> bool {
        let Some(r) = self.chosen_perspective().cloned() else { return false };
        let on = !r.level_fixed();
        self.perspective_replace(r.with_level_fixed(on), STEP)
    }

    /// Horizontalize eye level: the ruler turned so its eye level lies level (see
    /// [`Ruler::horizontalized`]); one step when it changed.
    pub fn perspective_horizontalize(&mut self) -> bool {
        let Some(r) = self.chosen_perspective().cloned() else { return false };
        self.perspective_replace(r.horizontalized(), STEP)
    }

    /// Add vanishing point from the canvas menu opened at screen point `at`: an extra point there
    /// (the ruler's type unchanged) with two guides toward the cross that moves the whole ruler,
    /// turned 10° either way (see [`Ruler::with_extra_point`]); one step.
    pub fn perspective_add_point(&mut self, at: Vec2) -> bool {
        let (Some(p), Some(r)) = (self.screen_to_canvas(at), self.chosen_perspective().cloned()) else { return false };
        // the cross's place on the canvas (ours sits a set way off the eye level's handle)
        let toward = self
            .perspective_handles()
            .mover
            .and_then(|m| self.screen_to_canvas(m))
            .or_else(|| r.level_handle())
            .unwrap_or(p);
        self.perspective_replace(r.with_extra_point(p, toward), STEP)
    }

    /// Whether a vanishing point or a guide of the chosen layer's perspective ruler is picked
    /// (Edit › Delete then takes nothing).
    pub fn perspective_has_picks(&self) -> bool {
        let (points, guides) = self.perspective_picked();
        !points.is_empty() || !guides.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use craftstudiopaint_engine::document::Document;
    use craftstudiopaint_engine::geom::Vec2;
    use craftstudiopaint_engine::rulers::Ruler;

    use super::PerspectivePick;
    use crate::editor::{Editor, Viewport};

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(1600, 1200, 72));
        e.set_viewport(Viewport { width: 800.0, height: 600.0, density: 1.0, insets: [0.0; 4] });
        e.fit();
        e
    }

    fn ruler(e: &Editor) -> Ruler {
        e.chosen_perspective().cloned().expect("a perspective ruler")
    }

    #[test]
    fn tools9_picks_go_alone_unless_picked_already_or_added_with_shift() {
        let mut e = editor();
        assert!(e.create_perspective(2, true));
        assert_eq!(e.perspective_snap_state(), None, "nothing picked: greyed");
        e.perspective_pick(PerspectivePick::Point(0));
        e.perspective_pick(PerspectivePick::Point(1));
        assert_eq!(e.perspective_picked(), (vec![1], vec![]));
        // a guide picked reaches its point
        e.perspective_pick(PerspectivePick::Guide(0));
        assert_eq!(e.perspective_picked(), (vec![], vec![0]));
        assert_eq!(e.perspective_picked_points(), vec![0]);
        // Shift adds
        e.held.0 = true;
        e.perspective_pick(PerspectivePick::Point(1));
        assert_eq!(e.perspective_picked_points(), vec![0, 1]);
        e.held.0 = false;
        // one picked already: the others stay
        e.perspective_pick(PerspectivePick::Point(1));
        assert_eq!(e.perspective_picked_points(), vec![0, 1]);
        e.perspective_unpick();
        assert!(e.perspective_picked_points().is_empty());
    }

    #[test]
    fn tools9_snapping_and_guides_act_on_the_picked_points() {
        let mut e = editor();
        assert!(e.create_perspective(2, true));
        e.perspective_pick(PerspectivePick::Point(1));
        assert_eq!(e.perspective_snap_state(), Some(true));
        let steps = e.history.done();
        assert!(e.perspective_snap_switch());
        assert_eq!(e.history.done(), steps + 1, "one step");
        let r = ruler(&e);
        assert!(r.point_flags(0).is_some_and(|f| f.snap), "the other point keeps snapping");
        assert!(r.point_flags(1).is_some_and(|f| !f.snap));
        assert_eq!(e.perspective_snap_state(), Some(false));
        // two picked, one off: all on
        e.held.0 = true;
        e.perspective_pick(PerspectivePick::Point(0));
        e.held.0 = false;
        assert_eq!(e.perspective_snap_state(), Some(false));
        assert!(e.perspective_snap_switch());
        assert!(ruler(&e).point_flags(1).is_some_and(|f| f.snap));
        // Add guide: through the menu's press to each picked point
        let Ruler::Perspective { guides: before, .. } = ruler(&e) else { panic!() };
        let at = e.to_screen().apply(Vec2::new(700.0, 900.0));
        assert!(e.perspective_add_guide(at));
        let Ruler::Perspective { guides, .. } = ruler(&e) else { panic!() };
        assert_eq!(guides.len(), before.len() + 2);
        for (k, g) in guides.iter().skip(before.len()) {
            assert!(g.distance(Vec2::new(700.0, 900.0)) < 0.01 && *k < 2, "{k} {g:?}");
        }
        // nothing picked: neither acts
        e.perspective_unpick();
        assert!(!e.perspective_snap_switch() && !e.perspective_add_guide(at));
    }

    #[test]
    fn tools9_fix_eye_level_switches_and_horizontalize_levels_it() {
        let mut e = editor();
        assert_eq!(e.perspective_level_fixed(), None);
        assert!(e.create_perspective(2, true));
        assert_eq!(e.perspective_level_fixed(), Some(false));
        assert!(e.perspective_fix_level());
        assert_eq!(e.perspective_level_fixed(), Some(true));
        assert!(e.perspective_fix_level());
        assert_eq!(e.perspective_level_fixed(), Some(false));
        // level already: nothing to do
        assert!(!e.perspective_horizontalize());
        let tilted = ruler(&e).with_point_moved(1, Vec2::new(1600.0, 800.0));
        assert!(e.perspective_add(tilted, true));
        assert!(e.perspective_horizontalize());
        let Ruler::Perspective { points, .. } = ruler(&e) else { panic!() };
        assert!((points[0].y - points[1].y).abs() < 1e-3, "{points:?}");
    }
}
