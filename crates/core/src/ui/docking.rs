//! Palettes pulled out of their booths to float in windows of their own, and docked again where the
//! marks show, as measured (`measurements/palettes.md` §1-3 in the workspace, pixels at 150 %).
//!
//! A palette's tab (or a collapsed column's icon) dragged takes that palette; the empty part of a tab
//! row takes its booth whole; a floating window's title bar takes the window. Over a booth's tab row
//! the palette goes in as a tab, over its room into the booth, near a booth's foot a new booth, near a
//! column's side a new column; over open room a palette floats there (a booth dragged whole stays).

use super::Ui;
use super::draw::{Align, Out, R, Shape};
use super::hits::{Action, Hit, WindowEdge};
use super::layout::{self, Booth, Column, Float, Palette, Side, Workspace};
use super::theme::Theme;
use crate::editor::Editor;
use crate::touch::Touches;

/// A floating window's frame at its sides and foot, and its title bar (measured: 8 px and 27 px).
pub const FRAME: f32 = 8.0 / 1.5;
pub const TITLE: f32 = 27.0 / 1.5;
/// How near an edge of a booth or a column counts as that edge (measured: 8.5 and 9.5 px in did, 15.5
/// and 16.5 px in didn't; ours: the mark's half, 12 px).
pub const EDGE: f32 = 12.0 / 1.5;
/// How near for a finger (ours: half the least width a finger is given to press), from a column's side
/// out over the canvas and in over the column; and from a booth's foot up over the booth.
pub const FINGER_EDGE: f32 = 24.0;
pub const FINGER_FOOT: f32 = 16.0;
/// The marks' bands: black, red, black, 6 px each (measured), at half strength.
pub const BAND: f32 = 6.0 / 1.5;
const RED: u32 = 0x80FF_0000;
const BLACK: u32 = 0x8000_0000;
/// A palette's room marked: inset 6 px (measured); the tab row's bar 12 px across (measured).
pub const INSET: f32 = 6.0 / 1.5;
pub const TAB_MARK: f32 = 12.0 / 1.5;
/// The ghost of a palette dragged: its content 16 px under the pointer (measured).
pub const GHOST_DOWN: f32 = 16.0 / 1.5;
/// A palette let go over open room: its window's top 11 px over the pointer (measured).
pub const DROP_UP: f32 = 11.0 / 1.5;
/// A palette taken from where its room isn't laid out (a folded column's icon): its room (GUESS).
const LOOSE_ROOM: (f32, f32) = (209.0, 228.0);
/// The least a floating window's content is resized to (ours).
pub const LEAST: (f32, f32) = (60.0, 40.0);

/// Its title bar's marks, from the window's top left and right (measured): the menu mark 15 px in and
/// 10 px down, three bars 13 px across; the fold mark a 13 x 2 px bar centred 41.5 px from the right,
/// its foot 19 px down; the close cross 11 px across centred 19.5 px from the right and 14 px down.
pub(super) const MENU_X: f32 = 15.0 / 1.5;
pub(super) const MENU_Y: f32 = 10.0 / 1.5;
const FOLD_X: f32 = 41.5 / 1.5;
const FOLD_FOOT: f32 = 19.0 / 1.5;
const CLOSE_X: f32 = 19.5 / 1.5;
const CLOSE_Y: f32 = 14.0 / 1.5;
/// The menu mark's grey, the fold mark's and the cross's (measured).
const MENU_MARK: u32 = 0x5F5F5F;
const FOLD_MARK: u32 = 0xAFAFAF;
const CLOSE_MARK: u32 = 0xB2B2B2;

/// The menu mark's colour in `th` (the light interface's its tabs' mark's: GUESS).
pub(super) fn menu_mark(th: &Theme) -> u32 {
    th.pick(MENU_MARK, th.tab_mark)
}
/// A floating window shown in a drag: half see-through (measured).
const DRAGGED_ALPHA: f32 = 0.5;

/// What a drag holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dragged {
    /// A palette (its tab, or a folded column's icon).
    Palette(Palette),
    /// A booth whole, by its tab row's empty part.
    Booth { side: Side, col: u8, booth: u8 },
    /// A floating window, by its title bar.
    Float(usize),
}

/// Where a drag would land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// A booth's tab row: a tab before its tab `at` (at the end when past the last).
    Tabs { side: Side, col: u8, booth: u8, at: u8 },
    /// A booth's room: its last tab.
    Room { side: Side, col: u8, booth: u8 },
    /// A new booth in the column, at its place `at`.
    Between { side: Side, col: u8, at: u8 },
    /// A new column on the side, at its place `at` (from the window's edge).
    Column { side: Side, at: u8 },
    /// A floating window's palettes.
    Float(usize),
    /// The booth at the canvas window's foot (only the Timeline palette goes there).
    Foot,
    /// Where it came from (its own icon on a strip): it stays.
    Home,
}

/// How a spot is marked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// A band of black, red and black (an edge).
    Band(R),
    /// A room gone red.
    Room(R),
    /// A red bar in a tab row.
    Bar(R),
}

/// A drag under way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockDrag {
    pub what: Dragged,
    /// How far into the ghost's content the pointer is across, and the content's size (units).
    pub grab_x: f32,
    pub size: (f32, f32),
    /// Where the pointer is.
    pub at: (f32, f32),
    /// Where it would land and its mark (none: open room).
    pub spot: Option<(Spot, Mark)>,
}

impl Workspace {
    /// The column at `side`, `col` and its booths' rectangles as the frame lays them out in `area`
    /// (the pinned strip and the tablet app's foot line left out, as the column draws them).
    fn booth_rects(&self, f: &layout::Frame, side: Side, col: u8) -> Vec<(R, R)> {
        let Some(c) = self.column(side, col) else { return Vec::new() };
        let list = if side == Side::Left { &f.left } else { &f.right };
        let Some(&(mut r, _)) = list.get(usize::from(col)) else { return Vec::new() };
        let m = self.metrics();
        if c.pinned_strip && !c.collapsed {
            r = if side == Side::Right { r.split_right(m.strip).1 } else { r.split_left(m.strip).1 };
        }
        if self.app {
            r = r.split_bottom(layout::DEVICE_LINE).1;
        }
        layout::booths(c, r, &m)
    }

    /// Takes what a drag holds out, leaving empty shells where it was (`sweep` clears them): the
    /// palettes as a booth of their own, with their room's size.
    fn take(&mut self, what: Dragged, room: (f32, f32)) -> Option<(Booth, (f32, f32))> {
        match what {
            Dragged::Palette(p) => {
                // (a hidden one by its button on the right strip: shown in its place first)
                self.restore(p);
                let booth = if let Some((side, c, b, t)) = self.find(p) {
                    self.column_mut(side, c)?.booths.get_mut(usize::from(b)).map(|b| (b, usize::from(t)))
                } else if let Some((f, t)) = self.find_float(p) {
                    self.floats.get_mut(f).map(|f| (&mut f.booth, t))
                } else if let Some(t) = self.find_foot(p) {
                    Some((&mut self.foot, t))
                } else {
                    None
                };
                let (booth, t) = booth?;
                booth.tabs.remove(t);
                booth.all.retain(|q| *q != p);
                booth.front = match booth.front {
                    f if f == t => 0,
                    f if f > t => f - 1,
                    f => f,
                };
                Some((Booth { tabs: vec![p], front: 0, height: None, all: vec![p] }, room))
            }
            Dragged::Booth { side, col, booth } => {
                let b = self.column_mut(side, col)?.booths.get_mut(usize::from(booth))?;
                let taken = std::mem::replace(b, Booth { tabs: Vec::new(), front: 0, height: None, all: Vec::new() });
                Some((Booth { height: None, ..taken }, room))
            }
            Dragged::Float(i) => {
                let f = self.floats.get_mut(i)?;
                let taken = std::mem::replace(
                    &mut f.booth,
                    Booth { tabs: Vec::new(), front: 0, height: None, all: Vec::new() },
                );
                Some((taken, (f.w, f.h)))
            }
        }
    }

