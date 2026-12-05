//! View › Grid: lines over the canvas from its start point (the top left corner at first), a main
//! line every grid size and division lines between them. Each document keeps its own grid.

use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::Ruler;

use super::Editor;
use super::rulers::{AIM_REACH, SNAP_REACH};

/// Millimetres in an inch.
pub const MM_PER_INCH: f32 = 25.4;
/// Most lines drawn along one side, however large the canvas.
const MOST_LINES: u32 = 4096;
/// Most divisions of a main square's side (ours: not measured).
pub const MOST_DIVISIONS: u32 = 100;

/// Where the grid starts (View › Grid/Ruler Bar Settings...'s start point: the top left at first,
/// measured): a main line runs through it each way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridOrigin {
    #[default]
    TopLeft,
    TopRight,
    Centre,
    BottomLeft,
    BottomRight,
    /// At [`Grid::custom`], in canvas pixels from the top left corner.
    Custom,
}

impl GridOrigin {
    /// The six in the dialog's order.
    pub const ALL: [GridOrigin; 6] = [
        GridOrigin::TopLeft,
        GridOrigin::TopRight,
        GridOrigin::Centre,
        GridOrigin::BottomLeft,
        GridOrigin::BottomRight,
        GridOrigin::Custom,
    ];
}

/// A document's grid: shown or not, its size and divisions (10.00 mm and 4 at first) and where it
/// starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub shown: bool,
    /// A main square's side in millimetres.
    pub size_mm: f32,
    /// The parts each main square's side is divided into.
    pub divisions: u32,
    pub origin: GridOrigin,
    /// The custom start point, canvas pixels across and down (0, 0 at first, measured).
    pub custom: (f32, f32),
}

impl Default for Grid {
    fn default() -> Grid {
        Grid { shown: false, size_mm: 10.0, divisions: 4, origin: GridOrigin::TopLeft, custom: (0.0, 0.0) }
    }
}

/// One line of the grid: down the canvas (`down`, at x = `at`) or across it (at y = `at`), in
/// canvas pixels; `main` for the grid size's lines, otherwise a division.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLine {
    pub down: bool,
    pub at: f32,
    pub main: bool,
}

impl Grid {
    /// A main square's side in canvas pixels at `dpi`.
    pub fn step_px(&self, dpi: u32) -> f32 {
        self.size_mm * dpi.max(1) as f32 / MM_PER_INCH
    }

    /// The start point on a `width` x `height` canvas, in canvas pixels.
    pub fn start(&self, width: u32, height: u32) -> (f32, f32) {
        let (w, h) = (width as f32, height as f32);
        match self.origin {
            GridOrigin::TopLeft => (0.0, 0.0),
            GridOrigin::TopRight => (w, 0.0),
            GridOrigin::Centre => (w / 2.0, h / 2.0),
            GridOrigin::BottomLeft => (0.0, h),
            GridOrigin::BottomRight => (w, h),
            GridOrigin::Custom => self.custom,
        }
    }

    /// The lines over a `width` x `height` canvas at `dpi`, both ways from the start point to the
    /// canvas's edges. Lines closer than `min_gap` canvas pixels are left out: the divisions
    /// first, then the main lines too.
    pub fn lines(&self, width: u32, height: u32, dpi: u32, min_gap: f32) -> Vec<GridLine> {
        let step = self.step_px(dpi);
        let parts = self.divisions.max(1);
        let sub = step / parts as f32;
        if !step.is_finite() || step <= 0.0 {
            return Vec::new();
        }
        let (each, every) = if sub >= min_gap {
            (sub, parts)
        } else if step >= min_gap {
            (step, 1)
        } else {
            return Vec::new();
        };
        let start = self.start(width, height);
        let mut out = Vec::new();
        for (down, len, o) in [(true, width, start.0), (false, height, start.1)] {
            let o = if o.is_finite() { o } else { 0.0 };
            let first = ((-1e-3 - o) / each).ceil().max(-(i32::MAX as f32) / 2.0) as i64;
            let last = ((len as f32 + 1e-3 - o) / each).floor().min(i32::MAX as f32 / 2.0) as i64;
            let last = last.min(first + i64::from(MOST_LINES));
            out.extend((first..=last).map(|k| GridLine {
                down,
                at: o + k as f32 * each,
                main: k.rem_euclid(i64::from(every)) == 0,
            }));
        }
        out
    }
}

impl Editor {
    /// The document's grid (View › Grid).
    pub fn grid(&self) -> Grid {
        self.grid
    }

