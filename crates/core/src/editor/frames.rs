//! The comic tool's frame border sub tools (measured): a rectangle frame dragged from corner to
//! corner, a polyline frame pressed out corner by corner (a press on the first corner, a double
//! press or Enter closes it), a frame drawn freehand with the frame border pen (closed straight
//! back to its start), each making a frame folder ("Frame n" holding a raster layer over a white
//! "Frame background n") or going into the chosen frame folder; and Divide frame border, a line
//! dragged across frames dividing each it crosses with the gutters between. While a layer in a
//! frame folder is chosen, what lies outside its frames shows tinted.

use craftstudiopaint_engine::document::LayerId;
use craftstudiopaint_engine::frames::{self, FrameBorder};
use craftstudiopaint_engine::geom::Vec2;

use super::Editor;

/// The frame border sub tools built, in the measured order (Rough rectangle and Divide frame
/// folder not built).
pub const FRAME_SUBS: [&str; 4] = ["Rectangle frame", "Polyline frame", "Frame border pen", "Divide frame border"];
pub const RECTANGLE: u8 = 0;
pub const POLYLINE: u8 = 1;
pub const PEN: u8 = 2;
pub const DIVIDE: u8 = 3;
/// How near (screen pixels) a press must land on a polyline frame's first corner to close it, or
/// on its last to end it (a double press).
pub const CLOSE_REACH: f32 = 6.0;
/// The tint over what lies outside a frame folder's frames (measured: 14.1 % blue while a layer
/// inside it is chosen; the folder itself chosen, the mask area's 29.4 %).
pub const OUTSIDE_INSIDE: f32 = 0.141;
pub const OUTSIDE_FOLDER: f32 = 0.294;

/// The frame border tools' settings (measured defaults).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSettings {
    /// The frame's border line is drawn.
    pub draw: bool,
    /// A new frame goes into a new frame folder (else into the chosen one).
    pub new_folder: bool,
    /// A raster layer comes inside a new frame folder.
    pub raster: bool,
    /// A white fill layer comes inside, under it.
    pub fill: bool,
    /// The border line's width, pixels.
    pub width: f32,
    /// The gaps a division leaves: for a line nearer down, and nearer across.
    pub vertical_gutter: f32,
    pub horizontal_gutter: f32,
}

impl Default for FrameSettings {
    fn default() -> FrameSettings {
        FrameSettings {
            draw: true,
            new_folder: true,
            raster: true,
            fill: true,
            width: frames::DEFAULT_WIDTH,
            vertical_gutter: frames::VERTICAL_GUTTER,
            horizontal_gutter: frames::HORIZONTAL_GUTTER,
        }
    }
}

/// A frame being made.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FrameMaking {
    /// Dragged from corner to corner (the rectangle) or along (the division's line).
    Drag { sub: u8, from: Vec2, to: Vec2 },
    /// The polyline's corners so far.
    Corners(Vec<Vec2>),
    /// The pen's path so far.
    Pen(Vec<Vec2>),
}

/// What shows of a frame being made (canvas): a thin dark outline (with a cross at a rectangle's
/// middle, small squares at a polyline's corners), the pen's line as it goes, or the gutter's two
/// edges inside the frames a division crosses.
#[derive(Clone, Debug, PartialEq)]
pub enum FrameSketch {
    Outline { points: Vec<Vec2>, closed: bool, centre: Option<Vec2>, corners: bool },
    Pen { points: Vec<Vec2>, width: f32 },
    Cuts(Vec<(Vec2, Vec2)>),
}

/// A pixel's middle (frames' corners sit there: measured).
fn middle(p: Vec2) -> Vec2 {
    Vec2::new(p.x.floor() + 0.5, p.y.floor() + 0.5)
}

impl Editor {
    pub fn frame_settings(&self) -> FrameSettings {
        self.frame_settings
    }

