//! The edge keyboard (the tablet app's): a column of keys along the screen's right edge, shown and
//! hidden by a round button on that edge that a finger drags up and down. Its keys act as the
//! keyboard's while held (or, with the modifier keys set to toggle, from one tap to the next): Esc,
//! Ctrl, Shift, Alt and Space, then the touch keys T1 to T16, as many as the screen's height fits.
//!
//! Measured (sizes in interface units, the system's dp): each key a 64-unit square; the wide keys'
//! faces 39 × 25 at (12.5, 19.5) in it, the touch keys' 25 × 25 at (19.5, 18.5); a face white at 70 %
//! inside a half-unit black line at 70 %, its corners rounded 3.5; a modifier key set to toggle
//! wears a second line one unit further out with its face 1.5 units further in, and latched on its
//! face is white at 21 % with the name in white. The button is 50 across, grey at 40 % inside a
//! two-unit light grey ring.

use super::draw::{Align, Out, R, Shape};
use crate::touch::HeldKeys;

/// Each key's square in the column.
pub const CELL: f32 = 64.0;
/// A wide key's face in its square (Esc, Ctrl, Shift, Alt, Space): x, y, width, height.
pub const WIDE: [f32; 4] = [12.5, 19.5, 39.0, 25.0];
/// A touch key's face in its square.
pub const SQUARE: [f32; 4] = [19.5, 18.5, 25.0, 25.0];
pub const FACE_RADIUS: f32 = 3.5;
pub const FACE_LINE: f32 = 0.5;
/// A modifier key set to toggle: its outer line this far out of the plain face, its face this far in.
pub const TOGGLE_OUT: f32 = 1.0;
pub const TOGGLE_IN: f32 = 1.5;
/// The colours, `0xAARRGGBB`.
pub const FACE: u32 = 0xB2FF_FFFF;
pub const FACE_EDGE: u32 = 0xB200_0000;
pub const LATCHED_FACE: u32 = 0x36FF_FFFF;
pub const LABEL: u32 = 0xFF00_0000;
pub const TOUCH_LABEL: u32 = 0xFF31_3133;
pub const LATCHED_LABEL: u32 = 0xFFFF_FFFF;
/// The keys' names' sizes (measured: their ink 9 units tall, the touch keys' 7.5).
pub const LABEL_SIZE: f32 = 12.0;
pub const TOUCH_LABEL_SIZE: f32 = 10.5;
/// The round button: its size, its ring and their colours.
/// A key's square: its fill and the thin lighter line round it (measured on screen: 1 px at 2.5 px a
/// unit), the square of a latched key, and the column's ground below the last whole key.
pub const CELL_FILL: u32 = 0xFF5E_5E5E;
pub const CELL_LINE: u32 = 0xFF88_8888;
pub const CELL_LINE_WIDTH: f32 = 0.4;
pub const LATCHED_CELL: u32 = 0xFF65_7189;
pub const COLUMN_FILL: u32 = 0xFF4E_4E4E;
/// Shift's and Space's names under their faces: the box they're centred in (from the square's top)
/// and their type (measured).
pub const NAME_UNDER: (f32, f32) = (44.4, 18.8);
pub const NAME_UNDER_SIZE: f32 = 14.0;
pub const NAME_UNDER_COLOUR: u32 = 0xFFD9_D9D9;

/// (The ring measured on screen #DADADA, 5 px thick at 2.5 px a unit.)
pub const BUTTON: f32 = 50.0;
pub const BUTTON_RING: f32 = 2.0;
pub const BUTTON_FILL: u32 = 0x6660_6060;
pub const BUTTON_RING_COLOUR: u32 = 0xFFDA_DADA;
/// Where the button's middle starts, as a share of the area's height (measured on screen in two
/// sessions: 1944 px down a 2462 px area from 98 px, three quarters of the way).
pub const BUTTON_AT: f32 = 0.75;
/// The chevron on the button (measured, from the button's middle): its point 16.9 units left of it,
/// its arms' ends 11.2 left and 5.6 up and down, its lines 1.6 thick.
pub const CHEVRON: [f32; 4] = [16.9, 11.2, 5.6, 1.6];
/// The tall bar beside the chevron (the key column's picture; measured, from the button's middle): its
/// outer left edge 6 units left of it, 32 units tall round the middle, a 2-unit line in the ring's
/// colour round a `#6D6D6D` face, its corners rounded about 1.6; it runs on past the screen's edge.
pub const BAR: [f32; 4] = [6.0, 32.0, 2.0, 1.6];
pub const BAR_FILL: u32 = 0xFF6D_6D6D;
/// The column lies over the canvas on a phone, a twentieth of what is under it showing through
/// (measured in the light interface: `#D1D1D1` over `#C7C7C7`, `#D4D4D4` over white).
const PHONE_CELL_ALPHA: u32 = 0xF2;
/// The touch keys' names are bold (measured on both): set twice, this far apart.
const TOUCH_BOLD: f32 = 0.35;