    /// Puts `booth` where `spot` says (the places as they were before the drag took anything out,
    /// shells kept): it shows in front there.
    fn put(&mut self, booth: Booth, room: (f32, f32), spot: Spot) {
        let into = |target: &mut Booth, at: Option<usize>| {
            let at = at.unwrap_or(target.tabs.len()).min(target.tabs.len());
            let before = at.checked_sub(1).and_then(|k| target.tabs.get(k)).copied();
            for (k, p) in booth.tabs.iter().enumerate() {
                target.tabs.insert(at + k, *p);
            }
            // in the booth's whole list after the tab before it (hidden ones stay where they were)
            let mut place = before.and_then(|b| target.all.iter().position(|q| *q == b)).map_or(0, |i| i + 1);
            if before.is_none() && at > 0 {
                place = target.all.len();
            }
            for p in &booth.all {
                target.all.insert(place.min(target.all.len()), *p);
                place += 1;
            }
            target.front = at;
        };
        // (a right strip folded to its bar hides the docks beside it: it opens for what lands there)
        if let Spot::Column { side: Side::Right, .. } = spot
            && let Some(strip) = self.right.first_mut().filter(|c| c.booths.is_empty())
        {
            strip.strip = true;
        }
        match spot {
            Spot::Tabs { side, col, booth: b, at } => {
                if let Some(c) = self.column_mut(side, col) {
                    if c.page.is_some_and(|p| p != b) {
                        c.page = None;
                    }
                    c.collapsed = false;
                    if let Some(t) = c.booths.get_mut(usize::from(b)) {
                        into(t, Some(usize::from(at)));
                    }
                }
            }
            Spot::Room { side, col, booth: b } => {
                if let Some(c) = self.column_mut(side, col) {
                    if c.page.is_some_and(|p| p != b) {
                        c.page = None;
                    }
                    c.collapsed = false;
                    if let Some(t) = c.booths.get_mut(usize::from(b)) {
                        into(t, None);
                    }
                }
            }
            Spot::Between { side, col, at } => {
                if let Some(c) = self.column_mut(side, col) {
                    let at = usize::from(at).min(c.booths.len());
                    c.booths.insert(at, Booth { height: None, front: booth.front.min(booth.tabs.len()), ..booth });
                    c.page = None;
                    c.collapsed = false;
                }
            }
            Spot::Column { side, at } => {
                let cols = if side == Side::Left { &mut self.left } else { &mut self.right };
                let at = usize::from(at).min(cols.len());
                let width = room.0.clamp(layout::MIN_COLUMN, 800.0);
                // (the Tool palette's own column folds to its bar alone, as shipped)
                let strip = booth.all != [Palette::Tool];
                cols.insert(at, Column { strip, ..Column::new(width, vec![Booth { height: None, ..booth }]) });
            }
            Spot::Float(i) => {
                if let Some(f) = self.floats.get_mut(i) {
                    f.folded = false;
                    into(&mut f.booth, None);
                }
            }
            Spot::Foot => into(&mut self.foot, None),
            Spot::Home => {}
        }
    }

    /// Clears the shells a move left: booths holding nothing (a column's page kept on its booth),
    /// columns left without booths (not the desktop's strip, which never holds any), floating windows
    /// holding nothing (measured: an emptied column goes).
    fn sweep(&mut self) {
        for cols in [&mut self.left, &mut self.right] {
            cols.retain_mut(|c| {
                if c.booths.is_empty() {
                    return true;
                }
                let paged = c.page.and_then(|p| c.booths.get(usize::from(p)).map(|b| b.all.clone()));
                c.booths.retain(|b| !b.all.is_empty());
                c.page = paged.and_then(|all| c.booths.iter().position(|b| b.all == all)).map(|i| i as u8);
                // (the page's palette moved away: the column's own booths come back; nothing left to
                // show beside the tablet's strip: the dock shuts, its buttons stay)
                if c.page.is_some_and(|p| c.booths.get(usize::from(p)).is_none_or(|b| b.tabs.is_empty())) {
                    c.page = None;
                }
                if c.pinned_strip && c.hides_all() {
                    c.collapsed = true;
                }
                for b in &mut c.booths {
                    b.front = b.front.min(b.tabs.len().saturating_sub(1));
                }
                !c.booths.is_empty()
            });
        }
        self.floats.retain(|f| !f.booth.all.is_empty());
    }

    /// Shows `palette` in front where it is (a hidden one back in its place first, a floating one at
    /// its window's place, opened): a material palette or Quick Access in the right dock's page booth
    /// shows alone there, on its page (measured: the column shows it alone, one at a time).
    pub fn bring(&mut self, palette: Palette) {
        self.restore(palette);
        // (a material palette's button on the strip comes back with it)
        if let Palette::Material(k) = palette {
            self.keep_strip_material(k, true);
        }
        if let Some(t) = self.find_foot(palette) {
            self.foot.front = t;
            return;
        }
        if let Some((f, t)) = self.find_float(palette) {
            if let Some(f) = self.floats.get_mut(f) {
                f.booth.front = t;
                f.folded = false;
            }
            return;
        }
        let Some((side, c, b, tab)) = self.find(palette) else { return };
        let Some(col) = self.column_mut(side, c) else { return };
        col.collapsed = false;
        let Some(booth) = col.booths.get_mut(usize::from(b)) else { return };
        if palette.paged() && booth.paged() {
            booth.tabs.retain(|p| *p == palette);
            booth.front = 0;
            col.page = Some(b);
        } else {
            booth.front = usize::from(tab);
            if col.page.is_some_and(|p| p != b) {
                col.page = None;
            }
        }
    }

    /// Moves what a drag holds to `spot` (none: a palette floats with its window at `float`; anything
    /// else stays). False when nothing moved.
    pub fn dock(&mut self, what: Dragged, spot: Option<Spot>, room: (f32, f32), float: (f32, f32)) -> bool {
        if self.hidden.is_some() || no_move(self, what, spot) {
            return false;
        }
        if spot.is_none() && !matches!(what, Dragged::Palette(_)) {
            return false;
        }
        // a tab moved along its own row: the places after it one fewer once it is out
        let spot = match (what, spot) {
            (Dragged::Palette(p), Some(Spot::Tabs { side, col, booth, at })) => {
                let shift = self.find(p).is_some_and(|(s, c, b, t)| (s, c, b) == (side, col, booth) && t < at);
                Some(Spot::Tabs { side, col, booth, at: if shift { at - 1 } else { at } })
            }
            _ => spot,
        };
        let Some((booth, room)) = self.take(what, room) else { return false };
        match spot {
            Some(s) => self.put(booth, room, s),
            None => self.floats.push(Float { booth, x: float.0, y: float.1, w: room.0, h: room.1, folded: false }),
        }
        self.sweep();
        true
    }
}

/// Whether dropping `what` on `spot` would leave everything as it is: a palette on its own booth when
/// it is the booth's only palette, a booth or a window on itself.
fn no_move(w: &Workspace, what: Dragged, spot: Option<Spot>) -> bool {
    let Some(spot) = spot else { return false };
    if spot == Spot::Home {
        return true;
    }
    let home = |side: Side, col: u8, booth: u8| match spot {
        Spot::Tabs { side: s, col: c, booth: b, .. } | Spot::Room { side: s, col: c, booth: b } => {
            (s, c, b) == (side, col, booth)
        }
        Spot::Between { side: s, col: c, at } => (s, c) == (side, col) && (at == booth || at == booth + 1),
        _ => false,
    };
    match what {
        Dragged::Palette(p) => match w.find(p) {
            Some((side, col, booth, _)) => {
                let alone = w
                    .column(side, col)
                    .and_then(|c| c.booths.get(usize::from(booth)))
                    .is_some_and(|b| b.all.len() == 1);
                alone && home(side, col, booth)
            }
            None if w.find_foot(p).is_some() => spot == Spot::Foot,
            None => w.find_float(p).is_some_and(|(f, t)| {
                spot == Spot::Float(f)
                    && w.floats.get(f).is_some_and(|x| x.booth.tabs.len() == 1 || t + 1 == x.booth.tabs.len())
            }),
        },
        Dragged::Booth { side, col, booth } => home(side, col, booth),
        Dragged::Float(i) => spot == Spot::Float(i),
    }
}

/// Whether `what` is the Timeline palette alone (the palette, or a floating window holding only it).
fn is_timeline(w: &Workspace, what: Dragged) -> bool {
    match what {
        Dragged::Palette(p) => p == Palette::Timeline,
        Dragged::Float(i) => w.floats.get(i).is_some_and(|f| f.booth.all == [Palette::Timeline]),
        Dragged::Booth { .. } => false,
    }
}

/// The canvas window's foot as a drop place for `what`: the booth where it stands, or (nothing shown
/// there) the room it would take. Only the Timeline palette goes there.
fn foot_spot(ui: &Ui, what: Dragged, f: &layout::Frame) -> Option<R> {
    if !is_timeline(&ui.work, what) || f.canvas.w <= 0.0 {
        return None;
    }
    if f.timeline.h > 0.0 {
        return Some(f.timeline);
    }
    let h = super::timeline::BOOTH_HEIGHT.min(f.canvas.h * 0.6);
    Some(R::new(f.canvas.x, f.canvas.bottom() - h, f.canvas.w, h))
}

