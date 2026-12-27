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

/// The frame border sub tools built, in the measured order (Rough rectangle not built).
pub const FRAME_SUBS: [&str; 5] =
    ["Rectangle frame", "Polyline frame", "Frame border pen", "Divide frame border", "Divide frame folder"];
pub const RECTANGLE: u8 = 0;
pub const POLYLINE: u8 = 1;
pub const PEN: u8 = 2;
pub const DIVIDE: u8 = 3;
/// Divide frame border with its parts kept apart (the stored division folder type 0: each
/// divided frame's second part goes into a frame folder of its own, holding copies of the
/// folder's layers, as Divide frame border equally's Duplicate Layer).
pub const DIVIDE_FOLDER: u8 = 4;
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
    /// The division takes the gutters in Preferences (Layer/Frame › Frame border) instead.
    pub prefs_gutters: bool,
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
            prefs_gutters: false,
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
    Outline {
        points: Vec<Vec2>,
        closed: bool,
        centre: Option<Vec2>,
    },
    /// A line laid point by point as it stands, each point's mark, and its handles with their points.
    Line {
        path: Vec<Vec2>,
        points: Vec<(Vec2, Mark)>,
        handles: Vec<(Vec2, Vec2)>,
    },
    Pen {
        points: Vec<Vec2>,
        width: f32,
    },
    Cuts(Vec<(Vec2, Vec2)>),
}

/// How a point of a line being laid is marked: a frame's corners by squares (measured), other lines' points by
/// circles, their corners by a square round one (seen in the reference's use).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Square,
    Circle,
    Corner,
}

/// A pixel's middle (frames' corners sit there: measured).
fn middle(p: Vec2) -> Vec2 {
    Vec2::new(p.x.floor() + 0.5, p.y.floor() + 0.5)
}

impl Editor {
    pub fn frame_settings(&self) -> FrameSettings {
        self.frame_settings
    }