    /// Takes the grid's settings (View › Grid/Ruler Bar Settings...), shown or hidden as it was;
    /// the document itself is untouched. A size that isn't a positive number is left as it was.
    pub fn set_grid(&mut self, g: Grid) {
        let size_mm = if g.size_mm.is_finite() && g.size_mm > 0.0 { g.size_mm } else { self.grid.size_mm };
        let side = craftstudiopaint_engine::document::MAX_SIDE as f32;
        let clean = |v: f32| if v.is_finite() { v.clamp(-side, side) } else { 0.0 };
        self.grid = Grid {
            shown: self.grid.shown,
            size_mm,
            divisions: g.divisions.clamp(1, MOST_DIVISIONS),
            origin: g.origin,
            custom: (clean(g.custom.0), clean(g.custom.1)),
        };
        self.mark_changed();
    }

    /// Shows or hides the grid; the document itself is untouched.
    pub fn set_grid_shown(&mut self, on: bool) {
        self.grid.shown = on;
        self.mark_changed();
    }

    /// The grid's lines to draw, none while it is hidden; lines closer than `min_gap` canvas
    /// pixels left out.
    pub fn grid_lines(&self, min_gap: f32) -> Vec<GridLine> {
        if !self.grid.shown {
            return Vec::new();
        }
        let (w, h) = self.canvas_size();
        self.grid.lines(w, h, self.document().dpi, min_gap)
    }

    /// Whether strokes snap to the grid (View › Snap › Snap to grid, off at first), shown or not.
    pub fn snap_grid(&self) -> bool {
        self.snap_grid
    }

    pub fn set_snap_grid(&mut self, on: bool) {
        self.snap_grid = on;
        self.mark_changed();
    }