/// Where a drag of `what` would land with the pointer at (`x`, `y`), and its mark (none: open room).
pub fn spot_at(ui: &Ui, what: Dragged, x: f32, y: f32) -> Option<(Spot, Mark)> {
    let w = &ui.work;
    // floating windows lie over the docks
    for (i, f) in w.floats.iter().enumerate().rev() {
        if f.booth.tabs.is_empty() || what == Dragged::Float(i) {
            continue;
        }
        let win = window_rect(ui, f);
        if win.contains(x, y) {
            let room = if f.folded { win } else { content_rect(ui, f) };
            return Some((Spot::Float(i), Mark::Room(room.inset(INSET))));
        }
    }
    let frame = ui.layout_frame();
    let m = w.metrics();
    // the canvas window's foot takes the Timeline palette (and a window holding only it)
    if let Some(foot) = foot_spot(ui, what, &frame)
        && foot.contains(x, y)
    {
        return Some((Spot::Foot, Mark::Room(foot.inset(INSET))));
    }
    if let Some((side, at, line)) = column_line(ui, &frame, x, y) {
        return Some((Spot::Column { side, at }, Mark::Band(line)));
    }
    let foot_reach = if by_finger(ui) { FINGER_FOOT } else { EDGE };
    for side in [Side::Left, Side::Right] {
        let (cols, rects) = if side == Side::Left { (&w.left, &frame.left) } else { (&w.right, &frame.right) };
        for (k, (col, (r, _))) in cols.iter().zip(rects).enumerate() {
            if r.w <= 0.0 || !r.contains(x, y) {
                continue;
            }
            if let Some(strip) = strip_room(col, *r, side, &m)
                && strip.contains(x, y)
            {
                return strip_spot(ui, what, side, k as u8, strip, y);
            }
            let booths = w.booth_rects(&frame, side, k as u8);
            let shown: Vec<usize> = (0..booths.len()).filter(|i| col.booth_shown(*i)).collect();
            for (n, &i) in shown.iter().enumerate() {
                let Some(&(b, sp)) = booths.get(i) else { continue };
                // its foot (the splitter under it, or the column's foot): a new booth there
                let foot = if sp.h > 0.0 { sp.y + sp.h / 2.0 } else { b.bottom() };
                let next = shown.get(n + 1).map_or(col.booths.len(), |j| *j);
                let over = foot - y;
                if over <= foot_reach.min((b.h / 3.0).max(EDGE)) && over >= -EDGE && x >= b.x && x < b.right() {
                    let mark = R::new(b.x, foot - EDGE, b.w, 2.0 * EDGE);
                    return Some((Spot::Between { side, col: k as u8, at: next.min(i + 1) as u8 }, Mark::Band(mark)));
                }
                if !b.contains(x, y) {
                    continue;
                }
                let (row, room) = b.split_top(m.tab_row);
                if row.contains(x, y) {
                    let (at, bar) = tab_place(ui, side, k as u8, i as u8, row, x);
                    return Some((Spot::Tabs { side, col: k as u8, booth: i as u8, at }, Mark::Bar(bar)));
                }
                return Some((Spot::Room { side, col: k as u8, booth: i as u8 }, Mark::Room(room.inset(INSET))));
            }
        }
    }
    None
}

/// Whether the press under way is a finger's (the edges reach further for it: [`FINGER_EDGE`]).
fn by_finger(ui: &Ui) -> bool {
    ui.press.is_some_and(|p| p.finger)
}

/// A line a new column can go on: where it is across, how far it reaches towards the window's edge
/// and towards the canvas, the place a column there takes, its top and height.
struct Line {
    x: f32,
    out: f32,
    canvas: f32,
    at: usize,
    top: f32,
    h: f32,
}

/// The line between two columns, or beside a side's first or last one, that (`x`, `y`) is near enough
/// to: the side, the place a new column there takes, and the line's band. A folded column's lines
/// count as an open one's, and a side with no column showing has the window's edge for its line (both
/// GUESS: only open columns were measured).
fn column_line(ui: &Ui, frame: &layout::Frame, x: f32, y: f32) -> Option<(Side, u8, R)> {
    let w = &ui.work;
    let reach = if by_finger(ui) { FINGER_EDGE } else { EDGE };
    // (a narrow column keeps a third of its width for its own room)
    let into = |r: &R| (r.w / 3.0).min(reach);
    let mut best: Option<(f32, Side, u8, R)> = None;
    for side in [Side::Left, Side::Right] {
        let (cols, rects) = if side == Side::Left { (&w.left, &frame.left) } else { (&w.right, &frame.right) };
        let shown: Vec<(usize, &Column, R, R)> = cols
            .iter()
            .zip(rects)
            .enumerate()
            .filter(|(_, (_, (r, _)))| r.w > 0.0)
            .map(|(k, (c, (r, split)))| (k, c, *r, *split))
            .collect();
        let mut lines: Vec<Line> = Vec::new();
        for (n, (k, c, r, split)) in shown.iter().enumerate() {
            // (no line at the window's edge beside a right strip: it stays outermost)
            let edge_strip = side == Side::Right && (c.pinned_strip || c.booths.is_empty());
            if n == 0 && !edge_strip {
                let outer = if side == Side::Left { r.x } else { r.right() };
                lines.push(Line { x: outer, out: reach, canvas: into(r), at: *k, top: r.y, h: r.h });
            }
            let inner = if side == Side::Left { r.right() + split.w / 2.0 } else { r.x - split.w / 2.0 };
            let canvas = shown.get(n + 1).map_or(reach, |(_, _, r, _)| into(r));
            lines.push(Line { x: inner, out: into(r), canvas, at: k + 1, top: r.y, h: r.h });
        }
        if shown.is_empty() {
            let edge = if side == Side::Left { ui.area.x } else { ui.area.right() };
            let top = frame.menu_bar.bottom();
            let h = (ui.area.bottom() - top).max(0.0);
            lines.push(Line { x: edge, out: reach, canvas: reach, at: cols.len(), top, h });
        }
        for l in lines {
            // how far towards the canvas the pointer is
            let d = if side == Side::Left { x - l.x } else { l.x - x };
            let near = d <= l.canvas && -d <= l.out && y >= l.top && y < l.top + l.h;
            if near && best.is_none_or(|b| d.abs() < b.0) {
                best = Some((d.abs(), side, l.at as u8, R::new(l.x - EDGE, l.top, 2.0 * EDGE, l.h)));
            }
        }
    }
    best.map(|(_, side, at, band)| (side, at, band))
}

/// The part of column `col` in `r` that shows icons or only its bar: all of a folded one and of the
/// desktop's right strip, the strip kept beside the tablet's open dock.
fn strip_room(col: &Column, r: R, side: Side, m: &layout::Metrics) -> Option<R> {
    if col.collapsed || col.booths.is_empty() {
        return Some(r);
    }
    col.pinned_strip.then(|| if side == Side::Right { r.split_right(m.strip).0 } else { r.split_left(m.strip).0 })
}

/// Where a drag over the icons (or the bar) of the folded column `side`, `col` lands, its strip in
/// `strip`: on an icon, before or after it in its booth; elsewhere the booth nearest; on a strip of a
/// side without booths, a new column beside it (GUESS: a folded column wasn't measured). What is
/// dragged let go on its own icon stays where it is.
fn strip_spot(ui: &Ui, what: Dragged, side: Side, col: u8, strip: R, y: f32) -> Option<(Spot, Mark)> {
    let whole = Mark::Room(strip.inset(INSET.min(strip.w / 4.0)));
    let middle = |r: &R| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let mut near: Option<(f32, R, u8, u8, u8)> = None;
    for (r, h) in ui.hits.iter().filter(|(r, _)| strip.contains(middle(r).0, middle(r).1)) {
        let on = y >= r.y && y < r.bottom();
        if on && ui.dragged_by(*h, middle(r)) == Some(what) {
            return Some((Spot::Home, Mark::Room(*r)));
        }
        if let Hit::StripIcon { side: s, col: c, booth, tab } | Hit::Tab { side: s, col: c, booth, tab } = *h
            && s == side
        {
            let off = if on { 0.0 } else { (y - middle(r).1).abs() };
            if near.is_none_or(|n| off < n.0) {
                near = Some((off, *r, c, booth, tab));
            }
        }
    }
    if let Some((off, r, c, booth, tab)) = near {
        if off > 0.0 {
            return Some((Spot::Room { side, col: c, booth }, whole));
        }
        let after = y >= middle(&r).1;
        let line = if after { r.bottom() } else { r.y };
        let bar = R::new(r.x, line - TAB_MARK / 2.0, r.w, TAB_MARK);
        return Some((Spot::Tabs { side, col: c, booth, at: tab + u8::from(after) }, Mark::Bar(bar)));
    }
    // folded to its bar: the first booth it shows opened
    let booths = &ui.work.column(side, col)?.booths;
    let shows = |b: &Booth| !b.tabs.is_empty();
    let first = booths.iter().position(|b| shows(b) && !b.paged()).or_else(|| booths.iter().position(shows));
    Some(match first {
        Some(b) => (Spot::Room { side, col, booth: b as u8 }, whole),
        None => {
            let edge = if side == Side::Left { strip.right() } else { strip.x };
            let band = R::new(edge - EDGE, strip.y, 2.0 * EDGE, strip.h);
            (Spot::Column { side, at: col + 1 }, Mark::Band(band))
        }
    })
}

/// Where a tab dropped on booth (`side`, `col`, `booth`)'s tab row `row` at `x` goes (before the tab
/// whose middle is past `x`), and its bar: 12 px from the tab's left line (after the last tab: from
/// its right line, measured), the row's height. From the tabs as last drawn.
fn tab_place(ui: &Ui, side: Side, col: u8, booth: u8, row: R, x: f32) -> (u8, R) {
    let mut tabs: Vec<(u8, R)> = ui
        .hits
        .iter()
        .filter_map(|(r, h)| match *h {
            Hit::Tab { side: s, col: c, booth: b, tab }
                if (s, c, b) == (side, col, booth) && row.contains(r.x + 0.1, r.y + 0.1) =>
            {
                Some((tab, *r))
            }
            _ => None,
        })
        .collect();
    tabs.sort_by_key(|t| t.0);
    let line = 1.0 / 1.5;
    let at = tabs.iter().filter(|(_, r)| r.x + r.w / 2.0 < x).count();
    let bar_x = match tabs.get(at) {
        Some((_, r)) => r.x - line,
        None => tabs.last().map_or(row.x + 33.0 / 1.5, |(_, r)| r.right() + line),
    };
    (at as u8, R::new(bar_x, row.y, TAB_MARK, row.h))
}

/// A floating window's rectangle, kept inside the interface's area (its title bar reachable).
pub fn window_rect(ui: &Ui, f: &Float) -> R {
    let a = ui.area;
    let w = f.w + 2.0 * FRAME;
    let h = TITLE + FRAME + if f.folded { 0.0 } else { f.h + tab_rows(ui, f) };
    let x = f.x.min(a.right() - w).max(a.x);
    let y = f.y.min(a.bottom() - TITLE).max(a.y);
    R::new(x, y, w, h)
}