    /// The gaps a division leaves now (across, down): the division tool's own, or the
    /// Preferences' when its row asks for them.
    pub fn division_gutters(&self) -> (f32, f32) {
        let s = &self.frame_settings;
        if s.prefs_gutters {
            (self.prefs.horizontal_gutter, self.prefs.vertical_gutter)
        } else {
            (s.horizontal_gutter, s.vertical_gutter)
        }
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
        let (first_reach, last_reach) = (self.first_reach(CLOSE_REACH), self.last_reach(CLOSE_REACH));
        match (sub, self.frame_making.take()) {
            (POLYLINE, Some(FrameMaking::Corners(mut pts))) => {
                let m = self.to_screen();
                let first = pts.first().map(|q| m.apply(*q).distance(at));
                let last = pts.last().map(|q| m.apply(*q).distance(at));
                let on_last = last.is_some_and(|d| d <= last_reach);
                if (pts.len() >= 3 && first.is_some_and(|d| d <= first_reach))
                    || first.is_some_and(|d| d <= last_reach.min(CLOSE_REACH * self.viewport.density.max(0.1)))
                    || (on_last && self.prefs.double_press_shape)
                {
                    // closed on its first corner, or a double press on its last
                    self.frame_add(pts, POLYLINE);
                } else if on_last {
                    // the preferences leave the double press alone (ours)
                    self.frame_making = Some(FrameMaking::Corners(pts));
                } else {
                    pts.push(middle(p));
                    self.point_laid(at, false);
                    self.frame_making = Some(FrameMaking::Corners(pts));
                }
            }
            (POLYLINE, _) => {
                self.frame_making = Some(FrameMaking::Corners(vec![middle(p)]));
                self.point_laid(at, true);
            }
            (PEN, _) => self.frame_making = Some(FrameMaking::Pen(vec![p])),
            (RECTANGLE | DIVIDE | DIVIDE_FOLDER, _) => {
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
        if self.point_held()
            && let Some(FrameMaking::Corners(mut pts)) = self.frame_making.take()
        {
            self.point_goes(&mut pts, middle(p), at);
            self.frame_making = Some(FrameMaking::Corners(pts));
        }
        match self.frame_making.as_mut() {
            Some(FrameMaking::Drag { sub, to, .. }) => *to = if *sub == RECTANGLE { middle(p) } else { p },
            Some(FrameMaking::Pen(pts)) => {
                if pts.last().is_none_or(|q| q.distance(p) >= 1.0) {
                    pts.push(p);
                }
            }
            Some(FrameMaking::Corners(_)) => {}
            _ => return,
        }
        self.mark_changed();
    }

    pub(super) fn frame_lays_points(&self) -> bool {
        matches!(self.frame_making, Some(FrameMaking::Corners(_)))
    }

    /// The last corner of a polyline frame is taken back; false when none is being laid.
    pub(super) fn frame_point_back(&mut self) -> bool {
        let Some(FrameMaking::Corners(pts)) = self.frame_making.as_mut() else { return false };
        pts.pop();
        if pts.is_empty() {
            self.frame_making = None;
        }
        true
    }

    /// The pointer is let go: a dragged frame (or division) is made; a polyline waits for its
    /// next corner.
    pub fn frame_release(&mut self) -> bool {
        self.point_let_go();
        match self.frame_making.take() {
            Some(FrameMaking::Drag { sub: RECTANGLE, from, to }) => {
                if (to.x - from.x).abs() < 1.0 || (to.y - from.y).abs() < 1.0 {
                    return false;
                }
                let r = vec![from, Vec2::new(to.x, from.y), to, Vec2::new(from.x, to.y)];
                self.frame_add(r, RECTANGLE)
            }
            Some(FrameMaking::Drag { sub, from, to }) => self.frame_divide(from, to, sub == DIVIDE_FOLDER),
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
    /// else the top one it crosses); the folder chosen after (measured). `apart` (Divide frame
    /// folder): the parts on the line's second side go into a new frame folder under it, holding
    /// copies of its layers. One step.
    fn frame_divide(&mut self, a: Vec2, b: Vec2, apart: bool) -> bool {
        let (across, down) = self.division_gutters();
        let mut folders: Vec<LayerId> = Vec::new();
        folders.extend(self.document.frame_folder_of(self.layer));
        for l in self.document.all().iter().rev() {
            if l.frame.is_some() && !folders.contains(&l.id) {
                folders.push(l.id);
            }
        }
        for id in folders {
            let Some(mut f) = self.document.layer(id).and_then(|l| l.frame.clone()) else { continue };
            let off = if apart { f.divide_apart(a, b, across, down) } else { Vec::new() };
            if off.is_empty() && (apart || f.divide(a, b, across, down) == 0) {
                continue;
            }
            let before = self.snapshot();
            let name = if apart { self.next_frame_name() } else { String::new() };
            if let Some(l) = self.document.layer_mut(id) {
                l.frame = Some(f.clone());
            }
            self.document.refresh_frame(id);
            if apart {
                // renamed below, whatever the copy naming
                let copy = self.document.duplicate(id, craftstudiopaint_engine::document::CopyNaming::Copy);
                if let Some(copy) = copy {
                    self.document.move_to(copy, id, craftstudiopaint_engine::document::Drop::Below);
                    if let Some(l) = self.document.layer_mut(copy) {
                        l.name = name;
                        l.frame = Some(FrameBorder { frames: off, ..f });
                    }
                    self.document.refresh_frame(copy);
                }
            }
            self.layer = id;
            self.on_mask = false;
            let sub = if apart { "Divide frame folder" } else { "Divide frame border" };
            self.history.record(before, format!("Comic/Frame border/{sub}"));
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
            }),
            Some(FrameMaking::Drag { from, to, .. }) => {
                let (across, down) = self.division_gutters();
                let mut cuts = Vec::new();
                for l in self.document.all() {
                    if let Some(f) = &l.frame {
                        cuts.extend(f.cut_edges(*from, *to, across, down));
                    }
                }
                Some(FrameSketch::Cuts(cuts))
            }
            Some(FrameMaking::Corners(pts)) => {
                let ahead = self.hover.filter(|_| !self.point_held());
                let path = pts.iter().copied().chain(ahead).collect();
                Some(FrameSketch::Line {
                    path,
                    points: pts.iter().map(|p| (*p, Mark::Square)).collect(),
                    handles: Vec::new(),
                })
            }
            Some(FrameMaking::Pen(pts)) => {
                Some(FrameSketch::Pen { points: pts.clone(), width: self.frame_settings.width })
            }
            None => None,
        }
    }

    /// Layer › Ruler/Frame › Divide frame border equally: the chosen frame folder's frames cut
    /// into `cols` × `rows` equal parts with the gutters between (measured); `mode` 0 gives each
    /// part its own frame folder holding copies of the folder's layers ("Duplicate Layer", the
    /// first), 1 its own empty frame folder, 2 keeps them all in the folder. One step.
    pub fn divide_frames_equally(&mut self, cols: u32, rows: u32, mode: u8) -> bool {
        self.end_work();
        let Some(folder) = self.document.frame_folder_of(self.layer) else { return false };
        let Some(border) = self.document.layer(folder).and_then(|l| l.frame.clone()) else { return false };
        let s = self.frame_settings;
        let parts: Vec<Vec<Vec2>> = border
            .divided_equally(
                cols.clamp(1, MAX_DIVISIONS),
                rows.clamp(1, MAX_DIVISIONS),
                s.horizontal_gutter,
                s.vertical_gutter,
            )
            .into_iter()
            .flatten()
            .collect();
        if parts.len() <= border.frames.len() {
            return false;
        }
        let before = self.snapshot();
        let with = |frames: Vec<Vec<Vec2>>| FrameBorder { frames, ..border.clone() };
        let mut chosen = folder;
        if mode == 2 {
            if let Some(l) = self.document.layer_mut(folder) {
                l.frame = Some(with(parts));
            }
            self.document.refresh_frame(folder);
        } else {
            let mut rest = parts.into_iter();
            let first = rest.next().unwrap_or_default();
            if let Some(l) = self.document.layer_mut(folder) {
                l.frame = Some(with(vec![first]));
            }
            self.document.refresh_frame(folder);
            // each other part in its own folder under the last (measured: "Frame 2", "Frame 3"…)
            let mut last = folder;
            for part in rest {
                let name = self.next_frame_name();
                let id = if mode == 0 {
                    // renamed below, whatever the copy naming
                    self.document.duplicate(folder, craftstudiopaint_engine::document::CopyNaming::Copy)
                } else {
                    Some(self.document.add_frame_folder(Some(folder), with(Vec::new()), false, false).0)
                };
                let Some(id) = id else { continue };
                self.document.move_to(id, last, craftstudiopaint_engine::document::Drop::Below);
                if let Some(l) = self.document.layer_mut(id) {
                    l.name = name;
                    l.frame = Some(with(vec![part]));
                }
                self.document.refresh_frame(id);
                last = id;
            }
            chosen = last;
        }
        self.layer = chosen;
        self.on_mask = false;
        self.others.clear();
        self.history.record(before, "Divide frame border equally".to_owned());
        self.edits += 1;
        self.changed();
        true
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
        self.end_work();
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
        self.end_work();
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

    /// The chosen frame folder's handles on the screen (see [`FrameHandles`]), with the object
    /// tool in hand.
    pub fn frame_handles(&self) -> Option<FrameHandles> {
        let f = self.chosen_frame()?;
        let m = self.to_screen();
        let density = self.viewport.density.max(0.1);
        let mut out = FrameHandles::default();
        for (fi, poly) in f.frames.iter().enumerate() {
            let n = poly.len();
            if n < 3 {
                continue;
            }
            let centre = poly.iter().fold(Vec2::ZERO, |a, p| a + *p) * (1.0 / n as f32);
            for i in 0..n {
                let (Some(a), Some(b)) = (poly.get(i).copied(), poly.get((i + 1) % n).copied()) else { continue };
                out.corners.push((fi, i, m.apply(a)));
                let mid = (a + b) * 0.5;
                let (sa, sb, sm) = (m.apply(a), m.apply(b), m.apply(mid));
                let along = sb - sa;
                let len = along.length().max(1e-3);
                let t = along * (1.0 / len);
                let mut normal = Vec2::new(t.y, -t.x);
                // outward: away from the frame's middle
                if (sm - m.apply(centre)).x * normal.x + (sm - m.apply(centre)).y * normal.y < 0.0 {
                    normal = normal * -1.0;
                }
                out.sides.push((fi, i, sm));
                let wedge = sm + normal * (FRAME_WEDGE_OUT * density) + t * (FRAME_WEDGE_ALONG * density);
                out.wedges.push((fi, i, wedge, normal));
            }
        }
        Some(out)
    }

    /// The frame handle under screen point `at` (the object tool, a frame folder chosen).
    pub(super) fn frame_handle_at(&self, at: Vec2) -> Option<FrameGrab> {
        let h = self.frame_handles()?;
        let reach = self.handle_reach();
        if let Some((f, i, _)) = h.corners.iter().find(|(_, _, q)| q.distance(at) <= reach) {
            return Some(FrameGrab::Corner(*f, *i));
        }
        if let Some((f, i, _, _)) = h.wedges.iter().find(|(_, _, q, _)| q.distance(at) <= reach) {
            return Some(FrameGrab::Wedge(*f, *i));
        }
        h.sides.iter().find(|(_, _, q)| q.distance(at) <= reach).map(|(f, i, _)| FrameGrab::Side(*f, *i))
    }

    /// The chosen frame folder's frames as `was` with handle `grab` moved by `d` (canvas pixels):
    /// a corner alone, or a side's two corners (measured).
    pub(super) fn frame_moved(&mut self, was: &FrameBorder, grab: FrameGrab, d: Vec2) {
        let mut border = was.clone();
        match grab {
            FrameGrab::Corner(f, i) => {
                if let Some(p) = border.frames.get_mut(f).and_then(|poly| poly.get_mut(i)) {
                    *p = *p + d;
                }
            }
            FrameGrab::Side(f, i) => {
                if let Some(poly) = border.frames.get_mut(f) {
                    let n = poly.len();
                    for k in [i, (i + 1) % n.max(1)] {
                        if let Some(p) = poly.get_mut(k) {
                            *p = *p + d;
                        }
                    }
                }
            }
            FrameGrab::Wedge(..) => return,
        }
        let id = self.layer;
        if let Some(l) = self.document.layer_mut(id) {
            l.frame = Some(border);
        }
        self.document.refresh_frame(id);
        self.changed();
    }

    /// A press on a side's wedge: that side out past the canvas's edge it faces, straight along
    /// it (measured: 20 px past the edge), as one "Edit frame border" step.
    pub(super) fn frame_side_out(&mut self, f: usize, i: usize) -> bool {
        let Some(h) = self.frame_handles() else { return false };
        let Some((_, _, _, normal)) = h.wedges.iter().find(|(ff, ii, _, _)| *ff == f && *ii == i).copied() else {
            return false;
        };
        let (w, ht) = (self.document.width as f32, self.document.height as f32);
        self.edit_chosen_frame(|b| {
            let Some(poly) = b.frames.get_mut(f) else { return };
            let n = poly.len();
            for k in [i, (i + 1) % n.max(1)] {
                let Some(p) = poly.get_mut(k) else { continue };
                if normal.x.abs() >= normal.y.abs() {
                    p.x = if normal.x > 0.0 { w + FRAME_BLEED } else { -FRAME_BLEED };
                } else {
                    p.y = if normal.y > 0.0 { ht + FRAME_BLEED } else { -FRAME_BLEED };
                }
            }
        })
    }

    /// The tint over what lies outside the chosen layer's frame folder's frames: its mask and how
    /// strong (measured: the folder chosen, or a layer inside it).
    pub fn frame_outside(&self) -> Option<(LayerId, f32)> {
        let folder = self.document.frame_folder_of(self.layer)?;
        Some((folder, if folder == self.layer { OUTSIDE_FOLDER } else { OUTSIDE_INSIDE }))
    }
}

/// The most parts a frame is divided into across or down.
pub const MAX_DIVISIONS: u32 = 100;

/// How far past the canvas's edge a side's wedge sends it (measured: 20 px at 72 dpi).
pub const FRAME_BLEED: f32 = 20.0;
/// A side's wedge: how far out from the side's middle and along it (measured ~20 and ~13 px at
/// 150 %), interface units.
const FRAME_WEDGE_OUT: f32 = 20.0 / 1.5;
const FRAME_WEDGE_ALONG: f32 = 13.0 / 1.5;

/// A frame folder's handles on the screen (measured with the object tool): each frame's corners
/// (small squares), a disc on each side's middle and a pale yellow wedge outside it (with the
/// way out), each with its frame and corner or side.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct FrameHandles {
    pub corners: Vec<(usize, usize, Vec2)>,
    pub sides: Vec<(usize, usize, Vec2)>,
    pub wedges: Vec<(usize, usize, Vec2, Vec2)>,
}

/// Which frame handle is held: frame f's corner i, its side i (from corner i), or its side i's
/// wedge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameGrab {
    Corner(usize, usize),
    Side(usize, usize),
    Wedge(usize, usize),
}

/// A freehand path thinned to its turns: points within `tolerance` of the line between kept ones
/// dropped (Douglas–Peucker), its end left off when it comes back onto its start.
pub(super) fn thin(pts: &[Vec2], tolerance: f32) -> Vec<Vec2> {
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
    fn dividing_with_the_folder_variant_makes_two_frame_folders() {
        let mut e = editor();
        let start = e.document().all().len();
        assert!(drag(&mut e, RECTANGLE, Vec2::new(200.0, 150.0), Vec2::new(900.0, 600.0)));
        let first = e.document().frame_folder_of(e.layer()).expect("folder");
        let made = e.document().all().len() - start;
        assert!(drag(&mut e, DIVIDE_FOLDER, Vec2::new(100.0, 420.0), Vec2::new(1000.0, 420.0)));
        let folders: Vec<_> = e.document().all().into_iter().filter(|l| l.frame.is_some()).collect();
        assert_eq!(folders.len(), 2);
        // one part each, the gutter between them, the frame's whole box shared
        assert!(folders.iter().all(|l| l.frame.as_ref().map(|f| f.frames.len()) == Some(1)));
        let ys = |l: &craftstudiopaint_engine::document::Layer| {
            let f = l.frame.as_ref().expect("frame");
            f.frames.iter().flatten().map(|p| p.y).fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)))
        };
        let (a, b) = (ys(folders[0]), ys(folders[1]));
        let (top, bottom) = if a.0 < b.0 { (a, b) } else { (b, a) };
        assert!(top.0 < 160.0 && bottom.1 > 590.0 && bottom.0 - top.1 > 40.0, "{top:?} {bottom:?}");
        // the new folder holds copies of the first's layers, named as the next frame
        assert_eq!(e.document().all().len() - start, 2 * made);
        let new = folders.iter().find(|l| l.id != first).expect("new folder");
        assert_eq!(new.name, "Frame 2");
        assert_eq!(e.layer(), first);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Comic/Frame border/Divide frame folder"));
        // undone in one step
        assert!(e.undo());
        assert_eq!(e.document().all().iter().filter(|l| l.frame.is_some()).count(), 1);
        // a line crossing nothing divides nothing
        assert!(!drag(&mut e, DIVIDE_FOLDER, Vec2::new(0.0, 650.0), Vec2::new(990.0, 650.0)));
    }

    #[test]
    fn a_division_takes_the_preferences_gutters_when_its_row_asks() {
        // the gap between the two parts' edges across a line at 420
        let gap = |prefs_gutters: bool| {
            let mut e = editor();
            e.set_prefs(crate::prefs::Prefs { horizontal_gutter: 120.0, vertical_gutter: 7.0, ..e.prefs().clone() });
            e.set_frame_settings(FrameSettings { prefs_gutters, ..e.frame_settings() });
            assert!(drag(&mut e, RECTANGLE, Vec2::new(200.0, 150.0), Vec2::new(900.0, 600.0)));
            assert!(drag(&mut e, DIVIDE, Vec2::new(100.0, 420.0), Vec2::new(1000.0, 420.0)));
            let f = e.document().layers.last().and_then(|l| l.frame.clone()).expect("frame");
            let ys = |i: usize| f.frames[i].iter().map(|p| p.y).collect::<Vec<f32>>();
            let (a, b) = (ys(0), ys(1));
            let top = |v: &[f32]| v.iter().copied().fold(f32::MAX, f32::min);
            let foot = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max);
            if top(&a) > top(&b) { top(&a) - foot(&b) } else { top(&b) - foot(&a) }
        };
        // the tool's own 50 px (measured), else the Preferences' 120
        assert!((gap(false) - 50.0).abs() <= 1.0, "{}", gap(false));
        assert!((gap(true) - 120.0).abs() <= 1.0, "{}", gap(true));
    }

    #[test]
    fn a_polyline_frame_closes_on_its_first_corner_and_the_pen_closes_itself() {
        let mut e = editor();
        let m = e.to_screen();
        for p in [(600.0, 100.0), (900.0, 100.0), (900.0, 300.0), (700.0, 350.0)] {
            assert!(e.frame_begin(m.apply(Vec2::new(p.0, p.1)), POLYLINE));
            e.frame_release();
        }
        assert!(matches!(e.frame_sketch(), Some(FrameSketch::Line { .. })));
        // a double press on the last corner closes it too, unless the preferences say not
        e.set_prefs(crate::prefs::Prefs { double_press_shape: false, ..e.prefs().clone() });
        assert!(e.frame_begin(m.apply(Vec2::new(700.0, 350.0)), POLYLINE));
        e.frame_release();
        assert!(e.frame_making() && e.document().layers.iter().all(|l| l.frame.is_none()));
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
    #[test]
    fn a_frames_corner_and_side_drag_and_its_wedge_sends_the_side_past_the_edge() {
        let mut e = editor();
        assert!(drag(&mut e, RECTANGLE, Vec2::new(200.0, 150.0), Vec2::new(800.0, 550.0)));
        let folder = e.document().frame_folder_of(e.layer()).unwrap();
        assert!(e.select_layer(folder));
        let frame = |e: &Editor| e.chosen_frame().unwrap().frames[0].clone();
        let h = e.frame_handles().unwrap();
        // measured: a square on each corner, a disc and a wedge on each side
        assert_eq!((h.corners.len(), h.sides.len(), h.wedges.len()), (4, 4, 4));
        let m = e.to_screen();
        // a corner moves alone (measured), one "Edit frame border" step
        let was = frame(&e);
        let tl = was[0];
        assert!(e.object_press(m.apply(tl)));
        e.object_to(m.apply(tl + Vec2::new(100.0, 100.0)));
        e.object_release();
        let f = frame(&e);
        assert!(f[0].distance(tl + Vec2::new(100.0, 100.0)) < 0.01);
        assert_eq!(f[1..], was[1..]);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Edit frame border"));
        assert!(e.undo());
        // a side's disc moves both its corners
        let sides = e.frame_handles().unwrap().sides;
        let (_, i, mid) = sides.into_iter().min_by(|a, b| a.2.x.total_cmp(&b.2.x)).unwrap();
        assert!(e.object_press(mid));
        e.object_to(mid + Vec2::new(-100.0, 0.0));
        e.object_release();
        let f = frame(&e);
        assert!(
            (f[i].x - (was[i].x - 100.0)).abs() < 0.01
                && (f[(i + 1) % 4].x - (was[(i + 1) % 4].x - 100.0)).abs() < 0.01
        );
        assert!(e.undo());
        // the top side's wedge: out past the canvas's top, 20 px (measured)
        let top = e.frame_handles().unwrap().wedges.into_iter().find(|w| w.3.y < -0.5).unwrap();
        assert!(e.object_press(top.2));
        e.object_release();
        let f = frame(&e);
        assert_eq!(f.iter().filter(|p| p.y == -FRAME_BLEED).count(), 2, "{f:?} {top:?}");
        assert_eq!(f.iter().filter(|p| (p.y - 550.0).abs() < 1.0).count(), 2, "{f:?}");
        // the frame's mask reaches the edge there
        let mask = &e.document().layer(folder).unwrap().mask.as_ref().unwrap().hidden;
        assert_eq!(mask.pixel(500, 0)[3], 0);
    }

    #[test]
    fn divide_equally_cuts_the_box_into_parts_each_in_its_own_folder() {
        let mut e = editor();
        assert!(drag(&mut e, RECTANGLE, Vec2::new(100.0, 100.0), Vec2::new(900.0, 600.0)));
        let folder = e.document().frame_folder_of(e.layer()).unwrap();
        e.select_layer(folder);
        assert!(e.divide_frames_equally(2, 2, 0));
        // measured: four folders "Frame 1"…"Frame 4", top to bottom, each with copies of the
        // layers, the last chosen; the cuts at the box's middles with the gutters
        let folders: Vec<(String, usize)> = e
            .document()
            .listed()
            .into_iter()
            .filter(|(_, l)| l.frame.is_some())
            .map(|(_, l)| (l.name.clone(), l.children.len()))
            .collect();
        assert_eq!(
            folders,
            [
                ("Frame 1".to_owned(), 2),
                ("Frame 2".to_owned(), 2),
                ("Frame 3".to_owned(), 2),
                ("Frame 4".to_owned(), 2)
            ]
        );
        assert_eq!(e.document().layer(e.layer()).map(|l| l.name.as_str()), Some("Frame 4"));
        let part = |name: &str| {
            let l = e.document().all().into_iter().find(|l| l.name == name).unwrap();
            l.frame.as_ref().unwrap().bounds().unwrap()
        };
        let (x0, y0, x1, y1) = part("Frame 1");
        assert!((x0 - 100.0).abs() < 1.0 && (y0 - 100.0).abs() < 1.0, "{x0} {y0}");
        // the vertical gutter (20) between the columns, the horizontal (50) between the rows
        assert!((x1 - 490.0).abs() < 1.0 && (y1 - 325.0).abs() < 1.0, "{x1} {y1}");
        let (x0, y0, _, _) = part("Frame 4");
        assert!((x0 - 510.0).abs() < 1.0 && (y0 - 375.0).abs() < 1.0, "{x0} {y0}");
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Divide frame border equally"));
        // kept in one folder: one step, four frames there
        assert!(e.undo());
        e.select_layer(folder);
        assert!(e.divide_frames_equally(2, 2, 2));
        assert_eq!(e.chosen_frame().map(|f| f.frames.len()), Some(4));
    }
}
