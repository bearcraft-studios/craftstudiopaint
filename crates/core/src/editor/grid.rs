//! View › Grid: lines over the canvas from its start point (the top left corner at first), a main
//! line every grid size and division lines between them. Each document keeps its own grid.

use craftstudiopaint_engine::geom::Vec2;

use super::Editor;

/// Most lines drawn along one side, however large the canvas.
const MOST_LINES: u32 = 4096;
/// Most divisions of a main square's side (measured: 1 to 10).
pub const MOST_DIVISIONS: u32 = 10;
/// The widest gap between main lines, canvas pixels (measured: 1 to 1000 px).
pub const MOST_GAP: f32 = 1000.0;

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

/// A document's grid: shown or not, its gap and divisions (100 px and 4 at first, at any resolution:
/// measured) and where it starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub shown: bool,
    /// A main square's side in canvas pixels.
    pub gap: f32,
    /// The parts each main square's side is divided into.
    pub divisions: u32,
    pub origin: GridOrigin,
    /// The custom start point, canvas pixels across and down (0, 0 at first, measured).
    pub custom: (f32, f32),
}

impl Default for Grid {
    fn default() -> Grid {
        Grid { shown: false, gap: 100.0, divisions: 4, origin: GridOrigin::TopLeft, custom: (0.0, 0.0) }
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

/// The grid line a stroke snapping to the grid is on: down the canvas (at x = `at`) or across it
/// (at y = `at`), in canvas pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GridOn {
    pub down: bool,
    pub at: f32,
}

impl Grid {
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

    /// The lines over a `width` x `height` canvas, both ways from the start point to the
    /// canvas's edges. While lines would come closer than `min_gap` canvas pixels the divisions
    /// are halved (down to one), then the gap between main lines doubled, so a grid zoomed out
    /// thins to every 2nd, 4th, ... main line and never vanishes.
    pub fn lines(&self, width: u32, height: u32, min_gap: f32) -> Vec<GridLine> {
        let (step, parts) = self.thinned(min_gap);
        if !step.is_finite() || step <= 0.0 {
            return Vec::new();
        }
        let (each, every) = (step / parts as f32, parts);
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

    /// The gap between main lines and the divisions drawn when lines may come no closer than
    /// `min_gap`: the divisions halved while too close, then the gap doubled.
    fn thinned(&self, min_gap: f32) -> (f32, u32) {
        let (mut step, mut parts) = (self.gap, self.divisions.max(1));
        if !min_gap.is_finite() || min_gap <= 0.0 || !step.is_finite() || step <= 0.0 {
            return (step, parts);
        }
        // a hundred doublings reach past any canvas from the smallest gap
        for _ in 0..100 {
            if step / parts as f32 >= min_gap {
                break;
            }
            if parts > 1 {
                parts /= 2;
            } else {
                step *= 2.0;
            }
        }
        (step, parts)
    }

    /// Where a stroke snapping to the grid (View › Snap › Snap to grid, measured) goes for canvas
    /// point `p` on a `width` x `height` canvas, from the line `on` (none at its first
    /// point): the line it is on next, the crossing it turns at first when it changes lines, and
    /// its point on that line.
    ///
    /// Every line counts, divisions too. A stroke starts on the line nearest the pen (across on a
    /// tie) and keeps to it while it stays the nearest its way; once another is nearer, it turns
    /// at their crossing onto the line nearest the pen the other way. So strokes come out as
    /// staircases along the lines, each step on the line nearest where the pen passed half way
    /// between two, and end at the pen's last point on their line. `None` for a grid without a
    /// gap.
    pub(crate) fn snap(
        &self,
        width: u32,
        height: u32,
        on: Option<GridOn>,
        p: Vec2,
    ) -> Option<(GridOn, Option<Vec2>, Vec2)> {
        let gap = self.gap / self.divisions.max(1) as f32;
        if !(gap.is_finite() && gap > 0.0 && p.x.is_finite() && p.y.is_finite()) {
            return None;
        }
        let (ox, oy) = self.start(width, height);
        let near = |v: f32, o: f32| o + ((v - o) / gap).round() * gap;
        let (nx, ny) = (near(p.x, ox), near(p.y, oy));
        let down = |x: f32| (GridOn { down: true, at: x }, Vec2::new(x, p.y));
        let across = |y: f32| (GridOn { down: false, at: y }, Vec2::new(p.x, y));
        Some(match on {
            None => {
                let (line, q) = if (p.y - ny).abs() <= (p.x - nx).abs() { across(ny) } else { down(nx) };
                (line, None, q)
            }
            Some(l) if l.down && (p.x - l.at).abs() <= gap / 2.0 => (l, None, down(l.at).1),
            Some(l) if !l.down && (p.y - l.at).abs() <= gap / 2.0 => (l, None, across(l.at).1),
            Some(l) if l.down => {
                let (line, q) = across(ny);
                (line, Some(Vec2::new(l.at, ny)), q)
            }
            Some(l) => {
                let (line, q) = down(nx);
                (line, Some(Vec2::new(nx, l.at)), q)
            }
        })
    }
}

impl Editor {
    /// The document's grid (View › Grid).
    pub fn grid(&self) -> Grid {
        self.grid
    }