/// The column's and the button's colours, `0xAARRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub cell: u32,
    pub line: u32,
    pub latched: u32,
    pub ground: u32,
    pub name_under: u32,
    pub ring: u32,
    pub bar: u32,
}

/// The dark interface's (measured on the tablet).
pub(crate) const DARK: Look = Look {
    cell: CELL_FILL,
    line: CELL_LINE,
    latched: LATCHED_CELL,
    ground: COLUMN_FILL,
    name_under: NAME_UNDER_COLOUR,
    ring: BUTTON_RING_COLOUR,
    bar: BAR_FILL,
};

/// The light interface's (measured on the phone; a latched key's square GUESS: the chosen rows').
pub(crate) const LIGHT: Look = Look {
    cell: 0xFFD2_D2D2,
    line: 0xFF88_8888,
    latched: 0xFFB3_CBE0,
    ground: 0xFFD2_D2D2,
    name_under: 0xFF33_3333,
    ring: 0xFF33_3333,
    bar: 0x554F_4F4F,
};

/// How far a finger moves the button before it is a drag rather than a tap.
const DRAG_SLOP: f32 = 6.0;

/// A key of the edge keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EdgeKey {
    Esc,
    Ctrl,
    Shift,
    Alt,
    Space,
    /// A touch key, 1 to 16 (the modifier key settings give them their uses).
    Touch(u8),
}

impl EdgeKey {
    /// The keys top to bottom.
    pub fn all() -> impl Iterator<Item = EdgeKey> {
        [EdgeKey::Esc, EdgeKey::Ctrl, EdgeKey::Shift, EdgeKey::Alt, EdgeKey::Space]
            .into_iter()
            .chain((1..=16).map(EdgeKey::Touch))
    }

    /// Ctrl, Shift, Alt and Space: held, or latched when set to toggle.
    pub fn modifier(self) -> bool {
        matches!(self, EdgeKey::Ctrl | EdgeKey::Shift | EdgeKey::Alt | EdgeKey::Space)
    }

    fn name(self) -> String {
        match self {
            EdgeKey::Esc => "Esc".into(),
            EdgeKey::Ctrl => "Ctrl".into(),
            EdgeKey::Alt => "Alt".into(),
            // their faces show an arrow and a bar, the names under them
            EdgeKey::Shift => "Shift".into(),
            EdgeKey::Space => "Space".into(),
            EdgeKey::Touch(n) => format!("T{n}"),
        }
    }
}

/// How the modifier keys work (Preferences: held while pressed, or a tap on and a tap off; measured:
/// a tap on and a tap off at first).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModifierMode {
    Push,
    #[default]
    Toggle,
}

/// What a key's press asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// The held keys changed.
    Keys,
    /// Esc pressed.
    Escape,
    /// Nothing more to do (a touch key with no use).
    Nothing,
}

/// A finger dragging the button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonDrag {
    pub id: u64,
    /// Where the finger went down and the button's place then.
    start: f32,
    from: f32,
    moved: bool,
}

/// The edge keyboard's state.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeKeyboard {
    /// The key column shows.
    pub open: bool,
    pub mode: ModifierMode,
    /// The button's middle as a share of the area's height (where it was last dragged).
    pub at: f32,
    /// The fingers on keys and their keys.
    held: Vec<(u64, EdgeKey)>,
    /// The modifier keys latched on (set to toggle).
    latched: HeldKeys,
    pub drag: Option<ButtonDrag>,
    /// A key's square's side: [`CELL`], on whole pixels ([`EdgeKeyboard::on`]).
    pub cell: f32,
    /// The phone's: the column over the canvas, which stays where it is.
    pub phone: bool,
}

impl Default for EdgeKeyboard {
    fn default() -> EdgeKeyboard {
        EdgeKeyboard {
            open: false,
            mode: ModifierMode::Toggle,
            at: BUTTON_AT,
            held: Vec::new(),
            latched: HeldKeys::default(),
            drag: None,
            cell: CELL,
            phone: false,
        }
    }
}

fn set(keys: &mut HeldKeys, key: EdgeKey, on: bool) {
    match key {
        EdgeKey::Ctrl => keys.ctrl = on,
        EdgeKey::Shift => keys.shift = on,
        EdgeKey::Alt => keys.alt = on,
        EdgeKey::Space => keys.space = on,
        EdgeKey::Esc | EdgeKey::Touch(_) => {}
    }
}

