//! The window's layout: the menu bar, the command bar over the canvas window, and the docks at
//! either side, each a row of columns of palettes stacked in booths (tabbed frames), as measured
//! (`measurements/ui-measured.md` in the workspace; sizes in interface units).

use super::draw::R;

/// The menu bar's height.
pub const MENU_BAR: f32 = 24.0;
/// The command bar's height and a button's width, and the line under the bar.
pub const COMMAND_BAR: f32 = 31.0;
pub const COMMAND_BUTTON: f32 = 42.0;
pub const COMMAND_LINE: f32 = 1.0;
/// A column's header (collapse button, grip) and the line under it.
pub const HEADER: f32 = 20.0;
pub const HEADER_LINE: f32 = 1.0;
/// A booth's tab row, a tab's height on it and the band of the palette's colour at its foot.
pub const TAB_ROW: f32 = 26.0;
pub const TAB_HEIGHT: f32 = 20.0;
pub const TAB_BAND: f32 = 5.0;
/// Splitters between columns and between booths.
pub const SPLITTER: f32 = 4.0 / 3.0;
/// A collapsed column: an icon strip, or (with nothing to show) its header alone.
pub const STRIP: f32 = 45.0;
pub const COLLAPSED: f32 = 14.0;
/// An icon strip's buttons and the gap between their groups.
pub const STRIP_BUTTON: f32 = 38.0;
pub const STRIP_GAP: f32 = 3.0;
/// The canvas window's bottom bar (zoom, angle, scroll bar) and its vertical scroll bar.
pub const BOTTOM_BAR: f32 = 17.0;
pub const SCROLL_BAR: f32 = 12.0;
/// Icons in bars and palettes, and the interface's text.
pub const ICON: f32 = 18.0;
pub const SMALL_ICON: f32 = 14.0;
pub const TEXT: f32 = 12.0;
/// The gap a fitted canvas keeps from the canvas window's edges, on the side that binds
/// (measured: 10 screen pixels at 150 %).
pub const FIT_MARGIN: f32 = 20.0 / 3.0;
/// The narrowest a column may be dragged.
pub const MIN_COLUMN: f32 = 30.0;

/// Which of the two default workspaces the window starts in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Enum)]
pub enum LayoutKind {
    /// The desktop's: the tool, tool group and colour palettes and the tool slider strip at the
    /// left; the navigator and the layer palette at the right.
    #[default]
    Desktop,
    /// The tablet interface's: the tool palette and the tool slider strip at the left, the tool
    /// group column collapsed to its header; the layer palettes collapsed to an icon strip at the
    /// right.
    Tablet,
}

/// The window's sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

/// A palette (a tab of a booth).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Palette {
    Tool,
    ToolGroup,
    ToolSettings,
    BrushSize,
    ColourWheel,
    ColourSlider,
    ColourSet,
    ToolSlider,
    Navigator,
    Layer,
    LayerProperty,
}

impl Palette {
    /// The palette's name on its tab.
    pub fn name(self) -> &'static str {
        match self {
            Palette::Tool => "Tool",
            Palette::ToolGroup => "Tool Group",
            Palette::ToolSettings => "Tool Settings",
            Palette::BrushSize => "Brush Size",
            Palette::ColourWheel => "Color Wheel",
            Palette::ColourSlider => "Color Slider",
            Palette::ColourSet => "Color Set",
            Palette::ToolSlider => "Tool Slider",
            Palette::Navigator => "Navigator",
            Palette::Layer => "Layer",
            Palette::LayerProperty => "Layer Properties",
        }
    }
}

/// Palettes framed together, one in front.
#[derive(Clone, Debug, PartialEq)]
pub struct Booth {
    pub tabs: Vec<Palette>,
    pub front: usize,
    /// Its height (the tab row with it) when it keeps one; none: it shares what is left.
    pub height: Option<f32>,
}

impl Booth {
    fn new(tabs: &[Palette], height: Option<f32>) -> Booth {
        Booth { tabs: tabs.to_vec(), front: 0, height }
    }

    pub fn palette(&self) -> Option<Palette> {
        self.tabs.get(self.front).copied()
    }
}

/// A column of booths.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub width: f32,
    pub collapsed: bool,
    /// Collapsed, it shows its palettes' icons (else only its header).
    pub strip: bool,
    /// Its icon strip stays at its outer edge while it is open too (the tablet's right dock: an
    /// icon opens and closes the column beside the strip).
    pub pinned_strip: bool,
    pub booths: Vec<Booth>,
}

impl Column {
    fn new(width: f32, booths: Vec<Booth>) -> Column {
        Column { width, collapsed: false, strip: true, pinned_strip: false, booths }
    }

    /// Its width as it shows.
    pub fn shown_width(&self) -> f32 {
        match (self.collapsed, self.strip) {
            (false, _) if self.pinned_strip => self.width + STRIP,
            (false, _) => self.width,
            (true, true) => STRIP,
            (true, false) => COLLAPSED,
        }
    }
}