    pub fn set_frame_settings(&mut self, s: FrameSettings) {
        let s = FrameSettings {
            width: frames::clean_width(s.width),
            vertical_gutter: s.vertical_gutter.clamp(0.0, 1000.0),
            horizontal_gutter: s.horizontal_gutter.clamp(0.0, 1000.0),
            ..s
        };
        if s != self.frame_settings {
            self.frame_settings = s;
            self.mark_changed();
        }
    }

    /// A press with frame border sub tool `sub` at screen point `at`; true when it took it.
    pub fn frame_begin(&mut self, at: Vec2, sub: u8) -> bool {
        let Some(p) = self.screen_to_canvas(at) else { return false };
        self.end_stroke();
        let reach = CLOSE_REACH * self.viewport.density.max(0.1);
        match (sub, self.frame_making.take()) {
            (POLYLINE, Some(FrameMaking::Corners(mut pts))) => {
                let m = self.to_screen();
                let first = pts.first().map(|q| m.apply(*q).distance(at));
                let last = pts.last().map(|q| m.apply(*q).distance(at));
                if first.is_some_and(|d| d <= reach) || last.is_some_and(|d| d <= reach) {
                    // closed on its first corner, or a double press on its last
                    self.frame_add(pts, POLYLINE);
                } else {
                    pts.push(middle(p));
                    self.frame_making = Some(FrameMaking::Corners(pts));
                }
            }
            (POLYLINE, _) => self.frame_making = Some(FrameMaking::Corners(vec![middle(p)])),
            (PEN, _) => self.frame_making = Some(FrameMaking::Pen(vec![p])),
            (RECTANGLE | DIVIDE, _) => {
                let p = if sub == RECTANGLE { middle(p) } else { p };
                self.frame_making = Some(FrameMaking::Drag { sub, from: p, to: p });
            }
            _ => return false,
        }
        self.mark_changed();
        true
    }