fn is_set(keys: HeldKeys, key: EdgeKey) -> bool {
    match key {
        EdgeKey::Ctrl => keys.ctrl,
        EdgeKey::Shift => keys.shift,
        EdgeKey::Alt => keys.alt,
        EdgeKey::Space => keys.space,
        EdgeKey::Esc | EdgeKey::Touch(_) => false,
    }
}

impl EdgeKeyboard {
    /// Laid out on a screen of `px` pixels a dp, a phone's or a tablet's: each key's square a whole
    /// number of pixels (measured: 132 on a phone of 2.056 px a dp).
    pub(crate) fn on(&mut self, px: f32, phone: bool) {
        self.cell = if px.is_finite() && px > 0.0 { (CELL * px).round().max(1.0) / px } else { CELL };
        self.phone = phone;
    }

    /// The button in `area`: on its right edge, half of it past the edge, the key column showing or
    /// not (measured: it stays over the column); kept within the area's height.
    pub fn button(&self, area: R) -> R {
        let cx = area.right();
        let half = BUTTON / 2.0;
        let cy = (area.y + self.at * area.h).clamp(area.y + half, (area.bottom() - half).max(area.y + half));
        R::new(cx - half, cy - half, BUTTON, BUTTON)
    }

    /// The keys showing and their squares: a column at the area's right edge from its top, as many
    /// whole keys as its height fits.
    pub fn keys(&self, area: R) -> Vec<(EdgeKey, R)> {
        if !self.open {
            return Vec::new();
        }
        let c = self.cell;
        let fit = (area.h / c + 1e-3).floor().max(0.0) as usize;
        EdgeKey::all()
            .take(fit)
            .enumerate()
            .map(|(i, k)| (k, R::new(area.right() - c, area.y + i as f32 * c, c, c)))
            .collect()
    }

    /// The key whose square is under (x, y).
    pub fn key_at(&self, area: R, x: f32, y: f32) -> Option<EdgeKey> {
        self.keys(area).into_iter().find(|(_, r)| r.contains(x, y)).map(|(k, _)| k)
    }

    /// The keys held down or latched on now.
    pub fn held_keys(&self) -> HeldKeys {
        let mut keys = self.latched;
        for &(_, k) in &self.held {
            // a toggled modifier counts by its latch, not by the finger on it
            let toggled = k.modifier() && self.mode == ModifierMode::Toggle;
            if !toggled {
                set(&mut keys, k, true);
            }
        }
        keys
    }

    /// The finger `id` went down on `key`.
    pub fn press(&mut self, id: u64, key: EdgeKey) -> Pressed {
        if key.modifier() && self.mode == ModifierMode::Toggle {
            let on = !is_set(self.latched, key);
            set(&mut self.latched, key, on);
            // the finger stays the keyboard's until it lifts
            self.held.push((id, key));
            return Pressed::Keys;
        }
        self.held.push((id, key));
        match key {
            EdgeKey::Esc => Pressed::Escape,
            EdgeKey::Touch(_) => Pressed::Nothing,
            _ => Pressed::Keys,
        }
    }

    /// The finger `id` lifted: true when it was on a key.
    pub fn release(&mut self, id: u64) -> bool {
        let before = self.held.len();
        self.held.retain(|&(i, _)| i != id);
        self.held.len() != before
    }

    /// The finger `id` is on a key.
    pub fn holds(&self, id: u64) -> bool {
        self.held.iter().any(|&(i, _)| i == id)
    }

    /// A finger went down on the button.
    pub fn grab(&mut self, id: u64, y: f32) {
        self.drag = Some(ButtonDrag { id, start: y, from: self.at, moved: false });
    }

    /// The finger dragging the button is at height `y`.
    pub fn drag_to(&mut self, area: R, y: f32) {
        if let Some(d) = self.drag.as_mut() {
            if (y - d.start).abs() > DRAG_SLOP {
                d.moved = true;
            }
            if d.moved && area.h > 0.0 {
                self.at = (d.from + (y - d.start) / area.h).clamp(0.0, 1.0);
            }
        }
    }

    /// The finger on the button lifted: a tap (it didn't move it) shows or hides the keys.
    pub fn let_go(&mut self, tapped: bool) {
        if let Some(d) = self.drag.take()
            && !d.moved
            && tapped
        {
            self.open = !self.open;
        }
    }

    /// Lets go of every key (the window lost its fingers).
    pub fn release_all(&mut self) {
        self.held.clear();
        self.drag = None;
    }

    /// Lets go of every key, the latched ones too (the keyboard went away).
    pub fn clear(&mut self) {
        self.release_all();
        self.latched = HeldKeys::default();
    }

