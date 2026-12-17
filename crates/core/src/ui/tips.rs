//! Tooltips: the name of the button the pointer rests on, shown after a moment in a small light box
//! under the pointer (as measured: the system's own tooltips, light whatever the theme).

use super::Ui;
use super::draw::{Align, Out, R};
use super::hits::{Action, Hit};
use super::layout::Side;
use crate::commands::Command;
use crate::editor::Editor;
use crate::layers::LayerAction;

/// How long the pointer rests before the tip shows, how soon the next one shows while one does,
/// and how long one stays (the system's defaults for its tooltips; not measured).
pub const DELAY: f64 = 0.5;
pub const RESHOW: f64 = 0.1;
pub const STAYS: f64 = 5.0;
/// How far over a finger its button's tip stands, or under it, units (ours).
pub const OVER_FINGER: f32 = 72.0;
pub const UNDER_FINGER: f32 = 24.0;

/// Measured at 150 %: the box's top border 26 px under the pointer and its left border on the
/// pointer's column, 30 px tall with its 1 px border, the words 7 px inside the left and right
/// borders, the corners rounded about 3.5 px.
const BELOW: f32 = 26.0 / 1.5;
pub const HEIGHT: f32 = 30.0 / 1.5;
const PAD: f32 = 7.0 / 1.5;
const BORDER: f32 = 1.0 / 1.5;
const RADIUS: f32 = 3.5 / 1.5;
/// Its words in the interface's size (measured: the system's face at 9 points, 18 px at 150 %).
const TEXT: f32 = 12.0;
/// Measured: the border `#E5E5E5`, the inside `#F9F9F9`, the words `#575757`.
const LINE: u32 = 0xE5E5E5;
const FILL: u32 = 0xF9F9F9;
const INK: u32 = 0x575757;
/// A shadow about 2 px wide under and right of it (measured: what shows there about 40 % darker).
const SHADOW: [(f32, u32); 2] = [(2.0 / 1.5, 0x30000000), (1.0 / 1.5, 0x40000000)];

/// The button the pointer rests on: where it came to rest (units), since when (the clock's
/// seconds), and whether a press put the tip away (until the pointer leaves the button).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tip {
    pub hit: Hit,
    pub x: f32,
    pub y: f32,
    pub since: f64,
    pub pressed: bool,
}

impl Tip {
    /// Whether it shows at `now`.
    pub fn shows_at(&self, now: f64) -> bool {
        !self.pressed && now >= self.since + DELAY && now < self.since + DELAY + STAYS
    }

    /// Seconds from `now` until it shows or goes (none: neither will happen).
    pub fn changes_in(&self, now: f64) -> Option<f64> {
        let (show, gone) = (self.since + DELAY, self.since + DELAY + STAYS);
        if self.pressed || now >= gone {
            None
        } else if now < show {
            Some(show - now)
        } else {
            Some(gone - now)
        }
    }
}

/// What a button's tip says (none: it has none). A tool its name and key in brackets, a
/// collapsed column's icon its palette's name, a button its control's name (the menus' words for
/// what the menus hold too).
pub fn text(ui: &Ui, e: &Editor, hit: Hit) -> Option<String> {
    match hit {
        Hit::Tool(i) => {
            let slot = super::palettes::SLOTS.get(usize::from(i))?;
            let key = slot.tool.and_then(|name| e.tools().tools.iter().find(|t| t.name == name)).map(|t| t.key);
            Some(match key {
                Some(k) if k.is_ascii_alphanumeric() => format!("{}({k})", slot.name),
                _ => slot.name.to_owned(),
            })
        }
        Hit::StripIcon { side, col, booth, tab } => {
            let cols = if side == Side::Left { &ui.work.left } else { &ui.work.right };
            let palette = cols.get(usize::from(col))?.booths.get(usize::from(booth))?.tabs.get(usize::from(tab))?;
            Some(palette.name().to_owned())
        }
        Hit::Act(a) => named(a).map(str::to_owned).or_else(|| from_menus(ui, e, a)),
        // a colour set's tile its colour's name, when it has one (ours)
        Hit::Swatch(i) => e.colours().set()?.tile_name(usize::from(i)).map(str::to_owned),
        _ => None,
    }
}