/// The docks.
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub kind: LayoutKind,
    /// Left to right from the window's left edge.
    pub left: Vec<Column>,
    /// Right to left from the window's right edge.
    pub right: Vec<Column>,
}

/// The tool group column's booths (as measured: the colour wheel and colour set booths keep
/// their heights, the tool group booth takes the rest).
fn tool_group_column(width: f32) -> Column {
    let mut c = Column::new(
        width,
        vec![
            Booth::new(&[Palette::ToolGroup, Palette::ToolSettings, Palette::BrushSize], None),
            Booth::new(&[Palette::ColourWheel, Palette::ColourSlider], Some(229.0)),
            Booth::new(&[Palette::ColourSet], Some(228.0)),
        ],
    );
    // collapsed, only its header shows (measured in the tablet interface)
    c.strip = false;
    c
}

impl Workspace {
    pub fn new(kind: LayoutKind) -> Workspace {
        match kind {
            LayoutKind::Desktop => Workspace {
                kind,
                left: vec![
                    Column::new(42.0, vec![Booth::new(&[Palette::Tool], None)]),
                    tool_group_column(209.0),
                    Column::new(42.0, vec![Booth::new(&[Palette::ToolSlider], None)]),
                ],
                right: vec![
                    // the collapsed strip at the window's edge (its palettes aren't built yet)
                    Column { width: STRIP, collapsed: true, strip: true, pinned_strip: false, booths: Vec::new() },
                    Column::new(
                        240.0,
                        vec![
                            Booth::new(&[Palette::Navigator], Some(228.0)),
                            Booth::new(&[Palette::Layer, Palette::LayerProperty], None),
                        ],
                    ),
                ],
            },
            LayoutKind::Tablet => {
                let mut group = tool_group_column(209.0);
                group.collapsed = true;
                Workspace {
                    kind,
                    left: vec![
                        Column::new(41.0, vec![Booth::new(&[Palette::Tool], None)]),
                        group,
                        Column::new(35.0, vec![Booth::new(&[Palette::ToolSlider], None)]),
                    ],
                    right: vec![Column {
                        width: 300.0,
                        collapsed: true,
                        strip: true,
                        pinned_strip: true,
                        booths: vec![Booth::new(&[Palette::Layer, Palette::LayerProperty], None)],
                    }],
                }
            }
        }
    }

    pub fn column(&self, side: Side, col: u8) -> Option<&Column> {
        match side {
            Side::Left => self.left.get(col as usize),
            Side::Right => self.right.get(col as usize),
        }
    }

    pub fn column_mut(&mut self, side: Side, col: u8) -> Option<&mut Column> {
        match side {
            Side::Left => self.left.get_mut(col as usize),
            Side::Right => self.right.get_mut(col as usize),
        }
    }

    /// Where `palette` is: its side, column and booth, and its tab.
    pub fn find(&self, palette: Palette) -> Option<(Side, u8, u8, u8)> {
        for (side, cols) in [(Side::Left, &self.left), (Side::Right, &self.right)] {
            for (c, col) in cols.iter().enumerate() {
                for (b, booth) in col.booths.iter().enumerate() {
                    if let Some(t) = booth.tabs.iter().position(|p| *p == palette) {
                        return Some((side, c as u8, b as u8, t as u8));
                    }
                }
            }
        }
        None
    }

    /// Whether `palette` shows now (its column open and it in front of its booth).
    pub fn shows(&self, palette: Palette) -> bool {
        self.find(palette).is_some_and(|(side, c, b, t)| {
            self.column(side, c).is_some_and(|col| {
                !col.collapsed && col.booths.get(b as usize).is_some_and(|booth| booth.front == t as usize)
            })
        })
    }
}

/// Where the window's parts are.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub menu_bar: R,
    pub command_bar: R,
    /// The canvas window: the canvas's place (without its bars).
    pub canvas: R,
    pub bottom_bar: R,
    pub vscroll: R,
    /// Each column's rectangle (header included) and the splitter beside it (towards the canvas).
    pub left: Vec<(R, R)>,
    pub right: Vec<(R, R)>,
}

/// The window's parts in `area`.
pub fn frame(w: &Workspace, area: R) -> Frame {
    let (menu_bar, body) = area.split_top(MENU_BAR);
    let mut rest = body;
    let mut left = Vec::new();
    for col in &w.left {
        let (c, r) = rest.split_left(col.shown_width());
        let (s, r) = r.split_left(SPLITTER);
        left.push((c, s));
        rest = r;
    }
    let mut right = Vec::new();
    for col in &w.right {
        let (c, r) = rest.split_right(col.shown_width());
        let (s, r) = r.split_right(SPLITTER);
        right.push((c, s));
        rest = r;
    }
    let (command_bar, r) = rest.split_top(COMMAND_BAR);
    let (_, window) = r.split_top(COMMAND_LINE);
    let (bottom_bar, r) = window.split_bottom(BOTTOM_BAR);
    let (vscroll, canvas) = r.split_right(SCROLL_BAR);
    Frame { menu_bar, command_bar, canvas, bottom_bar, vscroll, left, right }
}