    /// Takes the grid's settings (View › Grid/Ruler Bar Settings...), shown or hidden as it was;
    /// the document itself is untouched. A gap that isn't a positive number is left as it was; any
    /// other is kept within 1 to 1000 px.
    pub fn set_grid(&mut self, g: Grid) {
        let gap = if g.gap.is_finite() && g.gap > 0.0 { g.gap.clamp(1.0, MOST_GAP) } else { self.grid.gap };
        let side = craftstudiopaint_engine::document::MAX_SIDE as f32;
        let clean = |v: f32| if v.is_finite() { v.clamp(-side, side) } else { 0.0 };
        self.grid = Grid {
            shown: self.grid.shown,
            gap,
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
        self.grid.lines(w, h, min_gap)
    }

    /// Whether strokes snap to the grid (View › Snap › Snap to grid, off at first); only while the
    /// grid shows (measured: hidden, strokes go where the pen went).
    pub fn snap_grid(&self) -> bool {
        self.snap_grid
    }

    pub fn set_snap_grid(&mut self, on: bool) {
        self.snap_grid = on;
        self.mark_changed();
    }

    /// Where a stroke snapping to the grid goes for screen point `at`, from the line `on` (none at
    /// its first point; see [`Grid::snap`]): the line it is on next, the crossing it turns at first
    /// when it changes lines, and its point on that line, both on the screen. `None` when the view
    /// or the grid can't be worked out (the stroke goes free).
    pub(super) fn grid_snap(&self, on: Option<GridOn>, at: Vec2) -> Option<(GridOn, Option<Vec2>, Vec2)> {
        let m = self.to_screen();
        let back = m.inverse()?;
        let (w, h) = self.canvas_size();
        let (line, turn, p) = self.grid.snap(w, h, on, back.apply(at))?;
        Some((line, turn.map(|c| m.apply(c)), m.apply(p)))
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

    /// A grid of 28.35 px main squares in four (the manual's 10 mm at 72 dpi).
    fn mm10() -> Grid {
        Grid { gap: 10.0 * 72.0 / 25.4, ..Grid::default() }
    }

    /// The path of a stroke snapped to `g` on a 1200 x 800 canvas, its pen led along `pts` 3 px at
    /// a time (as the measuring run's pen).
    fn snapped(g: &Grid, pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let mut pen = vec![pts[0]];
        for w in pts.windows(2) {
            let ((ax, ay), (bx, by)) = (w[0], w[1]);
            let n = ((bx - ax).hypot(by - ay) / 3.0).ceil().max(1.0) as usize;
            pen.extend((1..=n).map(|k| {
                let t = k as f32 / n as f32;
                (ax + (bx - ax) * t, ay + (by - ay) * t)
            }));
        }
        let mut on = None;
        let mut path: Vec<(f32, f32)> = Vec::new();
        for (x, y) in pen {
            let (line, turn, q) = g.snap(1200, 800, on, Vec2::new(x, y)).expect("a gap");
            on = Some(line);
            path.extend(turn.map(|c| (c.x, c.y)));
            path.push((q.x, q.y));
        }
        path.dedup_by(|b, a| (a.0 - b.0).hypot(a.1 - b.1) < 1e-3);
        path
    }

    /// The corners of a stroke snapped to `g` (see [`snapped`]): where it turns from across to down
    /// or back, rounded to a hundredth.
    fn staircase(g: &Grid, pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let path = snapped(g, pts);
        // every piece runs along a line
        let down = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3;
        assert!(path.windows(2).all(|w| down(w[0], w[1]) || (w[0].1 - w[1].1).abs() < 1e-3), "{path:?}");
        let mut out = vec![path[0]];
        for i in 1..path.len().saturating_sub(1) {
            if down(path[i - 1], path[i]) != down(path[i], path[i + 1]) {
                out.push(path[i]);
            }
        }
        out.extend(path.last().filter(|_| path.len() > 1));
        out.iter().map(|&(x, y)| ((x * 100.0).round() / 100.0, (y * 100.0).round() / 100.0)).collect()
    }

    #[test]
    fn strokes_snapping_to_the_grid_come_out_as_measured_staircases() {
        // the default grid, as on the measuring run: 100 px main squares in four, a line every 25 px
        let g = Grid::default();
        // a 12 degree slope: along y 350 from the start's tie, a step down at the down line
        // nearest where the pen passed half way, each time (measured)
        assert_eq!(
            staircase(&g, &[(860.0, 360.0), (1150.0, 420.0)]),
            [
                (860.0, 350.0),
                (875.0, 350.0),
                (875.0, 375.0),
                (1000.0, 375.0),
                (1000.0, 400.0),
                (1125.0, 400.0),
                (1125.0, 425.0),
                (1150.0, 425.0)
            ]
        );
        // a wave across, 15 px either side of y 20: along y 0 and 25 in turn, changing on the down
        // lines at x 150, 225, 325 and 375 (measured)
        let wave: Vec<(f32, f32)> = (0..=60)
            .map(|k| {
                let t = k as f32 / 60.0;
                (60.0 + 340.0 * t, 20.0 + 15.0 * (std::f32::consts::TAU * 2.0 * t).sin())
            })
            .collect();
        assert_eq!(
            staircase(&g, &wave),
            [
                (60.0, 25.0),
                (150.0, 25.0),
                (150.0, 0.0),
                (225.0, 0.0),
                (225.0, 25.0),
                (325.0, 25.0),
                (325.0, 0.0),
                (375.0, 0.0),
                (375.0, 25.0),
                (400.0, 25.0)
            ]
        );
        // down a little, then across: starts on y 225 at the pen's own place, left to the down
        // line x 50, down it, along y 250, a step at x 350 (measured)
        assert_eq!(
            staircase(&g, &[(60.0, 220.0), (60.0, 250.0), (400.0, 265.0)]),
            [(60.0, 225.0), (50.0, 225.0), (50.0, 250.0), (350.0, 250.0), (350.0, 275.0), (400.0, 275.0)]
        );
        // 36 degrees: steps on x 250, 275, 325, 350 and 400 (the same run's picture)
        assert_eq!(
            staircase(&g, &[(240.0, 380.0), (420.0, 510.0)]),
            [
                (240.0, 375.0),
                (250.0, 375.0),
                (250.0, 400.0),
                (275.0, 400.0),
                (275.0, 425.0),
                (325.0, 425.0),
                (325.0, 450.0),
                (350.0, 450.0),
                (350.0, 475.0),
                (400.0, 475.0),
                (400.0, 500.0),
                (420.0, 500.0)
            ]
        );
        // a step behind the pen: the run goes on to the pen's last point before it passed half way
        // (at x 285) and back to the step on x 275 (the same picture: to about x 284)
        let path = snapped(&g, &[(240.0, 380.0), (420.0, 510.0)]);
        let far = path.iter().filter(|p| (p.1 - 400.0).abs() < 1e-2).map(|p| p.0).fold(0.0, f32::max);
        assert!((282.0..=285.0).contains(&far), "{far}");
        // a stroke starting on a down line keeps to it, turns, and ends at the pen's last point on
        // its line, not at a crossing (measured: (700, 320) on x 700, (520, 20) at y 20 on x 525)
        assert_eq!(
            staircase(&g, &[(500.0, 120.0), (700.0, 120.0), (700.0, 320.0)]),
            [(500.0, 120.0), (500.0, 125.0), (700.0, 125.0), (700.0, 320.0)]
        );
        assert_eq!(staircase(&g, &[(510.0, -220.0), (520.0, 20.0)]).last(), Some(&(525.0, 20.0)));
        // no gap, no snapping
        let flat = Grid { gap: 0.0, ..g };
        assert!(flat.snap(1200, 800, None, Vec2::new(5.0, 5.0)).is_none());
    }

    #[test]
    fn strokes_snap_only_to_the_grid_shown() {
        let mut e = editor();
        assert!(!e.snap_grid());
        // a line every 100 px
        e.set_grid(Grid { divisions: 1, ..Grid::default() });
        let m = e.to_screen();
        let pen: Vec<Vec2> =
            (0..=100).map(|k| m.apply(Vec2::new(110.0 + 2.8 * k as f32, 130.0 + 0.6 * k as f32))).collect();
        // shown and snapping: down x 100, along y 100, down x 200, along y 200; not where the pen went
        e.set_grid_shown(true);
        e.set_snap_grid(true);
        stroke(&mut e, &pen);
        assert!(painted(&e, 100.0, 115.0) && painted(&e, 175.0, 100.0));
        // its corners sharp, laid as snapped
        assert!(painted(&e, 100.0, 100.0) && painted(&e, 200.0, 100.0) && painted(&e, 200.0, 200.0));
        assert!(painted(&e, 200.0, 150.0) && painted(&e, 300.0, 200.0) && painted(&e, 389.0, 200.0));
        assert!(!painted(&e, 300.0, 170.7) && !painted(&e, 250.0, 160.0));
        assert!(e.undo());
        // hidden, snapping still on: where the pen went (measured)
        e.set_grid_shown(false);
        stroke(&mut e, &pen);
        assert!(painted(&e, 300.0, 170.7) && !painted(&e, 300.0, 200.0) && !painted(&e, 175.0, 100.0));
        assert!(e.undo());
        // shown, snapping off: where the pen went
        e.set_grid_shown(true);
        e.set_snap_grid(false);
        stroke(&mut e, &pen);
        assert!(painted(&e, 300.0, 170.7) && !painted(&e, 300.0, 200.0));
    }

    #[test]
    fn the_grid_is_100_px_in_four_parts_from_the_top_left_corner_at_any_resolution() {
        let g = Grid::default();
        assert!(!g.shown);
        assert_eq!((g.gap, g.divisions, g.origin), (100.0, 4, GridOrigin::TopLeft));
        // 250 x 60: a division every 25 px, every fourth a main line
        let lines = g.lines(250, 60, 1.0);
        let down: Vec<_> = lines.iter().filter(|l| l.down).map(|l| (l.at, l.main)).collect();
        let across: Vec<_> = lines.iter().filter(|l| !l.down).map(|l| (l.at, l.main)).collect();
        assert_eq!(down.len(), 11);
        assert_eq!(
            &down[..6],
            [(0.0, true), (25.0, false), (50.0, false), (75.0, false), (100.0, true), (125.0, false)]
        );
        assert_eq!(across, [(0.0, true), (25.0, false), (50.0, false)]);
        // the same 25 px on a 350 dpi document as on a 72 dpi one (measured: 100 px at both)
        for dpi in [72, 350] {
            let mut e = Editor::new(Document::new(250, 60, dpi));
            e.set_grid_shown(true);
            assert_eq!(e.grid_lines(1.0), lines, "{dpi}");
        }
        // the manual's 10 mm at 72 dpi, set as 28.35 px: a division every 7.087 px
        let g = mm10();
        let lines = g.lines(100, 60, 1.0);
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
    fn crowded_grids_halve_their_divisions_then_double_their_gap() {
        let g = mm10();
        // divisions 7.09 px apart: kept at a 7 px gap; at 8 halved to two (14.17 px, every 2nd main)
        assert_eq!(g.lines(100, 100, 7.0).len(), 30);
        let halved = g.lines(100, 100, 8.0);
        assert_eq!(halved.len(), 16);
        assert_eq!(halved.iter().filter(|l| l.main).count(), 8);
        // main lines 28.35 px apart: at a 30 px gap one division and every 2nd main line
        let doubled = g.lines(100, 100, 30.0);
        assert_eq!(doubled.len(), 4);
        assert!(doubled.iter().all(|l| l.main) && doubled.iter().any(|l| (l.at - 56.69).abs() < 0.01));
        // a 100 px grid of 4 divisions seen at 3 % (4 screen px = 133 canvas px): every 200 px
        let g = Grid::default();
        let far = g.lines(1000, 1000, 4.0 / 0.03);
        let at: Vec<f32> = far.iter().filter(|l| l.down).map(|l| l.at).collect();
        assert_eq!(at, vec![0.0, 200.0, 400.0, 600.0, 800.0, 1000.0]);
        assert!(far.iter().all(|l| l.main));
        // never vanishes: a single main line through the start point at any distance
        assert!(g.lines(1000, 1000, 1e9).iter().any(|l| l.at == 0.0));
        // a huge canvas at a tiny gap stays bounded
        assert!(g.lines(1_000_000, 10, 0.0).len() <= 2 * (MOST_LINES as usize + 1));
    }

    #[test]
    fn the_grid_runs_both_ways_from_its_start_point() {
        // 100 x 60 at 72 dpi, divisions 7.087 px apart
        let at = |o: GridOrigin, custom: (f32, f32)| {
            let g = Grid { origin: o, custom, ..mm10() };
            let lines = g.lines(100, 60, 1.0);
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
        assert!(g.lines(1_000_000, 10, 0.0).len() <= 2 * (MOST_LINES as usize + 1));
    }

    #[test]
    fn the_grid_settings_are_taken_whole_and_snapping_follows_the_start_point() {
        let mut e = editor();
        e.set_grid_shown(true);
        let rev = e.revision();
        e.set_grid(Grid {
            shown: false,
            gap: 150.0,
            divisions: 0,
            origin: GridOrigin::Centre,
            custom: (f32::INFINITY, 5.0),
        });
        let g = e.grid();
        assert!(g.shown && e.revision() != rev && !e.can_undo());
        assert_eq!(g.gap, 150.0);
        assert_eq!((g.divisions, g.origin, g.custom), (1, GridOrigin::Centre, (0.0, 5.0)));
        e.set_grid(Grid { gap: f32::NAN, divisions: 1000, ..g });
        assert_eq!((e.grid().gap, e.grid().divisions), (g.gap, MOST_DIVISIONS));
        e.set_grid(Grid { gap: 5000.0, ..g });
        assert_eq!(e.grid().gap, MOST_GAP);
        e.set_grid(Grid { gap: 0.25, ..g });
        assert_eq!(e.grid().gap, 1.0);
        // 400 x 300 from its middle, a line every 100 px: x 0, 100 ... and y 50, 150, 250
        e.set_grid(Grid { gap: 100.0, divisions: 1, ..g });
        let m = e.to_screen();
        let back = m.inverse().unwrap();
        let at = |x: f32, y: f32| m.apply(Vec2::new(x, y));
        let (line, turn, p) = e.grid_snap(None, at(120.0, 140.0)).expect("snapped");
        assert_eq!((line, turn), (GridOn { down: false, at: 150.0 }, None));
        assert!((back.apply(p) - Vec2::new(120.0, 150.0)).length() < 1e-2, "{:?}", back.apply(p));
        let (line, _, p) = e.grid_snap(None, at(192.0, 120.0)).expect("snapped");
        assert_eq!(line, GridOn { down: true, at: 200.0 });
        assert!((back.apply(p) - Vec2::new(200.0, 120.0)).length() < 1e-2, "{:?}", back.apply(p));
        // turning off y 150 onto x 200 at their crossing
        let (_, turn, _) = e.grid_snap(Some(GridOn { down: false, at: 150.0 }), at(192.0, 90.0)).expect("snapped");
        assert!((back.apply(turn.expect("a turn")) - Vec2::new(200.0, 150.0)).length() < 1e-2);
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
        assert_eq!(lines.iter().filter(|l| l.down).count(), 13);
        assert_eq!(lines.iter().filter(|l| l.down && l.main).count(), 4);
        e.set_grid_shown(false);
        assert!(e.grid_lines(1.0).is_empty());
    }
}
