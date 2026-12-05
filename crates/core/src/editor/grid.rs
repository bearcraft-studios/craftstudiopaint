//! View › Grid: lines over the canvas from its top left corner, a main line every grid size and
//! division lines between them. Each document keeps its own grid.

use super::Editor;

/// Millimetres in an inch.
const MM_PER_INCH: f32 = 25.4;
/// Most lines drawn along one side, however large the canvas.
const MOST_LINES: u32 = 4096;

/// A document's grid: shown or not, its size and divisions (10.00 mm and 4 at first).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub shown: bool,
    /// A main square's side in millimetres.
    pub size_mm: f32,
    /// The parts each main square's side is divided into.
    pub divisions: u32,
}

impl Default for Grid {
    fn default() -> Grid {
        Grid { shown: false, size_mm: 10.0, divisions: 4 }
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

    /// The lines over a `width` x `height` canvas at `dpi`, from its top left corner to its far
    /// edges. Lines closer than `min_gap` canvas pixels are left out: the divisions first, then
    /// the main lines too.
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
        let mut out = Vec::new();
        for (down, len) in [(true, width), (false, height)] {
            let last = ((len as f32 + 1e-3) / each).floor().min(MOST_LINES as f32) as u32;
            out.extend((0..=last).map(|k| GridLine { down, at: k as f32 * each, main: k % every == 0 }));
        }
        out
    }
}

impl Editor {
    /// The document's grid (View › Grid).
    pub fn grid(&self) -> Grid {
        self.grid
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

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