    /// The grid line a stroke from screen point `start` heading to `now` follows: the nearest line
    /// across or down (divisions too), whichever way it heads more, as it shows on the screen;
    /// `Some(None)` when that line is farther than a ruler's reach (the stroke goes free), `None`
    /// until the stroke has gone [`AIM_REACH`].
    pub(super) fn grid_way(&self, start: Vec2, now: Vec2) -> Option<Option<Ruler>> {
        let density = self.viewport.density.max(0.1);
        if (now - start).length() < AIM_REACH * density {
            return None;
        }
        let m = self.to_screen();
        let Some(back) = m.inverse() else { return Some(None) };
        let (s, n) = (back.apply(start), back.apply(now));
        let gap = self.grid.step_px(self.document().dpi) / self.grid.divisions.max(1) as f32;
        let (w, h) = self.canvas_size();
        let (ox, oy) = self.grid.start(w, h);
        let near = |v: f32, o: f32| o + ((v - o) / gap).round() * gap;
        let (a, b) = if (n.x - s.x).abs() >= (n.y - s.y).abs() {
            (Vec2::new(s.x, near(s.y, oy)), Vec2::new(s.x + 100.0, near(s.y, oy)))
        } else {
            (Vec2::new(near(s.x, ox), s.y), Vec2::new(near(s.x, ox), s.y + 100.0))
        };
        let (a, b) = (m.apply(a), m.apply(b));
        Some(((a - start).length() <= SNAP_REACH * density).then_some(Ruler::Line { a, b }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{PenState, Viewport};
    use craftstudiopaint_engine::document::Document;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(400, 300, 72));
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e.reset_display();
        e
    }

    fn stroke(e: &mut Editor, pts: &[Vec2]) {
        let mut t = 0.0;
        e.stroke_begin(pts[0], PenState::new(1.0, t));
        for p in &pts[1..] {
            t += 0.01;
            e.stroke_to(*p, PenState::new(1.0, t));
        }
        e.stroke_end();
        e.flush();
    }

    /// Whether any paint lies within 2 px of canvas point (x, y).
    fn painted(e: &Editor, x: f32, y: f32) -> bool {
        let px = &e.document().layer(e.layer()).unwrap().pixels;
        (-2i32..=2).any(|dy| (-2i32..=2).any(|dx| px.pixel((x as i32 + dx) as u32, (y as i32 + dy) as u32)[3] > 0))
    }

    #[test]
    fn strokes_follow_the_nearest_grid_line_the_way_they_head_with_snapping_on() {
        let mut e = editor();
        assert!(!e.snap_grid());
        let m = e.to_screen();
        let at = |x: f32, y: f32| m.apply(Vec2::new(x, y));
        // the divisions 7.087 px apart: from (100, 30) heading right, the line at y = 28.35
        e.set_snap_grid(true);
        assert_eq!(e.grid_way(at(100.0, 30.0), at(100.5, 30.0)), None);
        let Some(Some(Ruler::Line { a, b })) = e.grid_way(at(100.0, 30.0), at(140.0, 34.0)) else { panic!("a line") };
        let back = m.inverse().unwrap();
        let (a, b) = (back.apply(a), back.apply(b));
        assert!((a.y - 28.346).abs() < 1e-2 && (b.y - 28.346).abs() < 1e-2 && (a.x - 100.0).abs() < 1e-2);
        // heading down: the line at x = 99.21
        let Some(Some(Ruler::Line { a, .. })) = e.grid_way(at(100.0, 30.0), at(103.0, 70.0)) else { panic!("a line") };
        assert!((back.apply(a).x - 99.213).abs() < 1e-2);
        // a wavy stroke heading right is drawn along y = 28.35, not where the pen went
        stroke(&mut e, &[at(100.0, 30.0), at(150.0, 45.0), at(200.0, 12.0), at(250.0, 36.0)]);
        assert!(painted(&e, 175.0, 28.35) && painted(&e, 240.0, 28.35));
        assert!(!painted(&e, 150.0, 45.0) && !painted(&e, 200.0, 12.0));
        assert!(e.undo());
        // snapping off, the same stroke goes where the pen went; the grid need not show
        assert!(!e.grid().shown);
        e.set_snap_grid(false);
        stroke(&mut e, &[at(100.0, 30.0), at(150.0, 45.0), at(200.0, 60.0)]);
        assert!(painted(&e, 150.0, 45.0));
    }

    #[test]
    fn the_grid_is_ten_millimetres_in_four_parts_from_the_top_left_corner() {
        let g = Grid::default();
        assert!(!g.shown);
        assert!((g.step_px(72) - 28.346).abs() < 1e-3);
        assert!((g.step_px(350) - 137.795).abs() < 1e-3);
        // 100 x 60 at 72 dpi: a division every 7.087 px, every fourth a main line
        let lines = g.lines(100, 60, 72, 1.0);
        let down: Vec<_> = lines.iter().filter(|l| l.down).collect();
        let across: Vec<_> = lines.iter().filter(|l| !l.down).collect();
        assert_eq!((down.len(), across.len()), (15, 9));
        assert_eq!(down[0], &GridLine { down: true, at: 0.0, main: true });
        assert!((down[1].at - 7.0866).abs() < 1e-3 && !down[1].main);
        assert!(down[4].main && (down[4].at - 28.346).abs() < 1e-3);
        assert_eq!(down.iter().filter(|l| l.main).count(), 4);
        assert!(down.iter().all(|l| l.at <= 100.0) && across.iter().all(|l| l.at <= 60.0));
    }

    #[test]
    fn crowded_lines_are_left_out_divisions_first() {
        let g = Grid::default();
        // divisions 7.09 px apart: kept at a 7 px gap, dropped at 8 (main lines alone, all main)
        assert_eq!(g.lines(100, 100, 72, 7.0).len(), 30);
        let mains = g.lines(100, 100, 72, 8.0);
        assert_eq!(mains.len(), 8);
        assert!(mains.iter().all(|l| l.main));
        // main lines 28.35 px apart: none at a 30 px gap
        assert!(g.lines(100, 100, 72, 30.0).is_empty());
        // a huge canvas at a tiny gap stays bounded
        assert!(g.lines(1_000_000, 10, 72, 0.0).len() <= 2 * (MOST_LINES as usize + 1));
    }

    #[test]
    fn the_grid_runs_both_ways_from_its_start_point() {
        // 100 x 60 at 72 dpi, divisions 7.087 px apart
        let at = |o: GridOrigin, custom: (f32, f32)| {
            let g = Grid { origin: o, custom, ..Grid::default() };
            let lines = g.lines(100, 60, 72, 1.0);
            let main =
                |down: bool| -> Vec<f32> { lines.iter().filter(|l| l.down == down && l.main).map(|l| l.at).collect() };
            let all = lines.iter().filter(|l| l.down).count();
            assert!(lines.iter().all(|l| l.at >= -1e-3 && l.at <= if l.down { 100.001 } else { 60.001 }));
            (main(true), main(false), all)
        };
        let near =
            |v: &[f32], want: &[f32]| v.len() == want.len() && v.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-2);
        // the top left: as before
        let (down, across, n) = at(GridOrigin::TopLeft, (0.0, 0.0));
        assert!(near(&down, &[0.0, 28.346, 56.693, 85.039]) && near(&across, &[0.0, 28.346, 56.693]) && n == 15);
        // the bottom right: main lines through the far corner, back toward the top left
        let (down, across, _) = at(GridOrigin::BottomRight, (0.0, 0.0));
        assert!(
            near(&down, &[14.961, 43.307, 71.654, 100.0]) && near(&across, &[3.307, 31.654, 60.0]),
            "{down:?} {across:?}"
        );
        // the centre: a main line each way through the middle, divisions either side
        let (down, across, n) = at(GridOrigin::Centre, (0.0, 0.0));
        assert!(near(&down, &[21.654, 50.0, 78.346]) && near(&across, &[1.654, 30.0, 58.346]), "{down:?} {across:?}");
        assert_eq!(n, 15);
        // the top right and the bottom left mix the two
        let (down, across, _) = at(GridOrigin::TopRight, (0.0, 0.0));
        assert!(near(&down, &[14.961, 43.307, 71.654, 100.0]) && near(&across, &[0.0, 28.346, 56.693]));
        let (down, across, _) = at(GridOrigin::BottomLeft, (0.0, 0.0));
        assert!(near(&down, &[0.0, 28.346, 56.693, 85.039]) && near(&across, &[3.307, 31.654, 60.0]));
        // a custom point, even one off the canvas
        let (down, across, _) = at(GridOrigin::Custom, (40.0, -10.0));
        assert!(
            near(&down, &[11.654, 40.0, 68.346, 96.693]) && near(&across, &[18.346, 46.693]),
            "{down:?} {across:?}"
        );
        // far off the canvas stays bounded
        let g = Grid { origin: GridOrigin::Custom, custom: (-1.0e9, f32::NAN), ..Grid::default() };
        assert!(g.lines(1_000_000, 10, 72, 0.0).len() <= 2 * (MOST_LINES as usize + 1));
    }