    /// The frame being dragged goes on to screen point `at`.
    pub fn frame_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        match self.frame_making.as_mut() {
            Some(FrameMaking::Drag { sub, to, .. }) => *to = if *sub == RECTANGLE { middle(p) } else { p },
            Some(FrameMaking::Pen(pts)) => {
                if pts.last().is_none_or(|q| q.distance(p) >= 1.0) {
                    pts.push(p);
                }
            }
            _ => return,
        }
        self.mark_changed();
    }

    /// The pointer is let go: a dragged frame (or division) is made; a polyline waits for its
    /// next corner.
    pub fn frame_release(&mut self) -> bool {
        match self.frame_making.take() {
            Some(FrameMaking::Drag { sub: RECTANGLE, from, to }) => {
                if (to.x - from.x).abs() < 1.0 || (to.y - from.y).abs() < 1.0 {
                    return false;
                }
                let r = vec![from, Vec2::new(to.x, from.y), to, Vec2::new(from.x, to.y)];
                self.frame_add(r, RECTANGLE)
            }
            Some(FrameMaking::Drag { from, to, .. }) => self.frame_divide(from, to),
            Some(FrameMaking::Pen(pts)) => {
                // the path thinned to its turns (post correction), closed straight back
                let pts = thin(&pts, 2.0);
                self.frame_add(pts, PEN)
            }
            other => {
                self.frame_making = other;
                false
            }
        }
    }

    /// A polyline frame is done (Enter): closed when it has three corners or more.
    pub fn frame_done(&mut self) -> bool {
        match self.frame_making.take() {
            Some(FrameMaking::Corners(pts)) if pts.len() >= 3 => self.frame_add(pts, POLYLINE),
            Some(other) => {
                self.frame_making = Some(other);
                false
            }
            None => false,
        }
    }

    /// The frame being made is called off (Esc).
    pub fn frame_cancel(&mut self) -> bool {
        let had = self.frame_making.take().is_some();
        if had {
            self.mark_changed();
        }
        had
    }

    /// Whether a frame is being made.
    pub fn frame_making(&self) -> bool {
        self.frame_making.is_some()
    }

    /// A frame of outline `pts` made by sub tool `sub`: into a new frame folder above the chosen
    /// layer (its raster layer chosen), or into the chosen layer's frame folder. One step.
    fn frame_add(&mut self, pts: Vec<Vec2>, sub: u8) -> bool {
        if pts.len() < 3 || frames::area(&pts).abs() < 1.0 {
            self.mark_changed();
            return false;
        }
        let s = self.frame_settings;
        let before = self.snapshot();
        let into = (!s.new_folder).then(|| self.document.frame_folder_of(self.layer)).flatten();
        match into {
            Some(folder) => {
                if let Some(f) = self.document.layer_mut(folder).and_then(|l| l.frame.as_mut()) {
                    f.frames.push(pts);
                }
                self.document.refresh_frame(folder);
            }
            None => {
                let mut border = FrameBorder::new(pts, s.width);
                border.draw = s.draw;
                // never inside another frame folder: above the one the chosen layer is in
                let above = self.document.frame_folder_of(self.layer).unwrap_or(self.layer);
                let (folder, inner) = self.document.add_frame_folder(Some(above), border, s.raster, s.fill);
                self.layer = inner.unwrap_or(folder);
                self.on_mask = false;
            }
        }
        let name = FRAME_SUBS.get(usize::from(sub)).copied().unwrap_or("Rectangle frame");
        self.history.record(before, format!("Comic/Frame border/{name}"));
        self.edits += 1;
        self.changed();
        true
    }

    /// Divides the frames the line from `a` to `b` crosses (in the chosen layer's frame folder,
    /// else the top one it crosses); the folder chosen after (measured). One step.
    fn frame_divide(&mut self, a: Vec2, b: Vec2) -> bool {
        let s = self.frame_settings;
        let mut folders: Vec<LayerId> = Vec::new();
        folders.extend(self.document.frame_folder_of(self.layer));
        for l in self.document.all().iter().rev() {
            if l.frame.is_some() && !folders.contains(&l.id) {
                folders.push(l.id);
            }
        }
        for id in folders {
            let Some(mut f) = self.document.layer(id).and_then(|l| l.frame.clone()) else { continue };
            if f.divide(a, b, s.horizontal_gutter, s.vertical_gutter) == 0 {
                continue;
            }
            let before = self.snapshot();
            if let Some(l) = self.document.layer_mut(id) {
                l.frame = Some(f);
            }
            self.document.refresh_frame(id);
            self.layer = id;
            self.on_mask = false;
            self.history.record(before, "Comic/Frame border/Divide frame border".to_owned());
            self.edits += 1;
            self.changed();
            return true;
        }
        self.mark_changed();
        false
    }

    /// What shows of the frame being made.
    pub fn frame_sketch(&self) -> Option<FrameSketch> {
        match self.frame_making.as_ref() {
            Some(FrameMaking::Drag { sub: RECTANGLE, from, to }) => Some(FrameSketch::Outline {
                points: vec![*from, Vec2::new(to.x, from.y), *to, Vec2::new(from.x, to.y)],
                closed: true,
                centre: Some((*from + *to) * 0.5),
                corners: false,
            }),
            Some(FrameMaking::Drag { from, to, .. }) => {
                let s = self.frame_settings;
                let mut cuts = Vec::new();
                for l in self.document.all() {
                    if let Some(f) = &l.frame {
                        cuts.extend(f.cut_edges(*from, *to, s.horizontal_gutter, s.vertical_gutter));
                    }
                }
                Some(FrameSketch::Cuts(cuts))
            }
            Some(FrameMaking::Corners(pts)) => {
                let mut points = pts.clone();
                points.extend(self.hover);
                Some(FrameSketch::Outline { points, closed: false, centre: None, corners: true })
            }
            Some(FrameMaking::Pen(pts)) => {
                Some(FrameSketch::Pen { points: pts.clone(), width: self.frame_settings.width })
            }
            None => None,
        }
    }

    /// The name a new frame folder takes ("Frame n", the next free number).
    pub fn next_frame_name(&self) -> String {
        let names: Vec<String> = self.document.all().iter().map(|l| l.name.clone()).collect();
        let n = (1..).find(|n| !names.contains(&format!("Frame {n}"))).unwrap_or(1);
        format!("Frame {n}")
    }

    /// Layer › New Layer › Frame Border folder: an empty frame folder named `name` round the
    /// whole canvas (its line inside the edge), its border drawn or not at `width` (measured), at
    /// the top of the chosen layer's level (outside any frame folder). One step.
    pub fn new_frame_folder(&mut self, name: &str, draw: bool, width: f32) -> LayerId {
        let before = self.snapshot();
        let (w, h) = self.document.size();
        let mut border = FrameBorder::whole_canvas(w, h, width);
        border.draw = draw;
        let above = self.document.frame_folder_of(self.layer).unwrap_or(self.layer);
        let (id, _) = self.document.add_frame_folder(Some(above), border, false, false);
        if let Some(l) = self.document.layer_mut(id) {
            let n = name.trim();
            if !n.is_empty() {
                l.name = n.chars().take(256).collect();
            }
        }
        self.layer = id;
        self.on_mask = false;
        self.history.record(before, "New frame folder".to_owned());
        self.edits += 1;
        self.changed();
        id
    }

    /// The chosen layer's frames when it is a frame folder (the object tool works on them).
    pub fn chosen_frame(&self) -> Option<&FrameBorder> {
        self.document.layer(self.layer).and_then(|l| l.frame.as_ref())
    }

    /// Changes the chosen frame folder's border (its line drawn or not, width, colour) as one step.
    pub fn edit_chosen_frame(&mut self, f: impl FnOnce(&mut FrameBorder)) -> bool {
        let Some(mut border) = self.chosen_frame().cloned() else { return false };
        let was = border.clone();
        f(&mut border);
        border.width = frames::clean_width(border.width);
        if border == was {
            return false;
        }
        let before = self.snapshot();
        let id = self.layer;
        if let Some(l) = self.document.layer_mut(id) {
            l.frame = Some(border);
        }
        self.document.refresh_frame(id);
        self.history.record(before, "Edit frame border".to_owned());
        self.edits += 1;
        self.changed();
        true
    }

    /// The tint over what lies outside the chosen layer's frame folder's frames: its mask and how
    /// strong (measured: the folder chosen, or a layer inside it).
    pub fn frame_outside(&self) -> Option<(LayerId, f32)> {
        let folder = self.document.frame_folder_of(self.layer)?;
        Some((folder, if folder == self.layer { OUTSIDE_FOLDER } else { OUTSIDE_INSIDE }))
    }
}