/// A column's booths in `r` (under its header): each booth's rectangle and the splitter under it.
pub fn booths(col: &Column, r: R) -> Vec<(R, R)> {
    let (_, body) = r.split_top(HEADER + HEADER_LINE);
    let n = col.booths.len();
    if n == 0 {
        return Vec::new();
    }
    let splitters = SPLITTER * (n.saturating_sub(1)) as f32;
    let room = (body.h - splitters).max(0.0);
    let fixed: f32 = col.booths.iter().filter_map(|b| b.height).sum();
    let flexible = col.booths.iter().filter(|b| b.height.is_none()).count();
    // the booths keeping heights shrink together when there isn't room for them and the rest
    let min_rest = if flexible > 0 { TAB_ROW * 2.0 * flexible as f32 } else { 0.0 };
    let scale =
        if fixed > 0.0 && fixed > room - min_rest { ((room - min_rest).max(0.0) / fixed).min(1.0) } else { 1.0 };
    let shared = if flexible > 0 { ((room - fixed * scale) / flexible as f32).max(0.0) } else { 0.0 };
    let mut y = body.y;
    let mut out = Vec::new();
    for (i, b) in col.booths.iter().enumerate() {
        let mut h = b.height.map_or(shared, |h| h * scale);
        // with no booth sharing, the last takes what is left
        if flexible == 0 && i + 1 == n {
            h = (body.bottom() - y).max(0.0);
        }
        let booth = R::new(body.x, y, body.w, h);
        let split = R::new(body.x, y + h, body.w, if i + 1 < n { SPLITTER } else { 0.0 });
        out.push((booth, split));
        y += h + split.h;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_layout_keeps_the_measured_columns() {
        let w = Workspace::new(LayoutKind::Desktop);
        let f = frame(&w, R::new(0.0, 0.0, 1707.0, 1019.0));
        assert_eq!(f.menu_bar, R::new(0.0, 0.0, 1707.0, MENU_BAR));
        // tool palette, tool group column, tool slider strip
        let widths: Vec<f32> = f.left.iter().map(|(c, _)| c.w).collect();
        assert_eq!(widths, vec![42.0, 209.0, 42.0]);
        // the canvas column starts after them and their splitters, under the command bar
        assert!((f.command_bar.x - (293.0 + 3.0 * SPLITTER)).abs() < 1e-3);
        assert_eq!((f.command_bar.y, f.command_bar.h), (MENU_BAR, COMMAND_BAR));
        assert_eq!(f.canvas.y, MENU_BAR + COMMAND_BAR + COMMAND_LINE);
        // the strip at the right edge, then the 240-unit dock
        assert!((f.right[0].0.x - (1707.0 - STRIP)).abs() < 1e-3 && f.right[0].0.w == STRIP);
        assert_eq!(f.right[1].0.w, 240.0);
        assert!((f.vscroll.right() - (1707.0 - STRIP - 240.0 - 2.0 * SPLITTER)).abs() < 1e-3);
        assert_eq!(f.bottom_bar.bottom(), 1019.0);
        assert!(w.shows(Palette::Navigator) && w.shows(Palette::ToolGroup) && !w.shows(Palette::ToolSettings));
    }

    #[test]
    fn the_tablet_layout_collapses_the_tool_group_and_the_layers() {
        let w = Workspace::new(LayoutKind::Tablet);
        let f = frame(&w, R::new(0.0, 0.0, 1280.0, 800.0));
        let widths: Vec<f32> = f.left.iter().map(|(c, _)| c.w).collect();
        assert_eq!(widths, vec![41.0, COLLAPSED, 35.0]);
        assert_eq!(f.right[0].0.w, STRIP);
        assert!(!w.shows(Palette::Layer) && !w.shows(Palette::Navigator) && w.shows(Palette::Tool));
        assert_eq!(w.find(Palette::Layer), Some((Side::Right, 0, 0, 0)));
    }

    #[test]
    fn booths_keep_their_heights_and_share_the_rest() {
        let col = tool_group_column(209.0);
        let b = booths(&col, R::new(0.0, 24.0, 209.0, 995.0));
        assert_eq!(b.len(), 3);
        assert!((b[1].0.h - 229.0).abs() < 1e-3 && (b[2].0.h - 228.0).abs() < 1e-3);
        let top = 24.0 + HEADER + HEADER_LINE;
        assert!((b[0].0.y - top).abs() < 1e-3);
        assert!((b[2].0.bottom() - 1019.0).abs() < 1e-3);
        // too short a column squeezes the fixed booths, never below nothing
        let squeezed = booths(&col, R::new(0.0, 0.0, 209.0, 300.0));
        assert!(squeezed.iter().all(|(r, _)| r.h >= 0.0));
        assert!(squeezed[0].0.h >= TAB_ROW * 2.0 - 1e-3);
    }
}