/// The tab row a floating window shows over its palette when it holds several (ours: as a booth's).
fn tab_rows(ui: &Ui, f: &Float) -> f32 {
    if f.booth.tabs.len() > 1 { ui.work.metrics().tab_row } else { 0.0 }
}

/// A floating window's room for its palette (under its tab row when it has one).
pub fn content_rect(ui: &Ui, f: &Float) -> R {
    let win = window_rect(ui, f);
    let top = TITLE + tab_rows(ui, f);
    R::new(win.x + FRAME, win.y + top, f.w, f.h)
}

/// The room of palette `p` where it is laid out now (its booth's room under the tab row, or its
/// floating window's), and its left.
pub(super) fn room_of(ui: &Ui, p: Palette) -> Option<R> {
    let w = &ui.work;
    if w.pop == Some(p) {
        return ui.pop_at.map(super::strip_pop::room);
    }
    if let Some((f, _)) = w.find_float(p) {
        return w.floats.get(f).map(|f| content_rect(ui, f));
    }
    if w.find_foot(p).is_some() {
        let room = super::timeline::foot_room(ui.layout_frame().timeline);
        return (room.w > 0.0 && room.h > 0.0).then_some(room);
    }
    let (side, col, b, _) = w.find(p)?;
    let frame = ui.layout_frame();
    let c = w.column(side, col)?;
    if c.collapsed {
        return None;
    }
    let (r, _) = *w.booth_rects(&frame, side, col).get(usize::from(b))?;
    let room = r.split_top(w.metrics().tab_row).1;
    (room.w > 0.0 && room.h > 0.0).then_some(room)
}

impl Ui {
    /// The press on the interface moved to (`x`, `y`): a drag of a palette, a booth or a floating window
    /// starts (past the slop) or follows. True when it is one.
    pub(crate) fn dock_follow(&mut self, hit: Hit, start: (f32, f32), x: f32, y: f32, slop: f32) -> bool {
        if self.dock_drag.is_none() {
            if self.work.locked || self.work.hidden.is_some() || (x - start.0).hypot(y - start.1) <= slop {
                return false;
            }
            let Some(what) = self.dragged_by(hit, start) else { return false };
            let (grab_x, size) = match what {
                Dragged::Palette(p) => match room_of(self, p) {
                    Some(r) => ((start.0 - r.x).clamp(0.0, r.w), (r.w, r.h)),
                    None => (LOOSE_ROOM.0 / 2.0, LOOSE_ROOM),
                },
                Dragged::Booth { side, col, booth } => {
                    let frame = self.layout_frame();
                    let r = self.work.booth_rects(&frame, side, col).get(usize::from(booth)).map(|b| b.0);
                    r.map_or((0.0, LOOSE_ROOM), |r| ((start.0 - r.x).clamp(0.0, r.w), (r.w, r.h)))
                }
                Dragged::Float(_) => return false,
            };
            self.dock_drag = Some(DockDrag { what, grab_x, size, at: (x, y), spot: None });
        }
        let Some(mut d) = self.dock_drag else { return false };
        d.at = (x, y);
        d.spot = spot_at(self, d.what, x, y);
        self.dock_drag = Some(d);
        true
    }

    /// What a press on `hit` drags: a palette by its tab or icon, a booth by its tab row's empty part.
    /// A right strip's material button (pressed at `at`) drags its palette, open or not.
    fn dragged_by(&self, hit: Hit, at: (f32, f32)) -> Option<Dragged> {
        let w = &self.work;
        let tab_of = |side: Side, col: u8, booth: u8, tab: u8| -> Option<Palette> {
            w.column(side, col)?.booths.get(usize::from(booth))?.tabs.get(usize::from(tab)).copied()
        };
        match hit {
            Hit::Tab { side, col, booth, tab } | Hit::StripIcon { side, col, booth, tab } => {
                tab_of(side, col, booth, tab).map(Dragged::Palette)
            }
            Hit::FloatTab(f, t) => {
                w.floats.get(usize::from(f))?.booth.tabs.get(usize::from(t)).copied().map(Dragged::Palette)
            }
            Hit::BoothGrip { side, col, booth } => Some(Dragged::Booth { side, col, booth }),
            Hit::Act(Action::ShowMaterial(k)) => Some(Dragged::Palette(Palette::Material(k))),
            // (the strip's button of another palette open on the dock's page; the same command on the
            // command bar and in the menus drags nothing)
            Hit::Act(Action::TogglePalette(p))
                if p.paged() && self.layout_frame().right.iter().any(|(r, _)| r.contains(at.0, at.1)) =>
            {
                Some(Dragged::Palette(p))
            }
            Hit::FootTab => w.find_foot(Palette::Timeline).map(|_| Dragged::Palette(Palette::Timeline)),
            _ => None,
        }
    }

    /// A floating window's title bar dragged by (`dx`, `dy`) to (`x`, `y`): the window moves with it,
    /// the spot under the pointer marked.
    pub(crate) fn float_moved(&mut self, i: u8, dx: f32, dy: f32, x: f32, y: f32) {
        let i = usize::from(i);
        if self.work.locked {
            return;
        }
        let a = self.area;
        let Some(f) = self.work.floats.get(i).cloned() else { return };
        let win = window_rect(self, &f);
        if let Some(f) = self.work.floats.get_mut(i) {
            // from where it shows (a window kept in from the area's edge moves from there)
            f.x = (win.x + dx).min(a.right() - win.w).max(a.x);
            f.y = (win.y + dy).min(a.bottom() - TITLE).max(a.y);
        }
        let what = Dragged::Float(i);
        // (a press on the title bar that hasn't gone anywhere yet docks nothing)
        let still = self.press.is_some_and(|p| (x - p.start.0).hypot(y - p.start.1) <= super::SCROLL_SLOP);
        let spot = if still { None } else { spot_at(self, what, x, y) };
        self.dock_drag = Some(DockDrag { what, grab_x: 0.0, size: (f.w, f.h), at: (x, y), spot });
    }

    /// A floating window resized from its frame's `edge` by (`dx`, `dy`).
    pub(crate) fn float_resized(&mut self, i: u8, edge: WindowEdge, dx: f32, dy: f32) {
        let Some(f) = self.work.floats.get_mut(usize::from(i)) else { return };
        let (west, east, north, south) = match edge {
            WindowEdge::West => (true, false, false, false),
            WindowEdge::East => (false, true, false, false),
            WindowEdge::South => (false, false, false, true),
            WindowEdge::North => (false, false, true, false),
            WindowEdge::SouthWest => (true, false, false, true),
            WindowEdge::SouthEast => (false, true, false, true),
            WindowEdge::NorthWest => (true, false, true, false),
            WindowEdge::NorthEast => (false, true, true, false),
        };
        if east {
            f.w = (f.w + dx).max(LEAST.0);
        }
        if west {
            let w = (f.w - dx).max(LEAST.0);
            f.x += f.w - w;
            f.w = w;
        }
        if south {
            f.h = (f.h + dy).max(LEAST.1);
        }
        if north {
            let h = (f.h - dy).max(LEAST.1);
            f.y += f.h - h;
            f.h = h;
        }
    }

    /// The drag let go at (`x`, `y`): what it held goes where its mark showed (a palette over open room
    /// floats there; a floating window stays where it was moved). True when the layout changed.
    pub(crate) fn dock_drop(&mut self, e: &mut Editor, d: DockDrag) -> bool {
        let (x, y) = d.at;
        let spot = d.spot.map(|s| s.0);
        let float = (x - d.grab_x - FRAME, y - DROP_UP);
        self.work.pop = None;
        let moved = self.work.dock(d.what, spot, d.size, float);
        if moved {
            self.sync_viewport(e);
        }
        moved
    }

    /// A floating window's buttons: folded to its title bar or opened again; closed (its palettes
    /// hidden, its place and size kept to show them there again: measured).
    pub(crate) fn float_fold(&mut self, i: u8) {
        if let Some(f) = self.work.floats.get_mut(usize::from(i)) {
            f.folded = !f.folded;
        }
    }

    pub(crate) fn float_close(&mut self, i: u8) {
        if let Some(f) = self.work.floats.get_mut(usize::from(i)) {
            f.booth.tabs.clear();
            f.booth.front = 0;
        }
    }

    /// A floating window's tab pressed: its palette in front.
    pub(crate) fn float_tab(&mut self, i: u8, t: u8) {
        if let Some(f) = self.work.floats.get_mut(usize::from(i)) {
            f.booth.front = usize::from(t).min(f.booth.tabs.len().saturating_sub(1));
        }
    }
}

/// Draws the floating windows (back to front), the one in a drag half see-through.
pub(super) fn draw_floats(out: &mut Out, ui: &mut Ui, e: &Editor, t: &Touches, th: &Theme) {
    // Window › Hide All Palettes hides them too (GUESS)
    if ui.work.hidden.is_some() {
        return;
    }
    let dragged = match ui.dock_drag {
        Some(DockDrag { what: Dragged::Float(i), .. }) => Some(i),
        _ => None,
    };
    for i in 0..ui.work.floats.len() {
        let Some(f) = ui.work.floats.get(i).cloned() else { continue };
        if f.booth.tabs.is_empty() {
            continue;
        }
        if dragged == Some(i) {
            let mut g = Out::default();
            float_window(&mut g, ui, e, t, i, &f, th);
            append_faded(out, g, DRAGGED_ALPHA);
        } else {
            float_window(out, ui, e, t, i, &f, th);
        }
    }
}