    /// Draws the column and the button in `lk`'s colours, a pixel `pixel` across.
    pub(crate) fn draw(&self, out: &mut Out, area: R, lk: &Look, pixel: f32) {
        let keys = self.keys(area);
        // (over the canvas it shows a little of what is under it)
        let through = |c: u32| if self.phone { (PHONE_CELL_ALPHA << 24) | (c & 0xFF_FFFF) } else { c };
        if self.open {
            let c = self.cell;
            let from = if self.phone { keys.last().map_or(area.y, |(_, r)| r.bottom()) } else { area.y };
            out.rect_a(R::new(area.right() - c, from, c, (area.bottom() - from).max(0.0)), through(lk.ground), 0.0);
        }
        for (key, cell) in keys {
            let latched = is_set(self.latched, key);
            out.rect_a(cell, through(if latched { lk.latched } else { lk.cell }), 0.0);
            // (the phone's lines a whole pixel along the square's sides: measured)
            let (l, i) = if self.phone { (pixel, 0.0) } else { (CELL_LINE_WIDTH, CELL_LINE_WIDTH / 2.0) };
            edge(out, cell.inset(i), lk.line, l, 0.0);
            draw_key(out, key, cell, self.mode, latched, lk);
        }
        let b = self.button(area);
        let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        out.shapes.push(Shape::Disc { x: cx, y: cy, r: BUTTON / 2.0, colour: BUTTON_FILL });
        out.shapes.push(Shape::Ring {
            x: cx,
            y: cy,
            r: BUTTON / 2.0 - BUTTON_RING / 2.0,
            colour: lk.ring,
            width: BUTTON_RING,
        });
        // the key column as a tall bar at the edge, and a chevron pointing the way it will go
        let [left, tall, line, radius] = BAR;
        let bar = R::new(cx - left, cy - tall / 2.0, 2.0 * left, tall);
        out.rect_a(bar, lk.bar, radius);
        edge(out, bar, lk.ring, line, radius);
        let [tip, ends, reach, width] = CHEVRON;
        let (point, open) = if self.open && !self.phone { (cx - ends, cx - tip) } else { (cx - tip, cx - ends) };
        for dy in [-reach, reach] {
            out.line_a(open, cy + dy, point, cy, lk.ring, width);
        }
    }
}

/// A rounded line `width` wide round `r`, in `argb`.
fn edge(out: &mut Out, r: R, argb: u32, width: f32, radius: f32) {
    out.shapes.push(Shape::Outline { x: r.x, y: r.y, w: r.w, h: r.h, colour: argb, width, radius });
}