    #[test]
    fn the_grid_settings_are_taken_whole_and_snapping_follows_the_start_point() {
        let mut e = editor();
        e.set_grid_shown(true);
        let rev = e.revision();
        e.set_grid(Grid {
            shown: false,
            size_mm: 100.0 * 25.4 / 72.0,
            divisions: 0,
            origin: GridOrigin::Centre,
            custom: (f32::INFINITY, 5.0),
        });
        let g = e.grid();
        assert!(g.shown && e.revision() != rev && !e.can_undo());
        assert!((g.step_px(72) - 100.0).abs() < 1e-3);
        assert_eq!((g.divisions, g.origin, g.custom), (1, GridOrigin::Centre, (0.0, 5.0)));
        e.set_grid(Grid { size_mm: f32::NAN, divisions: 1000, ..g });
        assert_eq!((e.grid().size_mm, e.grid().divisions), (g.size_mm, MOST_DIVISIONS));
        // 400 x 300 from its middle, a line every 100 px: x 0, 100 ... and y 50, 150, 250
        e.set_grid(Grid { divisions: 1, ..g });
        e.set_snap_grid(true);
        let m = e.to_screen();
        let back = m.inverse().unwrap();
        let at = |x: f32, y: f32| m.apply(Vec2::new(x, y));
        let Some(Some(Ruler::Line { a, .. })) = e.grid_way(at(120.0, 140.0), at(170.0, 142.0)) else {
            panic!("a line")
        };
        assert!((back.apply(a).y - 150.0).abs() < 1e-2, "{:?}", back.apply(a));
        let Some(Some(Ruler::Line { a, .. })) = e.grid_way(at(192.0, 120.0), at(193.0, 170.0)) else {
            panic!("a line")
        };
        assert!((back.apply(a).x - 200.0).abs() < 1e-2, "{:?}", back.apply(a));
    }

    #[test]
    fn the_editor_shows_its_grid_only_when_asked() {
        let mut e = Editor::new(Document::new(300, 200, 72));
        assert!(e.grid_lines(1.0).is_empty());
        let rev = e.revision();
        e.set_grid_shown(true);
        assert!(e.grid().shown && e.revision() != rev);
        assert!(!e.can_undo());
        let lines = e.grid_lines(1.0);
        assert_eq!(lines.iter().filter(|l| l.down).count(), 43);
        assert_eq!(lines.iter().filter(|l| l.down && l.main).count(), 11);
        e.set_grid_shown(false);
        assert!(e.grid_lines(1.0).is_empty());
    }
}