/// One floating window: its frame and title bar (measured), its tab row when it holds several
/// palettes, its palette.
fn float_window(out: &mut Out, ui: &mut Ui, e: &Editor, t: &Touches, i: usize, f: &Float, th: &Theme) {
    let win = window_rect(ui, f);
    let k = i as u8;
    out.rect(win, th.header);
    out.hit(win, Hit::Block);
    let Some(front) = f.booth.palette() else { return };
    let title = R::new(win.x, win.y, win.w, TITLE);
    out.hit(title, Hit::FloatTitle(k));
    // the menu mark: three bars (the desktop tab's), its palette's menu
    let [_, _, bw, bh, gap] = super::build::DESKTOP_TAB_MARK;
    let (mx, my) = (win.x + MENU_X + bw / 2.0, win.y + MENU_Y + bh / 2.0 + gap);
    for row in [-1.0, 0.0, 1.0] {
        out.soft_rect(
            R::new(mx - bw / 2.0, my + row * gap - bh / 2.0, bw, bh),
            menu_mark(th),
            1.0 / ui.density.max(0.1),
        );
    }
    if let Some(m) = super::build::palette_menu(front) {
        out.hit(R::new(win.x, win.y, MENU_X * 2.0 + bw, TITLE), Hit::MenuTitle(m));
    }
    out.system_words(title, super::materials::palette_title(ui, front), layout::tab_text(), th.text_dim, Align::Centre);
    let px = 1.0 / 1.5;
    let fold = R::new(win.right() - FOLD_X - 13.0 * px / 2.0, win.y + FOLD_FOOT - 2.0 * px, 13.0 * px, 2.0 * px);
    out.rect(fold, th.pick(FOLD_MARK, th.icon_dim));
    out.hit(R::new(fold.x - 3.0, win.y, fold.w + 6.0, TITLE), Hit::FloatFold(k));
    let cross = R::new(win.right() - CLOSE_X - 8.0, win.y + CLOSE_Y - 8.0, 16.0, 16.0);
    out.icon(
        cross,
        super::icons::Icon::Close,
        11.0 * px / super::draw::GLYPH_SCALE * 1.5,
        th.pick(CLOSE_MARK, th.icon),
    );
    out.hit(R::new(cross.x - 2.0, win.y, cross.w + 4.0, TITLE), Hit::FloatClose(k));
    if f.folded {
        return;
    }
    let room = content_rect(ui, f);
    if f.booth.tabs.len() > 1 {
        float_tabs(
            out,
            ui,
            k,
            f,
            R::new(room.x, room.y - ui.work.metrics().tab_row, room.w, ui.work.metrics().tab_row),
            th,
        );
    }
    super::palettes::draw(out, ui, e, t, front, room, th);
    // its frame resizes it (ours: the frame's 8 px, the corners 16 px)
    let c = 2.0 * FRAME;
    for (r, edge) in [
        (R::new(win.x, win.y + TITLE, FRAME, win.h - TITLE), WindowEdge::West),
        (R::new(win.right() - FRAME, win.y + TITLE, FRAME, win.h - TITLE), WindowEdge::East),
        (R::new(win.x, win.bottom() - FRAME, win.w, FRAME), WindowEdge::South),
        (R::new(win.x, win.bottom() - c, c, c), WindowEdge::SouthWest),
        (R::new(win.right() - c, win.bottom() - c, c, c), WindowEdge::SouthEast),
    ] {
        out.hit(r, Hit::FloatEdge(k, edge));
    }
}

/// A floating window's tab row (ours: as a booth's, each tab its icon and name, the one in front lit).
fn float_tabs(out: &mut Out, ui: &Ui, k: u8, f: &Float, row: R, th: &Theme) {
    out.rect(row, th.header);
    let band = layout::TAB_BAND;
    out.rect(R::new(row.x, row.bottom() - band, row.w, band), th.bar);
    let size = layout::tab_text();
    let mut x = row.x + 8.0;
    for (i, p) in f.booth.tabs.iter().enumerate() {
        let front = i == f.booth.front;
        let name = super::materials::palette_title(ui, *p);
        let w = super::build::DESKTOP_TAB_WORDS
            + super::build::text_width_unkerned(&name, size)
            + super::build::DESKTOP_TAB_END;
        let w = if front { w } else { 44.0 / 1.5 };
        let tab = R::new(x, row.bottom() - layout::TAB_HEIGHT, w, layout::TAB_HEIGHT);
        let fill = if front { tab } else { R::new(tab.x, tab.y, tab.w, tab.h - band - 1.0 / 1.5) };
        out.rect(fill, th.bar);
        out.outline(
            R::new(tab.x - 1.0 / 1.5, tab.y - 1.0 / 1.5, tab.w + 2.0 / 1.5, fill.h + 1.0 / 1.5),
            th.splitter,
            1.0 / 1.5,
            0.0,
        );
        let [behind, behind_icon] = th.tab_behind;
        let (words, icon) = if front { (th.text, th.icon) } else { (behind, behind_icon) };
        let mid = if front { 21.2 / 1.5 } else { w / 2.0 };
        out.icon(R::new(tab.x + mid - 8.0, tab.y + 2.0, 16.0, 16.0), super::palettes::tab_icon(*p), 14.0, icon);
        if front {
            out.system_words(
                R::new(tab.x + super::build::DESKTOP_TAB_WORDS, tab.y, w, tab.h - band),
                name,
                size,
                words,
                Align::Left,
            );
        }
        out.hit(tab, Hit::FloatTab(k, i as u8));
        x += w + 1.0 / 1.5;
    }
}

/// Draws a drag under way: the ghost of what it holds under the pointer and the mark of where it would
/// land (a floating window being moved shows itself, drawn by `draw_floats`).
pub(super) fn draw_drag(out: &mut Out, ui: &mut Ui, e: &Editor, t: &Touches, th: &Theme) {
    let Some(d) = ui.dock_drag else { return };
    if let Some((_, mark)) = d.spot {
        draw_mark(out, mark);
    }
    let ghost = R::new(d.at.0 - d.grab_x, d.at.1 + GHOST_DOWN, d.size.0, d.size.1);
    let mut g = Out::default();
    match d.what {
        Dragged::Palette(p) => {
            g.rect(ghost, th.bar);
            super::palettes::draw(&mut g, ui, e, t, p, ghost, th);
        }
        Dragged::Booth { side, col, booth } => {
            // the booth whole: its tab row's names and its front palette under them
            let Some(b) = ui.work.column(side, col).and_then(|c| c.booths.get(usize::from(booth))).cloned() else {
                return;
            };
            let (row, room) = ghost.split_top(ui.work.metrics().tab_row);
            g.rect(row, th.header);
            let names: Vec<String> = b.tabs.iter().map(|p| super::materials::palette_title(ui, *p)).collect();
            g.system_words(
                R::new(row.x + 33.0 / 1.5, row.y, row.w, row.h),
                names.join("   "),
                layout::tab_text(),
                th.text,
                Align::Left,
            );
            g.rect(room, th.bar);
            if let Some(p) = b.palette() {
                super::palettes::draw(&mut g, ui, e, t, p, room, th);
            }
        }
        Dragged::Float(_) => return,
    }
    // over open room a palette floats where it is let go: red at half strength under its ghost, and
    // framed red and black (measured: the ghost's black is #7F3F3F over white, its white #FFBFBF)
    let floats = d.spot.is_none() && matches!(d.what, Dragged::Palette(_));
    if floats {
        out.rect_a(ghost, RED, 0.0);
    }
    append_faded(out, g, 0.5);
    if floats {
        let red = R::new(ghost.x - BAND, ghost.y - BAND, ghost.w + 2.0 * BAND, ghost.h + 2.0 * BAND);
        frame_band(out, red, BAND, RED);
        let black = R::new(red.x - BAND, red.y - BAND, red.w + 2.0 * BAND, red.h + 2.0 * BAND);
        frame_band(out, black, BAND, BLACK);
    }
}

/// A frame `width` thick inside `r`, in `argb`.
fn frame_band(out: &mut Out, r: R, width: f32, argb: u32) {
    out.rect_a(R::new(r.x, r.y, r.w, width), argb, 0.0);
    out.rect_a(R::new(r.x, r.bottom() - width, r.w, width), argb, 0.0);
    out.rect_a(R::new(r.x, r.y + width, width, r.h - 2.0 * width), argb, 0.0);
    out.rect_a(R::new(r.right() - width, r.y + width, width, r.h - 2.0 * width), argb, 0.0);
}

/// A spot's mark (measured): an edge's band of black, red and black 6 px each, a room gone red at half
/// strength, a tab row's red bar.
fn draw_mark(out: &mut Out, mark: Mark) {
    match mark {
        Mark::Band(r) => {
            if r.w < r.h {
                let (a, rest) = r.split_left(BAND);
                let (b, c) = rest.split_left(2.0 * BAND);
                out.rect_a(a, BLACK, 0.0);
                out.rect_a(b, RED, 0.0);
                out.rect_a(c, BLACK, 0.0);
            } else {
                let (a, rest) = r.split_top(BAND);
                let (b, c) = rest.split_top(2.0 * BAND);
                out.rect_a(a, BLACK, 0.0);
                out.rect_a(b, RED, 0.0);
                out.rect_a(c, BLACK, 0.0);
            }
        }
        Mark::Room(r) => out.rect_a(r, RED, 0.0),
        Mark::Bar(r) => out.rect_a(r, 0xFFFF_0000, 0.0),
    }
}