/// The buttons whose names were read off their tips (the layer palette's flags and actions, the
/// navigator's buttons, the sub tool and colour set palettes' foot buttons).
fn named(a: Action) -> Option<&'static str> {
    Some(match a {
        Action::Layer(l) => match l {
            LayerAction::Clip => "Clip to Layer Below",
            LayerAction::Reference => "Set as Reference Layer",
            LayerAction::Draft => "Set as Draft Layer",
            LayerAction::Lock => "Lock Layer",
            LayerAction::LockAlpha => "Lock transparent pixels",
            LayerAction::MaskOnOff => "Enable Mask",
            LayerAction::LayerColour => "Change layer color",
            LayerAction::NewLayer => "New Raster Layer",
            LayerAction::NewVector => "New vector layer",
            LayerAction::NewFolder => "New Layer Folder",
            LayerAction::TransferDown => "Transfer To Lower Layer",
            LayerAction::MergeDown => "Merge with layer below",
            LayerAction::Mask => "Create layer mask",
            LayerAction::ApplyMask => "Apply Mask to Layer",
            LayerAction::Delete => "Delete Layer",
            _ => return None,
        },
        Action::Cmd(Command::ZoomOut) => "Zoom Out",
        Action::Cmd(Command::ZoomIn) => "Zoom In",
        Action::Cmd(Command::ActualSize) => "100%",
        Action::FitNavigator => "Fit to Navigator",
        Action::Cmd(Command::Fit) => "Fit to Screen",
        Action::Cmd(Command::RotateLeft) => "Rotate Left",
        Action::Cmd(Command::RotateRight) => "Rotate Right",
        Action::Cmd(Command::ResetRotation) => "Reset rotation",
        Action::Cmd(Command::FlipHorizontal) => "Flip Horizontal",
        Action::FlipVertical => "Flip Vertical",
        Action::DuplicateSubTool => "Create copy of selected tool",
        Action::AskDelete => "Delete selected tool",
        Action::ColourReplace => "Replace color",
        Action::ColourAdd => "Add color",
        Action::ColourDelete => "Delete color",
        _ => return None,
    })
}

/// A button that does what a menu line does: that line's words, without its dots and access
/// letter ("Fit To Screen(W)" → "Fit To Screen").
fn from_menus(ui: &Ui, e: &Editor, a: Action) -> Option<String> {
    fn find(items: &[super::menus::Item], a: Action) -> Option<String> {
        items.iter().find_map(|i| if i.action == Some(a) { Some(i.label.clone()) } else { find(&i.sub, a) })
    }
    let label = (0..super::menus::TITLES.len() as u8).find_map(|m| find(&super::build::menu_items(ui, e, m), a))?;
    Some(plain(&label))
}

/// A menu line's words as a tip says them: no dots after, no access letter in brackets.
pub fn plain(label: &str) -> String {
    let mut s = label.trim_end_matches("...").trim_end_matches('…').trim_end();
    if let Some(open) = s.rfind('(')
        && s.ends_with(')')
        && s.len() - open == 3
    {
        s = s[..open].trim_end();
    }
    s.to_owned()
}

/// Where the tip's box goes for a pointer at (x, y) in `area`, `w` wide: under the pointer, moved
/// left to end at the window's right edge and above the pointer when there's no room under it.
pub fn place(area: R, x: f32, y: f32, w: f32) -> R {
    let left = x.min(area.right() - w).max(area.x);
    let below = y + BELOW;
    let top = if below + HEIGHT > area.bottom() { (y - HEIGHT - BORDER).max(area.y) } else { below };
    R::new(left, top, w, HEIGHT)
}

/// The box's width for `text`.
pub fn width(text: &str) -> f32 {
    super::build::text_width_unkerned(text, TEXT) + 2.0 * (PAD + BORDER)
}

/// Draws the tip `text` for a pointer at (x, y).
pub fn draw(out: &mut Out, area: R, x: f32, y: f32, text: &str) {
    let r = place(area, x, y, width(text));
    for (d, argb) in SHADOW {
        out.rect_a(R::new(r.x + d, r.y + d, r.w, r.h), argb, RADIUS);
    }
    out.round(r, LINE, RADIUS);
    out.round(r.inset(BORDER), FILL, RADIUS - BORDER);
    let words = R::new(r.x + BORDER + PAD, r.y, r.w - 2.0 * (BORDER + PAD), r.h);
    out.system_words(words, text, TEXT, INK, Align::Left);
}