/// The key's face (and its second line when set to toggle), then its name or mark.
fn draw_key(out: &mut Out, key: EdgeKey, cell: R, mode: ModifierMode, latched: bool, lk: &Look) {
    let [fx, fy, fw, fh] = if matches!(key, EdgeKey::Touch(_)) { SQUARE } else { WIDE };
    let mut face = R::new(cell.x + fx, cell.y + fy, fw, fh);
    let toggles = key.modifier() && mode == ModifierMode::Toggle;
    if toggles {
        // a white band from the outer line in to the face, the face inside it
        let o = TOGGLE_OUT;
        let outer = R::new(face.x - o, face.y - o, face.w + 2.0 * o, face.h + 2.0 * o);
        edge(out, outer, FACE, TOGGLE_OUT + TOGGLE_IN, FACE_RADIUS + o);
        edge(out, outer, FACE_EDGE, FACE_LINE, FACE_RADIUS + o);
        let i = TOGGLE_IN;
        face = R::new(face.x + i, face.y + i, face.w - 2.0 * i, face.h - 2.0 * i);
    }
    out.rect_a(face, if latched { LATCHED_FACE } else { FACE }, FACE_RADIUS);
    edge(out, face, FACE_EDGE, FACE_LINE, FACE_RADIUS);
    let ink = match (latched, key) {
        (true, _) => LATCHED_LABEL,
        (false, EdgeKey::Touch(_)) => TOUCH_LABEL,
        _ => LABEL,
    };
    let (cx, cy) = (cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
    match key {
        EdgeKey::Shift => {
            // an arrow up, 12 wide and 14 tall, in outline (measured)
            let (l, r, t, b) = (cx - 6.0, cx + 6.0, cy - 7.0, cy + 7.0);
            let (sl, sr, mid) = (cx - 3.0, cx + 3.0, cy);
            let pts = [(cx, t), (r, mid), (sr, mid), (sr, b), (sl, b), (sl, mid), (l, mid), (cx, t)];
            for w in pts.windows(2) {
                if let [(x0, y0), (x1, y1)] = w {
                    out.line_a(*x0, *y0, *x1, *y1, ink, 1.0);
                }
            }
        }
        EdgeKey::Space => {
            // a bar 28 wide with its ends turned up 5 (measured), low in the face
            let (l, r, b) = (cx - 14.0, cx + 14.0, cy + 6.5);
            out.line_a(l, b, r, b, ink, 1.0);
            out.line_a(l, b - 4.5, l, b, ink, 1.0);
            out.line_a(r, b - 4.5, r, b, ink, 1.0);
        }
        _ => {}
    }
    match key {
        EdgeKey::Shift | EdgeKey::Space => {
            // their names under the face (measured)
            out.shapes.push(Shape::Text {
                x: cell.x,
                y: cell.y + NAME_UNDER.0,
                w: cell.w,
                h: NAME_UNDER.1,
                text: key.name(),
                size: NAME_UNDER_SIZE,
                colour: lk.name_under,
                align: Align::Centre,
                scale_x: None,
            });
        }
        _ => {
            let touch = matches!(key, EdgeKey::Touch(_));
            let bold: &[f32] = if touch { &[-TOUCH_BOLD / 2.0, TOUCH_BOLD / 2.0] } else { &[0.0] };
            for dx in bold {
                out.shapes.push(Shape::Text {
                    x: face.x + dx,
                    y: face.y,
                    w: face.w,
                    h: face.h,
                    text: key.name(),
                    size: if touch { TOUCH_LABEL_SIZE } else { LABEL_SIZE },
                    colour: ink,
                    align: Align::Centre,
                    scale_x: None,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Legion's portrait screen under its status bar (640 × 985 units).
    fn area() -> R {
        R::new(0.0, 39.2, 640.0, 984.8)
    }

    #[test]
    fn the_button_sits_half_past_the_right_edge_three_quarters_down_until_the_keys_show() {
        // measured on the tablet (portrait, 2.5 px a unit, the area from 98 px): its ring 1882 to
        // 2006 px down, 1537 px to the screen's edge across, #DADADA
        let mut k = EdgeKeyboard::default();
        let b = k.button(area());
        assert_eq!((b.w, b.h), (50.0, 50.0));
        assert_eq!(b.x + b.w / 2.0, 640.0);
        let px = |v: f32| (v - 39.2) * 2.5 + 98.0;
        assert!((px(b.y) - 1882.0).abs() <= 1.0 && (px(b.bottom()) - 2007.0).abs() <= 1.0, "{b:?}");
        assert!((b.x * 2.5 - 1537.0).abs() <= 1.0, "{b:?}");
        let mut out = Out::default();
        k.draw(&mut out, area(), &DARK, 1.0);
        assert!(out.shapes.iter().any(|s| matches!(s, Shape::Ring { colour, width, .. }
            if *colour == 0xFFDA_DADA && (*width * 2.5 - 5.0).abs() < 1e-3)));
        // its chevron: the point 42 px left of the middle, the arms' ends 28 px left and 14 px up
        // and down (ink 1555-1575 px across, 1928-1961 down)
        let lines: Vec<(f32, f32, f32, f32)> = out
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { x0, y0, x1, y1, .. } => Some((*x0, *y0, *x1, *y1)),
                _ => None,
            })
            .collect();
        let (cx, cy) = (b.x + 25.0, b.y + 25.0);
        assert_eq!(lines.len(), 2, "{lines:?}");
        for (x0, y0, x1, y1) in lines {
            assert!(((cx - x1) * 2.5 - 42.25).abs() <= 1.0 && (y1 - cy).abs() < 1e-3, "the point");
            assert!(((cx - x0) * 2.5 - 28.0).abs() <= 1.0 && (((y0 - cy).abs()) * 2.5 - 14.0).abs() <= 1.0, "an end");
        }
        // its tall bar: the outer left edge at 1585 px (15 px left of the middle), 1905 to 1985 px
        // down, a 5 px #DADADA line round a #6D6D6D face; no other outline (ours had a key there)
        let outlines: Vec<(R, u32, f32)> = out
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Outline { x, y, w, h, colour, width, .. } => Some((R::new(*x, *y, *w, *h), *colour, *width)),
                _ => None,
            })
            .collect();
        assert_eq!(outlines.len(), 1, "{outlines:?}");
        let (bar, colour, width) = outlines[0];
        assert_eq!(colour, 0xFFDA_DADA);
        assert!((width * 2.5 - 5.0).abs() < 1e-3 && (bar.x * 2.5 - 1585.0).abs() <= 0.5, "{bar:?}");
        assert!((px(bar.y) - 1905.0).abs() <= 1.0 && (px(bar.bottom()) - 1985.0).abs() <= 1.0, "{bar:?}");
        assert!(bar.right() >= 640.0, "it runs past the edge");
        assert!(out.shapes.iter().any(|s| matches!(s, Shape::Rect { x, w, colour, .. }
            if *colour == 0xFF6D_6D6D && (*x - bar.x).abs() < 1e-3 && (*w - bar.w).abs() < 1e-3)));
        // measured: it stays at the edge, over the key column
        k.open = true;
        assert_eq!(k.button(area()).x + 25.0, 640.0);
    }

    #[test]
    fn the_keys_fill_the_column_from_the_top_as_many_as_fit() {
        let mut k = EdgeKeyboard::default();
        assert!(k.keys(area()).is_empty());
        k.open = true;
        let keys = k.keys(area());
        // 984.8 / 64: fifteen whole keys
        assert_eq!(keys.len(), 15);
        assert_eq!(keys.first().map(|k| k.0), Some(EdgeKey::Esc));
        assert_eq!(keys.get(4).map(|k| k.0), Some(EdgeKey::Space));
        assert_eq!(keys.get(5).map(|k| k.0), Some(EdgeKey::Touch(1)));
        assert_eq!(keys.get(1).map(|k| k.1), Some(R::new(576.0, 39.2 + 64.0, 64.0, 64.0)));
        // landscape fits fewer
        assert_eq!(k.keys(R::new(0.0, 24.0, 1024.0, 576.0)).len(), 9);
        assert_eq!(EdgeKey::all().count(), 21);
    }

    #[test]
    fn pushed_modifiers_hold_while_the_finger_stays() {
        let mut k = EdgeKeyboard { mode: ModifierMode::Push, ..EdgeKeyboard::default() };
        assert_eq!(k.press(7, EdgeKey::Ctrl), Pressed::Keys);
        assert_eq!(k.press(8, EdgeKey::Shift), Pressed::Keys);
        assert!(k.held_keys().ctrl && k.held_keys().shift);
        assert!(k.release(7));
        assert!(!k.held_keys().ctrl && k.held_keys().shift);
        assert!(!k.release(7));
        assert_eq!(k.press(9, EdgeKey::Esc), Pressed::Escape);
        assert_eq!(k.press(10, EdgeKey::Touch(3)), Pressed::Nothing);
        k.release_all();
        assert_eq!(k.held_keys(), HeldKeys::default());
    }

    #[test]
    fn toggled_modifiers_latch_from_one_tap_to_the_next() {
        // measured: the keys toggle at first
        let mut k = EdgeKeyboard::default();
        assert_eq!(k.mode, ModifierMode::Toggle);
        k.press(1, EdgeKey::Alt);
        assert!(k.holds(1), "the finger stays the keyboard's");
        assert!(k.release(1));
        assert!(k.held_keys().alt);
        k.press(2, EdgeKey::Alt);
        k.release(2);
        assert!(!k.held_keys().alt);
        // Esc still acts at once
        assert_eq!(k.press(3, EdgeKey::Esc), Pressed::Escape);
    }

    #[test]
    fn a_tap_on_the_button_shows_the_keys_and_a_drag_moves_it_within_the_area() {
        let a = area();
        let mut k = EdgeKeyboard::default();
        k.grab(1, 500.0);
        k.drag_to(a, 503.0);
        k.let_go(true);
        assert!(k.open);
        k.grab(2, 500.0);
        k.drag_to(a, 500.0 - 0.25 * a.h);
        k.let_go(true);
        assert!(k.open, "a drag doesn't toggle");
        assert!((k.at - 0.5).abs() < 1e-4);
        k.grab(3, 500.0);
        k.drag_to(a, 5000.0);
        k.let_go(true);
        assert_eq!(k.at, 1.0);
        let b = k.button(a);
        assert!((b.bottom() - a.bottom()).abs() < 1e-3, "kept on the screen");
    }

    #[test]
    fn a_key_face_and_its_name_sit_where_measured() {
        let mut k = EdgeKeyboard { open: true, ..EdgeKeyboard::default() };
        let mut out = Out::default();
        k.draw(&mut out, area(), &DARK, 1.0);
        let faces: Vec<R> = out
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, y, w, h, colour: FACE, .. } => Some(R::new(*x, *y, *w, *h)),
                _ => None,
            })
            .collect();
        assert_eq!(faces.first(), Some(&R::new(576.0 + 12.5, 39.2 + 19.5, 39.0, 25.0)));
        assert_eq!(faces.get(5), Some(&R::new(576.0 + 19.5, 39.2 + 5.0 * 64.0 + 18.5, 25.0, 25.0)));
        assert!(out.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "T1")));
        // each square grey with a lighter line round it; Shift's and Space's names under their faces
        let cells = out.shapes.iter().filter(|s| matches!(s, Shape::Rect { colour: CELL_FILL, .. })).count();
        assert_eq!(cells, 15);
        assert!(out.shapes.iter().any(|s| matches!(s, Shape::Outline { colour: CELL_LINE, .. })));
        let under = |name: &str| {
            out.shapes.iter().find_map(|s| match s {
                Shape::Text { y, text, colour: NAME_UNDER_COLOUR, .. } if text == name => Some(*y),
                _ => None,
            })
        };
        assert_eq!(under("Shift"), Some(39.2 + 2.0 * 64.0 + 44.4));
        assert_eq!(under("Space"), Some(39.2 + 4.0 * 64.0 + 44.4));
        // a latched key's square is tinted, its face lets it through and its name is white
        k.press(1, EdgeKey::Ctrl);
        let mut out = Out::default();
        k.draw(&mut out, area(), &DARK, 1.0);
        assert!(out.shapes.iter().any(|s| matches!(s, Shape::Rect { colour: LATCHED_FACE, .. })));
        assert!(out.shapes.iter().any(|s| matches!(s, Shape::Rect { colour: LATCHED_CELL, .. })));
        assert!(
            out.shapes.iter().any(|s| matches!(s, Shape::Text { text, colour: LATCHED_LABEL, .. } if text == "Ctrl"))
        );
    }

    /// The whole app: the tablet's interface (not the desktop's) takes the fingers on the keyboard.
    mod in_the_app {
        use super::super::*;
        use crate::editor::Editor;
        use crate::touch::{Phase, PointerEvent, PointerKind, Touches};
        use crate::ui::Ui;
        use crate::ui::layout::LayoutKind;
        use craftstudiopaint_engine::document::Document;

        #[test]
        fn the_edge_keyboard_holds_ctrl_for_the_pen_while_a_finger_stays_on_it() {
            let mut e = Editor::new(Document::new(800, 600, 72));
            let mut t = Touches::default();
            let mut ui = Ui::new(LayoutKind::Tablet, false);
            ui.edge.mode = ModifierMode::Push;
            ui.set_window(&mut e, 640.0, 1024.0, 1.0, [0.0; 4]);
            ui.frame(&e, &t);
            let finger = |id, phase, x, y| PointerEvent::new(id, phase, PointerKind::Touch, x, y, 1.0, 0.0, 0.0);
            // the button shows half of itself at the right edge; a tap shows the keys
            let b = ui.edge.button(ui.edge_area());
            assert_eq!(b.x + b.w / 2.0, ui.area.right());
            let frame = ui.frame(&e, &t);
            assert!(frame.shapes.iter().any(|s| matches!(s, Shape::Disc { colour: BUTTON_FILL, .. })));
            assert!(ui.pointer(&mut e, &mut t, &finger(1, Phase::Down, b.x + 10.0, b.y + 25.0)));
            assert!(ui.pointer(&mut e, &mut t, &finger(1, Phase::Up, b.x + 10.0, b.y + 25.0)));
            assert!(ui.edge.open);
            let ctrl = ui.edge.keys(ui.edge_area())[1];
            assert_eq!(ctrl.0, EdgeKey::Ctrl);
            let (cx, cy) = (ctrl.1.x + 32.0, ctrl.1.y + 32.0);
            assert!(ui.pointer(&mut e, &mut t, &finger(2, Phase::Down, cx, cy)));
            assert!(t.keys.ctrl);
            // the keyboard's own Shift held meanwhile adds to it, and stays when the key lifts
            t.set_keys(&mut e, HeldKeys { shift: true, ..Default::default() });
            assert!(t.keys.ctrl && t.keys.shift);
            // the pen still goes to the canvas while the finger holds the key
            let pen = PointerEvent::new(3, Phase::Down, PointerKind::Pen, 300.0, 500.0, 1.0, 0.0, 0.0);
            assert!(!ui.pointer(&mut e, &mut t, &pen));
            assert!(ui.pointer(&mut e, &mut t, &finger(2, Phase::Up, cx, cy)));
            assert!(!t.keys.ctrl && t.keys.shift);
            // measured: the interface is laid out again beside the column, the view keeping its zoom;
            // closed, it takes the whole width again
            assert_eq!(ui.area.right(), 640.0 - CELL);
            assert_eq!(ui.edge_area().right(), 640.0);
            let zoom = e.to_screen().a;
            let b = ui.edge.button(ui.edge_area());
            assert!(ui.pointer(&mut e, &mut t, &finger(4, Phase::Down, b.x + 10.0, b.y + 25.0)));
            assert!(ui.pointer(&mut e, &mut t, &finger(4, Phase::Up, b.x + 10.0, b.y + 25.0)));
            assert!(!ui.edge.open);
            assert_eq!(ui.area.right(), 640.0);
            assert_eq!(e.to_screen().a, zoom);
            // the desktop has no edge keyboard
            let mut d = Ui::new(LayoutKind::Tablet, true);
            d.set_window(&mut e, 640.0, 1024.0, 1.0, [0.0; 4]);
            let frame = d.frame(&e, &t);
            assert!(!frame.shapes.iter().any(|s| matches!(s, Shape::Disc { colour: BUTTON_FILL, .. })));
        }

        #[test]
        fn simple_mode_has_no_edge_keyboard_and_lets_its_latched_keys_go() {
            let mut e = Editor::new(Document::new(800, 600, 72));
            let mut t = Touches::default();
            let mut ui = Ui::new(LayoutKind::Tablet, false);
            ui.set_window(&mut e, 640.0, 1024.0, 1.0, [0.0; 4]);
            ui.frame(&e, &t);
            let finger = |id, phase, x, y| PointerEvent::new(id, phase, PointerKind::Touch, x, y, 1.0, 0.0, 0.0);
            // Studio Mode: the keys shown, Ctrl latched (the keys toggle at first)
            let b = ui.edge.button(ui.edge_area());
            assert!(ui.pointer(&mut e, &mut t, &finger(1, Phase::Down, b.x + 10.0, b.y + 25.0)));
            assert!(ui.pointer(&mut e, &mut t, &finger(1, Phase::Up, b.x + 10.0, b.y + 25.0)));
            let ctrl = ui.edge.keys(ui.edge_area())[1].1;
            assert!(ui.pointer(&mut e, &mut t, &finger(2, Phase::Down, ctrl.x + 32.0, ctrl.y + 32.0)));
            assert!(ui.pointer(&mut e, &mut t, &finger(2, Phase::Up, ctrl.x + 32.0, ctrl.y + 32.0)));
            assert!(t.keys.ctrl);
            assert_eq!(ui.area.right(), 640.0 - CELL);
            // Simple Mode (measured: no edge keyboard there): the whole width, nothing drawn or
            // taken at the edge, Ctrl let go
            ui.act(&mut e, &mut t, crate::ui::Action::SimpleMode(true));
            assert!(ui.simple && !ui.edge_shown());
            assert!(!t.keys.ctrl);
            assert_eq!(ui.area.right(), 640.0);
            let frame = ui.frame(&e, &t);
            assert!(!frame.shapes.iter().any(|s| matches!(s, Shape::Disc { colour: BUTTON_FILL, .. })));
            assert!(!frame.shapes.iter().any(|s| matches!(s, Shape::Rect { colour: CELL_FILL, .. })));
            let b = ui.edge.button(ui.edge_area());
            ui.pointer(&mut e, &mut t, &finger(3, Phase::Down, b.x + 10.0, b.y + 25.0));
            ui.pointer(&mut e, &mut t, &finger(3, Phase::Up, b.x + 10.0, b.y + 25.0));
            assert!(ui.edge.drag.is_none() && !ui.edge.holds(3));
            // back in Studio Mode the column comes back as it was, no key latched
            ui.set_simple(&mut e, false);
            assert_eq!(ui.area.right(), 640.0 - CELL);
            assert_eq!(ui.edge.held_keys(), HeldKeys::default());
            let frame = ui.frame(&e, &t);
            assert!(frame.shapes.iter().any(|s| matches!(s, Shape::Disc { colour: BUTTON_FILL, .. })));
        }

        #[test]
        fn the_tablet_app_has_no_canvas_bars_and_fits_the_canvas_ten_pixels_in() {
            let mut e = Editor::new(Document::new(1600, 1200, 72));
            let t = Touches::default();
            let mut ui = Ui::new(LayoutKind::Tablet, false);
            // the tablet in portrait: 1600 x 2560 px at 2.5 px a unit under a 98 px status bar
            ui.set_window(&mut e, 1600.0, 2560.0, 2.5, [0.0, 98.0, 0.0, 0.0]);
            let f = ui.layout_frame();
            assert_eq!((f.bottom_bar.h, f.vscroll.w), (0.0, 0.0));
            assert_eq!(f.canvas.bottom(), ui.area.bottom());
            // measured: the 1600 x 1200 canvas fitted by its width, 10 px inside the canvas window
            let left = e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::ZERO).x;
            assert!((left - (f.canvas.x * 2.5 + 10.0)).abs() < 0.01, "{left} vs {}", f.canvas.x * 2.5 + 10.0);
            let frame = ui.frame(&e, &t);
            assert!(!frame.shapes.is_empty());
            // the desktop's tablet layout keeps them, and its own margin
            let mut d = Ui::new(LayoutKind::Tablet, true);
            d.set_window(&mut e, 1600.0, 2560.0, 2.5, [0.0; 4]);
            assert!(d.layout_frame().bottom_bar.h > 0.0);
            assert!(d.layout_frame().vscroll.w > 0.0);
        }
    }
}