/// Whether rectangle `under` is hidden by the very next thing drawn, a solid square-cornered rectangle
/// (a palette's own face over the ghost's), but for clips that cut nothing of it.
fn painted_over<'a>(under: &Shape, next: impl Iterator<Item = &'a Shape>) -> bool {
    let Shape::Rect { x, y, w, h, .. } = under else { return false };
    let holds = |ox: f32, oy: f32, ow: f32, oh: f32| {
        ox <= x + 0.01 && oy <= y + 0.01 && x + w <= ox + ow + 0.01 && y + h <= oy + oh + 0.01
    };
    for s in next {
        match s {
            Shape::Clip { x, y, w, h } if holds(*x, *y, *w, *h) => {}
            Shape::Rect { x, y, w, h, colour, radius } => {
                return *colour >> 24 == 255 && *radius <= 0.0 && holds(*x, *y, *w, *h);
            }
            _ => return false,
        }
    }
    false
}

/// Puts `g`'s shapes into `out` at `alpha` of their strength (pictures left out), their hits dropped;
/// `red`: their red raised as the ghost of a floating palette's is (measured: by a quarter).
fn append_faded(out: &mut Out, g: Out, alpha: f32) {
    let fade = |c: &mut u32| {
        let a = ((*c >> 24) as f32 * alpha).round() as u32;
        *c = (a.min(255) << 24) | (*c & 0x00FF_FFFF);
    };
    let mut kept = Vec::new();
    // (a face painted over at once by another is left out: both faded would show through twice)
    let hidden: Vec<bool> =
        g.shapes.iter().enumerate().map(|(i, s)| painted_over(s, g.shapes.iter().skip(i + 1))).collect();
    for ((i, mut s), hidden) in g.shapes.into_iter().enumerate().zip(hidden) {
        if hidden {
            continue;
        }
        match &mut s {
            Shape::Rect { colour, .. }
            | Shape::Outline { colour, .. }
            | Shape::Line { colour, .. }
            | Shape::Disc { colour, .. }
            | Shape::Ring { colour, .. }
            | Shape::Text { colour, .. }
            | Shape::TextUp { colour, .. }
            | Shape::Glyph { colour, .. } => fade(colour),
            Shape::Checker { a, b, .. } => {
                fade(a);
                fade(b);
            }
            Shape::Image { .. } => continue,
            Shape::Clip { .. } | Shape::Unclip => {}
        }
        kept.push((i as u32, out.shapes.len() as u32));
        out.shapes.push(s);
    }
    let moved = |i: &u32| kept.iter().find(|(from, _)| from == i).map(|(_, to)| *to);
    out.system_text.extend(g.system_text.iter().filter_map(moved));
    out.system_face.extend(g.system_face.iter().filter_map(moved));
}

/// The kept settings' mark of a palette layout kept as a whole tree.
pub const TREE: u32 = 2;

/// The floating windows as kept: each one's palettes, place, size and fold.
pub(crate) fn floats_json(w: &Workspace) -> serde_json::Value {
    let names = |v: &[Palette]| v.iter().map(|p| p.name()).collect::<Vec<_>>();
    w.floats
        .iter()
        .map(|f| {
            serde_json::json!({
                "tabs": names(&f.booth.tabs),
                "all": names(&f.booth.all),
                "front": f.booth.front,
                "x": f.x, "y": f.y, "w": f.w, "h": f.h,
                "folded": f.folded,
            })
        })
        .collect()
}

/// The foot booth as kept (the Timeline palette's tab and place; empty once it was put elsewhere).
pub(crate) fn foot_json(w: &Workspace) -> serde_json::Value {
    let names = |v: &[Palette]| v.iter().map(|p| p.name()).collect::<Vec<_>>();
    serde_json::json!({ "tabs": names(&w.foot.tabs), "all": names(&w.foot.all) })
}

/// A layout kept before the Timeline palette could move: shown at the foot or hidden there (only while
/// the palette is still there).
pub(crate) fn set_foot_shown(w: &mut Workspace, shown: bool) {
    if w.foot.all.contains(&Palette::Timeline) {
        w.foot.tabs = if shown { vec![Palette::Timeline] } else { Vec::new() };
        w.foot.front = 0;
    }
}