/// A freehand path thinned to its turns: points within `tolerance` of the line between kept ones
/// dropped (Douglas–Peucker), its end left off when it comes back onto its start.
fn thin(pts: &[Vec2], tolerance: f32) -> Vec<Vec2> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; n];
    if let Some(k) = keep.first_mut() {
        *k = true;
    }
    if let Some(k) = keep.last_mut() {
        *k = true;
    }
    let mut todo = vec![(0usize, n - 1)];
    while let Some((a, b)) = todo.pop() {
        if b <= a + 1 {
            continue;
        }
        let (Some(&pa), Some(&pb)) = (pts.get(a), pts.get(b)) else { continue };
        let d = pb - pa;
        let len = d.length();
        let mut far = (0.0f32, a);
        for i in a + 1..b {
            let Some(&p) = pts.get(i) else { continue };
            let dist = if len > 1e-6 { ((p.x - pa.x) * d.y - (p.y - pa.y) * d.x).abs() / len } else { p.distance(pa) };
            if dist > far.0 {
                far = (dist, i);
            }
        }
        if far.0 > tolerance {
            if let Some(k) = keep.get_mut(far.1) {
                *k = true;
            }
            todo.push((a, far.1));
            todo.push((far.1, b));
        }
    }
    let mut out: Vec<Vec2> = pts.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect();
    if out.len() > 3
        && let (Some(f), Some(l)) = (out.first(), out.last())
        && f.distance(*l) < tolerance * 2.0
    {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::{Document, LayerKind};

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(1000, 700, 72));
        e.set_viewport(crate::editor::Viewport { width: 1000.0, height: 700.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e
    }

    fn drag(e: &mut Editor, sub: u8, a: Vec2, b: Vec2) -> bool {
        let m = e.to_screen();
        assert!(e.frame_begin(m.apply(a), sub));
        e.frame_to(m.apply(a.lerp(b, 0.5)));
        e.frame_to(m.apply(b));
        e.frame_release()
    }

    #[test]
    fn a_rectangle_frame_makes_a_frame_folder_with_a_layer_over_a_white_background() {
        let mut e = editor();
        let steps = e.history_done();
        assert!(drag(&mut e, RECTANGLE, Vec2::new(200.0, 150.0), Vec2::new(900.0, 600.0)));
        assert_eq!(e.history_done(), steps + 1);
        let doc = e.document();
        let folder = doc.layers.last().expect("a folder on top");
        assert_eq!((folder.name.as_str(), folder.kind), ("Frame 1", LayerKind::Folder));
        let names: Vec<&str> = folder.children.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec!["Frame background 1", "Layer 2"]);
        // its raster layer chosen; outside the frame tinted lightly, the folder chosen more
        let inner = folder.children.last().map(|l| l.id).expect("inner");
        assert_eq!(e.layer(), inner);
        assert_eq!(e.frame_outside().map(|(_, k)| k), Some(OUTSIDE_INSIDE));
        // a stroke across shows only inside the frame; the line over it, centred on the edge
        let px = |e: &Editor, x: u32, y: u32| craftstudiopaint_engine::compose::pixel(e.document(), x, y);
        let line = px(&e, 500, 150);
        assert!(line[0] < 0.05 && line[3] > 0.99, "{line:?}");
        // the mask hides outside: a pixel painted there doesn't show
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id) {
            l.pixels.set_pixel(100, 100, [255, 0, 0, 255]);
            l.pixels.set_pixel(500, 300, [255, 0, 0, 255]);
        }
        let (out, inn) = (px(&e, 100, 100), px(&e, 500, 300));
        assert!(out[1] > 0.9 && inn[1] < 0.1, "{out:?} {inn:?}");
    }

    #[test]
    fn a_stroke_on_the_frames_layer_shows_only_inside_its_frames() {
        let mut e = editor();
        assert!(drag(&mut e, RECTANGLE, Vec2::new(200.0, 150.0), Vec2::new(900.0, 600.0)));
        assert!(drag(&mut e, DIVIDE, Vec2::new(100.0, 420.0), Vec2::new(1000.0, 420.0)));
        assert!(drag(&mut e, DIVIDE, Vec2::new(550.0, 350.0), Vec2::new(550.0, 700.0)));
        let inner = e.document().layers.last().and_then(|l| l.children.last()).map(|l| l.id).expect("inner");
        assert!(e.select_layer(inner));
        e.select_tool_named("Pen");
        let m = e.to_screen();
        let (a, b) = (m.apply(Vec2::new(100.0, 300.0)), m.apply(Vec2::new(990.0, 320.0)));
        e.stroke_begin_as(a, crate::editor::PenState::new(1.0, 0.0), false);
        for k in 1..=60 {
            e.stroke_to(a.lerp(b, k as f32 / 60.0), crate::editor::PenState::new(1.0, f64::from(k) * 0.01));
        }
        e.stroke_end();
        e.flush();
        let pic = e.composite();
        let (out, inn) = (pic.pixel(150, 301), pic.pixel(500, 309));
        assert!(out[0] > 200 && inn[0] < 60, "outside {out:?} inside {inn:?}");
    }

    #[test]
    fn a_division_splits_the_frame_with_the_gutter_and_chooses_the_folder() {
        let mut e = editor();
        assert!(drag(&mut e, RECTANGLE, Vec2::new(200.0, 150.0), Vec2::new(900.0, 600.0)));
        // the cut's edges show while dragging
        let m = e.to_screen();
        assert!(e.frame_begin(m.apply(Vec2::new(100.0, 420.0)), DIVIDE));
        e.frame_to(m.apply(Vec2::new(1000.0, 420.0)));
        match e.frame_sketch() {
            Some(FrameSketch::Cuts(c)) => assert_eq!(c.len(), 2),
            other => panic!("{other:?}"),
        }
        assert!(e.frame_release());
        let folder = e.document().layers.last().expect("folder");
        assert_eq!(folder.frame.as_ref().map(|f| f.frames.len()), Some(2));
        assert_eq!(e.layer(), folder.id);
        assert_eq!(e.frame_outside().map(|(_, k)| k), Some(OUTSIDE_FOLDER));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Comic/Frame border/Divide frame border"));
        // a line crossing nothing divides nothing
        assert!(!drag(&mut e, DIVIDE, Vec2::new(0.0, 650.0), Vec2::new(990.0, 650.0)));
    }

    #[test]
    fn a_polyline_frame_closes_on_its_first_corner_and_the_pen_closes_itself() {
        let mut e = editor();
        let m = e.to_screen();
        for p in [(600.0, 100.0), (900.0, 100.0), (900.0, 300.0), (700.0, 350.0)] {
            assert!(e.frame_begin(m.apply(Vec2::new(p.0, p.1)), POLYLINE));
            e.frame_release();
        }
        assert!(matches!(e.frame_sketch(), Some(FrameSketch::Outline { corners: true, .. })));
        assert!(e.frame_begin(m.apply(Vec2::new(601.0, 101.0)), POLYLINE));
        let f = e.document().layers.last().and_then(|l| l.frame.clone()).expect("frame");
        assert_eq!(f.frames.first().map(Vec::len), Some(4));
        // the pen: a loop closed back to its start, thinned to its turns
        let pts = [(100.0, 400.0), (300.0, 380.0), (400.0, 500.0), (300.0, 650.0), (120.0, 600.0), (105.0, 420.0)];
        assert!(e.frame_begin(m.apply(Vec2::new(pts[0].0, pts[0].1)), PEN));
        for w in pts.windows(2) {
            let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
            for k in 1..=20 {
                e.frame_to(m.apply(a.lerp(b, k as f32 / 20.0)));
            }
        }
        assert!(e.frame_release());
        let f = e.document().layers.last().and_then(|l| l.frame.clone()).expect("frame");
        let n = f.frames.first().map_or(0, Vec::len);
        assert!((5..=7).contains(&n), "{n}");
        assert_eq!(e.document().layers.iter().filter(|l| l.frame.is_some()).count(), 2);
    }

    #[test]
    fn the_dialog_makes_an_empty_frame_folder_round_the_canvas() {
        let mut e = editor();
        assert_eq!(e.next_frame_name(), "Frame 1");
        let id = e.new_frame_folder("Frame 1", true, 5.0);
        let l = e.document().layer(id).expect("folder");
        assert!(l.children.is_empty() && l.frame.is_some());
        assert_eq!(e.layer(), id);
        assert_eq!(e.next_frame_name(), "Frame 2");
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("New frame folder"));
        // its line inside the canvas's edge
        assert_eq!(l.pixels.pixel(2, 300)[3], 255);
    }

    #[test]
    fn into_the_chosen_frame_folder_when_asked() {
        let mut e = editor();
        assert!(drag(&mut e, RECTANGLE, Vec2::new(100.0, 100.0), Vec2::new(400.0, 300.0)));
        e.set_frame_settings(FrameSettings { new_folder: false, ..FrameSettings::default() });
        assert!(drag(&mut e, RECTANGLE, Vec2::new(500.0, 100.0), Vec2::new(800.0, 300.0)));
        let folders: Vec<_> = e.document().layers.iter().filter(|l| l.frame.is_some()).collect();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders.first().and_then(|f| f.frame.as_ref()).map(|f| f.frames.len()), Some(2));
    }
}