/// Puts back a palette layout kept as a whole tree (columns as they were moved, booths, floating
/// windows, the dock's locks) over `w`, laid out afresh in its kind: every palette at most once,
/// names this version doesn't know left out, a palette the kept tree lacks (a newer one) hidden where
/// its booth's others are, else in a hidden window of its own. False when `v` isn't one (an older
/// version's: read the old way).
pub(crate) fn apply_tree(w: &mut Workspace, v: &serde_json::Value) -> bool {
    use serde_json::Value;
    use std::collections::HashSet;
    if v.get("tree").and_then(Value::as_u64) != Some(u64::from(TREE)) {
        return false;
    }
    let num = |v: Option<&Value>| v.and_then(Value::as_f64).filter(|x| x.is_finite()).map(|x| x as f32);
    let mut seen: HashSet<Palette> = HashSet::new();
    let mut booth_of = |bv: &Value| -> Option<Booth> {
        let names = |k: &str| -> Vec<Palette> {
            bv.get(k)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).filter_map(Palette::named).collect())
                .unwrap_or_default()
        };
        let all: Vec<Palette> = names("all").into_iter().filter(|p| seen.insert(*p)).collect();
        if all.is_empty() {
            return None;
        }
        let shown = names("tabs");
        let tabs: Vec<Palette> = all.iter().copied().filter(|p| shown.contains(p)).collect();
        let front = bv.get("front").and_then(Value::as_u64).map_or(0, |f| f as usize).min(tabs.len().saturating_sub(1));
        let height = num(bv.get("height")).map(|h| h.clamp(20.0, 2000.0));
        Some(Booth { tabs, front, height, all })
    };
    let mut side = |list: Option<&Value>| -> Vec<Column> {
        let mut cols = Vec::new();
        for cv in list.and_then(Value::as_array).into_iter().flatten() {
            let kept = cv.get("booths").and_then(Value::as_array);
            let booths: Vec<Booth> = kept.into_iter().flatten().filter_map(&mut booth_of).collect();
            // (a column kept without booths is the desktop's strip; one whose booths all went, goes)
            if booths.is_empty() && kept.is_some_and(|k| !k.is_empty()) {
                continue;
            }
            let width = num(cv.get("width")).unwrap_or(layout::MIN_COLUMN).clamp(layout::MIN_COLUMN, 800.0);
            let flag = |k: &str, or: bool| cv.get(k).and_then(Value::as_bool).unwrap_or(or);
            let page = cv.get("page").and_then(Value::as_u64).filter(|p| (*p as usize) < booths.len()).map(|p| p as u8);
            cols.push(Column {
                width,
                collapsed: flag("collapsed", false),
                strip: flag("strip", true),
                pinned_strip: flag("pinned", false),
                booths,
                page,
            });
        }
        cols
    };
    let left = side(v.get("left"));
    let right = side(v.get("right"));
    let mut floats = Vec::new();
    for fv in v.get("floats").and_then(Value::as_array).into_iter().flatten() {
        let Some(booth) = booth_of(fv) else { continue };
        let at = |k: &str, or: f32| num(fv.get(k)).unwrap_or(or);
        floats.push(Float {
            booth,
            x: at("x", 0.0).clamp(-10_000.0, 10_000.0),
            y: at("y", 0.0).clamp(-10_000.0, 10_000.0),
            w: at("w", LOOSE_ROOM.0).clamp(LEAST.0, 4000.0),
            h: at("h", LOOSE_ROOM.1).clamp(LEAST.1, 4000.0),
            folded: fv.get("folded").and_then(Value::as_bool).unwrap_or(false),
        });
    }
    // the Timeline palette: in a booth or window of the tree, else at the foot as kept ("foot"; a layout
    // kept before it could move has only its "timeline", read before)
    if seen.contains(&Palette::Timeline) {
        w.foot = Booth { tabs: Vec::new(), front: 0, height: None, all: Vec::new() };
    } else if let Some(fv) = v.get("foot") {
        let has = |k: &str| {
            fv.get(k).and_then(Value::as_array).is_some_and(|a| a.iter().any(|n| n.as_str() == Some("Timeline")))
        };
        let there = has("all");
        w.foot = Booth {
            tabs: if there && has("tabs") { vec![Palette::Timeline] } else { Vec::new() },
            front: 0,
            height: None,
            all: if there { vec![Palette::Timeline] } else { Vec::new() },
        };
    }
    let fresh = w.clone();
    w.left = left;
    w.right = right;
    w.floats = floats;
    let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
    (w.locked, w.fixed_width, w.fixed_height) = (flag("locked"), flag("fixedWidth"), flag("fixedHeight"));
    // a booth of palettes the kept tree has none of (kept before the layout had it) stands in its place
    // in its column, the palettes hidden
    for (kept, first) in [(&mut w.left, &fresh.left), (&mut w.right, &fresh.right)] {
        for col in first {
            let mates: Vec<Palette> = col.booths.iter().flat_map(|b| b.all.iter().copied()).collect();
            for (i, b) in col.booths.iter().enumerate() {
                if b.all.is_empty() || b.all.iter().any(|p| seen.contains(p)) {
                    continue;
                }
                let its = |c: &&mut Column| c.booths.iter().any(|k| k.all.iter().any(|p| mates.contains(p)));
                let Some(c) = kept.iter_mut().find(its) else { continue };
                let at = i.min(c.booths.len());
                c.booths.insert(at, Booth { tabs: Vec::new(), front: 0, ..b.clone() });
                c.page = c.page.map(|p| if usize::from(p) >= at { p + 1 } else { p });
                seen.extend(b.all.iter().copied());
            }
        }
    }
    for p in Palette::all() {
        if seen.contains(&p) {
            continue;
        }
        // where it would be at first: with the palettes it shares a booth with there
        let mates: Vec<Palette> = fresh
            .left
            .iter()
            .chain(&fresh.right)
            .flat_map(|c| &c.booths)
            .find(|b| b.all.contains(&p))
            .map(|b| b.all.clone())
            .unwrap_or_default();
        // (one this layout never holds stays out, as at first)
        if mates.is_empty() && !fresh.floats.iter().any(|f| f.booth.all.contains(&p)) {
            continue;
        }
        let home = w
            .left
            .iter_mut()
            .chain(w.right.iter_mut())
            .flat_map(|c| c.booths.iter_mut())
            .find(|b| b.all.iter().any(|q| mates.contains(q)));
        match home {
            Some(b) => b.all.push(p),
            None => w.floats.push(Float {
                booth: Booth { tabs: Vec::new(), front: 0, height: None, all: vec![p] },
                x: 100.0,
                y: 100.0,
                w: LOOSE_ROOM.0,
                h: LOOSE_ROOM.1,
                folded: false,
            }),
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::layout::{LayoutKind, Palette as P};

    fn desktop() -> Workspace {
        Workspace::new(LayoutKind::Desktop)
    }

    #[test]
    fn a_palette_floats_and_docks_back_as_a_tab_in_front() {
        let mut w = desktop();
        assert!(w.dock(Dragged::Palette(P::ColourSlider), None, (313.0 / 1.5, 304.0 / 1.5), (500.0, 300.0)));
        // it left its booth (the wheel alone there) and floats with its room's size
        let (side, c, b, _) = w.find(P::ColourWheel).unwrap();
        assert_eq!(w.column(side, c).unwrap().booths[b as usize].tabs, vec![P::ColourWheel]);
        assert_eq!(w.find_float(P::ColourSlider), Some((0, 0)));
        assert!(w.shows(P::ColourSlider));
        let f = &w.floats[0];
        assert!(((f.w * 1.5) - 313.0).abs() < 1e-3 && ((f.h * 1.5) - 304.0).abs() < 1e-3 && f.x == 500.0);
        // docked back on the wheel's tab row after its tab: the second tab, in front (measured)
        let spot = Spot::Tabs { side, col: c, booth: b, at: 1 };
        assert!(w.dock(Dragged::Float(0), Some(spot), (0.0, 0.0), (0.0, 0.0)));
        let booth = &w.column(side, c).unwrap().booths[b as usize];
        assert_eq!((booth.tabs.clone(), booth.front), (vec![P::ColourWheel, P::ColourSlider], 1));
        assert!(w.floats.is_empty() && w.find_float(P::ColourSlider).is_none());
    }

    #[test]
    fn a_closed_float_shows_again_where_it_was() {
        let mut w = desktop();
        w.dock(Dragged::Palette(P::Navigator), None, (200.0, 150.0), (640.0, 220.0));
        assert!(w.hide(P::Navigator));
        assert!(!w.shows(P::Navigator) && w.floats.len() == 1);
        assert!(w.restore(P::Navigator));
        let f = &w.floats[0];
        assert!(w.shows(P::Navigator) && (f.x, f.y, f.w, f.h) == (640.0, 220.0, 200.0, 150.0));
    }

    #[test]
    fn a_new_column_takes_the_palettes_width_and_an_emptied_column_goes() {
        let mut w = desktop();
        let cols = w.left.len();
        // the edge between the tool palette and the tool group column (measured)
        assert!(w.dock(
            Dragged::Palette(P::ColourSlider),
            Some(Spot::Column { side: Side::Left, at: 1 }),
            (313.0 / 1.5, 304.0 / 1.5),
            (0.0, 0.0)
        ));
        assert_eq!(w.left.len(), cols + 1);
        assert!((w.left[1].width * 1.5 - 313.0).abs() < 1e-3 && w.left[1].booths[0].tabs == vec![P::ColourSlider]);
        // dragged back into the wheel's booth, its column goes (measured)
        let (side, c, b, _) = w.find(P::ColourWheel).unwrap();
        assert!(w.dock(
            Dragged::Palette(P::ColourSlider),
            Some(Spot::Room { side, col: c, booth: b }),
            (0.0, 0.0),
            (0.0, 0.0)
        ));
        assert_eq!(w.left.len(), cols);
        assert_eq!(w, {
            let mut d = desktop();
            let (s, c, b, _) = d.find(P::ColourWheel).unwrap();
            d.column_mut(s, c).unwrap().booths[b as usize].front = 1;
            d
        });
    }

    #[test]
    fn a_booth_moves_whole_but_never_floats() {
        let mut w = desktop();
        let (side, c, b, _) = w.find(P::ColourSet).unwrap();
        let before = w.clone();
        assert!(!w.dock(Dragged::Booth { side, col: c, booth: b }, None, (200.0, 200.0), (0.0, 0.0)));
        assert_eq!(w, before);
        assert!(w.dock(
            Dragged::Booth { side, col: c, booth: b },
            Some(Spot::Column { side: Side::Left, at: 1 }),
            (209.0, 228.0),
            (0.0, 0.0)
        ));
        // its tabs, the hidden ones too, in a column of their own
        assert_eq!(w.left[1].booths[0].tabs, vec![P::ColourSet, P::ColourHistory]);
        assert!(w.left[1].booths[0].all.contains(&P::IntermediateColour));
        assert!(w.restore(P::IntermediateColour) && w.find(P::IntermediateColour).unwrap().1 == 1);
    }

    #[test]
    fn a_new_booth_shares_the_column() {
        let mut w = desktop();
        let (side, c, _, _) = w.find(P::ToolGroup).unwrap();
        let n = w.column(side, c).unwrap().booths.len();
        assert!(w.dock(
            Dragged::Palette(P::Navigator),
            Some(Spot::Between { side, col: c, at: 1 }),
            (0.0, 0.0),
            (0.0, 0.0)
        ));
        let col = w.column(side, c).unwrap();
        assert_eq!(col.booths.len(), n + 1);
        assert_eq!((col.booths[1].tabs.clone(), col.booths[1].height), (vec![P::Navigator], None));
    }

    #[test]
    fn dropping_on_itself_changes_nothing_and_locked_palettes_stay() {
        let mut w = desktop();
        let (side, c, b, _) = w.find(P::Tool).unwrap();
        let before = w.clone();
        assert!(!w.dock(
            Dragged::Palette(P::Tool),
            Some(Spot::Room { side, col: c, booth: b }),
            (0.0, 0.0),
            (0.0, 0.0)
        ));
        assert_eq!(w, before);
        w.hidden = Some(Vec::new());
        assert!(!w.dock(Dragged::Palette(P::Layer), None, (100.0, 100.0), (0.0, 0.0)));
    }

    #[test]
    fn the_windows_title_bar_and_frame_are_as_measured() {
        // the window measured 329 x 339 px round a 313 x 304 px palette
        let f = Float {
            booth: Booth { tabs: vec![P::ColourSlider], front: 0, height: None, all: vec![P::ColourSlider] },
            x: 10.0,
            y: 10.0,
            w: 313.0 / 1.5,
            h: 304.0 / 1.5,
            folded: false,
        };
        let mut ui = crate::ui::Ui::new(LayoutKind::Desktop, true);
        ui.area = R::new(0.0, 0.0, 1707.0, 1000.0);
        let r = window_rect(&ui, &f);
        assert!((r.w * 1.5 - 329.0).abs() <= 1.0 && (r.h * 1.5 - 339.0).abs() <= 1.0, "{r:?}");
        let c = content_rect(&ui, &f);
        assert!(((c.x - r.x) * 1.5 - 8.0).abs() <= 1.0 && ((c.y - r.y) * 1.5 - 27.0).abs() <= 1.0);
        // folded: the title bar and the foot's frame, 35 px (measured)
        let folded = window_rect(&ui, &Float { folded: true, ..f.clone() });
        assert!((folded.h * 1.5 - 35.0).abs() <= 1.0);
        // kept on the screen: its title bar reachable
        let far = window_rect(&ui, &Float { x: 5000.0, y: 5000.0, ..f });
        assert!(far.right() <= ui.area.right() && far.y + TITLE <= ui.area.bottom());
    }

    #[test]
    fn the_spots_lie_where_measured() {
        let mut ui = crate::ui::Ui::new(LayoutKind::Desktop, true);
        ui.area = R::new(0.0, 0.0, 2560.0 / 1.5, 1528.0 / 1.5);
        let f = ui.layout_frame();
        let px = |v: f32| v / 1.5;
        let what = Dragged::Palette(P::Navigator);
        // a column's side within 12 px: the band on the line between the columns (measured 8.5 px in)
        let edge = f.left[1].0.x;
        match spot_at(&ui, what, edge + px(8.5), px(1000.0)) {
            Some((Spot::Column { side: Side::Left, at: 1 }, Mark::Band(r))) => {
                assert!((r.w * 1.5 - 24.0).abs() <= 1.0 && ((r.x + r.w / 2.0) - edge).abs() <= px(1.5));
            }
            other => panic!("{other:?}"),
        }
        // 15.5 px in: the booth's room, inset 6 px (measured)
        assert!(matches!(spot_at(&ui, what, edge + px(15.5), px(1000.0)), Some((Spot::Room { .. }, Mark::Room(_)))));
        // 9.5 px over the splitter between the wheel's and the set's booths: a new booth (measured), 16.5
        // px over it: the room
        let booths = ui.work.booth_rects(&f, Side::Left, 1);
        let split = booths[1].1;
        let mid = split.y + split.h / 2.0;
        let x = booths[1].0.x + px(150.0);
        assert!(matches!(spot_at(&ui, what, x, mid - px(9.5)), Some((Spot::Between { at: 2, .. }, Mark::Band(_)))));
        assert!(matches!(spot_at(&ui, what, x, mid - px(16.5)), Some((Spot::Room { booth: 1, .. }, _))));
        // the canvas: open room
        assert_eq!(spot_at(&ui, what, f.canvas.x + 300.0, f.canvas.y + 300.0), None);
    }

    #[test]
    fn a_moved_layout_comes_back_from_the_kept_settings() {
        let mut w = desktop();
        w.dock(Dragged::Palette(P::ColourSlider), None, (200.0, 190.0), (700.0, 300.0));
        w.dock(Dragged::Palette(P::History), Some(Spot::Column { side: Side::Left, at: 1 }), (150.0, 0.0), (0.0, 0.0));
        w.bring(P::Material(8));
        w.floats[0].folded = true;
        w.locked = true;
        w.left[1].width = 180.0;
        let kept = crate::settings::workspace_json(&w);
        let mut back = desktop();
        crate::settings::apply_workspace(&mut back, &kept);
        assert_eq!(back, w);
        // a kept tree naming a palette twice or one unknown keeps the first, leaves the unknown out, and
        // a palette it lacks comes back hidden beside its booth's others
        let mut odd = kept.clone();
        odd["left"][0]["booths"][0]["all"] = serde_json::json!(["Tool", "Navigator", "No such palette"]);
        odd["left"][0]["booths"][0]["tabs"] = serde_json::json!(["Tool"]);
        let mut back = desktop();
        crate::settings::apply_workspace(&mut back, &odd);
        assert_eq!(back.left[0].booths[0].all, vec![P::Tool, P::Navigator]);
        let count = |w: &Workspace, p: P| {
            w.left
                .iter()
                .chain(&w.right)
                .flat_map(|c| &c.booths)
                .chain(w.floats.iter().map(|f| &f.booth))
                .chain([&w.foot])
                .filter(|b| b.all.contains(&p))
                .count()
        };
        for p in P::all() {
            assert_eq!(count(&back, p), 1, "{p:?}");
        }
    }

    #[test]
    fn a_layout_kept_before_the_tablet_had_the_navigators_booth_gets_it() {
        let mut w = Workspace::for_app(LayoutKind::Tablet, crate::ui::layout::InterfaceSize::Touch, false);
        w.right[0].width = 250.0;
        // the material palettes' page shown (the dock's last booth)
        w.bring(P::Material(2));
        assert_eq!(w.right[0].page, Some(2));
        let mut kept = crate::settings::workspace_json(&w);
        let booths = kept["right"][0]["booths"].as_array_mut().unwrap();
        let first = serde_json::json!(["Navigator", "Sub View", "Information", "Layer Comps"]);
        assert_eq!(booths.remove(0)["all"], first);
        kept["right"][0]["page"] = serde_json::json!(1);
        let mut back = Workspace::for_app(LayoutKind::Tablet, crate::ui::layout::InterfaceSize::Touch, false);
        crate::settings::apply_workspace(&mut back, &kept);
        assert_eq!(back, w);
        // no window of its own for each, and it shows in the dock
        assert!(back.floats.is_empty());
        back.bring(P::Navigator);
        assert!(back.shows(P::Navigator) && back.find(P::Navigator).is_some());
    }

    #[test]
    fn an_older_kept_layout_still_reads_beside_the_page_booth() {
        // kept before the page booth: the dock's two booths, the navigator's booth taller
        let mut w = desktop();
        let mut kept = crate::settings::workspace_json(&w);
        let obj = kept.as_object_mut().unwrap();
        obj.remove("tree");
        let dock = &mut kept["right"][1]["booths"];
        dock.as_array_mut().unwrap().pop();
        dock[0]["height"] = serde_json::json!(300.0);
        crate::settings::apply_workspace(&mut w, &kept);
        assert_eq!(w.right[1].booths[0].height, Some(300.0));
        assert_eq!(w.right[1].booths.len(), 3);
    }

    #[test]
    fn hidden_and_paged_palettes_open_on_the_docks_page() {
        let mut w = desktop();
        let (side, c, b, _) = w.find(P::Navigator).unwrap();
        let _ = b;
        assert!(w.restore(P::Material(0)));
        let (s2, c2, b2, _) = w.find(P::Material(0)).unwrap();
        assert_eq!((s2, c2), (side, c));
        w.column_mut(side, c).unwrap().page = Some(b2);
        assert!(w.shows(P::Material(0)) && !w.shows(P::Navigator));
        w.column_mut(side, c).unwrap().page = None;
        assert!(w.shows(P::Navigator));
    }

    #[test]
    fn the_timeline_moves_like_the_other_palettes_and_comes_back_by_name() {
        let mut w = desktop();
        assert!(!w.shows(P::Timeline) && w.foot.all == [P::Timeline], "hidden at the foot as shipped");
        w.bring(P::Timeline);
        assert!(w.shows(P::Timeline) && w.find_foot(P::Timeline) == Some(0));
        // out to a window, hidden, shown again there
        assert!(w.dock(Dragged::Palette(P::Timeline), None, (700.0, 150.0), (300.0, 200.0)));
        assert!(w.foot.tabs.is_empty() && w.foot.all.is_empty() && w.find_float(P::Timeline) == Some((0, 0)));
        assert!(w.hide(P::Timeline) && !w.shows(P::Timeline));
        w.bring(P::Timeline);
        assert!(w.shows(P::Timeline) && w.floats.len() == 1);
        // into the Layer palette's booth as its first tab, then back to the foot
        let spot = Spot::Tabs { side: Side::Right, col: 1, booth: 1, at: 0 };
        assert!(w.dock(Dragged::Palette(P::Timeline), Some(spot), (700.0, 150.0), (0.0, 0.0)));
        assert_eq!(w.find(P::Timeline), Some((Side::Right, 1, 1, 0)));
        assert!(w.floats.is_empty(), "the emptied window went");
        // dropped on the foot it goes back there, and a second drop there changes nothing
        assert!(w.dock(Dragged::Palette(P::Timeline), Some(Spot::Foot), (700.0, 150.0), (0.0, 0.0)));
        assert!(w.find(P::Timeline).is_none() && w.shows(P::Timeline) && w.find_foot(P::Timeline) == Some(0));
        assert!(!w.dock(Dragged::Palette(P::Timeline), Some(Spot::Foot), (700.0, 150.0), (0.0, 0.0)));
        // hidden there it keeps its place, and comes back to it
        assert!(w.hide(P::Timeline) && !w.shows(P::Timeline) && w.foot.all == [P::Timeline]);
        w.bring(P::Timeline);
        assert!(w.shows(P::Timeline) && w.find_foot(P::Timeline) == Some(0));
    }

    #[test]
    fn the_timelines_place_is_kept_and_a_layout_kept_before_it_moved_opens_as_it_was() {
        let kept = |w: &Workspace| {
            let mut back = desktop();
            crate::settings::apply_workspace(&mut back, &crate::settings::workspace_json(w));
            back
        };
        // at the foot shown, hidden; in a booth; in a window folded
        let mut w = desktop();
        assert_eq!(kept(&w), w);
        w.bring(P::Timeline);
        assert_eq!(kept(&w), w);
        let spot = Spot::Tabs { side: Side::Right, col: 1, booth: 1, at: 1 };
        w.dock(Dragged::Palette(P::Timeline), Some(spot), (700.0, 150.0), (0.0, 0.0));
        assert_eq!(kept(&w), w);
        assert_eq!(kept(&w).find(P::Timeline), Some((Side::Right, 1, 1, 1)));
        w.dock(Dragged::Palette(P::Timeline), None, (700.0, 150.0), (300.0, 200.0));
        w.floats[0].folded = true;
        let back = kept(&w);
        assert_eq!(back, w);
        assert!(back.foot.all.is_empty() && back.find_float(P::Timeline).is_some());
        // a layout kept before: the tree without the palette and the foot's flag alone
        let mut old = crate::settings::workspace_json(&desktop());
        old.as_object_mut().unwrap().remove("foot");
        old["timeline"] = serde_json::json!(true);
        let mut opened = desktop();
        crate::settings::apply_workspace(&mut opened, &old);
        assert!(opened.shows(P::Timeline) && opened.find_foot(P::Timeline) == Some(0));
        old["timeline"] = serde_json::json!(false);
        let mut opened = desktop();
        crate::settings::apply_workspace(&mut opened, &old);
        assert!(!opened.shows(P::Timeline) && opened.foot.all == [P::Timeline]);
    }
}
