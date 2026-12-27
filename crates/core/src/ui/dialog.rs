//! The dialogs: New (the canvas's name, size, resolution and paper), Preferences (the interface's
//! colours, its touch or mouse sizes, scaling and layout), Expand and Shrink selected area, the
//! prompt to save before a document is closed, About, and messages. Each is drawn over the window,
//! the rest of it held.

use super::FileKind;
use super::adjust::AdjustDialog;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, SliderId, ToggleId};
use super::icons::Icon;
use super::layout::{InterfaceSize, LayoutKind, Scaling, TEXT};
use super::layouts::LayoutChoice;
use super::theme::{Theme, ThemeKind};
use crate::editor::grid::{Grid, GridOrigin, MOST_DIVISIONS, MOST_GAP};
use crate::files::{ExportOptions, ExpressionColour, OutputSize};
use crate::prefs::LengthUnit;
use crate::spaces::{lab, lab_hex};

/// The New dialog's size list: name, width and height in millimetres (none: Custom).
pub const SIZES: [(&str, Option<(f32, f32)>); 10] = [
    ("B4", Some((257.0, 364.0))),
    ("B5", Some((182.0, 257.0))),
    ("B6", Some((128.0, 182.0))),
    ("A4", Some((210.0, 297.0))),
    ("A5", Some((148.0, 210.0))),
    ("A6", Some((105.0, 148.0))),
    ("B5 square", Some((182.0, 182.0))),
    ("A5 square", Some((148.0, 148.0))),
    ("Postcard", Some((100.0, 148.0))),
    ("Custom", None),
];

/// The resolution list, dots per inch.
pub const RESOLUTIONS: [u32; 6] = [72, 144, 300, 350, 600, 1200];

/// The new canvas's defaults (measured): 1600 × 1200 px at 72 dpi on white paper.
pub const DEFAULT_CANVAS: (u32, u32, u32) = (1600, 1200, 72);

/// The New dialog's Unit list in its order, each unit with its count to the inch (none for px): read
/// from the dialog's strings in the tablet app's interface resource (cm, mm, in, px, pt; the same in
/// 5.1.4 and 5.2.1) and the length units' table (cm 2.54, mm 25.4, inch 1, point 72).
pub const NEW_UNITS: [(&str, Option<f64>); 5] =
    [("cm", Some(2.54)), ("mm", Some(25.4)), ("in", Some(1.0)), ("px", None), ("pt", Some(72.0))];
/// The New dialog's largest width and height, pixels (read: the tablet app's library checks the
/// size against 1 to 20000 px, 10000 in the smallest edition; the phone's slider goes from 1 to
/// 20000 too; GUESS: the desktop's the same). Ours keeps a typed size within it, where the
/// reference has a message for a size out of range.
pub const NEW_MAX_SIDE: u32 = 20_000;
/// Pixels' place in [`NEW_UNITS`] (the unit the dialog opens with, measured).
pub const NEW_UNIT_PX: usize = 3;
/// The paper's colour at first.
pub const WHITE_PAPER: u32 = 0xFF_FFFF;
/// The Record timelapse list (read from the same strings; `timelapse::LapseMode`, in order).
pub const NEW_TIMELAPSE: [&str; 3] = ["Off", "Prioritize quality", "Prioritize file size"];
/// Millimetres' place in [`NEW_UNITS`].
pub const NEW_UNIT_MM: usize = 1;

/// A New preset's size: fixed (in the preset's unit), the screen's own pixels, or a square of the
/// screen's shorter side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PresetSize {
    Fixed(f64, f64),
    Screen,
    Square,
}

/// New's Preset list for an illustration, in its order: name, size, unit (a [`NEW_UNITS`] place)
/// and resolution. Read from the tablet app's library (5.2.1): its 45 stock size sets (each a name
/// from the dialog's strings, a size, a unit and a resolution) and the code that makes the
/// illustration's list from them in their order, which takes the screen's size and its square, the
/// nine screen sizes, Postcard and the sticker, then the two animated stickers. Left out there:
/// Square (1000 x 1000px), the 4:3 and 16:9 sizes (taken instead of the nine under a mode not
/// read), the comic and webtoon sizes (Webtoon 3 taken under a condition not read: GUESS not ours).
/// The screen's two take the window's pixels (GUESS, as the simple start sheet's tiles).
pub const NEW_PRESETS: [(&str, PresetSize, usize, u32); 15] = [
    ("Screen size", PresetSize::Screen, NEW_UNIT_PX, 72),
    ("Square", PresetSize::Square, NEW_UNIT_PX, 72),
    ("SVGA (800 x 600px)", PresetSize::Fixed(800.0, 600.0), NEW_UNIT_PX, 72),
    ("XGA (1024 x 768px)", PresetSize::Fixed(1024.0, 768.0), NEW_UNIT_PX, 72),
    ("WXGA + (1440 x 900px)", PresetSize::Fixed(1440.0, 900.0), NEW_UNIT_PX, 72),
    ("SXGA (1280 x 1024px)", PresetSize::Fixed(1280.0, 1024.0), NEW_UNIT_PX, 72),
    ("WSXGA + (1680 x 1050px)", PresetSize::Fixed(1680.0, 1050.0), NEW_UNIT_PX, 72),
    ("UXGA (1600 x 1200px)", PresetSize::Fixed(1600.0, 1200.0), NEW_UNIT_PX, 72),
    ("FHD (1920 x 1080px)", PresetSize::Fixed(1920.0, 1080.0), NEW_UNIT_PX, 72),
    ("WUXGA (1920 x 1200px)", PresetSize::Fixed(1920.0, 1200.0), NEW_UNIT_PX, 72),
    ("4K (3840 x 2160px)", PresetSize::Fixed(3840.0, 2160.0), NEW_UNIT_PX, 72),
    ("Postcard (100 x 148mm)", PresetSize::Fixed(100.0, 148.0), NEW_UNIT_MM, 350),
    ("Sticker size (370 x 320px)", PresetSize::Fixed(370.0, 320.0), NEW_UNIT_PX, 72),
    ("Animated sticker (APNG) x 1 (320 x 270px)", PresetSize::Fixed(320.0, 270.0), NEW_UNIT_PX, 72),
    ("Animated sticker (APNG) x 2 (640 x 540px)", PresetSize::Fixed(640.0, 540.0), NEW_UNIT_PX, 72),
];

/// The phone's stock presets (measured in its New: the screen's size and its square, 4:3, 16:9, Postcard
/// and the sticker): their places in [`NEW_PRESETS`] and their names.
pub const PHONE_PRESETS: [(usize, &str); 6] = [
    (0, "Screen size"),
    (1, "Square"),
    (7, "4:3 (1600 x 1200px)"),
    (8, "16:9 (1920 x 1080px)"),
    (11, "Postcard (100 x 148mm)"),
    (12, "Sticker size (370 x 320px)"),
];

/// The New dialog's values.
#[derive(Clone, Debug, PartialEq)]
pub struct NewCanvas {
    pub name: String,
    /// The canvas's size in pixels (what OK makes).
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub paper: bool,
    /// The paper's colour, `0xRRGGBB` (its swatch: a press opens the colour settings dialog). Kept
    /// while the paper is unticked, as the paper layer's is while it is hidden.
    pub paper_colour: u32,
    /// Record timelapse's choice (its place in [`NEW_TIMELAPSE`]).
    pub timelapse: usize,
    /// The size list's choice (Custom when the numbers were typed).
    pub size: usize,
    /// The basic expression colour: 0 Color, 1 Gray, 2 Monochrome (`fills::Expression::NAMES`).
    pub expression: usize,
    /// The Unit list's choice ([`NEW_UNITS`]).
    pub unit: usize,
    /// The width and height in a unit other than px (the fields show them to hundredths): typed (to
    /// hundredths), from the size list's millimetres or the pixels turned into the unit; a typed
    /// one's pixels worked out from it at the resolution. None in px.
    pub lengths: Option<[f64; 2]>,
    /// The screen's pixels for the Preset list's screen size and square (the window's, set as the
    /// dialog opens; not kept).
    pub screen: [u32; 2],
    /// Edit › Canvas Properties: the open canvas's settings in the dialog's change layout (read
    /// from the tablet app's library: the project settings dialog's second layout, no file name or
    /// preset rows, the unit and the canvas block higher), OK changing that canvas; else New.
    pub properties: bool,
    /// The presets added (listed after the app's), the one last chosen, Add to presets and the
    /// questions while open (see [`super::new_presets`]).
    pub user: super::new_presets::UserPresets,
    /// The project kind Animation chosen: the animation work's settings (none: an illustration).
    pub animation: Option<crate::editor::animating::AnimationWork>,
    /// Create animated illustration and what it makes (an illustration's alone).
    pub illustrated: crate::editor::animating::AnimatedIllustration,
    /// Opened in the phone layout: the Preset list holds the phone's stock presets ([`PHONE_PRESETS`]).
    pub phone: bool,
    /// How far the animation's form is scrolled on a screen lower than the dialog, units (as it is drawn).
    pub scroll: f32,
}

/// A length to hundredths, as the dialog shows it (read: its messages give the range in other
/// units than px with two decimals).
fn hundredths(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// The paper's colour as kept (`0xRRGGBB`); white when none is, or it isn't one.
pub(crate) fn kept_colour(v: Option<&serde_json::Value>) -> u32 {
    v.and_then(serde_json::Value::as_u64)
        .and_then(|c| u32::try_from(c).ok())
        .filter(|c| *c <= 0xFF_FFFF)
        .unwrap_or(WHITE_PAPER)
}

impl NewCanvas {
    /// A new canvas `width` x `height` px at `dpi`, in px (the dialog's first values).
    pub fn sized(name: String, width: u32, height: u32, dpi: u32) -> NewCanvas {
        NewCanvas {
            name,
            width,
            height,
            dpi,
            paper: true,
            paper_colour: WHITE_PAPER,
            timelapse: 0,
            size: SIZES.len() - 1,
            expression: 0,
            unit: NEW_UNIT_PX,
            lengths: None,
            screen: [0, 0],
            properties: false,
            user: super::new_presets::UserPresets::default(),
            animation: None,
            illustrated: Default::default(),
            phone: false,
            scroll: 0.0,
        }
    }

    /// The name the canvas gets: typed, or an animation's own by its scene and shot (Set file name
    /// automatically).
    pub fn file_name(&self) -> String {
        match &self.animation {
            Some(w) if w.auto_file => w.code(),
            _ => self.name.clone(),
        }
    }

    /// How many of the Preset list's lines are the app's own (the added ones after them).
    pub fn stock_len(&self) -> usize {
        if self.phone { PHONE_PRESETS.len() } else { NEW_PRESETS.len() }
    }

    /// Line `i` of the app's own presets: its place in [`NEW_PRESETS`] and its name.
    fn stock(&self, i: usize) -> Option<(usize, &'static str)> {
        if self.phone { PHONE_PRESETS.get(i).copied() } else { NEW_PRESETS.get(i).map(|p| (i, p.0)) }
    }

    /// Preset `i`'s size in its unit (the screen's two from its pixels).
    fn preset_size(&self, i: usize) -> Option<(f64, f64)> {
        let (_, size, _, _) = NEW_PRESETS.get(i)?;
        let [w, h] = self.screen.map(|v| f64::from(v.max(1)));
        Some(match *size {
            PresetSize::Fixed(w, h) => (w, h),
            PresetSize::Screen => (w, h),
            PresetSize::Square => (w.min(h), w.min(h)),
        })
    }

    /// The Preset list's names (the screen's two with their pixels, as the strings' "Screen size
    /// (%d x %dpx)" and "Square (%d x %dpx)"), then the presets added (GUESS: after the app's).
    pub fn preset_names(&self) -> Vec<String> {
        (0..self.stock_len())
            .filter_map(|i| self.stock(i))
            .map(|(i, name)| match (NEW_PRESETS.get(i).map(|p| p.1), self.preset_size(i)) {
                (Some(PresetSize::Screen | PresetSize::Square), Some((w, h))) => format!("{name} ({w} x {h}px)"),
                _ => name.to_owned(),
            })
            .chain(self.user.kept.list.iter().map(|p| p.name.clone()))
            .collect()
    }

    /// Preset `i`'s pixels (a length in its unit at its resolution, rounded) and resolution.
    fn preset_pixels(&self, i: usize) -> Option<(u32, u32, u32)> {
        use craftstudiopaint_engine::document::MIN_SIDE;
        let (_, _, unit, dpi) = NEW_PRESETS.get(i)?;
        let (w, h) = self.preset_size(i)?;
        let per_inch = NEW_UNITS.get(*unit).and_then(|u| u.1);
        let px = |v: f64| {
            per_inch.map_or(v, |p| v * f64::from(*dpi) / p).round().clamp(f64::from(MIN_SIDE), f64::from(NEW_MAX_SIDE))
                as u32
        };
        Some((px(w), px(h), *dpi))
    }

    /// The preset the Preset box names (its place in the list): an added one last chosen or added
    /// while the values agree with it, else the first of the app's whose pixels and resolution the
    /// values have, else the first added one they agree with, else none (the box says Custom).
    /// GUESS: the reference names UXGA (1600 x 1200px) at the default 1600 x 1200 px at 72 dpi
    /// (measured) and keeps no other record of a choice of the app's.
    pub fn preset(&self) -> Option<usize> {
        let user = |j: usize| self.stock_len() + j;
        let now = Some((self.width, self.height, self.dpi));
        self.user_match()
            .map(user)
            .or_else(|| (0..self.stock_len()).find(|i| self.stock(*i).and_then(|(i, _)| self.preset_pixels(i)) == now))
            .or_else(|| self.any_user_match().map(user))
    }

    /// Preset `i` chosen: one of the app's (its resolution, its unit and its size; in a length unit
    /// the fields show its lengths, and the size list the named size of the same millimetres, else
    /// Custom; GUESS: the unit follows the preset's, as each stock size set carries one), or an
    /// added one (see [`super::new_presets::CanvasPreset::apply`]).
    pub fn set_preset(&mut self, i: usize) {
        if let Some(j) = i.checked_sub(self.stock_len()) {
            self.set_user_preset(j);
            return;
        }
        let Some((i, _)) = self.stock(i) else { return };
        self.user.chosen = None;
        let (Some((width, height, dpi)), Some((w, h)), Some(p)) =
            (self.preset_pixels(i), self.preset_size(i), NEW_PRESETS.get(i))
        else {
            return;
        };
        (self.width, self.height, self.dpi, self.unit) = (width, height, dpi, p.2);
        self.lengths = self.per_inch().map(|_| [w, h]);
        let mm = p.2 == NEW_UNIT_MM;
        self.size = SIZES
            .iter()
            .position(|s| mm && s.1.is_some_and(|(sw, sh)| f64::from(sw) == w && f64::from(sh) == h))
            .unwrap_or(SIZES.len() - 1);
    }

    /// The chosen unit's count to the inch (none for px).
    pub fn per_inch(&self) -> Option<f64> {
        NEW_UNITS.get(self.unit).and_then(|u| u.1)
    }

    /// Side `k`'s field (0 the width, 1 the height): whole pixels, else the length to hundredths.
    pub fn shown(&self, k: usize) -> String {
        match self.lengths {
            Some([w, h]) if self.per_inch().is_some() => format!("{:.2}", if k == 0 { w } else { h }),
            _ => (if k == 0 { self.width } else { self.height }).to_string(),
        }
    }

    /// Pixels for `length` in the chosen unit at the resolution (GUESS: rounded half away, as the
    /// size list's), unlimited.
    fn raw_pixels(&self, length: f64) -> f64 {
        (length * f64::from(self.dpi) / self.per_inch().unwrap_or(1.0)).round()
    }

    /// [`Self::raw_pixels`] within the canvas's limits.
    fn pixels(&self, length: f64) -> u32 {
        use craftstudiopaint_engine::document::MIN_SIDE;
        self.raw_pixels(length).clamp(f64::from(MIN_SIDE), f64::from(NEW_MAX_SIDE)) as u32
    }

    /// Side `k` typed as `v` in the chosen unit: kept as typed (to hundredths) and the pixels
    /// worked out; a length past the canvas's limits shows the limit's (GUESS: the reference says
    /// the range instead).
    fn type_length(&mut self, k: usize, v: f64) {
        let Some(per_inch) = self.per_inch() else { return };
        let mut l = self.lengths.unwrap_or_else(|| self.lengths_from_pixels(per_inch));
        let typed = hundredths(v);
        let px = self.pixels(typed);
        let kept = if f64::from(px) == self.raw_pixels(typed) {
            typed
        } else {
            hundredths(f64::from(px) * per_inch / f64::from(self.dpi.max(1)))
        };
        if let Some(side) = l.get_mut(k) {
            *side = kept;
        }
        if k == 0 {
            self.width = px;
        } else {
            self.height = px;
        }
        self.lengths = Some(l);
    }

    /// The size in the chosen unit (shown to hundredths): a named size's own millimetres when one
    /// is chosen, else the pixels at the resolution.
    fn lengths_from_pixels(&self, per_inch: f64) -> [f64; 2] {
        match SIZES.get(self.size) {
            Some((_, Some((w, h)))) => [f64::from(*w), f64::from(*h)].map(|mm| mm / 25.4 * per_inch),
            _ => [self.width, self.height].map(|p| f64::from(p) * per_inch / f64::from(self.dpi.max(1))),
        }
    }

    /// Unit `i` chosen: the canvas keeps its pixels, the fields show them in the new unit (a
    /// length kept in another unit turned into the new one, else worked out from the pixels).
    pub fn set_unit(&mut self, i: usize) {
        let i = i.min(NEW_UNITS.len() - 1);
        let before = self.per_inch();
        self.unit = i;
        self.lengths = match (before, self.lengths, self.per_inch()) {
            (_, _, None) => None,
            (Some(old), Some(l), Some(new)) if SIZES.get(self.size).is_none_or(|s| s.1.is_none()) => {
                Some(l.map(|v| v / old * new))
            }
            (_, _, Some(new)) => Some(self.lengths_from_pixels(new)),
        };
    }

    /// The resolution `dpi`: a named size keeps its millimetres and a length in another unit than
    /// px its length (their pixels worked out again); in px the pixels stay.
    pub fn set_dpi(&mut self, dpi: u32) {
        self.dpi = dpi.clamp(1, 9_999);
        if let Some((_, Some((w, h)))) = SIZES.get(self.size) {
            let dpi = self.dpi as f32;
            let px = |mm: f32| ((mm / 25.4 * dpi).round() as u32).clamp(1, NEW_MAX_SIDE);
            (self.width, self.height) = (px(*w), px(*h));
        } else if let (Some(l), Some(_)) = (self.lengths, self.per_inch()) {
            (self.width, self.height) = (self.pixels(l[0]), self.pixels(l[1]));
        }
    }
}

/// The Expand / Shrink selected area dialog's values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionChange {
    /// Shrinking (else expanding).
    pub shrink: bool,
    /// The width as its box shows it, in `unit`.
    pub width: f32,
    /// The preferences' length unit the width is shown and typed in (read).
    pub unit: LengthUnit,
    /// Round corners (else square).
    pub round: bool,
    /// Shrinks from the canvas's edge too.
    pub at_edge: bool,
    /// The width's pop-up slider while open.
    pub popup: Option<SliderPopup>,
}

/// A pop-up slider while open (read): its top left, units from its dialog's corner, and its kind:
/// the tap kind (opened by a press let go, its step buttons beside the track, open until a press
/// beside it) or the hold kind (opened by a press held half a second, no buttons, open while that
/// press lasts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderPopup {
    pub at: (f32, f32),
    pub hold: bool,
}

impl SliderPopup {
    /// Opened at the point `at` (units from the dialog's corner: the release for the tap kind, the
    /// press for the hold kind) with its knob at `place` (0 the least, 1 the most): its left 9 units
    /// before the point and its knob level with it (read).
    pub fn opened(at: (f32, f32), place: f32, hold: bool) -> SliderPopup {
        let (top, track) = WIDTH_POPUP_TRACK;
        SliderPopup { at: (at.0 - 9.0, at.1 - (top + track) + place.clamp(0.0, 1.0) * track), hold }
    }

    /// Where its track takes presses, units from the dialog's corner (the track and 6 units either
    /// side of it).
    pub fn track(&self) -> R {
        let (top, track) = WIDTH_POPUP_TRACK;
        R::new(self.at.0 + WIDTH_POPUP_KNOB_X - 8.0, self.at.1 + top, 16.0, track)
    }
}

/// The Select Color Gamut dialog's values (measured: a margin of 10.00 at first, a new selection,
/// Refer multiple off on All layers).
#[derive(Clone, Debug, PartialEq)]
pub struct ColourGamut {
    /// How far a colour may be from the one pressed and still be selected, 0..100 (two decimals).
    pub margin: f32,
    /// New, added or taken away (the three eyedroppers).
    pub mode: craftstudiopaint_engine::selection::SelectMode,
    pub refer_multiple: bool,
    pub refer: craftstudiopaint_engine::optools::Refer,
    /// The selection changes the canvas presses made while it was open (Cancel undoes them).
    pub steps: u32,
    /// The margin's ">" pop-up slider while open (measured: its thumb level with the margin field
    /// as it opens, then left there while the value moves; read: as the selection dialogs' one).
    pub popup: Option<SliderPopup>,
}

impl Default for ColourGamut {
    fn default() -> Self {
        ColourGamut {
            margin: 10.0,
            mode: craftstudiopaint_engine::selection::SelectMode::New,
            refer_multiple: false,
            refer: craftstudiopaint_engine::optools::Refer::All,
            steps: 0,
            popup: None,
        }
    }
}

/// The margin's pop-up slider (read: the box's range and value in hundredths, as for a box with
/// decimals): the least and the most, the big and the small step (measured: 50 up 51, double up
/// 60, down 59, double down 50).
pub const GAMUT_SLIDER: (i64, i64, i64, i64) = (0, 10_000, 1000, 100);

/// A pop-up slider's value after step button `k` (0 up by the `big` step, 1 up by the `small`
/// one, 2 down by the small one, 3 down by the big one): the next whole step above or below (read:
/// 137 by 10 goes to 140 or 130), within `lo..=hi`.
pub fn slider_step(v: i64, k: u8, big: i64, small: i64, lo: i64, hi: i64) -> i64 {
    let step = if k == 0 || k == 3 { big.max(1) } else { small.max(1) };
    let to = if k < 2 { (v.div_euclid(step) + 1) * step } else { (v + step - 1).div_euclid(step) * step - step };
    to.clamp(lo, hi)
}

/// A pop-up slider's value with the pointer `t` of the way down its track (0 its top, the most; 1
/// its foot, the least): linear in whole slider steps, cut down (read; a hundredth of a step over,
/// so the knob's own place gives its own value whatever the rounding).
pub fn slider_at(t: f32, lo: i64, hi: i64) -> i64 {
    (lo + ((hi - lo) as f32 * (1.0 - t.clamp(0.0, 1.0)) + 0.01) as i64).clamp(lo, hi)
}

impl ColourGamut {
    /// The margin's place on its pop-up slider (0 the least, 1 the most).
    pub fn place(&self) -> f32 {
        let (lo, hi, ..) = GAMUT_SLIDER;
        (((self.margin * 100.0).round() - lo as f32) / (hi - lo) as f32).clamp(0.0, 1.0)
    }

    /// A step button of the margin's pop-up slider (see [`slider_step`]), within 0..100.
    pub fn step(&mut self, k: u8) {
        let (lo, hi, big, small) = GAMUT_SLIDER;
        self.margin = slider_step((self.margin * 100.0).round() as i64, k, big, small, lo, hi) as f32 / 100.0;
    }

    /// The pop-up's track pressed or dragged, `t` from its top (100) to its foot (0): hundredths
    /// (see [`slider_at`]).
    pub fn slide(&mut self, t: f32) {
        let (lo, hi, ..) = GAMUT_SLIDER;
        self.margin = slider_at(t, lo, hi) as f32 / 100.0;
    }

    /// The layers a press looks at: none for the chosen layer alone.
    pub fn refer(&self) -> Option<craftstudiopaint_engine::optools::Refer> {
        self.refer_multiple.then_some(self.refer)
    }
}

/// The Select Color Gamut dialog's Refer multiple list.
pub const GAMUT_REFER: [&str; 4] = ["All layers", "Reference layer", "Selected layer", "Layer in folder"];

/// What waits on the save prompt: the document is closed for it once saved or let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    New,
    Open,
    Quit,
    /// The document shown closes (File › Close, a tab's close button).
    Close,
    /// Quitting goes through the documents not saved: this one closes, then the next is asked.
    QuitNext,
    /// Simple Mode's start sheet's tile `n` (its canvas takes the shown one's place).
    Tile(u8),
    /// File › Recent's file `n` opened.
    Recent(u8),
}

/// The widths a selection border may be drawn at, pixels.
pub const MAX_SELECTION_CHANGE: f32 = 1000.0;
/// The widths Expand and Shrink selected area take, whole pixels (read: 1 to 500, the typed
/// number rounded half away from zero).
pub const SELECTION_CHANGE: (f32, f32) = (1.0, 500.0);
/// Blur border's strengths, pixels (read: 1 to 200, two decimals; 1 at first).
pub const BLUR: (f32, f32) = (1.0, 200.0);
/// The widths in millimetres (read, two decimals): Expand and Shrink, Blur border.
pub const SELECTION_CHANGE_MM: (f32, f32) = (0.01, 10.0);
pub const BLUR_MM: (f32, f32) = (0.1, 10.0);

/// The three selection dialogs' first width in `unit` (read: 1 px, or 0.5 mm).
pub fn first_selection_width(unit: LengthUnit) -> f32 {
    match unit {
        LengthUnit::Px => 1.0,
        LengthUnit::Mm => 0.5,
    }
}

/// A typed or kept width as a selection dialog (Blur border's or else Expand's and Shrink's) keeps
/// it in `unit` (read): within its range, then whole pixels for Expand and Shrink in px, else
/// hundredths, rounded half away.
pub fn selection_width(v: f32, blur: bool, unit: LengthUnit) -> f32 {
    let (lo, hi) = match (blur, unit) {
        (true, LengthUnit::Px) => BLUR,
        (true, LengthUnit::Mm) => BLUR_MM,
        (false, LengthUnit::Px) => SELECTION_CHANGE,
        (false, LengthUnit::Mm) => SELECTION_CHANGE_MM,
    };
    let v = v.clamp(lo, hi);
    if !blur && unit == LengthUnit::Px { v.round() } else { ((v * 100.0).round() / 100.0).clamp(lo, hi) }
}

/// A width kept in `from` as a selection dialog shows it in `to`, for a canvas of `dpi` dots per
/// inch (read: a kept width is shown in the preferences' unit).
pub fn kept_selection_width(v: f32, from: LengthUnit, to: LengthUnit, blur: bool, dpi: f32) -> f32 {
    if from == to { v } else { selection_width(to.from_px(from.to_px(v, dpi), dpi), blur, to) }
}

/// A selection dialog's width pop-up slider (read: the box's range and value copied into it, in
/// hundredths for a box with decimals; the dialog's big and small steps): how many slider steps
/// make one of the box's units, the least and the most, the big and the small step. Expand and
/// Shrink in px 1 to 500 by 10 and 1; in mm 0.01 to 10 by 1 and 0.1 mm; Blur border 1 to 200 px
/// by 10 and 1 px (GUESS: read 10 and 1 slider steps, taken as whole pixels as for Expand) or 0.1
/// to 10 mm by 1 and 0.1 mm.
pub fn width_slider(blur: bool, unit: LengthUnit) -> (f32, i64, i64, i64, i64) {
    match (blur, unit) {
        (false, LengthUnit::Px) => (1.0, 1, 500, 10, 1),
        (false, LengthUnit::Mm) => (100.0, 1, 1000, 100, 10),
        (true, LengthUnit::Px) => (100.0, 100, 20_000, 1000, 100),
        (true, LengthUnit::Mm) => (100.0, 10, 1000, 100, 10),
    }
}

/// A selection dialog's width as its pop-up changes it: the number, its unit and whether it is
/// Blur border's.
struct WidthParts<'a> {
    w: &'a mut f32,
    unit: LengthUnit,
    blur: bool,
}

/// The pop-up slider's sizes (read, units: the tablet layout's tap kind): 38 x 76 (the hold kind
/// 18 wide), its track 60 long from 8 down, the knob's middle 12 across.
pub const WIDTH_POPUP: (f32, f32) = (38.0, 76.0);
pub const WIDTH_POPUP_HOLD: f32 = 18.0;
pub const WIDTH_POPUP_TRACK: (f32, f32) = (8.0, 60.0);
pub const WIDTH_POPUP_KNOB_X: f32 = 12.0;
/// Blur border's window and its controls, units from its corner (read: its resource's client
/// 335 x 75 at 3 across and 24 down; the label, the number's box, the slider's button, the unit,
/// OK and Cancel).
pub const BLUR_SIZE: (f32, f32) = (341.0, 102.0);
pub const BLUR_LABEL: [f32; 4] = [13.0, 39.0, 85.0, 16.0];
pub const BLUR_FIELD: [f32; 4] = [108.0, 34.0, 65.0, 25.0];
pub const BLUR_POPUP: [f32; 4] = [183.0, 34.0, 25.0, 25.0];
pub const BLUR_UNIT: [f32; 4] = [213.0, 38.0, 30.0, 16.0];
pub const BLUR_OK: [f32; 4] = [248.0, 34.0, 80.0, 25.0];
pub const BLUR_CANCEL: [f32; 4] = [248.0, 64.0, 80.0, 25.0];

/// Expand's and Shrink's controls, units from the window's corner (read: their resources'
/// rectangles at 3 across and 24 down; measured so on Expand's dialog, its window 364 x 136).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionLayout {
    /// The width's label, its box, the slider's button and the unit.
    pub label: [f32; 4],
    pub field: [f32; 4],
    pub popup: [f32; 4],
    pub unit: [f32; 4],
    /// The type's label and its square and round corners' buttons.
    pub kind: [f32; 4],
    pub corners: [[f32; 4]; 2],
    pub ok: [f32; 4],
    pub cancel: [f32; 4],
    /// Shrink at edge of canvas (Shrink's only): its box and words.
    pub edge: Option<[f32; 4]>,
}

pub const EXPAND_LAYOUT: SelectionLayout = SelectionLayout {
    label: [13.0, 39.0, 105.0, 16.0],
    field: [128.0, 34.0, 65.0, 25.0],
    popup: [203.0, 34.0, 25.0, 25.0],
    unit: [233.0, 39.0, 30.0, 16.0],
    kind: [13.0, 74.0, 105.0, 16.0],
    corners: [[133.0, 74.0, 40.0, 40.0], [183.0, 74.0, 40.0, 40.0]],
    ok: [263.0, 34.0, 80.0, 25.0],
    cancel: [263.0, 64.0, 80.0, 25.0],
    edge: None,
};

pub const SHRINK_LAYOUT: SelectionLayout = SelectionLayout {
    label: [13.0, 39.0, 95.0, 16.0],
    field: [118.0, 34.0, 65.0, 25.0],
    popup: [193.0, 34.0, 25.0, 25.0],
    unit: [223.0, 39.0, 30.0, 16.0],
    kind: [13.0, 74.0, 95.0, 16.0],
    corners: [[123.0, 74.0, 40.0, 40.0], [173.0, 74.0, 40.0, 40.0]],
    ok: [258.0, 34.0, 80.0, 25.0],
    cancel: [258.0, 64.0, 80.0, 25.0],
    edge: Some([13.0, 129.0, 160.0, 16.0]),
};

/// A selection dialog's width as its box shows it (Blur border's when `blur`): its two decimals
/// kept to the end (measured: Blur border's "1.00" to "200.00"; the boxes with decimals show them
/// all), Expand's and Shrink's whole pixels without (measured: "1").
pub fn width_text(w: f32, blur: bool, unit: LengthUnit) -> String {
    if !blur && unit == LengthUnit::Px {
        format!("{}", w.round())
    } else {
        format!("{:.2}", (w * 100.0).round() / 100.0)
    }
}

/// The Preferences' settings other than the interface's, as the dialog changes them: the
/// preferences, the scale list's chosen row (counted from its top, the largest scale) and the scale
/// typed into the field beside it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrefsEdit {
    pub prefs: crate::prefs::Prefs,
    pub scale_row: Option<u8>,
    pub scale_text: String,
    /// Tools › Minimum drag distance's pop-up slider while open (read: its box's ">" is the
    /// selection dialogs' kind of button).
    pub drag_popup: Option<SliderPopup>,
    /// The layout chosen (Interface).
    pub layout: super::layouts::LayoutPick,
    /// Whether fingers use the tools (Touch gestures; off, they only move the canvas and tap), as the
    /// dialog was told it and changed it (none: not told, and OK leaves it alone).
    pub fingers: Option<bool>,
}

/// Minimum drag distance's pop-up slider's big and small steps (read: its button's record holds
/// 10 and 1; GUESS that they are its steps).
pub const MIN_DRAG_STEPS: (i64, i64) = (10, 1);

/// Minimum drag distance `n`'s place on its pop-up slider (0 the least, 1 the most).
fn min_drag_place(n: u32) -> f32 {
    let (lo, hi) = crate::prefs::MIN_DRAG_RANGE;
    (n.saturating_sub(lo) as f32 / (hi - lo).max(1) as f32).clamp(0.0, 1.0)
}

impl PrefsEdit {
    /// The scale list as shown, largest first.
    pub fn scales(&self) -> impl Iterator<Item = f32> + '_ {
        self.prefs.zoom_steps.iter().rev().copied()
    }

    /// The scale list's row `i` chosen, its scale put in the field.
    pub fn choose_scale(&mut self, i: u8) {
        let scale = self.scales().nth(usize::from(i));
        if let Some(z) = scale {
            self.scale_row = Some(i);
            self.scale_text = format!("{:.2}", z * 100.0);
        }
    }

    /// The scale list's buttons: the typed scale added (0), the chosen row deleted (1) or changed
    /// to the typed scale (2), the list put back as it was at first (3).
    pub fn scale_button(&mut self, n: u8) {
        let typed = crate::prefs::parse_percent(&self.scale_text);
        let chosen = self.scale_row.and_then(|i| self.scales().nth(usize::from(i)));
        let mut list = self.prefs.zoom_steps.clone();
        let keep = match (n, typed, chosen) {
            (0, Some(t), _) => {
                list.push(t);
                Some(t)
            }
            // the last one stays: zooming needs a step
            (1, _, Some(c)) if list.len() > 1 => {
                list.retain(|z| *z != c);
                None
            }
            (2, Some(t), Some(c)) => {
                list.retain(|z| *z != c);
                list.push(t);
                Some(t)
            }
            (3, ..) => {
                self.prefs.zoom_steps = crate::editor::ZOOM_STEPS.to_vec();
                self.scale_row = None;
                return;
            }
            _ => return,
        };
        self.prefs.zoom_steps = crate::prefs::zoom_list(list);
        // the scale added or changed chosen, none after a delete
        self.scale_row = keep.and_then(|t| {
            self.scales().position(|z| (z - t).abs() <= t * 1e-4).map(|i| i.min(usize::from(u8::MAX)) as u8)
        });
    }
}

/// An open dialog.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    NewCanvas(NewCanvas),
    /// `size` is the touch option's and `scaling` Interface Scaling (none: not offered).
    Preferences {
        theme: ThemeKind,
        kind: LayoutKind,
        size: Option<InterfaceSize>,
        scaling: Option<Scaling>,
        /// The page shown (its place in [`PREFERENCE_PAGES`]).
        page: u8,
        /// The other pages' settings being changed.
        live: Box<PrefsEdit>,
    },
    /// Whether to save document `name`'s changes before `then` closes it.
    SavePrompt {
        name: String,
        then: Pending,
    },
    /// Quitting with `count` documents not saved: go through them, or let their changes go.
    QuitAsk {
        count: usize,
    },
    Selection(SelectionChange),
    /// Edit › Outline Selection.
    Outline(crate::editor::Outline),
    /// The freeform gradient's Output Settings (`ui::output_curve`).
    OutputCurve(super::output_curve::OutputCurve),
    /// Select › Blur border: its width as its box shows it (fractional), in the preferences' length
    /// unit (read).
    BlurBorder(f32, LengthUnit, Option<SliderPopup>),
    /// A colour correction or filter (drawn and run by `adjust`).
    Adjust(Box<AdjustDialog>),
    /// The change its OK was pressed for, still being worked out.
    Working(Box<super::working::Working>),
    About,
    /// About's Licenses: the notice and every third-party licence the app carries, in full.
    Licences,
    Message(String),
    /// A sub tool's properties, or the copy about to be made of it.
    ToolProps(ToolProps),
    /// Asked before the sub tool `name` is deleted or reset to its defaults; `several`: the ticked
    /// rows deleted together (Select with checkbox, more than one), else empty.
    Confirm {
        delete: bool,
        name: String,
        several: Vec<usize>,
    },
    /// The colour sets being edited (OK keeps them, Cancel drops the changes).
    ColourSets(ColourSets),
    /// Window › Workspace's dialogs.
    Workspace(super::workspaces::WorkspaceDialog),
    /// A new frame folder: its name, whether its border is drawn and the line's width.
    FrameFolder(FrameFolder),
    /// Create Perspective Ruler: how many vanishing points and whether on a new layer (measured:
    /// three points and a new layer at first).
    Perspective {
        points: u8,
        new_layer: bool,
    },
    /// Edit › Change Image Resolution.
    Resolution(Resolution),
    /// Edit › Change Canvas Size.
    CanvasSize(CanvasSize),
    /// Asked before the canvas is turned with text layers in it (they become raster layers).
    TurnAsk(u8),
    /// Asked before File › Revert reads the document shown again from its file.
    RevertAsk,
    /// File › Save over a `.clip` that would lose something: `why`, in one line, and whether to save
    /// it as a new file, offered as one of `kind`.
    SaveElsewhere {
        why: String,
        kind: FileKind,
    },
    /// A work's question before something of a page's file, or of its management file, would be lost
    /// (`story_save`): `why`, in one line, and what OK goes on with.
    WorkAsk {
        why: String,
        then: super::story_save::Then,
    },
    /// Asked before a file another program changed is written over (`outside`): a document's own, or one
    /// of a work's.
    ChangedOutside {
        why: String,
        work: bool,
    },
    /// The tablet app's question before the layer palette's Delete deletes (measured: every time
    /// until "Do not show again" is ticked: `never`, kept when Delete is pressed).
    DeleteLayerAsk {
        never: bool,
    },
    /// Merge with layer below onto a layer with a mask: whether the mask is worked into it first or stays
    /// a mask over the two (read).
    MergeMaskAsk,
    /// View › Print size with no display resolution set: whether to set it now (measured).
    PrintSizeAsk,
    /// The print size question's OK: Display resolution settings, the screen's dots per inch.
    DisplayResolution(DisplayResolution),
    /// Layer › Ruler/Frame › Divide frame border equally.
    DivideEqually(DivideEqually),
    /// View › Grid/Ruler Bar Settings...
    GridSettings(GridSettings),
    /// The tool group palette's Export tool group: as files of their own or one group file.
    ExportTools {
        as_group: bool,
    },
    /// An export's settings, after its file was chosen.
    ExportSettings(Box<ExportSettings>),
    /// Layer › Convert Layer.
    ConvertLayer(ConvertLayer),
    /// Layer › Layer Settings › Change Layer Name: the name typed.
    LayerName(String),
    /// The colour set's Change color name: the chosen tile's name typed.
    ColourName(String),
    /// The text tool's Reading setting: the selected characters and the reading typed for them.
    Reading {
        target: String,
        text: String,
    },
    /// File › Export multiple pages: where, which format, the files' names.
    BatchExport(Box<super::batch::BatchExport>),
    /// New's comic page and the Story menu's dialogs.
    Story(Box<super::story::StoryDialog>),
    /// A PDF's document information, page layout and compression, after its settings.
    PdfInfo(Box<super::batch::PdfDialog>),
    /// The export about to be written, after its settings (when its preview is ticked).
    ExportPreview(Box<super::batch::PreviewDialog>),
    /// The colour settings dialog (another palette colour, a sub tool's icon colour).
    ColourPick(Box<ColourPick>),
    /// Select › Color Gamut: canvas presses pick a colour and select by it while it is open.
    ColourGamut(ColourGamut),
    /// Layer › Convert to lines and tones...: its two pages.
    LinesTones(Box<super::linetone::LinesTones>),
    /// Command Bar Settings: the list's source, the tree's open and chosen lines.
    BarSettings(super::bar_settings::BarSettings),
    /// The tool group palette's Rename tool group: the name typed.
    GroupName(String),
    /// Asked before the group in hand (called so) and its sub tools are deleted.
    DeleteGroupAsk(String),
    /// The Auto Action palette's Create new set (`new`) and Settings of set: the set's name.
    AutoSet {
        new: bool,
        name: String,
    },
    /// The question before auto actions, their commands or the shown set (`set`) are deleted.
    AutoDelete {
        set: bool,
        words: String,
    },
    /// The question before a layer comp is saved over (`save`), or some are deleted.
    CompAsk {
        save: bool,
        words: String,
    },
    /// Register tool as material: the material's name and where it goes.
    RegisterMaterial(super::tool_materials::RegisterMaterial),
    /// Add tool: the tool materials' list.
    AddTool(super::tool_materials::AddTool),
    /// Modifier Key Settings: the settings as changed in it.
    ModifierKeys(Box<super::modifier_keys::ModifierKeysDialog>),
    /// Shortcut Settings: the keys as changed in it.
    Shortcuts(Box<super::shortcut_settings::ShortcutSettings>),
    /// Add from default: the tool in hand's default sub tools, one chosen.
    AddDefault(super::tool_materials::AddDefault),
    /// An animation dialog (see `ui::animation`).
    Anim(Box<super::animation::AnimDialog>),
    /// File › Timelapse › Export timelapse: the video's length, size and shape.
    LapseExport(super::lapse::LapseExport),
    /// The video being made, this many per cent of it done.
    LapseMaking(u8),
    /// Asked before the timelapse is turned off: this many frames go.
    LapseOff(usize),
    /// Layer › New Layer › Share › Foil layer (see `ui::foil`).
    Foil(super::foil::FoilDialog),
}

/// What the colour settings dialog's colour goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourTarget {
    /// The selected layers' palette colour (the palette colour list's "Use other color...").
    Palette,
    /// The tool properties dialog's icon colour (its swatch).
    IconColour,
    /// Preferences › Layer/Frame › Mask's area colour.
    MaskArea,
    /// Preferences › Canvas › Transparency's Color 1 (0) or Color 2 (1).
    Checker(u8),
    /// Preferences › Ruler/Unit's colour `k` (see [`crate::prefs::RULER_COLOURS`]).
    RulerColour(u8),
    /// The gradient map's (or Edit gradient's) node worked on: its Specified color.
    GradientNode,
    /// The onion skin settings' colour of the cels before (true) or after.
    Onion(bool),
    /// A colour's button on the bar Command Bar Settings is about.
    BarButton,
    /// The foil window's colour.
    Foil,
    /// The New dialog's (or Canvas Properties') paper colour.
    NewPaper,
    /// The open canvas's paper.
    Paper,
}

/// The colour settings dialog's colour (measured: a square and a hue bar, the colour's numbers as
/// HSV, Lab, RGB, CMYK and hex, OK and Cancel).
#[derive(Clone, Debug, PartialEq)]
pub struct ColourPick {
    /// The colour, `0xRRGGBB`.
    pub colour: u32,
    /// Its hue, saturation and value (hue in degrees; kept while the colour is grey or black).
    pub hsv: (f32, f32, f32),
    pub target: ColourTarget,
    /// The dialog it was opened from, shown again when it closes.
    pub back: Option<Box<Dialog>>,
    /// The way of picking shown (0 the square and bar, 1 the ring, 2 the disc, 3 the colour set's
    /// tiles, 4 the history's).
    pub way: u8,
    /// The colour it opened with (the swatch's top half; measured).
    pub start: u32,
    /// The round button chosen: what the bar shows, the square the other two (0 H, 1 S, 2 V, 3 R,
    /// 4 G, 5 B, 6 L, 7 a, 8 b; measured).
    pub axis: u8,
    /// The eyedropper on: the next press on the canvas takes the colour there.
    pub dropper: bool,
    /// The field (its place in [`PICK_FIELDS`]) whose stepper is open: a slider and four step
    /// buttons in a popup.
    pub stepper: Option<u8>,
    /// The hue circle list's HLS (measured): the square saturation across and lightness down (white
    /// at its top), the fields under H lightness and saturation.
    pub hls: bool,
    /// The inks last typed or stepped and the colour they made: shown as they were set while the
    /// colour is theirs (as the colour slider's).
    pub inks_set: Option<([i32; 4], u32)>,
}

impl ColourPick {
    pub fn new(colour: u32, target: ColourTarget, back: Option<Box<Dialog>>) -> ColourPick {
        let colour = colour & 0xFF_FFFF;
        let hsv = craftstudiopaint_engine::colour::Rgba::from_rgb_hex(colour).to_hsv();
        ColourPick {
            colour,
            hsv,
            target,
            back,
            way: 0,
            start: colour,
            axis: 0,
            dropper: false,
            stepper: None,
            hls: false,
            inks_set: None,
        }
    }

    /// Its hue (degrees, kept while the colour is grey), lightness and saturation (0..1).
    pub fn hls_numbers(&self) -> (f32, f32, f32) {
        let (_, l, s) = crate::spaces::to_hls(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(self.colour));
        (self.hsv.0, l, s)
    }

    /// The colour from its hue (degrees), lightness and saturation (0..1).
    pub fn set_hls(&mut self, h: f32, l: f32, s: f32) {
        let h = if h.is_finite() { h.rem_euclid(360.0) } else { 0.0 };
        let c = crate::spaces::from_hls(h, finite01(l), finite01(s));
        let (_, sv, v) = c.to_hsv();
        self.hsv = (h, sv, v);
        self.colour = c.rgb_hex() & 0xFF_FFFF;
    }

    /// Its C, M, Y and K as whole percents (our print model).
    pub fn inks(&self) -> [i32; 4] {
        match self.inks_set {
            Some((inks, colour)) if colour == self.colour => inks,
            _ => crate::spaces::cmyk_percent(self.colour),
        }
    }

    /// The colour at (`tx`, `ty`) across and down the square (0..1 each) for the round button
    /// chosen (measured, each with the colour's own third number held): H saturation across and value
    /// up; S and V the hue across (red at both sides), value or saturation up; R green across, blue
    /// up; G and B red across, blue or green up; L a* across, b* up; a and b L* across, b* or a* up.
    pub fn square_colour(&self, tx: f32, ty: f32) -> u32 {
        let (tx, ty) = (finite01(tx), finite01(ty));
        let (h, s, v) = self.hsv;
        let [r, g, b] = rgb_of(self.colour);
        let (l, la, lb) = lab(self.colour);
        let up = 1.0 - ty;
        if self.hls && self.axis <= 2 {
            // saturation across and lightness up for H; the hue across and the other up for L and S
            let (_, hl, hs) = self.hls_numbers();
            return match self.axis {
                1 => hls_hex(tx * 360.0, hl, up),
                2 => hls_hex(tx * 360.0, up, hs),
                _ => hls_hex(h, up, tx),
            };
        }
        match self.axis {
            1 => hsv_hex(tx * 360.0, s, up),
            2 => hsv_hex(tx * 360.0, up, v),
            3 => hex(r, tx, up),
            4 => hex(tx, g, up),
            5 => hex(tx, up, b),
            6 => lab_hex(l, lab_ab(tx), lab_ab(up)),
            7 => lab_hex(tx * 100.0, la, lab_ab(up)),
            8 => lab_hex(tx * 100.0, lab_ab(up), lb),
            _ => hsv_hex(h, tx, up),
        }
    }

    /// The bar's colour `t` of the way down it (0 its top), the chosen round button's number from its
    /// most at the top to its least at the foot, the others held (measured).
    pub fn bar_colour(&self, t: f32) -> u32 {
        let up = 1.0 - finite01(t);
        let (h, s, v) = self.hsv;
        let [r, g, b] = rgb_of(self.colour);
        let (l, la, lb) = lab(self.colour);
        if self.hls && (self.axis == 1 || self.axis == 2) {
            let (_, hl, hs) = self.hls_numbers();
            return if self.axis == 1 { hls_hex(h, up, hs) } else { hls_hex(h, hl, up) };
        }
        match self.axis {
            1 => hsv_hex(h, up, v),
            2 => hsv_hex(h, s, up),
            3 => hex(up, g, b),
            4 => hex(r, up, b),
            5 => hex(r, g, up),
            6 => lab_hex(up * 100.0, la, lb),
            7 => lab_hex(l, lab_ab(up), lb),
            8 => lab_hex(l, la, lab_ab(up)),
            _ => hsv_hex(up * 360.0, 1.0, 1.0),
        }
    }

    /// Where the colour sits in the square (across, down; 0..1) and on the bar (down), for the round
    /// button chosen.
    pub fn places(&self) -> ((f32, f32), f32) {
        let (h, s, v) = self.hsv;
        let [r, g, b] = rgb_of(self.colour);
        let (l, la, lb) = lab(self.colour);
        let ab = |x: f32| finite01((x + 128.0) / 255.0);
        let (_, hl, hs) = self.hls_numbers();
        let (sq, bar) = match self.axis {
            0 if self.hls => ((hs, hl), h / 360.0),
            1 if self.hls => ((h / 360.0, hs), hl),
            2 if self.hls => ((h / 360.0, hl), hs),
            1 => ((h / 360.0, v), s),
            2 => ((h / 360.0, s), v),
            3 => ((g, b), r),
            4 => ((r, b), g),
            5 => ((r, g), b),
            6 => ((ab(la), ab(lb)), l / 100.0),
            7 => ((l / 100.0, ab(lb)), ab(la)),
            8 => ((l / 100.0, ab(la)), ab(lb)),
            _ => ((s, v), h / 360.0),
        };
        ((finite01(sq.0), 1.0 - finite01(sq.1)), 1.0 - finite01(bar))
    }

    /// A press or drag on the square at (`tx`, `ty`).
    pub fn press_square(&mut self, tx: f32, ty: f32) {
        let (tx, ty) = (finite01(tx), finite01(ty));
        let (h, s, v) = self.hsv;
        let (_, hl, hs) = self.hls_numbers();
        match self.axis {
            0 if self.hls => self.set_hls(h, 1.0 - ty, tx),
            1 if self.hls => self.set_hls(tx * 359.9, hl, 1.0 - ty),
            2 if self.hls => self.set_hls(tx * 359.9, 1.0 - ty, hs),
            0 => self.set_hsv(h, tx, 1.0 - ty),
            1 => self.set_hsv(tx * 359.9, s, 1.0 - ty),
            2 => self.set_hsv(tx * 359.9, 1.0 - ty, v),
            _ => {
                let c = self.square_colour(tx, ty);
                self.set_rgb(c);
            }
        }
    }

    /// A press or drag on the bar `t` of the way down it.
    pub fn press_bar(&mut self, t: f32) {
        let up = 1.0 - finite01(t);
        let (h, s, v) = self.hsv;
        let (_, hl, hs) = self.hls_numbers();
        match self.axis {
            1 if self.hls => self.set_hls(h, up, hs),
            2 if self.hls => self.set_hls(h, hl, up),
            // red at the foot, the hues rising up the bar (measured)
            0 => self.set_hsv(up * 360.0, s, v),
            1 => self.set_hsv(h, up, v),
            2 => self.set_hsv(h, s, up),
            _ => {
                let c = self.bar_colour(t);
                self.set_rgb(c);
            }
        }
    }

    /// The colour from its hue (degrees), saturation and value (0..1).
    pub fn set_hsv(&mut self, h: f32, s: f32, v: f32) {
        let h = if h.is_finite() { h.rem_euclid(360.0) } else { 0.0 };
        let (s, v) = (finite01(s), finite01(v));
        self.hsv = (h, s, v);
        self.colour = craftstudiopaint_engine::colour::Rgba::from_hsv(h, s, v, 1.0).rgb_hex() & 0xFF_FFFF;
    }

    /// The colour from its red, green and blue (its hue kept where it has none).
    pub fn set_rgb(&mut self, colour: u32) {
        let colour = colour & 0xFF_FFFF;
        let (h, s, v) = craftstudiopaint_engine::colour::Rgba::from_rgb_hex(colour).to_hsv();
        self.hsv = (if s > 0.0 && v > 0.0 { h } else { self.hsv.0 }, s, v);
        self.colour = colour;
    }

    /// The numbers shown in its fields: H, S, V, R, G, B, L, a, b (whole numbers) and the hex code.
    pub fn numbers(&self) -> ([i32; 9], String) {
        let (h, s, v) = self.hsv;
        let [r, g, b] = [16, 8, 0].map(|k| ((self.colour >> k) & 0xFF) as i32);
        let (l, la, lb) = lab(self.colour);
        let round = |x: f32| x.round() as i32;
        // under HLS the second and third fields are lightness and saturation
        let (second, third) = if self.hls {
            let (_, hl, hs) = self.hls_numbers();
            (hl, hs)
        } else {
            (s, v)
        };
        (
            [round(h) % 360, round(second * 100.0), round(third * 100.0), r, g, b, round(l), round(la), round(lb)],
            format!("{:06X}", self.colour),
        )
    }

    /// The least and most of field `i`'s number (H 0..359, S and V 0..100, R G B 0..255, the inks
    /// and L 0..100, a and b -128..127; the last two not measured).
    pub fn number_range(i: usize) -> (i32, i32) {
        match i {
            0 => (0, 359),
            1 | 2 => (0, 100),
            k if (PICK_INKS..=PICK_LAB).contains(&k) => (0, 100),
            k if k > PICK_LAB => (-128, 127),
            _ => (0, 255),
        }
    }

    /// Whether field `i` has a stepper (all but the hex code's).
    pub fn steps(i: usize) -> bool {
        i < PICK_HEX || (PICK_INKS..PICK_LAB + 3).contains(&i)
    }

    /// Field `i`'s number as it shows.
    pub fn field_number(&self, i: usize) -> i32 {
        let (n, _) = self.numbers();
        match i {
            k if (PICK_INKS..PICK_INKS + 4).contains(&k) => self.inks().get(k - PICK_INKS).copied(),
            k if (PICK_LAB..PICK_LAB + 3).contains(&k) => n.get(k - PICK_LAB + 6).copied(),
            k => n.get(k).copied(),
        }
        .unwrap_or(0)
    }

    /// Field `i`'s number moved by `by`, held within its range (a stepper's buttons).
    pub fn step_number(&mut self, i: usize, by: i32) {
        if !ColourPick::steps(i) {
            return;
        }
        let (lo, hi) = ColourPick::number_range(i);
        let now = self.field_number(i);
        self.set_field(i, &(now.saturating_add(by)).clamp(lo, hi).to_string());
    }

    /// Field `i`'s number at `t` of its range (0 its least, 1 its most: a stepper's slider).
    pub fn slide_number(&mut self, i: usize, t: f32) {
        if !ColourPick::steps(i) {
            return;
        }
        let (lo, hi) = ColourPick::number_range(i);
        let t = finite01(t);
        let n = (lo as f32 + t * (hi - lo) as f32).round() as i32;
        self.set_field(i, &n.to_string());
    }

    /// A field typed in (`i`: its place in [`PICK_FIELDS`]).
    pub fn set_field(&mut self, i: usize, text: &str) {
        let t = text.trim();
        if i == PICK_HEX {
            let digits: String = t.trim_start_matches('#').chars().filter(char::is_ascii_hexdigit).take(6).collect();
            if digits.len() == 6
                && let Ok(c) = u32::from_str_radix(&digits, 16)
            {
                self.set_rgb(c);
            }
            return;
        }
        let Some(n) = crate::numbers::number(t).map(|n| n as f32) else { return };
        let (h, s, v) = self.hsv;
        let [r, g, b] = [16, 8, 0].map(|k| ((self.colour >> k) & 0xFF) as f32);
        let byte = |x: f32| x.round().clamp(0.0, 255.0) as u32;
        if self.hls && (i == 1 || i == 2) {
            let (_, hl, hs) = self.hls_numbers();
            let n = n.clamp(0.0, 100.0) / 100.0;
            if i == 1 {
                self.set_hls(h, n, hs)
            } else {
                self.set_hls(h, hl, n)
            }
            return;
        }
        if (PICK_LAB..PICK_LAB + 3).contains(&i) {
            // L 0..100, a and b -128..127, the others as they are
            let (l, la, lb) = lab(self.colour);
            let c = match i - PICK_LAB {
                0 => lab_hex(n.round().clamp(0.0, 100.0), la, lb),
                1 => lab_hex(l, n.round().clamp(-128.0, 127.0), lb),
                _ => lab_hex(l, la, n.round().clamp(-128.0, 127.0)),
            };
            self.set_rgb(c);
            return;
        }
        if (PICK_INKS..PICK_INKS + 4).contains(&i) {
            // an ink typed: the colour of the inks with that one changed
            let mut inks = self.inks();
            if let Some(k) = inks.get_mut(i - PICK_INKS) {
                *k = n.round().clamp(0.0, 100.0) as i32;
            }
            self.set_rgb(crate::spaces::cmyk_hex(inks.map(|v| v as f32 / 100.0)));
            self.inks_set = Some((inks, self.colour));
            return;
        }
        match i {
            0 => self.set_hsv(n.clamp(0.0, 359.0), s, v),
            1 => self.set_hsv(h, n.clamp(0.0, 100.0) / 100.0, v),
            2 => self.set_hsv(h, s, n.clamp(0.0, 100.0) / 100.0),
            3 => self.set_rgb(byte(n) << 16 | byte(g) << 8 | byte(b)),
            4 => self.set_rgb(byte(r) << 16 | byte(n) << 8 | byte(b)),
            5 => self.set_rgb(byte(r) << 16 | byte(g) << 8 | byte(n)),
            _ => {}
        }
    }
}

fn finite01(x: f32) -> f32 {
    if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 }
}

/// A colour's red, green and blue, 0..1.
fn rgb_of(colour: u32) -> [f32; 3] {
    [16, 8, 0].map(|k| ((colour >> k) & 0xFF) as f32 / 255.0)
}

/// `0xRRGGBB` of red, green and blue 0..1.
fn hex(r: f32, g: f32, b: f32) -> u32 {
    let byte = |v: f32| (finite01(v) * 255.0).round() as u32;
    byte(r) << 16 | byte(g) << 8 | byte(b)
}

fn hsv_hex(h: f32, s: f32, v: f32) -> u32 {
    craftstudiopaint_engine::colour::Rgba::from_hsv(h.rem_euclid(360.0), finite01(s), finite01(v), 1.0).rgb_hex()
        & 0xFF_FFFF
}

/// a* or b* from 0..1 across its range (-128 to 127).
fn lab_ab(t: f32) -> f32 {
    finite01(t) * 255.0 - 128.0
}

/// The colour settings dialog's ways of picking as its list names them (measured).
pub const PICK_WAYS: [&str; 5] = ["Default", "Color Wheel 1", "Color Wheel 2", "Color Set", "Color History"];

/// The colour settings dialog's typed fields: H, S, V, R, G, B, then the hex code, then C, M, Y and K,
/// then L, a and b.
pub const PICK_FIELDS: usize = 14;
pub const PICK_HEX: usize = 6;
pub const PICK_INKS: usize = 7;
pub const PICK_LAB: usize = 11;

fn hls_hex(h: f32, l: f32, s: f32) -> u32 {
    crate::spaces::from_hls(h, l, s).rgb_hex() & 0xFF_FFFF
}

/// Layer › Convert Layer (measured rows): the new layer's name, kind, expression colour and
/// blending mode, and whether the layer as it was stays.
#[derive(Clone, Debug, PartialEq)]
pub struct ConvertLayer {
    pub name: String,
    /// 0 a raster layer, 1 a vector layer, 2 an image material layer (measured list).
    pub kind: usize,
    /// 0 colour, 1 grey, 2 monochrome.
    pub expression: usize,
    pub blend: usize,
    pub keep: bool,
    /// The vector conversion's settings, and a copy being changed while its dialog is open.
    pub vector: VectorConversion,
    pub vector_open: Option<VectorConversion>,
}

/// The vector layer conversion's settings (measured defaults: lines up to 20 px wide, correction
/// 3, all in black, white left out, no anti-aliasing, density threshold 50).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VectorConversion {
    pub max_width: f32,
    pub correction: f32,
    pub black: bool,
    pub include_white: bool,
    /// 0 none, 1 weak, 2 middle, 3 strong.
    pub anti_aliasing: u8,
    pub threshold: f32,
}

impl Default for VectorConversion {
    fn default() -> VectorConversion {
        VectorConversion {
            max_width: 20.0,
            correction: 3.0,
            black: true,
            include_white: false,
            anti_aliasing: 0,
            threshold: 50.0,
        }
    }
}

impl VectorConversion {
    /// The tracing's own settings from these.
    pub fn trace(&self) -> craftstudiopaint_engine::trace::TraceSettings {
        craftstudiopaint_engine::trace::TraceSettings {
            max_width: self.max_width,
            correction: self.correction,
            include_white: self.include_white,
            threshold: self.threshold,
        }
    }
}

const VECTOR_AA_NAMES: [&str; 4] = ["None", "Weak", "Middle", "Strong"];
const VECTOR_AA_LIST: u8 = 113;

/// How far the desktop's dialogs stand above the middle of the area: half the window's title bar
/// (measured). The tablet app's stand in the middle (measured: no lift).
pub(super) const DIALOG_LIFT: f32 = 18.0 / 1.5;

const CONVERT_KINDS: [&str; 3] = ["Raster layer", "Vector layer", "Image material layer"];
const CONVERT_EXPRESSIONS: [&str; 3] = ["Color", "Gray", "Monochrome"];
const CONVERT_KIND_LIST: u8 = 110;
const CONVERT_EXPRESSION_LIST: u8 = 111;
const CONVERT_BLEND_LIST: u8 = 112;

/// The export settings dialog (measured: its rows and their defaults, a block of the format's own
/// after the preview's): the file chosen and how the picture comes out.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportSettings {
    pub kind: FileKind,
    pub name: String,
    pub location: String,
    pub options: ExportOptions,
    /// The document's size and resolution, for the output size's rows.
    pub doc: (u32, u32, u32),
    /// Part of a batch export: the folder it goes into (the system's address for it).
    pub batch: Option<String>,
    /// The presets kept (every format's; the list shows this one's).
    pub presets: Vec<super::export_presets::ExportPreset>,
    /// Add to presets or Edit preset, open over the settings.
    pub preset_page: Option<super::export_presets::PresetPage>,
    /// Watermark settings open over the settings: the watermark and noise pattern as they were
    /// (Cancel puts them back).
    pub watermark_before: Option<(crate::watermark::Watermark, crate::watermark::Noise)>,
    /// The watermark as it was when its preview was pressed, the part of its frame the press
    /// took (none: nothing), and whether the press has become a drag yet.
    pub watermark_grab: Option<(crate::watermark::Watermark, Option<u8>, bool)>,
    /// The noise pattern's strength's popup slider open.
    pub strength_popup: bool,
    /// A box's pop-up slider while open (`export_popup`): the box and the pop-up.
    pub popup: Option<(u8, SliderPopup)>,
    /// The page preview's picture as the frame names it (id, version).
    pub watermark_image: Option<(u64, u64)>,
    /// On a screen lower than the dialog, how far its body is scrolled and how tall it is (set as it
    /// is drawn).
    pub scroll: Option<(f32, f32)>,
    /// Asking whether to export without a watermark (it is on with no picture chosen).
    pub no_picture_ask: bool,
    /// Advanced color settings open over the settings: its rows as they were (Cancel puts them
    /// back).
    pub colour_before: Option<(bool, bool)>,
    /// A work's pages: Export range (0 all pages, 1 cropped to the bleed's marks, 2 to the crop
    /// marks: measured list); none for a single document (the row greyed).
    pub range: Option<u8>,
}

/// Export range's list (measured).
pub const EXPORT_RANGES: [&str; 3] = ["All pages", "Crop to bleed marks", "Crop to crop marks"];
pub const EXPORT_RANGE_LIST: u8 = 145;

/// The export settings' checkboxes and radio buttons.
pub const EXPORT_PREVIEW: u8 = 0;
pub const EXPORT_DRAFT: u8 = 1;
pub const EXPORT_TEXT: u8 = 2;
pub const EXPORT_ICC: u8 = 3;
pub const EXPORT_TRANSPARENCY: u8 = 4;
pub const EXPORT_BACKGROUND: u8 = 5;
pub const EXPORT_STORY: u8 = 6;
pub const EXPORT_FOLIO: u8 = 7;
pub const EXPORT_SCALE: u8 = 10;
pub const EXPORT_PIXELS: u8 = 11;
pub const EXPORT_DPI: u8 = 12;
pub const EXPORT_WEBP_QUALITY: u8 = 20;
pub const EXPORT_WEBP_SIZE: u8 = 21;
/// The export settings' boxes' and lists' height, units (read: every control 25 high in the
/// output size's and the qualities' layout records; GUESS: the other lists the same), each centred
/// where it stood.
pub const EXPORT_CONTROL_H: f32 = 25.0;
/// Its two lists (the expression colour, the process when scaling).
pub(super) const EXPORT_COLOUR_LIST: u8 = 100;
pub(super) const EXPORT_PROCESS_LIST: u8 = 101;

impl ExportSettings {
    /// The output's size in pixels as the settings make it.
    pub fn out_size(&self) -> (u32, u32) {
        self.options.out_size(self.doc.0, self.doc.1, self.doc.2)
    }

    /// The block the format adds after the preview's, units high (JPEG's quality: measured on the
    /// comparison sheet, 88 px from its header to the next at 1.49 px a unit; WebP's two choices
    /// and quality with the same 20 units from its last field to the next rule (ours); Photoshop's
    /// background).
    fn block(&self) -> f32 {
        match self.kind {
            FileKind::Jpeg => 59.0,
            FileKind::Psd | FileKind::Psb => 42.0,
            FileKind::Webp => 82.0,
            _ => 0.0,
        }
    }

    /// The preset the settings agree with (its place in the whole list), if any: the Preset list
    /// shows it, else Custom (ours, as the line and tone conversion's list).
    pub fn preset_shown(&self) -> Option<usize> {
        let doc = (self.doc.0, self.doc.1);
        super::export_presets::of_kind(&self.presets, self.kind)
            .into_iter()
            .find(|(_, p)| p.matches(&self.options, doc))
            .map(|(i, _)| i)
    }

    /// A preset button pressed (`k`): the pages opened, or the open page's button.
    pub(super) fn preset_press(&mut self, k: u8) {
        use super::export_presets::{self as ep, PageDone, PresetPage};
        if let Some(page) = self.preset_page.as_mut() {
            if let PageDone::Closed = ep::press(page, k, &mut self.presets, self.kind, &self.options) {
                self.preset_page = None;
            }
            return;
        }
        self.preset_page = match k {
            // every group it can hold ticked at first (ours)
            ep::ADD => Some(PresetPage::Add {
                name: ep::new_name(&self.presets, self.kind),
                groups: std::array::from_fn(|g| ep::items(self.kind).iter().any(|(i, _, live)| *i == g && *live)),
                asked: false,
            }),
            ep::EDIT => {
                let first = ep::of_kind(&self.presets, self.kind).first().map(|(_, p)| p.name.clone());
                Some(PresetPage::Edit { chosen: first.as_ref().map(|_| 0), name: first.unwrap_or_default() })
            }
            _ => None,
        };
    }

    pub(super) fn title(&self) -> &'static str {
        match self.kind {
            FileKind::Jpeg => "JPEG export settings",
            FileKind::Bmp => "BMP export settings",
            FileKind::Tiff => "TIFF export settings",
            FileKind::Tga => "TGA export settings",
            FileKind::Webp => "WebP export settings",
            FileKind::Psd => "psd export settings",
            FileKind::Psb => "psb export settings",
            FileKind::Pdf => "pdf export settings",
            _ => "PNG export settings",
        }
    }

    /// Whether the format keeps clear parts (measured: PNG, WebP and TIFF show the row).
    pub(super) fn has_transparency(&self) -> bool {
        matches!(self.kind, FileKind::Png | FileKind::Webp | FileKind::Tiff)
    }
}

/// Display resolution settings' values: the screen's dots per inch, and the screen's pixels to one
/// unit of the interface (the ruler is drawn at that resolution).
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayResolution {
    pub dpi: f32,
    pub unit: f32,
}

/// Its three lines of help (our own words).
const DISPLAY_HELP: [&str; 3] = [
    "Hold a ruler against the one drawn below and move the slider until the two agree.",
    "View > Print size then shows the picture as large as it prints.",
    "The number is the screen's dots per inch.",
];

/// Divide frame border equally's values (measured: two across and two down, both ticked, each
/// part its own folder with copies of the layers).
#[derive(Clone, Debug, PartialEq)]
pub struct DivideEqually {
    pub cols: u32,
    pub rows: u32,
    pub cols_on: bool,
    pub rows_on: bool,
    /// 0 Duplicate Layer, 1 Create empty folder, 2 Do not change.
    pub mode: u8,
}

impl Default for DivideEqually {
    fn default() -> DivideEqually {
        DivideEqually { cols: 2, rows: 2, cols_on: true, rows_on: true, mode: 0 }
    }
}

/// View › Grid/Ruler Bar Settings...'s values, in pixels (the measured unit): the start point, the
/// custom point, the gap between main lines and the divisions.
#[derive(Clone, Debug, PartialEq)]
pub struct GridSettings {
    pub origin: GridOrigin,
    pub custom: (f32, f32),
    /// A main square's side in canvas pixels.
    pub gap: f32,
    pub divisions: u32,
    /// A value changed since the dialog opened or since Save as default: its button is lit (measured).
    pub changed: bool,
}

impl GridSettings {
    /// A document's grid.
    pub fn of(g: Grid) -> GridSettings {
        GridSettings { origin: g.origin, custom: g.custom, gap: g.gap, divisions: g.divisions, changed: false }
    }

    /// `was` with these settings.
    pub fn grid(&self, was: Grid) -> Grid {
        Grid { gap: self.gap, divisions: self.divisions, origin: self.origin, custom: self.custom, ..was }
    }
}

/// A length as the dialogs show it: two decimals at most, no trailing zeros.
fn short(v: f32) -> String {
    let s = format!("{:.2}", v + 0.0);
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Change Image Resolution's values (measured: the canvas's size, scale 1.00, its resolution,
/// high accuracy (average colours), the number of pixels changing with the resolution).
#[derive(Clone, Debug, PartialEq)]
pub struct Resolution {
    /// The canvas as it is: width, height, dpi.
    pub from: (u32, u32, u32),
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    /// "Don't change number of pixels": a new resolution leaves the size in pixels alone.
    pub keep_pixels: bool,
    pub interp: craftstudiopaint_engine::transform::Interp,
}

impl Resolution {
    pub fn new(width: u32, height: u32, dpi: u32) -> Resolution {
        Resolution {
            from: (width, height, dpi),
            width,
            height,
            dpi,
            keep_pixels: false,
            interp: craftstudiopaint_engine::transform::Interp::Average,
        }
    }

    /// The size against the canvas's (across).
    pub fn scale(&self) -> f32 {
        self.width as f32 / self.from.0.max(1) as f32
    }

    /// The size OK makes: the height shown, and the width worked out again from it in the
    /// canvas's shape (measured: 400 typed across a 1200 x 800 canvas shows 400 x 267 and makes
    /// 401 x 267).
    pub fn applied(&self) -> (u32, u32) {
        let (w, h) = (self.from.0.max(1) as f32, self.from.1.max(1) as f32);
        let width = ((self.height as f32 * w / h).round() as u32)
            .clamp(craftstudiopaint_engine::document::MIN_SIDE, craftstudiopaint_engine::document::MAX_SIDE);
        (width, self.height)
    }

    /// Both sides at `scale` times the canvas's (the shape kept).
    pub fn set_scale(&mut self, scale: f32) {
        if !(scale.is_finite() && scale > 0.0) {
            return;
        }
        let side = |v: u32| {
            ((v as f32 * scale).round() as u32)
                .clamp(craftstudiopaint_engine::document::MIN_SIDE, craftstudiopaint_engine::document::MAX_SIDE)
        };
        self.width = side(self.from.0);
        self.height = side(self.from.1);
    }
}

/// The interpolation methods in their measured order (the dialog's list), and their names.
pub const INTERPS: [(craftstudiopaint_engine::transform::Interp, &str); 4] = [
    (craftstudiopaint_engine::transform::Interp::Bilinear, "Smooth edges (bilinear)"),
    (craftstudiopaint_engine::transform::Interp::Nearest, "Hard edges (nearest neighbor)"),
    (craftstudiopaint_engine::transform::Interp::Bicubic, "Clear edges (bicubic)"),
    (craftstudiopaint_engine::transform::Interp::Average, "High accuracy (average colors)"),
];

/// Change Canvas Size's values (measured: the canvas's size, the middle reference point).
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasSize {
    pub from: (u32, u32),
    pub width: u32,
    pub height: u32,
    /// The reference point, 0–8 row by row (4 the middle).
    pub anchor: u8,
}

/// The new frame folder dialog's values (measured: "Frame n", Draw border on, 5 px).
#[derive(Clone, Debug, PartialEq)]
pub struct FrameFolder {
    pub name: String,
    pub draw: bool,
    pub width: f32,
}

/// The Edit color sets dialog's sets as they are being edited.
#[derive(Clone, Debug, PartialEq)]
pub struct ColourSets {
    pub colours: crate::colours::Colours,
    /// A set being dragged by its handle: which, and the pointer's height.
    pub drag: Option<(usize, f32)>,
}

/// The tool properties dialog's values (measured: name, its processes, its icon, its icon colour).
#[derive(Clone, Debug, PartialEq)]
pub struct ToolProps {
    /// Making a copy (the duplicate tool dialog) rather than changing the sub tool.
    pub duplicate: bool,
    /// Making a new one of one's own (Create custom tool: the same dialog, its output process a
    /// list).
    pub create: bool,
    /// The group's sub tool copied (the first ticked one with several ticked), else the one in hand.
    pub source: Option<usize>,
    pub name: String,
    /// The icon colour, `0xRRGGBB`, when ticked.
    pub colour: Option<u32>,
    /// The colour the swatch holds while unticked (black at first, measured).
    pub swatch: u32,
    /// What the sub tool lays and how it takes the pen (our words for the kinds).
    pub output: &'static str,
    pub input: &'static str,
    /// The tool's icon and name.
    pub icon: super::icons::Icon,
    pub tool: String,
}

/// Today's date where the user is, as YYYYMMDD, for a new canvas's name.
pub(crate) fn today() -> String {
    let local = crate::applog::unix_now_ms() + 1000 * crate::local_time::utc_offset();
    crate::applog::date(local).replace('-', "")
}

impl Dialog {
    /// The New dialog, with the values it was last OK'd with (else the measured defaults) and a
    /// fresh name.
    pub fn new_canvas(current: &str, last: Option<&NewCanvas>) -> Dialog {
        let base = format!("Illustration {}", today());
        let name = if current == base { format!("{base} 2") } else { base };
        let (width, height, dpi) = DEFAULT_CANVAS;
        let n = match last {
            Some(l) => NewCanvas { name, ..l.clone() },
            None => NewCanvas::sized(name, width, height, dpi),
        };
        Dialog::NewCanvas(n)
    }

    /// Edit › Canvas Properties: the canvas of `doc` as it is (its size in px, its resolution, paper
    /// and basic expression colour) and what its timelapse records (its place in [`NEW_TIMELAPSE`]),
    /// the size list on Custom.
    pub fn canvas_properties(doc: &craftstudiopaint_engine::document::Document, timelapse: usize) -> Dialog {
        let (width, height, dpi) = (doc.width, doc.height, doc.dpi);
        Dialog::NewCanvas(NewCanvas {
            paper: doc.paper.visible && doc.paper.present,
            paper_colour: doc.paper.colour.rgb_hex() & 0xFF_FFFF,
            timelapse,
            expression: doc.basic.index().min(2),
            properties: true,
            ..NewCanvas::sized(String::new(), width, height, dpi)
        })
    }

    pub fn preferences(
        theme: ThemeKind,
        kind: LayoutKind,
        size: Option<InterfaceSize>,
        scaling: Option<Scaling>,
    ) -> Dialog {
        Dialog::Preferences { theme, kind, size, scaling, page: 0, live: Box::default() }
    }

    /// The Preferences dialog showing preferences `p`.
    /// The Preferences with the fingers' use of the tools as it stands.
    pub fn with_fingers(mut self, on: bool) -> Dialog {
        if let Dialog::Preferences { live, .. } = &mut self {
            live.fingers = Some(on);
        }
        self
    }

    pub fn with_prefs(mut self, p: crate::prefs::Prefs) -> Dialog {
        if let Dialog::Preferences { live, .. } = &mut self {
            live.prefs = p;
        }
        self
    }

    /// The Preferences dialog with the layout `pick`.
    pub(crate) fn with_layout(mut self, pick: super::layouts::LayoutPick) -> Dialog {
        if let Dialog::Preferences { live, .. } = &mut self {
            live.layout = pick;
        }
        self
    }

    /// The prompt to save `name` before `then`.
    pub fn save_prompt(name: &str, then: Pending) -> Dialog {
        Dialog::SavePrompt { name: name.to_owned(), then }
    }

    /// Expand (or `shrink`) selected area, as it starts (measured: 1 px, square corners, the
    /// canvas's edge shrinking too).
    pub fn selection_change(shrink: bool) -> Dialog {
        Dialog::Selection(SelectionChange {
            shrink,
            width: 1.0,
            unit: LengthUnit::Px,
            round: false,
            at_edge: true,
            popup: None,
        })
    }

    pub fn about() -> Dialog {
        Dialog::About
    }

    /// A selection dialog's width, its unit and whether it is Blur border's (none for the other
    /// dialogs).
    fn width_parts(&mut self) -> Option<WidthParts<'_>> {
        match self {
            Dialog::BlurBorder(w, unit, _) => Some(WidthParts { w, unit: *unit, blur: true }),
            Dialog::Selection(c) => Some(WidthParts { w: &mut c.width, unit: c.unit, blur: false }),
            _ => None,
        }
    }

    /// The width's pop-up slider's place in the slider's own steps (0 at its least, 1 at its most);
    /// in Preferences, Minimum drag distance's.
    pub fn width_place(&self) -> Option<f32> {
        let (w, unit, blur) = match self {
            Dialog::BlurBorder(w, unit, _) => (*w, *unit, true),
            Dialog::Selection(c) => (c.width, c.unit, false),
            Dialog::Preferences { live, .. } => return Some(min_drag_place(live.prefs.min_drag)),
            _ => return None,
        };
        let (scale, lo, hi, ..) = width_slider(blur, unit);
        Some((((w * scale).round() - lo as f32) / (hi - lo).max(1) as f32).clamp(0.0, 1.0))
    }

    /// The open dialog's pop-up slider (the selection dialogs' width's, Color Gamut's margin's)
    /// and its knob's place (0 the least, 1 the most); none for the other dialogs.
    pub fn slider_popup(&self) -> Option<(Option<SliderPopup>, f32)> {
        match self {
            Dialog::BlurBorder(_, _, popup) => Some((*popup, self.width_place().unwrap_or(0.0))),
            Dialog::Selection(c) => Some((c.popup, self.width_place().unwrap_or(0.0))),
            Dialog::ColourGamut(g) => Some((g.popup, g.place())),
            Dialog::Preferences { live, .. } => Some((live.drag_popup, self.width_place().unwrap_or(0.0))),
            Dialog::ExportSettings(x) => {
                Some((x.popup.map(|p| p.1), x.popup.map_or(0.0, |p| super::export_popup::place(x, p.0))))
            }
            _ => None,
        }
    }

    fn slider_popup_mut(&mut self) -> Option<&mut Option<SliderPopup>> {
        match self {
            Dialog::BlurBorder(_, _, popup) => Some(popup),
            Dialog::Selection(c) => Some(&mut c.popup),
            Dialog::ColourGamut(g) => Some(&mut g.popup),
            Dialog::Preferences { live, .. } => Some(&mut live.drag_popup),
            _ => None,
        }
    }

    /// A pop-up slider's ">" let go at `at` (units from the dialog's corner): the tap kind opens
    /// there (read: its left 9 units before the point and its knob level with it), or a press
    /// beside the open one closes it.
    pub fn flip_slider_popup(&mut self, at: (f32, f32)) {
        let place = self.slider_popup().map_or(0.0, |p| p.1);
        if let Some(popup) = self.slider_popup_mut() {
            *popup = if popup.is_some() { None } else { Some(SliderPopup::opened(at, place, false)) };
        }
    }

    /// A pop-up slider's ">" held half a second at `at` (read): the hold kind opens there, its
    /// knob under the press. Its track's press place, units from the dialog's corner.
    pub fn hold_slider_popup(&mut self, at: (f32, f32)) -> Option<R> {
        let place = self.slider_popup().map(|p| p.1)?;
        let popup = self.slider_popup_mut()?;
        let open = SliderPopup::opened(at, place, true);
        *popup = Some(open);
        Some(open.track())
    }

    /// The press holding the hold kind open let go: it closes (read). Whether it was open.
    pub fn end_held_popup(&mut self) -> bool {
        if let Dialog::ExportSettings(x) = self {
            let held = x.popup.is_some_and(|(_, p)| p.hold);
            if held {
                x.popup = None;
            }
            return held;
        }
        match self.slider_popup_mut() {
            Some(popup) if popup.is_some_and(|p| p.hold) => {
                *popup = None;
                true
            }
            _ => false,
        }
    }

    /// The width's pop-up slider's track pressed or dragged `t` from its top (its most) to its
    /// foot (its least): the width there (read: linear, whole slider steps, the box following).
    pub fn slide_width(&mut self, t: f32) {
        if let Dialog::Preferences { live, .. } = self {
            let (lo, hi) = crate::prefs::MIN_DRAG_RANGE;
            live.prefs.min_drag = crate::prefs::min_drag(slider_at(t, i64::from(lo), i64::from(hi)) as u64);
            return;
        }
        if let Some(WidthParts { w, unit, blur, .. }) = self.width_parts() {
            let (scale, lo, hi, ..) = width_slider(blur, unit);
            *w = selection_width(slider_at(t, lo, hi) as f32 / scale, blur, unit);
        }
    }

    /// A step button of the width's pop-up slider (see [`slider_step`]).
    pub fn step_width(&mut self, k: u8) {
        if let Dialog::Preferences { live, .. } = self {
            let ((lo, hi), (big, small)) = (crate::prefs::MIN_DRAG_RANGE, MIN_DRAG_STEPS);
            let to = slider_step(i64::from(live.prefs.min_drag), k, big, small, i64::from(lo), i64::from(hi));
            live.prefs.min_drag = crate::prefs::min_drag(to.max(0) as u64);
            return;
        }
        if let Some(WidthParts { w, unit, blur, .. }) = self.width_parts() {
            let (scale, lo, hi, big, small) = width_slider(blur, unit);
            let to = slider_step((*w * scale).round() as i64, k, big, small, lo, hi);
            *w = selection_width(to as f32 / scale, blur, unit);
        }
    }

    /// A field's text.
    pub fn field(&self, id: FieldId) -> String {
        match (self, id) {
            (Dialog::Anim(d), FieldId::Anim(k)) => return d.field(k),
            (Dialog::NewCanvas(n), FieldId::Anim(k)) => {
                return super::animation::new_field(n, k).unwrap_or_default();
            }
            _ => {}
        }
        match (self, id) {
            (Dialog::Preferences { live, .. }, FieldId::Pref(PREF_ROTATION_STEP)) => {
                format!("{}", live.prefs.rotation_step)
            }
            (Dialog::Preferences { live, .. }, FieldId::Pref(PREF_SCALE)) => live.scale_text.clone(),
            (Dialog::Preferences { live, .. }, FieldId::Pref(PREF_UNDO_LEVELS)) => live.prefs.undo_levels.to_string(),
            (Dialog::Preferences { live, .. }, FieldId::Pref(PREF_MASK_OPACITY)) => live.prefs.mask_opacity.to_string(),
            (Dialog::Preferences { live, .. }, FieldId::Pref(PREF_SELECTION_OPACITY)) => {
                live.prefs.selection_opacity.to_string()
            }
            (Dialog::Preferences { live, .. }, FieldId::Pref(PREF_TOOL_HOLD_MS)) => live.prefs.tool_hold_ms.to_string(),
            (Dialog::Preferences { live, .. }, FieldId::Pref(PREF_MIN_DRAG)) => live.prefs.min_drag.to_string(),
            (Dialog::Preferences { live, .. }, FieldId::Pref(PREF_RULER_OPACITY)) => {
                live.prefs.ruler_opacity.to_string()
            }
            (Dialog::Preferences { live, .. }, FieldId::Pref(PREF_VERTICAL_GUTTER)) => {
                format!("{:.2}", live.prefs.vertical_gutter)
            }
            (Dialog::Preferences { live, .. }, FieldId::Pref(PREF_HORIZONTAL_GUTTER)) => {
                format!("{:.2}", live.prefs.horizontal_gutter)
            }
            (Dialog::Preferences { live, .. }, FieldId::Pref(id)) => live.prefs.more.number(id).unwrap_or_default(),
            // (Add to presets open: its name)
            (Dialog::NewCanvas(n), FieldId::DialogName) => {
                n.user.add.as_ref().map_or_else(|| n.file_name(), |a| a.name.clone())
            }
            (Dialog::NewCanvas(n), FieldId::DialogWidth) => n.shown(0),
            (Dialog::NewCanvas(n), FieldId::DialogHeight) => n.shown(1),
            (Dialog::NewCanvas(n), FieldId::DialogDpi) => n.dpi.to_string(),
            (Dialog::Selection(c), FieldId::DialogAmount) => width_text(c.width, false, c.unit),
            (Dialog::Outline(o), FieldId::DialogAmount) => format!("{}", o.width),
            (Dialog::BlurBorder(w, unit, _), FieldId::DialogAmount) => width_text(*w, true, *unit),
            (Dialog::ColourGamut(g), FieldId::DialogAmount) => format!("{:.2}", g.margin),
            (Dialog::DisplayResolution(d), FieldId::DialogDpi) => format!("{:.1}", d.dpi),
            (Dialog::LinesTones(d), FieldId::LineTone(i)) => d.field(i),
            (Dialog::Resolution(r), FieldId::DialogWidth) => r.width.to_string(),
            (Dialog::Resolution(r), FieldId::DialogHeight) => r.height.to_string(),
            (Dialog::Resolution(r), FieldId::DialogAmount) => format!("{:.2}", r.scale()),
            (Dialog::Resolution(r), FieldId::DialogDpi) => r.dpi.to_string(),
            (Dialog::ExportSettings(x), FieldId::DialogName) => match &x.preset_page {
                Some(
                    super::export_presets::PresetPage::Add { name, .. }
                    | super::export_presets::PresetPage::Edit { name, .. },
                ) => name.clone(),
                None => String::new(),
            },
            (Dialog::ExportSettings(x), FieldId::Adjust(i)) if x.watermark_before.is_some() => {
                super::export_watermark::field(x, i).unwrap_or_default()
            }
            (Dialog::ExportSettings(x), id) => export_field(x, id),
            (Dialog::ExportPreview(p), FieldId::Adjust(0)) => p.quality().map_or(String::new(), |q| q.to_string()),
            (Dialog::BatchExport(b), FieldId::DialogName) => b.prefix.clone(),
            (Dialog::BatchExport(b), FieldId::Adjust(k)) => (if k == 0 { b.start } else { b.end }).to_string(),
            (Dialog::Story(d), id) => d.field_text(id).unwrap_or_default(),
            (Dialog::PdfInfo(p), FieldId::Adjust(i)) => {
                let info = &p.settings.options.pdf;
                [&info.title, &info.subject, &info.author, &info.keywords]
                    .get(usize::from(i))
                    .map_or(String::new(), |s| (*s).clone())
            }
            (Dialog::ConvertLayer(c), FieldId::DialogName) => c.name.clone(),
            (
                Dialog::LayerName(n) | Dialog::ColourName(n) | Dialog::GroupName(n) | Dialog::AutoSet { name: n, .. },
                FieldId::DialogName,
            ) => n.clone(),
            (Dialog::Reading { text, .. }, FieldId::DialogName) => text.clone(),
            (Dialog::RegisterMaterial(m), FieldId::DialogName) => m.name.clone(),
            (Dialog::ConvertLayer(c), FieldId::Adjust(i)) => c.vector_open.map_or(String::new(), |v| {
                let n = [v.max_width, v.correction, v.threshold].get(usize::from(i)).copied().unwrap_or(0.0);
                format!("{n}")
            }),
            (Dialog::GridSettings(g), FieldId::Adjust(i)) => match i {
                0 => short(g.custom.0),
                1 => short(g.custom.1),
                2 => short(g.gap),
                3 => g.divisions.to_string(),
                _ => String::new(),
            },
            (Dialog::DivideEqually(d), FieldId::DialogWidth) => d.cols.to_string(),
            (Dialog::DivideEqually(d), FieldId::DialogHeight) => d.rows.to_string(),
            (Dialog::CanvasSize(c), FieldId::DialogWidth) => c.width.to_string(),
            (Dialog::CanvasSize(c), FieldId::DialogHeight) => c.height.to_string(),
            (Dialog::FrameFolder(f), FieldId::DialogName) => f.name.clone(),
            (Dialog::FrameFolder(f), FieldId::DialogAmount) => format!("{:.2}", f.width),
            (Dialog::Adjust(a), FieldId::Adjust(i)) => a.field(usize::from(i)),
            (Dialog::ToolProps(t), FieldId::DialogName) => t.name.clone(),
            (Dialog::ColourPick(c), FieldId::Adjust(i)) => {
                let (n, hex) = c.numbers();
                match usize::from(i) {
                    PICK_HEX => hex,
                    k if (PICK_INKS..PICK_INKS + 4).contains(&k) => {
                        c.inks().get(k - PICK_INKS).map_or(String::new(), |v| v.to_string())
                    }
                    k if (PICK_LAB..PICK_LAB + 3).contains(&k) => {
                        n.get(k - PICK_LAB + 6).map_or(String::new(), |v| v.to_string())
                    }
                    k => n.get(k).map_or(String::new(), |v| v.to_string()),
                }
            }
            (Dialog::Workspace(d), FieldId::DialogName) => d.field(),
            (Dialog::ColourSets(d), FieldId::DialogName) => d.colours.set().map_or(String::new(), |s| s.name.clone()),
            _ => String::new(),
        }
    }

    /// A field typed in.
    pub fn set_field(&mut self, id: FieldId, text: &str) {
        match (&mut *self, id) {
            (Dialog::Anim(d), FieldId::Anim(k)) => return d.set_field(k, text),
            (Dialog::NewCanvas(n), FieldId::Anim(k)) => {
                super::animation::set_new_field(n, k, text);
                return;
            }
            _ => {}
        }
        if let (Dialog::DisplayResolution(d), FieldId::DialogDpi) = (&mut *self, id) {
            // a number outside the range goes to its nearer end (measured)
            if let Some(v) = crate::numbers::number_in(text, "dpi") {
                d.dpi = crate::prefs::display_dpi(v as f32);
            }
            return;
        }
        if let (Dialog::ColourPick(c), FieldId::Adjust(i)) = (&mut *self, id) {
            c.set_field(usize::from(i), text);
            return;
        }
        if let (Dialog::ExportSettings(x), FieldId::DialogName) = (&mut *self, id) {
            if let Some(super::export_presets::PresetPage::Add { name, asked, .. }) = x.preset_page.as_mut() {
                *name = text.chars().filter(|c| !c.is_control()).take(64).collect();
                *asked = false;
            } else if let Some(super::export_presets::PresetPage::Edit { name, .. }) = x.preset_page.as_mut() {
                *name = text.chars().filter(|c| !c.is_control()).take(64).collect();
            }
            return;
        }
        if let (Dialog::ExportSettings(x), FieldId::Adjust(i)) = (&mut *self, id)
            && x.watermark_before.is_some()
            && super::export_watermark::set_field(x, i, text)
        {
            return;
        }
        if let Dialog::ExportSettings(x) = &mut *self {
            set_export_field(x, id, text);
            return;
        }
        if let (Dialog::ExportPreview(p), FieldId::Adjust(0)) = (&mut *self, id) {
            p.set_quality(text);
            return;
        }
        let clean = |t: &str| t.chars().filter(|c| !c.is_control()).take(256).collect::<String>();
        if let (Dialog::BatchExport(b), FieldId::Adjust(k)) = (&mut *self, id) {
            b.set_page(k, text);
            return;
        }
        if let Dialog::Story(d) = &mut *self
            && d.set_field(id, text)
        {
            return;
        }
        if let (Dialog::BatchExport(b), FieldId::DialogName) = (&mut *self, id) {
            // a file's name: no folder marks in it
            b.prefix = clean(text).replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
            return;
        }
        if let (Dialog::PdfInfo(p), FieldId::Adjust(i)) = (&mut *self, id) {
            let info = &mut p.settings.options.pdf;
            if let Some(s) = [&mut info.title, &mut info.subject, &mut info.author, &mut info.keywords]
                .into_iter()
                .nth(usize::from(i))
            {
                *s = clean(text);
            }
            return;
        }
        if let (Dialog::ConvertLayer(c), FieldId::DialogName) = (&mut *self, id) {
            c.name = text.chars().filter(|c| !c.is_control()).take(256).collect();
            return;
        }
        if let (Dialog::LayerName(n) | Dialog::ColourName(n) | Dialog::Reading { text: n, .. }, FieldId::DialogName) =
            (&mut *self, id)
        {
            *n = text.chars().filter(|c| !c.is_control()).take(256).collect();
            return;
        }
        if let (
            Dialog::GroupName(n)
            | Dialog::AutoSet { name: n, .. }
            | Dialog::RegisterMaterial(super::tool_materials::RegisterMaterial { name: n, .. }),
            FieldId::DialogName,
        ) = (&mut *self, id)
        {
            *n = text.chars().filter(|c| !c.is_control()).take(64).collect();
            return;
        }
        if let (Dialog::ConvertLayer(c), FieldId::Adjust(i)) = (&mut *self, id) {
            // measured limits: the width 1..100 px, the correction 0..100, the threshold 1..100
            if let (Some(v), Some(n)) = (c.vector_open.as_mut(), crate::numbers::number(text).map(|n| n as f32)) {
                match i {
                    0 => v.max_width = n.clamp(1.0, 100.0),
                    1 => v.correction = n.clamp(0.0, 100.0),
                    _ => v.threshold = n.clamp(1.0, 100.0),
                }
            }
            return;
        }
        if let (Dialog::Adjust(a), FieldId::Adjust(i)) = (&mut *self, id) {
            if let Some(v) = crate::numbers::number(text) {
                a.set(usize::from(i), v as f32);
            }
            return;
        }
        if let (Dialog::Workspace(d), FieldId::DialogName) = (&mut *self, id) {
            d.set_field(text);
            return;
        }
        if let (Dialog::ColourSets(d), FieldId::DialogName) = (&mut *self, id) {
            let name: String = text.chars().filter(|c| !c.is_control()).take(64).collect();
            d.colours.rename_set(&name);
            return;
        }
        let number = crate::numbers::number(text).map(|v| v as f32).filter(|v| *v > 0.0);
        let side = |v: f32| {
            (v.round() as u32)
                .clamp(craftstudiopaint_engine::document::MIN_SIDE, craftstudiopaint_engine::document::MAX_SIDE)
        };
        if let Dialog::Resolution(r) = &mut *self {
            let Some(v) = number else { return };
            match id {
                // the shape kept: either side sets the scale
                FieldId::DialogWidth => r.set_scale(side(v) as f32 / r.from.0.max(1) as f32),
                FieldId::DialogHeight => r.set_scale(side(v) as f32 / r.from.1.max(1) as f32),
                FieldId::DialogAmount => r.set_scale(v),
                FieldId::DialogDpi => {
                    let dpi = (v.round() as u32).clamp(1, 9_999);
                    if !r.keep_pixels {
                        // the printed size kept: the pixels follow the resolution
                        let k = dpi as f32 / r.dpi.max(1) as f32 * r.scale();
                        r.set_scale(k);
                    }
                    r.dpi = dpi;
                }
                _ => {}
            }
            return;
        }
        if let Dialog::GridSettings(g) = &mut *self {
            let was = g.clone();
            let typed = crate::numbers::number(text).map(|v| v as f32);
            // the gap and the divisions take whole numbers only: a point typed isn't taken (measured:
            // 12.5 gives 125), then 1 to 1000 px and 1 to 10
            let whole = |most: f64| {
                let digits: String = crate::numbers::plain(text).chars().filter(char::is_ascii_digit).collect();
                digits.parse::<f64>().ok().map(|v| v.clamp(1.0, most))
            };
            let side = craftstudiopaint_engine::document::MAX_SIDE as f32;
            match (id, typed) {
                (FieldId::Adjust(0), Some(v)) => g.custom.0 = v.clamp(-side, side),
                (FieldId::Adjust(1), Some(v)) => g.custom.1 = v.clamp(-side, side),
                (FieldId::Adjust(2), _) => g.gap = whole(f64::from(MOST_GAP)).map_or(g.gap, |v| v as f32),
                (FieldId::Adjust(3), _) => {
                    g.divisions = whole(f64::from(MOST_DIVISIONS)).map_or(g.divisions, |v| v as u32);
                }
                _ => {}
            }
            g.changed |= *g != was;
            return;
        }
        if let Dialog::DivideEqually(d) = &mut *self {
            let Some(v) = number else { return };
            let n = (v.round() as u32).clamp(1, crate::editor::frames::MAX_DIVISIONS);
            match id {
                FieldId::DialogWidth => d.cols = n,
                FieldId::DialogHeight => d.rows = n,
                _ => {}
            }
            return;
        }
        if let Dialog::CanvasSize(c) = &mut *self {
            let Some(v) = number else { return };
            match id {
                FieldId::DialogWidth => c.width = side(v),
                FieldId::DialogHeight => c.height = side(v),
                _ => {}
            }
            return;
        }
        if let (Dialog::ToolProps(t), FieldId::DialogName) = (&mut *self, id) {
            t.name = text.chars().filter(|c| !c.is_control()).take(64).collect();
            return;
        }
        if let Dialog::FrameFolder(f) = &mut *self {
            match id {
                FieldId::DialogName => {
                    let t: String = text.chars().filter(|c| !c.is_control()).take(256).collect();
                    if !t.trim().is_empty() {
                        f.name = t;
                    }
                }
                FieldId::DialogAmount => {
                    if let Some(v) = crate::numbers::number(text).map(|v| v as f32) {
                        f.width = craftstudiopaint_engine::frames::clean_width(v);
                    }
                }
                _ => {}
            }
            return;
        }
        if let (Dialog::Preferences { live, .. }, FieldId::Pref(i)) = (&mut *self, id) {
            match i {
                PREF_ROTATION_STEP => {
                    let typed = crate::numbers::number(text).map(|v| v as f32);
                    if let Some(s) = typed.and_then(crate::prefs::rotation_step) {
                        live.prefs.rotation_step = s;
                    }
                }
                PREF_SCALE => live.scale_text = clean(text).chars().take(16).collect(),
                PREF_UNDO_LEVELS => {
                    if let Some(n) = crate::numbers::number(text) {
                        live.prefs.undo_levels = crate::prefs::undo_levels(n.round().max(0.0) as u64);
                    }
                }
                PREF_MASK_OPACITY => {
                    if let Some(n) = crate::numbers::number_in(text, "%") {
                        live.prefs.mask_opacity = crate::prefs::mask_opacity(n.round().max(0.0) as u64);
                    }
                }
                PREF_SELECTION_OPACITY => {
                    if let Some(n) = crate::numbers::number_in(text, "%") {
                        live.prefs.selection_opacity = crate::prefs::selection_opacity(n.round().max(0.0) as u64);
                    }
                }
                PREF_TOOL_HOLD_MS => {
                    if let Some(n) = crate::numbers::number_in(text, "ms") {
                        live.prefs.tool_hold_ms = crate::prefs::tool_hold_ms(n.round().max(0.0) as u64);
                    }
                }
                PREF_MIN_DRAG => {
                    if let Some(n) = crate::numbers::number(text) {
                        live.prefs.min_drag = crate::prefs::min_drag(n.round().max(0.0) as u64);
                    }
                }
                PREF_RULER_OPACITY => {
                    if let Some(n) = crate::numbers::number_in(text, "%") {
                        live.prefs.ruler_opacity = crate::prefs::ruler_opacity(n.round().max(0.0) as u64);
                    }
                }
                PREF_VERTICAL_GUTTER | PREF_HORIZONTAL_GUTTER => {
                    let typed = crate::numbers::number(text).map(|v| v as f32).and_then(crate::prefs::gutter);
                    if let Some(g) = typed {
                        if i == PREF_VERTICAL_GUTTER {
                            live.prefs.vertical_gutter = g;
                        } else {
                            live.prefs.horizontal_gutter = g;
                        }
                    }
                }
                _ => {
                    live.prefs.more.type_in(i, text);
                }
            }
            return;
        }
        if let (Dialog::LinesTones(d), FieldId::LineTone(i)) = (&mut *self, id) {
            d.type_in(i, text);
            return;
        }
        if let (Dialog::ColourGamut(g), FieldId::DialogAmount) = (&mut *self, id) {
            if let Some(v) = crate::numbers::number(text).map(|v| v as f32) {
                g.margin = (v.clamp(0.0, 100.0) * 100.0).round() / 100.0;
            }
            return;
        }
        if let (Dialog::Selection(c), FieldId::DialogAmount) = (&mut *self, id) {
            // read: whole pixels, 1 to 500, or 0.01 to 10 mm in hundredths
            if let Some(v) = crate::numbers::number(text).map(|v| v as f32) {
                c.width = selection_width(v, false, c.unit);
            }
            return;
        }
        if let (Dialog::BlurBorder(w, unit, _), FieldId::DialogAmount) = (&mut *self, id) {
            // read: 1 to 200 px or 0.1 to 10 mm, to hundredths (rounded half away), kept fractional
            if let Some(v) = crate::numbers::number(text).map(|v| v as f32) {
                *w = selection_width(v, true, *unit);
            }
            return;
        }
        if let (Dialog::Outline(o), FieldId::DialogAmount) = (&mut *self, id) {
            if let Some(v) = crate::numbers::number(text).map(|v| v as f32) {
                o.width = v.clamp(1.0, MAX_SELECTION_CHANGE);
            }
            return;
        }
        let Dialog::NewCanvas(n) = self else { return };
        let number = crate::numbers::number(text).filter(|v| *v >= 1.0).map(|v| v.round() as u32);
        // a width or height in another unit than px: hundredths (read: its range given so)
        let length = crate::numbers::number(text).filter(|v| *v > 0.0);
        let side = |v: u32| v.clamp(craftstudiopaint_engine::document::MIN_SIDE, NEW_MAX_SIDE);
        match id {
            // (Add to presets open: its name, as typed)
            FieldId::DialogName if n.user.add.is_some() => {
                if let Some(a) = n.user.add.as_mut() {
                    a.name = text.chars().filter(|c| !c.is_control()).take(64).collect();
                }
            }
            FieldId::DialogName => {
                let t = text.trim();
                if !t.is_empty() {
                    n.name = t.chars().take(120).collect();
                }
            }
            FieldId::DialogWidth | FieldId::DialogHeight if n.per_inch().is_some() => {
                if let Some(v) = length {
                    n.type_length(usize::from(id == FieldId::DialogHeight), v);
                    n.size = SIZES.len() - 1;
                }
            }
            FieldId::DialogWidth => {
                if let Some(v) = number {
                    n.width = side(v);
                    n.size = SIZES.len() - 1;
                }
            }
            FieldId::DialogHeight => {
                if let Some(v) = number {
                    n.height = side(v);
                    n.size = SIZES.len() - 1;
                }
            }
            FieldId::DialogDpi => {
                if let Some(v) = number {
                    n.set_dpi(v);
                }
            }
            _ => {}
        }
    }

    pub fn swap(&mut self) {
        if let Dialog::NewCanvas(n) = self {
            std::mem::swap(&mut n.width, &mut n.height);
            if let Some([w, h]) = n.lengths {
                n.lengths = Some([h, w]);
            }
        }
    }

    pub fn toggle(&mut self, id: ToggleId) {
        if let (Dialog::Anim(d), ToggleId::Anim(k)) = (&mut *self, id) {
            d.toggle(k);
            return;
        }
        match (self, id) {
            (Dialog::NewCanvas(n), ToggleId::Anim(k)) => super::animation::toggle_new(n, k),
            (Dialog::NewCanvas(n), ToggleId::DialogPaper) => n.paper = !n.paper,
            (Dialog::Workspace(d), ToggleId::Workspace(k)) => d.toggle(k),
            (Dialog::DeleteLayerAsk { never }, ToggleId::DoNotAsk) => *never = !*never,
            (Dialog::Preferences { live, .. }, ToggleId::FingerTools) => {
                live.fingers = Some(!live.fingers.unwrap_or(true))
            }
            (Dialog::Preferences { live, .. }, ToggleId::Pref(PREF_FOLDERS_THROUGH)) => {
                live.prefs.folders_through = !live.prefs.folders_through;
            }
            (Dialog::Preferences { live, .. }, ToggleId::Pref(PREF_TOOL_HOLD)) => {
                live.prefs.tool_hold = !live.prefs.tool_hold;
            }
            (Dialog::Preferences { live, .. }, ToggleId::Pref(PREF_DOUBLE_PRESS_SHAPE)) => {
                live.prefs.double_press_shape = !live.prefs.double_press_shape;
            }
            (Dialog::Preferences { live, .. }, ToggleId::Pref(PREF_DOUBLE_PRESS_FINISH)) => {
                live.prefs.double_press_finish = !live.prefs.double_press_finish;
            }
            (Dialog::Preferences { live, .. }, ToggleId::Pref(PREF_MASK_SHOWN)) => {
                live.prefs.mask_shown_on_make = !live.prefs.mask_shown_on_make;
            }
            (Dialog::Preferences { live, .. }, ToggleId::Pref(PREF_TRANSPARENT_WHITE)) => {
                live.prefs.transparent_white = !live.prefs.transparent_white;
            }
            (Dialog::Preferences { live, .. }, ToggleId::Pref(PREF_COPY_PICTURE)) => {
                live.prefs.copy_picture = !live.prefs.copy_picture;
            }
            (Dialog::Preferences { live, .. }, ToggleId::Pref(id)) => {
                live.prefs.more.toggle(id);
            }
            (Dialog::Preferences { kind, live, .. }, ToggleId::TabletLayout) => {
                *kind = if *kind == LayoutKind::Tablet { LayoutKind::Desktop } else { LayoutKind::Tablet };
                live.layout.choice = LayoutChoice::showing(*kind, live.layout.auto);
                live.layout.listed = false;
            }
            (Dialog::Preferences { size: Some(size), .. }, ToggleId::TouchSize) => {
                *size = if *size == InterfaceSize::Touch { InterfaceSize::Mouse } else { InterfaceSize::Touch };
            }
            // greyed while the touch option is off (measured)
            (Dialog::Preferences { kind, size: Some(size), scaling: Some(s), live, .. }, ToggleId::Scaling(to))
                if live.layout.touch_sized(*kind, *size) =>
            {
                *s = to;
            }
            (Dialog::Resolution(r), ToggleId::KeepPixels) => r.keep_pixels = !r.keep_pixels,
            (Dialog::CanvasSize(c), ToggleId::Anchor(a)) => c.anchor = a.min(8),
            (Dialog::GridSettings(g), ToggleId::GridOrigin(k)) => {
                if let Some(o) = GridOrigin::ALL.get(usize::from(k)) {
                    g.changed |= g.origin != *o;
                    g.origin = *o;
                }
            }
            (Dialog::DivideEqually(d), ToggleId::DivideCols) => d.cols_on = !d.cols_on,
            (Dialog::DivideEqually(d), ToggleId::DivideRows) => d.rows_on = !d.rows_on,
            (Dialog::DivideEqually(d), ToggleId::DivideMode(m)) => d.mode = m.min(2),
            (Dialog::FrameFolder(f), ToggleId::FrameDraw) => f.draw = !f.draw,
            (Dialog::Perspective { points, .. }, ToggleId::PerspectiveType(n)) => *points = n.clamp(1, 3),
            (Dialog::Perspective { new_layer, .. }, ToggleId::PerspectiveLayer) => *new_layer = !*new_layer,
            (Dialog::ExportTools { as_group }, ToggleId::ExportAsGroup(on)) => *as_group = on,
            (Dialog::ConvertLayer(c), ToggleId::ConvertKeep) => c.keep = !c.keep,
            (Dialog::ConvertLayer(c), ToggleId::ConvertBlack) => {
                if let Some(v) = c.vector_open.as_mut() {
                    v.black = !v.black;
                }
            }
            (Dialog::ConvertLayer(c), ToggleId::ConvertWhite) => {
                if let Some(v) = c.vector_open.as_mut() {
                    v.include_white = !v.include_white;
                }
            }
            (Dialog::ExportSettings(x), ToggleId::Export(k))
                if (super::export_presets::ADD..super::export_watermark::FIRST).contains(&k)
                    || x.preset_page.is_some() =>
            {
                x.preset_press(k);
            }
            (Dialog::ExportSettings(x), ToggleId::Export(k))
                if (super::export_colour::FIRST..=super::export_colour::LAST).contains(&k)
                    || x.colour_before.is_some() =>
            {
                super::export_colour::press(x, k);
            }
            (Dialog::ExportSettings(x), ToggleId::Export(k))
                if (super::export_popup::CLOSE..=super::export_popup::LAST).contains(&k) =>
            {
                super::export_popup::press(x, k);
            }
            (Dialog::ExportSettings(x), ToggleId::Export(k))
                if k >= super::export_watermark::FIRST || x.watermark_before.is_some() =>
            {
                super::export_watermark::press(x, k);
            }
            (Dialog::ExportSettings(x), ToggleId::Export(k @ EXPORT_SCALE..=EXPORT_DPI)) => {
                super::export_size::choose(x, k - EXPORT_SCALE);
            }
            (Dialog::ExportSettings(x), ToggleId::Export(k)) => {
                let o = &mut x.options;
                match k {
                    EXPORT_PREVIEW => o.preview = !o.preview,
                    EXPORT_DRAFT => o.draft = !o.draft,
                    EXPORT_TEXT => o.text = !o.text,
                    EXPORT_STORY => o.story = !o.story,
                    EXPORT_FOLIO => o.folio = !o.folio,
                    EXPORT_ICC => o.icc = !o.icc,
                    EXPORT_TRANSPARENCY => o.transparency = !o.transparency,
                    EXPORT_BACKGROUND => o.background = !o.background,
                    EXPORT_WEBP_QUALITY => o.small_webp = false,
                    EXPORT_WEBP_SIZE => o.small_webp = true,
                    _ => {}
                }
            }
            (Dialog::Selection(c), ToggleId::DialogEdge) => c.at_edge = !c.at_edge,
            (d, ToggleId::WidthStep(k)) => d.step_width(k),
            (Dialog::Selection(c), ToggleId::DialogRound(round)) => c.round = round,
            (Dialog::Outline(o), ToggleId::DialogEdge) => o.at_edge = !o.at_edge,
            (Dialog::Outline(o), ToggleId::DialogRound(round)) => o.round = round,
            (Dialog::Outline(o), ToggleId::DialogSmooth) => o.smooth = !o.smooth,
            (Dialog::Outline(o), ToggleId::DialogPlace(i)) => {
                o.place = craftstudiopaint_engine::selection::BorderPlace::ALL
                    .get(usize::from(i))
                    .copied()
                    .unwrap_or_default();
            }
            (Dialog::ColourGamut(g), ToggleId::GamutMode(m)) => {
                use craftstudiopaint_engine::selection::SelectMode;
                g.mode = match m {
                    0 => SelectMode::New,
                    1 => SelectMode::Add,
                    _ => SelectMode::Remove,
                };
            }
            (Dialog::ColourGamut(g), ToggleId::GamutRefer) => g.refer_multiple = !g.refer_multiple,
            (Dialog::ColourGamut(g), ToggleId::GamutReset) => {
                *g = ColourGamut { steps: g.steps, ..ColourGamut::default() }
            }
            (Dialog::ColourGamut(g), ToggleId::GamutStep(k)) => g.step(k),
            (Dialog::LinesTones(d), ToggleId::LineTone(t)) => d.toggle(t),
            (Dialog::Adjust(a), id) => a.toggle(id),
            (Dialog::ToolProps(t), ToggleId::IconColour) => {
                t.colour = match t.colour {
                    Some(c) => {
                        t.swatch = c;
                        None
                    }
                    None => Some(t.swatch),
                }
            }
            _ => {}
        }
    }

    pub fn choices(&self, id: ChoiceId) -> (Vec<String>, Option<usize>) {
        if let Dialog::Story(d) = self {
            return d.choices(id).unwrap_or_default();
        }
        match (self, id) {
            (Dialog::Anim(d), ChoiceId::Anim(k)) => return d.choices(k),
            (Dialog::NewCanvas(n), ChoiceId::Anim(super::animation::NEW_FPS)) => {
                let fps = n.animation.as_ref().map_or(n.illustrated.fps, |w| w.fps);
                let list = craftstudiopaint_engine::animation::FPS_LIST;
                return (list.iter().map(|f| format!("{f} fps")).collect(), list.iter().position(|f| *f == fps));
            }
            (Dialog::NewCanvas(n), ChoiceId::Anim(super::animation::NEW_CELS)) => {
                let list = super::animation::cel_counts(n.illustrated.fps);
                let at = list.iter().position(|c| *c == n.illustrated.cels);
                return (list.iter().map(|c| super::animation::cel_count_name(*c, n.illustrated.fps)).collect(), at);
            }
            (Dialog::NewCanvas(n), ChoiceId::NewPreset) if n.animation.is_some() => {
                return (n.work_presets(), Some(n.shown_work()));
            }
            _ => {}
        }
        match (self, id) {
            (Dialog::NewCanvas(n), ChoiceId::DialogSize) => {
                (SIZES.iter().map(|(name, _)| (*name).to_owned()).collect(), Some(n.size))
            }
            (Dialog::NewCanvas(n), ChoiceId::DialogDpi) => {
                (RESOLUTIONS.iter().map(|d| format!("{d} dpi")).collect(), RESOLUTIONS.iter().position(|d| *d == n.dpi))
            }
            (Dialog::NewCanvas(n), ChoiceId::NewUnit) => {
                (NEW_UNITS.iter().map(|(u, _)| (*u).to_owned()).collect(), Some(n.unit))
            }
            (Dialog::NewCanvas(n), ChoiceId::NewTimelapse) => {
                (NEW_TIMELAPSE.iter().map(|t| (*t).to_owned()).collect(), Some(n.timelapse))
            }
            (Dialog::NewCanvas(n), ChoiceId::NewPreset) => (n.preset_names(), n.preset()),
            (Dialog::Preferences { theme, .. }, ChoiceId::Theme) => {
                (vec!["Light mode".to_owned(), "Dark mode".to_owned()], Some(usize::from(*theme == ThemeKind::Dark)))
            }
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(PREF_LAYOUT)) => (
                LayoutChoice::ALL.iter().map(|c| c.label().to_owned()).collect(),
                LayoutChoice::ALL.iter().position(|c| *c == live.layout.choice),
            ),
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(PREF_PNG_LEVEL)) => {
                (crate::prefs::PNG_LEVELS.iter().map(|s| (*s).to_owned()).collect(), Some(live.prefs.png_level.index()))
            }
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(PREF_COPY_NAMING)) => (
                crate::prefs::COPY_NAMINGS.iter().map(|s| (*s).to_owned()).collect(),
                Some(crate::prefs::copy_naming_index(live.prefs.copy_naming)),
            ),
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(PREF_LENGTH_UNIT)) => (
                crate::prefs::LENGTH_UNITS.iter().map(|s| (*s).to_owned()).collect(),
                Some(live.prefs.length_unit.index()),
            ),
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(PREF_TEXT_UNIT)) => {
                (crate::prefs::TEXT_UNITS.iter().map(|s| (*s).to_owned()).collect(), Some(live.prefs.text_unit.index()))
            }
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(id)) => live.prefs.more.choices(id).unwrap_or_default(),
            (Dialog::Adjust(a), id) => a.choices(id),
            (Dialog::ConvertLayer(c), ChoiceId::AdjustList(CONVERT_KIND_LIST)) => {
                (CONVERT_KINDS.iter().map(|s| (*s).to_owned()).collect(), Some(c.kind))
            }
            (Dialog::ConvertLayer(c), ChoiceId::AdjustList(CONVERT_EXPRESSION_LIST)) => {
                (CONVERT_EXPRESSIONS.iter().map(|s| (*s).to_owned()).collect(), Some(c.expression))
            }
            (Dialog::ConvertLayer(c), ChoiceId::AdjustList(CONVERT_BLEND_LIST)) => (
                craftstudiopaint_engine::document::LAYER_MODES.iter().map(|m| m.name().to_owned()).collect(),
                Some(c.blend),
            ),
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(EXPORT_COLOUR_LIST)) => (
                ExpressionColour::ALL.iter().map(|c| c.name().to_owned()).collect(),
                ExpressionColour::ALL.iter().position(|c| *c == x.options.colour),
            ),
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(super::export_size::UNIT_LIST)) => {
                super::export_size::choices(x)
            }
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(EXPORT_RANGE_LIST)) => {
                (EXPORT_RANGES.iter().map(|s| (*s).to_owned()).collect(), x.range.map(usize::from))
            }
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(EXPORT_PROCESS_LIST)) => {
                (vec!["For illustration".to_owned(), "For comic".to_owned()], Some(usize::from(x.options.comic)))
            }
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(l)) if super::export_watermark::is_list(l) => {
                super::export_watermark::choices(&x.options.watermark, l).unwrap_or_default()
            }
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(super::export_colour::FREQUENCY_LIST)) => {
                super::export_colour::choices(x)
            }
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(super::export_presets::PRESET_LIST)) => {
                let list = super::export_presets::of_kind(&x.presets, x.kind);
                let shown = x.preset_shown().and_then(|i| list.iter().position(|(j, _)| *j == i));
                let mut names: Vec<String> = list.iter().map(|(_, p)| p.name.clone()).collect();
                names.push("Custom".to_owned());
                let custom = names.len() - 1;
                (names, Some(shown.unwrap_or(custom)))
            }
            (Dialog::BatchExport(b), ChoiceId::AdjustList(super::batch::BATCH_FORMAT_LIST)) => (
                super::batch::BATCH_FORMATS.iter().map(|(_, n)| (*n).to_owned()).collect(),
                super::batch::BATCH_FORMATS.iter().position(|(k, _)| *k == b.kind),
            ),
            (Dialog::BatchExport(b), ChoiceId::AdjustList(super::batch::COMP_LIST)) => {
                let all = std::iter::once("All".to_owned()).chain(b.comps.names.iter().cloned());
                (all.collect(), Some(b.comps.one.map_or(0, |k| k + 1)))
            }
            (Dialog::BatchExport(b), ChoiceId::AdjustList(super::batch::COMP_OTHERS_LIST)) => {
                (super::batch::COMP_OTHERS.iter().map(|n| (*n).to_owned()).collect(), Some(usize::from(b.comps.others)))
            }
            (Dialog::BatchExport(b), ChoiceId::AdjustList(super::batch::COMP_NAMES_LIST)) => (
                super::batch::COMP_NAMES.iter().map(|n| (*n).to_owned()).collect(),
                Some(usize::from(b.comps.name_first)),
            ),
            (Dialog::PdfInfo(p), ChoiceId::AdjustList(super::batch::PDF_LAYOUT_LIST)) => (
                crate::pdf::LAYOUTS.iter().map(|(n, _)| (*n).to_owned()).collect(),
                Some(usize::from(p.settings.options.pdf.layout)),
            ),
            (Dialog::PdfInfo(p), ChoiceId::AdjustList(super::batch::PDF_COMPRESSION_LIST)) => (
                crate::pdf::COMPRESSIONS.iter().map(|(n, _)| (*n).to_owned()).collect(),
                Some(usize::from(p.settings.options.pdf.compression)),
            ),
            (Dialog::LinesTones(d), ChoiceId::AdjustList(0)) => d.types(),
            (Dialog::LinesTones(d), ChoiceId::AdjustList(super::linetone::FREQUENCY_LIST)) => d.frequencies(),
            (Dialog::LinesTones(d), ChoiceId::AdjustList(super::linetone::PRESET_LIST)) => d.preset_list(),
            (Dialog::LapseExport(x), ChoiceId::AdjustList(k)) => x.list(k),
            (Dialog::Foil(d), ChoiceId::AdjustList(super::foil::FINISH_LIST)) => d.list(),
            (Dialog::ColourGamut(g), ChoiceId::AdjustList(0)) => (
                GAMUT_REFER.iter().map(|n| (*n).to_owned()).collect(),
                craftstudiopaint_engine::optools::Refer::ALL.iter().position(|r| *r == g.refer),
            ),
            (Dialog::Resolution(r), ChoiceId::Interp) => (
                INTERPS.iter().map(|(_, n)| (*n).to_owned()).collect(),
                INTERPS.iter().position(|(i, _)| *i == r.interp),
            ),
            (Dialog::Resolution(r), ChoiceId::DialogDpi) => {
                (RESOLUTIONS.iter().map(|d| d.to_string()).collect(), RESOLUTIONS.iter().position(|d| *d == r.dpi))
            }
            (Dialog::NewCanvas(_), ChoiceId::WorkingProfile) => {
                (WORKING_PROFILES.iter().map(|s| (*s).to_owned()).collect(), Some(0))
            }
            (Dialog::NewCanvas(n), ChoiceId::NewExpression) => (
                craftstudiopaint_engine::fills::Expression::NAMES.iter().map(|s| (*s).to_owned()).collect(),
                Some(n.expression),
            ),
            (Dialog::BarSettings(b), ChoiceId::BarSource) => {
                (super::bar_settings::SOURCES.iter().map(|s| (*s).to_owned()).collect(), Some(b.source))
            }
            (Dialog::Shortcuts(d), ChoiceId::BarSource) => {
                let names = super::bar_settings::SOURCES.iter().take(super::shortcut_settings::CATEGORIES);
                (names.map(|s| (*s).to_owned()).collect(), Some(d.source))
            }
            (Dialog::ModifierKeys(m), ChoiceId::AdjustList(list)) => m.choices(list),
            (Dialog::AddDefault(a), ChoiceId::AdjustList(super::tool_materials::DEFAULT_GROUP_LIST)) => {
                (a.groups.iter().map(|g| g.0.clone()).collect(), Some(a.group))
            }
            (Dialog::ToolProps(t), ChoiceId::AdjustList(super::tool_materials::CUSTOM_OUTPUT_LIST)) if t.create => (
                super::tool_materials::CUSTOM_OUTPUTS.iter().map(|s| (*s).to_owned()).collect(),
                super::tool_materials::CUSTOM_OUTPUTS.iter().position(|o| *o == t.output),
            ),
            _ => (Vec::new(), None),
        }
    }

    pub fn choose(&mut self, id: ChoiceId, i: usize) {
        match (&mut *self, id) {
            (Dialog::Anim(d), ChoiceId::Anim(k)) => return d.choose(k, i),
            (Dialog::NewCanvas(n), ChoiceId::Anim(super::animation::NEW_FPS)) => {
                if let Some(f) = craftstudiopaint_engine::animation::FPS_LIST.get(i) {
                    *n.animation.as_mut().map_or(&mut n.illustrated.fps, |w| &mut w.fps) = *f;
                }
                return;
            }
            (Dialog::NewCanvas(n), ChoiceId::Anim(super::animation::NEW_CELS)) => {
                if let Some(c) = super::animation::cel_counts(n.illustrated.fps).get(i) {
                    n.illustrated.cels = *c;
                }
                return;
            }
            (Dialog::NewCanvas(n), ChoiceId::NewPreset) if n.animation.is_some() => return n.set_work_preset(i),
            _ => {}
        }
        if let Dialog::Story(d) = self {
            d.choose(id, i);
            return;
        }
        match (self, id) {
            (Dialog::ConvertLayer(c), ChoiceId::AdjustList(CONVERT_KIND_LIST)) => c.kind = i.min(2),
            (Dialog::ConvertLayer(c), ChoiceId::AdjustList(VECTOR_AA_LIST)) => {
                if let Some(v) = c.vector_open.as_mut() {
                    v.anti_aliasing = i.min(3) as u8;
                }
            }
            (Dialog::ConvertLayer(c), ChoiceId::AdjustList(CONVERT_EXPRESSION_LIST)) => c.expression = i.min(2),
            (Dialog::ConvertLayer(c), ChoiceId::AdjustList(CONVERT_BLEND_LIST)) => c.blend = i,
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(EXPORT_COLOUR_LIST)) => {
                x.options.colour = ExpressionColour::ALL.get(i).copied().unwrap_or_default();
            }
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(EXPORT_PROCESS_LIST)) => x.options.comic = i == 1,
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(EXPORT_RANGE_LIST)) => {
                if x.range.is_some() {
                    x.range = Some(i.min(EXPORT_RANGES.len() - 1) as u8);
                }
            }
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(super::export_size::UNIT_LIST)) => {
                super::export_size::choose_unit(x, i);
            }
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(l)) if super::export_watermark::is_list(l) => {
                super::export_watermark::choose(&mut x.options.watermark, l, i);
            }
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(super::export_colour::FREQUENCY_LIST)) => {
                super::export_colour::choose(x, i);
            }
            (Dialog::ExportSettings(x), ChoiceId::AdjustList(super::export_presets::PRESET_LIST)) => {
                // a preset chosen: its groups put in (Custom keeps the settings)
                let p = super::export_presets::of_kind(&x.presets, x.kind).get(i).map(|(_, p)| (*p).clone());
                if let Some(p) = p {
                    x.options = p.apply(&x.options, (x.doc.0, x.doc.1));
                }
            }
            (Dialog::BatchExport(b), ChoiceId::AdjustList(super::batch::BATCH_FORMAT_LIST)) => {
                if let Some((k, _)) = super::batch::BATCH_FORMATS.get(i) {
                    b.kind = *k;
                }
            }
            (Dialog::BatchExport(b), ChoiceId::AdjustList(super::batch::COMP_LIST)) => {
                b.comps.one = i.checked_sub(1).filter(|k| *k < b.comps.names.len());
            }
            (Dialog::BatchExport(b), ChoiceId::AdjustList(super::batch::COMP_OTHERS_LIST)) => b.comps.others = i == 1,
            (Dialog::BatchExport(b), ChoiceId::AdjustList(super::batch::COMP_NAMES_LIST)) => {
                b.comps.name_first = i == 1;
            }
            (Dialog::PdfInfo(p), ChoiceId::AdjustList(super::batch::PDF_LAYOUT_LIST)) => {
                p.settings.options.pdf.layout = i.min(crate::pdf::LAYOUTS.len() - 1) as u8;
            }
            (Dialog::PdfInfo(p), ChoiceId::AdjustList(super::batch::PDF_COMPRESSION_LIST)) => {
                p.settings.options.pdf.compression = i.min(crate::pdf::COMPRESSIONS.len() - 1) as u8;
            }
            (Dialog::NewCanvas(n), ChoiceId::DialogSize) => {
                n.size = i.min(SIZES.len() - 1);
                // a named size's pixels at the resolution, its millimetres shown in the unit
                if SIZES.get(n.size).is_some_and(|s| s.1.is_some()) {
                    n.set_dpi(n.dpi);
                    n.lengths = n.per_inch().map(|u| n.lengths_from_pixels(u));
                }
            }
            (Dialog::NewCanvas(n), ChoiceId::DialogDpi) => {
                if let Some(d) = RESOLUTIONS.get(i) {
                    // a size from the list keeps its millimetres, a length typed in a unit its length
                    n.set_dpi(*d);
                }
            }
            (Dialog::NewCanvas(n), ChoiceId::NewUnit) => n.set_unit(i),
            (Dialog::NewCanvas(n), ChoiceId::NewTimelapse) => n.timelapse = i.min(NEW_TIMELAPSE.len() - 1),
            (Dialog::NewCanvas(n), ChoiceId::NewPreset) => n.set_preset(i),
            (Dialog::Preferences { theme, .. }, ChoiceId::Theme) => {
                *theme = if i == 0 { ThemeKind::Light } else { ThemeKind::Dark };
            }
            (Dialog::Preferences { kind, live, .. }, ChoiceId::Pref(PREF_LAYOUT)) => {
                if let Some(c) = LayoutChoice::ALL.get(i) {
                    live.layout.choice = *c;
                    live.layout.listed = true;
                    *kind = c.layout(live.layout.auto);
                }
            }
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(PREF_PNG_LEVEL)) => {
                live.prefs.png_level = crate::prefs::PngLevel::from_index(i);
            }
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(PREF_COPY_NAMING)) => {
                live.prefs.copy_naming = crate::prefs::copy_naming(i);
            }
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(PREF_LENGTH_UNIT)) => {
                live.prefs.length_unit = LengthUnit::from_index(i);
            }
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(PREF_TEXT_UNIT)) => {
                live.prefs.text_unit = crate::prefs::TextUnit::from_index(i);
            }
            (Dialog::Preferences { live, .. }, ChoiceId::Pref(id)) => {
                live.prefs.more.choose(id, i);
            }
            (Dialog::Adjust(a), id) => a.choose(id, i),
            (Dialog::LinesTones(d), ChoiceId::AdjustList(0)) => d.choose_type(i),
            (Dialog::LinesTones(d), ChoiceId::AdjustList(super::linetone::FREQUENCY_LIST)) => d.choose_frequency(i),
            (Dialog::LinesTones(d), ChoiceId::AdjustList(super::linetone::PRESET_LIST)) => d.choose_preset(i),
            (Dialog::LapseExport(x), ChoiceId::AdjustList(k)) => x.choose(k, i),
            (Dialog::Foil(d), ChoiceId::AdjustList(super::foil::FINISH_LIST)) => d.choose(i),
            (Dialog::ColourGamut(g), ChoiceId::AdjustList(0)) => {
                if let Some(r) = craftstudiopaint_engine::optools::Refer::ALL.get(i) {
                    g.refer = *r;
                }
            }
            (Dialog::Resolution(r), ChoiceId::Interp) => {
                if let Some((m, _)) = INTERPS.get(i) {
                    r.interp = *m;
                }
            }
            (d @ Dialog::Resolution(_), ChoiceId::DialogDpi) => {
                if let Some(v) = RESOLUTIONS.get(i) {
                    d.set_field(FieldId::DialogDpi, &v.to_string());
                }
            }
            (Dialog::BarSettings(b), ChoiceId::BarSource) => b.choose_source(i),
            (Dialog::Shortcuts(d), ChoiceId::BarSource) => d.choose_source(i),
            (Dialog::NewCanvas(n), ChoiceId::NewExpression) => n.expression = i.min(2),
            (Dialog::ModifierKeys(m), ChoiceId::AdjustList(list)) => m.choose(list, i),
            (Dialog::AddDefault(a), ChoiceId::AdjustList(super::tool_materials::DEFAULT_GROUP_LIST)) => {
                if i < a.groups.len() && i != a.group {
                    a.group = i;
                    a.chosen = None;
                }
            }
            (Dialog::ToolProps(t), ChoiceId::AdjustList(super::tool_materials::CUSTOM_OUTPUT_LIST)) if t.create => {
                if let Some(o) = super::tool_materials::CUSTOM_OUTPUTS.get(i) {
                    t.output = *o;
                }
            }
            _ => {}
        }
    }

    /// The dialog's title.
    pub(crate) fn title(&self) -> &'static str {
        match self {
            Dialog::Anim(d) => d.title(),
            Dialog::NewCanvas(n) if n.properties => "Canvas Properties",
            Dialog::NewCanvas(_) => "New",
            Dialog::Preferences { .. } => "Preferences",
            Dialog::Selection(c) if c.shrink => "Shrink selected area",
            Dialog::Selection(_) => "Expand selected area",
            Dialog::Outline(_) => "Outline Selection",
            Dialog::OutputCurve(_) => "Output Settings",
            Dialog::BlurBorder(..) => "Blur border",
            Dialog::Adjust(a) => a.title(),
            Dialog::Working(w) => w.title(),
            Dialog::About => "About",
            Dialog::Licences => "Licenses",
            Dialog::ToolProps(t) if t.duplicate => "Duplicate tool",
            Dialog::ToolProps(t) if t.create => "Create custom tool",
            Dialog::ToolProps(_) => "Tool Properties",
            Dialog::ColourSets(_) => "Edit color sets",
            Dialog::Workspace(d) => d.title(),
            Dialog::FrameFolder(_) => "New frame folder",
            Dialog::Perspective { .. } => "Create Perspective Ruler",
            Dialog::Resolution(_) => "Change Image Resolution",
            Dialog::CanvasSize(_) => "Change Canvas Size",
            Dialog::DisplayResolution(_) => "Display resolution settings",
            Dialog::DivideEqually(_) => "Divide frame border equally",
            Dialog::GridSettings(_) => "Grid/Ruler bar settings",
            Dialog::ExportTools { .. } => "Export tool(s)",
            Dialog::ExportSettings(x) => x.title(),
            Dialog::ConvertLayer(c) if c.vector_open.is_some() => "Vector layer conversion",
            Dialog::ConvertLayer(_) => "Convert Layer",
            Dialog::LayerName(_) => "Change Layer Name",
            Dialog::ColourName(_) => "Change color name",
            Dialog::Reading { .. } => "Reading setting",
            Dialog::BatchExport(_) => "Batch export",
            Dialog::Story(d) => d.title(),
            Dialog::PdfInfo(_) => "Export PDF format",
            Dialog::ExportPreview(_) => "Export preview",
            Dialog::ColourPick(_) => "Color settings",
            Dialog::ColourGamut(_) => "Select Color Gamut",
            Dialog::LinesTones(_) => "Convert to lines and tones",
            Dialog::BarSettings(b) => b.bar.title(),
            Dialog::GroupName(_) => "Rename tool group",
            Dialog::AutoSet { new: true, .. } => "Create new set",
            Dialog::AutoSet { .. } => "Settings of set",
            // measured: Register Image as Material's is "Material properties"
            Dialog::RegisterMaterial(m) if m.picture.is_some() => "Material properties",
            Dialog::RegisterMaterial(_) => "Material property",
            Dialog::AddTool(_) => "Add tool",
            Dialog::ModifierKeys(_) => "Modifier Key Settings",
            Dialog::Shortcuts(_) => "Shortcut Settings",
            Dialog::AddDefault(_) => "Add from default",
            Dialog::LapseExport(_) | Dialog::LapseMaking(_) => "Export timelapse",
            Dialog::Foil(_) => super::foil::TITLE,
            Dialog::DeleteGroupAsk(_)
            | Dialog::AutoDelete { .. }
            | Dialog::CompAsk { .. }
            | Dialog::Message(_)
            | Dialog::SavePrompt { .. }
            | Dialog::QuitAsk { .. }
            | Dialog::Confirm { .. }
            | Dialog::TurnAsk(_)
            | Dialog::RevertAsk
            | Dialog::SaveElsewhere { .. }
            | Dialog::WorkAsk { .. }
            | Dialog::ChangedOutside { .. }
            | Dialog::DeleteLayerAsk { .. }
            | Dialog::MergeMaskAsk
            | Dialog::LapseOff(_)
            | Dialog::PrintSizeAsk => crate::APP_NAME,
        }
    }

    /// The tablet app's message box for this question, laid out as its Delete and save questions
    /// (measured): its one line (ours), its "Do not show again" (greyed where the desktop's is) and its
    /// buttons, the default last; `None` for the dialogs that aren't such questions or have their own.
    fn tablet_question(&self) -> Option<Question> {
        let cancel = ("Cancel", Action::DialogCancel, false);
        let ok = |label: &'static str| (label, Action::DialogOk, true);
        Some(match self {
            Dialog::Confirm { delete: true, several, .. } if several.len() > 1 => {
                (format!("Delete the {} ticked tools?", several.len()), Some(Never::Greyed), vec![cancel, ok("Delete")])
            }
            Dialog::Confirm { delete: true, name, .. } => {
                (format!("Delete the tool '{name}'?"), Some(Never::Greyed), vec![cancel, ok("Delete")])
            }
            Dialog::Confirm { name, .. } => (
                format!("Put the tool '{name}' back to its default settings?"),
                Some(Never::Greyed),
                vec![cancel, ok("OK")],
            ),
            Dialog::TurnAsk(_) => (TURN_TEXT.to_owned(), Some(Never::Greyed), vec![cancel, ok("OK")]),
            Dialog::DeleteGroupAsk(name) => (delete_group_text(name), None, vec![cancel, ok("OK")]),
            Dialog::AutoDelete { words, .. } | Dialog::CompAsk { words, .. } => {
                (words.clone(), None, vec![cancel, ok("OK")])
            }
            Dialog::RevertAsk => (REVERT_TEXT.to_owned(), None, vec![("No", Action::DialogCancel, false), ok("Yes")]),
            Dialog::SaveElsewhere { why, .. } | Dialog::WorkAsk { why, .. } => {
                (why.clone(), None, vec![cancel, ok("OK")])
            }
            Dialog::ChangedOutside { why, work } => {
                let [elsewhere, over, cancel] = changed_buttons(*work);
                (why.clone(), None, vec![over, cancel, elsewhere])
            }
            Dialog::PrintSizeAsk => (PRINT_SIZE_LINES.join(" "), None, vec![cancel, ok("OK")]),
            Dialog::LapseOff(n) => (super::lapse::off_text(*n), None, super::lapse::OFF_BUTTONS.to_vec()),
            Dialog::MergeMaskAsk => {
                let [apply, keep, cancel] = MERGE_MASK_BUTTONS;
                (MERGE_MASK_TEXT.to_owned(), None, vec![keep, cancel, apply])
            }
            _ => return None,
        })
    }

    /// Its size in the tablet app (`tablet`) or the desktop app's (see [`Dialog::size`]): the New
    /// dialog is shorter on the tablet ([`TABLET_NEW_HEIGHT`]).
    pub(crate) fn size_on(&self, tablet: bool) -> (f32, f32) {
        match self {
            Dialog::NewCanvas(_) if tablet => (NEW_SIZE.0, TABLET_NEW_HEIGHT),
            // the tablet's save question as wide as its line needs, as measured; its other questions
            // the same message box
            Dialog::SavePrompt { name, .. } if tablet => tablet_ask_size(&prompt_text(name)),
            _ => match self.tablet_question() {
                Some((line, ..)) if tablet => tablet_ask_size(&line),
                _ => self.size(),
            },
        }
    }

    /// Its size, units (its title bar included).
    pub(crate) fn size(&self) -> (f32, f32) {
        match self {
            Dialog::Anim(d) => d.size(),
            Dialog::NewCanvas(n) if n.animation.is_some() => super::animation::NEW_ANIMATION_SIZE,
            Dialog::NewCanvas(_) => NEW_SIZE,
            Dialog::Story(d) => d.size(),
            // measured: 1124 x 763 px at 150 % (its title bar included)
            Dialog::Preferences { .. } => (1124.0 / 1.5, 763.0 / 1.5),
            // measured: 459 × 164 px at 150 % (its title bar included) with a seven-letter name, 564 wide
            // with a longer line: the line's width between its margins, never under the narrower box
            Dialog::SavePrompt { name, .. } => {
                let text = super::build::text_width(&prompt_text(name), TEXT);
                ((PROMPT_TEXT_X + text + PROMPT_PAD).max(459.0 / 1.5), 164.0 / 1.5)
            }
            // measured: 536 × 162 px at 150 % (two lines), wider for a longer line
            Dialog::QuitAsk { count } => {
                let text = super::build::text_width(&quit_text(*count).0, TEXT);
                ((PROMPT_TEXT_X + text + PROMPT_PAD).max(536.0 / 1.5), 162.0 / 1.5)
            }
            // measured: 364 × 136 and 364 × 156
            Dialog::Selection(c) if c.shrink => (364.0, 156.0),
            Dialog::Selection(_) => (364.0, 136.0),
            // GUESS (not measured): the Expand dialog's width, a row more for each setting
            Dialog::Outline(_) => (420.0, 256.0),
            Dialog::OutputCurve(_) => super::output_curve::SIZE,
            Dialog::BlurBorder(..) => BLUR_SIZE,
            Dialog::Adjust(a) => a.kind.size(),
            Dialog::Working(_) => super::working::SIZE,
            Dialog::About => (380.0, 150.0),
            // a long line (what an import tells) gets a wider box, up to a screen's worth
            Dialog::Message(m) => {
                let text = super::build::text_width(m, TEXT);
                ((PROMPT_TEXT_X + text + PROMPT_PAD).clamp(380.0, 900.0), 150.0)
            }
            Dialog::Licences => super::licences_dialog::SIZE,
            // measured: 711 × 324, 474 × 174 (delete), 566 × 174 (reset) px at 150 %
            Dialog::ToolProps(_) => (474.0, 216.0),
            Dialog::Confirm { delete: true, .. } => (316.0, 116.0),
            Dialog::Confirm { .. } => (377.3, 116.0),
            // measured: 571 × 494 px at 150 %
            Dialog::ColourSets(_) => (571.0 / 1.5, 494.0 / 1.5),
            Dialog::Workspace(d) => d.size(),
            // measured: 681 × 227 px at 150 %
            Dialog::FrameFolder(_) => (681.0 / 1.5, 227.0 / 1.5),
            // measured: 486 × 257 px at 150 %
            Dialog::Perspective { .. } => (486.0 / 1.5, 257.0 / 1.5),
            // measured: 591 x 257 px at 150 %
            Dialog::ColourGamut(_) => (591.0 / 1.5, 257.0 / 1.5),
            Dialog::LinesTones(_) => super::linetone::SIZE,
            // measured on the tablet (2.5 px a unit): 1226 x 1323 px with its title bar and frame
            Dialog::BarSettings(_) => (super::bar_settings::SIZE.0 / 2.5, super::bar_settings::SIZE.1 / 2.5),
            // measured: about 471 × 377 and 621 × 294 px at 150 % (their frames included)
            Dialog::Resolution(_) => (471.0 / 1.5, 377.0 / 1.5),
            Dialog::CanvasSize(_) => (621.0 / 1.5, 294.0 / 1.5),
            // measured: 909 x 288 px at 150 % by its window
            Dialog::DisplayResolution(_) => (909.0 / 1.5, 288.0 / 1.5),
            // measured: 801 × 294 px at 150 %
            Dialog::DivideEqually(_) => (801.0 / 1.5, 294.0 / 1.5),
            // measured: 689 x 444 px at 150 % (its frame and title bar included)
            Dialog::GridSettings(_) => (689.0 / 1.5, 444.0 / 1.5),
            // measured: 626 × 164 px at 150 %
            // (Revert's question: ours, the same box)
            // measured: 471 x 155 px at 150 % by its window (no icon in it)
            Dialog::PrintSizeAsk => (471.0 / 1.5, 155.0 / 1.5),
            // measured on the tablet (2.5 px a unit): 783 x 269 px with its title bar and frame
            Dialog::DeleteLayerAsk { .. } => (DELETE_ASK.0 / 2.5, DELETE_ASK.1 / 2.5),
            Dialog::TurnAsk(_) => (626.0 / 1.5, 164.0 / 1.5),
            // measured: 825 × 164 px at 150 % around its one line (82 px before it, 18 after); ours, not
            // measured: never under the save prompt's narrower box
            Dialog::RevertAsk => {
                let text = super::build::text_width(REVERT_TEXT, TEXT);
                ((PROMPT_TEXT_X + text + PROMPT_PAD).max(459.0 / 1.5), 164.0 / 1.5)
            }
            // (ours: the same box)
            Dialog::SaveElsewhere { why, .. } | Dialog::WorkAsk { why, .. } | Dialog::ChangedOutside { why, .. } => {
                let text = super::build::text_width(why, TEXT);
                ((PROMPT_TEXT_X + text + PROMPT_PAD).max(459.0 / 1.5), 164.0 / 1.5)
            }
            Dialog::MergeMaskAsk => {
                let text = super::build::text_width(MERGE_MASK_TEXT, TEXT);
                ((PROMPT_TEXT_X + text + PROMPT_PAD).max(459.0 / 1.5), 164.0 / 1.5)
            }
            // measured: 726 × 150 px at 150 %
            Dialog::ExportTools { .. } => (726.0 / 1.5, 150.0 / 1.5),
            // measured: 840 x 1096 px at 150 % (a PDF's: no preview, no transparency)
            Dialog::ExportSettings(x) if x.kind == FileKind::Pdf => (560.0, 1096.0 / 1.5),
            // measured: 840 x 1220 px at 150 % (PNG's; the other formats' blocks added)
            Dialog::ExportSettings(x) => (560.0, 813.0 + x.block()),
            // measured: 849 x 1004, 906 x 323 and 916 x 644 px at 150 %
            Dialog::BatchExport(_) => (849.0 / 1.5, 1004.0 / 1.5),
            Dialog::PdfInfo(_) => (906.0 / 1.5, 323.0 / 1.5),
            Dialog::ExportPreview(_) => (916.0 / 1.5, 644.0 / 1.5),
            // measured: 839 x 549 px at 150 % (its title bar and 3 px frame included)
            Dialog::ColourPick(_) => (839.0 / 1.5, 549.0 / 1.5),
            // measured: 680 x 394 px at 150 %
            // measured: 554 x 347 px at 150 %
            Dialog::ConvertLayer(c) if c.vector_open.is_some() => (554.0 / 1.5, 347.0 / 1.5),
            Dialog::ConvertLayer(_) => (680.0 / 1.5, 394.0 / 1.5),
            // measured: 564 × 153 px at 150 % (its frame and title bar included)
            Dialog::LayerName(_) => (564.0 / 1.5, 153.0 / 1.5),
            // measured: 561 x 137 px at 150 % (its frame and title bar included)
            Dialog::ColourName(_) => (561.0 / 1.5, 137.0 / 1.5),
            // GUESS (not measured): Change Layer Name's, a row taller for the characters it reads
            Dialog::Reading { .. } => (564.0 / 1.5, 153.0 / 1.5 + 30.0),
            // GUESS (not measured): the layer name's box (the reference's renaming dialogs share one
            // layout, a name field with OK over Cancel)
            Dialog::GroupName(_) | Dialog::AutoSet { .. } => (564.0 / 1.5, 153.0 / 1.5),
            // GUESS: the canvas turn's question box, as wide as its line needs
            Dialog::DeleteGroupAsk(name) => ask_size(&delete_group_text(name)),
            Dialog::AutoDelete { words, .. } | Dialog::CompAsk { words, .. } => ask_size(words),
            Dialog::RegisterMaterial(_) => super::tool_materials::REGISTER_SIZE,
            Dialog::AddTool(_) => super::tool_materials::ADD_SIZE,
            Dialog::ModifierKeys(_) => super::modifier_keys::SIZE,
            Dialog::Shortcuts(_) => super::shortcut_settings::SIZE,
            Dialog::AddDefault(_) => super::tool_materials::DEFAULT_SIZE,
            Dialog::LapseExport(_) => super::lapse::SIZE,
            Dialog::LapseMaking(_) => super::lapse::MAKING_SIZE,
            Dialog::LapseOff(n) => ask_size(&super::lapse::off_text(*n)),
            Dialog::Foil(d) => d.size,
        }
    }

    /// Where the dialog stands in `area`: centred, `lift` units higher (the desktop's: centred on the
    /// window with its title bar, measured 18 px above the middle of the area under the title bar at
    /// 150 %; the tablet's none, see [`super::Ui::dialog_lift`]), never above the area.
    pub fn rect_in(&self, area: R, lift: f32) -> R {
        self.rect_on(area, lift, false)
    }

    /// [`Dialog::rect_in`] in the tablet app (`tablet`) or the desktop app's.
    pub fn rect_on(&self, area: R, lift: f32, tablet: bool) -> R {
        let (w, h) = match self {
            Dialog::Preferences { .. } if tablet && prefs_narrow(area.w) => PREFS_NARROW,
            // (a line longer than the box goes on under it, the box as much taller)
            Dialog::Message(m) => {
                let (w, h) = self.size();
                let w = w.min(area.w);
                (w, h + (message_lines(m, w, tablet).len() - 1) as f32 * LINE)
            }
            _ => self.size_on(tablet),
        };
        let r = area.centred(w.min(area.w), h.min(area.h));
        // the tablet app's message boxes (measured, the Delete question and the save question,
        // upright and in landscape): centred across on whole pixels, their top a third of the way
        // down the room left under them (829 px upright: 98 + (2462 - 269) / 3; 509 in landscape)
        let message = matches!(self, Dialog::DeleteLayerAsk { .. } | Dialog::SavePrompt { .. });
        if tablet && (message || self.tablet_question().is_some()) {
            let l = super::layout::DEVICE_LINE;
            let x = area.x + ((area.w - r.w).max(0.0) / 2.0 / l + 1e-3).floor() * l;
            let y = area.y + ((area.h - r.h).max(0.0) / 3.0 / l + 1e-3).floor() * l;
            return R::new(x, y, r.w, r.h);
        }
        // Command Bar Settings (measured in landscape: 667 x 187 px on the screen, 2.5 px a unit):
        // centred under the status bar on whole pixels
        if tablet && matches!(self, Dialog::BarSettings(_)) {
            let l = super::layout::DEVICE_LINE;
            let x = area.x + ((area.w - r.w).max(0.0) / 2.0 / l + 1e-3).floor() * l;
            let y = area.y + ((area.h - r.h).max(0.0) / 2.0 / l + 1e-3).floor() * l;
            return R::new(x, y, r.w, r.h);
        }
        R::new(r.x, (r.y - lift).max(area.y), r.w, r.h)
    }

    /// Draws the dialog in `area` (see [`Dialog::rect_on`]), over a hold on everything else; `tablet`:
    /// framed and laid out as the tablet app's ([`TABLET_FRAME`]).
    pub fn draw(&self, out: &mut Out, area: R, lift: f32, th: &Theme, field: Option<FieldId>, tablet: bool) {
        out.hit(area, Hit::Block);
        let r = self.rect_on(area, lift, tablet);
        if let Dialog::SavePrompt { name, .. } = self {
            if tablet {
                let buttons = [
                    ("Do Not Save", Action::DialogDiscard, false),
                    ("Cancel", Action::DialogCancel, false),
                    ("Save", Action::DialogOk, true),
                ];
                tablet_ask(out, r, &prompt_text(name), None, &buttons, th);
            } else {
                save_prompt(out, r, name, th);
            }
            return;
        }
        if let Dialog::QuitAsk { count } = self {
            quit_prompt(out, r, *count, th);
            return;
        }
        if tablet && let Some((line, never, buttons)) = self.tablet_question() {
            tablet_ask(out, r, &line, never, &buttons, th);
            return;
        }
        if let Dialog::Confirm { delete, name, several } = self {
            confirm(out, r, *delete, name, several.len(), th);
            return;
        }
        if let Dialog::ExportSettings(x) = self {
            export_settings(out, r, x, th, field);
            return;
        }
        if let Dialog::Anim(d) = self {
            d.draw(out, r, th, field);
            return;
        }
        if let Dialog::NewCanvas(n) = self {
            match &n.animation {
                Some(w) => super::animation::draw_new(out, r, n, w, th, field),
                None => new_canvas(out, r, n, th, field, tablet),
            }
            // Add to presets and the questions over it
            super::new_presets::draw_page(out, area, r, n, th, field, tablet);
            if let Some((line, buttons)) = n.preset_question() {
                out.hit(area, Hit::Block);
                let q = question_rect(area, lift, &line, tablet, buttons.len());
                if tablet {
                    tablet_ask(out, q, &line, None, &buttons, th);
                } else {
                    // (the desktop's default first, as its save prompt's)
                    let mut buttons = buttons;
                    buttons.reverse();
                    prompt_buttons(out, q, &line, &buttons, th);
                }
            }
            return;
        }
        if let Dialog::Preferences { theme, kind, size, scaling, page, live } = self {
            preferences(out, r, (*theme, *kind, *size, *scaling, *page), live, th, None, field);
            return;
        }
        if let Dialog::BatchExport(b) = self {
            super::batch::batch(out, r, b, th, field);
            return;
        }
        if let Dialog::Story(d) = self {
            d.draw(out, r, th, field);
            return;
        }
        if let Dialog::PdfInfo(p) = self {
            super::batch::pdf(out, r, p, th, field);
            return;
        }
        if let Dialog::TurnAsk(_) = self {
            ask(out, r, th, TURN_TEXT, true, false);
            return;
        }
        if let Dialog::LapseOff(n) = self {
            // (the desktop's default first)
            let [cancel, off] = super::lapse::OFF_BUTTONS;
            prompt_buttons(out, r, &super::lapse::off_text(*n), &[off, cancel], th);
            return;
        }
        if let Dialog::DeleteGroupAsk(name) = self {
            ask(out, r, th, &delete_group_text(name), false, false);
            return;
        }
        if let Dialog::AutoDelete { words, .. } | Dialog::CompAsk { words, .. } = self {
            ask(out, r, th, words, false, false);
            return;
        }
        if let Dialog::RevertAsk = self {
            ask(out, r, th, REVERT_TEXT, false, true);
            return;
        }
        if let Dialog::SaveElsewhere { why, .. } | Dialog::WorkAsk { why, .. } = self {
            ask(out, r, th, why, false, false);
            return;
        }
        if let Dialog::ChangedOutside { why, work } = self {
            prompt_buttons(out, r, why, &changed_buttons(*work), th);
            return;
        }
        if let Dialog::MergeMaskAsk = self {
            prompt_buttons(out, r, MERGE_MASK_TEXT, &MERGE_MASK_BUTTONS, th);
            return;
        }
        if let Dialog::DeleteLayerAsk { never } = self {
            delete_layer_ask(out, r, *never, th);
            return;
        }
        if let Dialog::PrintSizeAsk = self {
            // two lines of our own: what is missing, and whether to set it now
            ask_plain(out, r, th, PRINT_SIZE_LINES);
            return;
        }
        if let Dialog::ToolProps(t) = self {
            tool_props(out, r, t, self.title(), th, field);
            return;
        }
        if let Dialog::Workspace(d) = self {
            d.draw(out, r, th, field);
            return;
        }
        if let Dialog::ColourSets(d) = self {
            colour_sets(out, r, d, th, field);
            return;
        }
        if let Dialog::ColourPick(c) = self {
            // (its pictures are asked for where the frame is built)
            let shown = PickShown { pictures: [0; 5], set: &[], set_name: "", history: &[] };
            colour_pick(out, area, lift, c, th, field, &shown);
            return;
        }
        if let Dialog::LinesTones(d) = self {
            super::linetone::draw(out, r, d, th, field);
            return;
        }
        if let Dialog::OutputCurve(c) = self {
            super::output_curve::draw_popup(out, area, r, c, th);
            return;
        }
        if let Dialog::ModifierKeys(m) = self {
            super::modifier_keys::draw(out, r, m, th, None);
            return;
        }
        if let Dialog::Licences = self {
            super::licences_dialog::draw(out, r, th, None);
            return;
        }
        if let Dialog::ColourGamut(g) = self {
            colour_gamut(out, area, r, g, th, field);
            return;
        }
        if let Dialog::Adjust(a) = self {
            a.draw(out, area, lift, th, field);
            return;
        }
        if let Dialog::Working(w) = self {
            w.draw(out, r, th);
            return;
        }
        // a soft shadow, the frame, its title bar
        out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
        out.rect(r, th.bar);
        out.outline(r, th.menu_rim, if tablet { TABLET_FRAME } else { 1.0 }, 0.0);
        let (title, body) = r.split_top(24.0);
        out.rect(title, th.header);
        out.system_words(title, self.title(), TEXT, th.text_dim, Align::Centre);
        let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
        out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
        out.hit(close, Hit::Act(Action::DialogCancel));
        let body = body.inset(14.0);
        let button = |out: &mut Out, r: R, label: &str, action: Action, chosen: bool| {
            out.round(r, if chosen { th.chosen } else { th.field }, 2.0);
            out.text(r, label, TEXT, th.text, Align::Centre);
            out.hit(r, Hit::Act(action));
        };
        let value_box = |out: &mut Out, r: R, text: String, id: FieldId| {
            out.rect(r, th.list);
            out.outline(r, th.splitter, 1.0, 0.0);
            if field != Some(id) {
                out.text(R::new(r.x + 5.0, r.y, r.w - 8.0, r.h), text, TEXT, th.text, Align::Left);
            }
            out.hit(r, Hit::Field(id));
        };
        let dropdown = |out: &mut Out, r: R, text: String, id: ChoiceId| {
            out.round(r, th.field, 2.0);
            out.text(R::new(r.x, r.y, r.w - 18.0, r.h), text, TEXT, th.text, Align::Centre);
            out.icon(R::new(r.right() - 20.0, r.y, 18.0, r.h), super::icons::Icon::ChevronDown, 14.0, th.icon);
            out.hit(r, Hit::Choice(id));
        };
        let checkbox = |out: &mut Out, x: f32, y: f32, on: bool, label: &str, id: ToggleId| {
            let b = R::new(x, y, 16.0, 16.0);
            out.rect(b, th.list);
            out.outline(b, th.separator, 1.0, 0.0);
            if on {
                out.icon(b, super::icons::Icon::Check, 14.0, th.text);
            }
            out.text(R::new(x + 22.0, y - 2.0, 220.0, 20.0), label, TEXT, th.text, Align::Left);
            out.hit(R::new(x, y - 2.0, 22.0 + super::build::text_width(label, TEXT) + 4.0, 20.0), Hit::Toggle(id));
        };
        let label = |out: &mut Out, r: R, text: &str| out.text(r, text, TEXT, th.text, Align::Right);
        match self {
            Dialog::BlurBorder(w, unit, popup) => {
                // read: its resource's rectangles (the label's alignment ours)
                let at = |q: [f32; 4]| R::new(r.x + q[0], r.y + q[1], q[2], q[3]);
                button(out, at(BLUR_OK), "OK", Action::DialogOk, true);
                button(out, at(BLUR_CANCEL), "Cancel", Action::DialogCancel, false);
                label(out, at(BLUR_LABEL), "Strength");
                value_box(out, at(BLUR_FIELD), width_text(*w, true, *unit), FieldId::DialogAmount);
                // the slider's button (measured on Expand's: a bare ">")
                let pop = at(BLUR_POPUP);
                out.icon(pop, super::icons::Icon::ChevronRight, 12.0, th.icon);
                out.hit(pop, Hit::Toggle(ToggleId::WidthPopup));
                out.text(at(BLUR_UNIT), unit.name(), TEXT, th.text, Align::Left);
                width_popup(out, r, *popup, self.width_place(), th);
            }
            // drawn as a popup before the frame (see `draw`)
            Dialog::OutputCurve(_) => {}
            // drawn above (its own form)
            Dialog::Anim(_) => {}
            Dialog::Selection(c) => {
                // read: their resources' rectangles (measured so on Expand's dialog)
                let l = if c.shrink { SHRINK_LAYOUT } else { EXPAND_LAYOUT };
                let at = |q: [f32; 4]| R::new(r.x + q[0], r.y + q[1], q[2], q[3]);
                button(out, at(l.ok), "OK", Action::DialogOk, true);
                button(out, at(l.cancel), "Cancel", Action::DialogCancel, false);
                let (width, kind) = if c.shrink {
                    ("Shrinking width:", "Shrinking type:")
                } else {
                    ("Expansion width:", "Expansion type:")
                };
                label(out, at(l.label), width);
                value_box(out, at(l.field), width_text(c.width, false, c.unit), FieldId::DialogAmount);
                // the slider's button (measured: a bare ">")
                out.icon(at(l.popup), super::icons::Icon::ChevronRight, 12.0, th.icon);
                out.hit(at(l.popup), Hit::Toggle(ToggleId::WidthPopup));
                out.text(at(l.unit), c.unit.name(), TEXT, th.text, Align::Left);
                label(out, at(l.kind), kind);
                for (q, (icon, round)) in l
                    .corners
                    .into_iter()
                    .zip([(super::icons::Icon::CornerSquare, false), (super::icons::Icon::CornerRound, true)])
                {
                    let b = at(q);
                    if c.round == round {
                        out.rect(b, th.chosen);
                    }
                    out.icon(b, icon, 22.0, th.icon);
                    out.hit(b, Hit::Toggle(ToggleId::DialogRound(round)));
                }
                if let Some(q) = l.edge {
                    let b = at(q);
                    checkbox(out, b.x, b.y, c.at_edge, "Shrink at edge of canvas", ToggleId::DialogEdge);
                }
                width_popup(out, r, c.popup, self.width_place(), th);
            }
            Dialog::Outline(o) => {
                // GUESS (not measured): the Expand dialog's rows, the three places stacked
                use craftstudiopaint_engine::selection::BorderPlace;
                let (buttons, form) = body.split_right(96.0);
                button(out, R::new(buttons.x + 8.0, buttons.y, 80.0, 26.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 8.0, buttons.y + 32.0, 80.0, 26.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                label(out, R::new(form.x, form.y, 116.0, 24.0), "Line width:");
                value_box(
                    out,
                    R::new(form.x + 124.0, form.y, 64.0, 24.0),
                    format!("{}", o.width),
                    FieldId::DialogAmount,
                );
                out.text(R::new(form.x + 196.0, form.y, 30.0, 24.0), "px", TEXT, th.text, Align::Left);
                label(out, R::new(form.x, form.y + 34.0, 116.0, 24.0), "Border type:");
                for (i, (place, name)) in BorderPlace::ALL.into_iter().zip(BorderPlace::NAMES).enumerate() {
                    let b = R::new(form.x + 124.0, form.y + 34.0 + i as f32 * 24.0, 160.0, 22.0);
                    out.round(b, if o.place == place { th.chosen } else { th.field }, 2.0);
                    out.text(b, name, TEXT, th.text, Align::Centre);
                    out.hit(b, Hit::Toggle(ToggleId::DialogPlace(i as u8)));
                }
                label(out, R::new(form.x, form.y + 116.0, 116.0, 24.0), "Expansion type:");
                for (i, (icon, round)) in
                    [(super::icons::Icon::CornerSquare, false), (super::icons::Icon::CornerRound, true)]
                        .into_iter()
                        .enumerate()
                {
                    let b = R::new(form.x + 124.0 + i as f32 * 48.0, form.y + 108.0, 40.0, 40.0);
                    if o.round == round {
                        out.rect(b, th.chosen);
                    }
                    out.icon(b, icon, 22.0, th.icon);
                    out.hit(b, Hit::Toggle(ToggleId::DialogRound(round)));
                }
                checkbox(out, form.x, form.y + 160.0, o.smooth, "Anti-aliasing", ToggleId::DialogSmooth);
                checkbox(out, form.x, form.y + 184.0, o.at_edge, "Draw on canvas edge", ToggleId::DialogEdge);
            }
            Dialog::LapseExport(x) => super::lapse::draw(out, body, x, th),
            Dialog::LapseMaking(percent) => super::lapse::draw_making(out, body, *percent, th),
            Dialog::Foil(d) => super::foil::draw(out, body, d, th),
            Dialog::FrameFolder(f) => {
                // measured: the name's box, Draw border, Line width with "px", Anti-aliasing; OK
                // and Cancel at the right
                let (buttons, form) = body.split_right(96.0);
                button(out, R::new(buttons.x + 8.0, buttons.y, 80.0, 26.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 8.0, buttons.y + 32.0, 80.0, 26.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                label(out, R::new(form.x, form.y, 100.0, 24.0), "Name:");
                value_box(out, R::new(form.x + 108.0, form.y, 200.0, 24.0), f.name.clone(), FieldId::DialogName);
                checkbox(out, form.x + 8.0, form.y + 36.0, f.draw, "Draw border", ToggleId::FrameDraw);
                label(out, R::new(form.x + 100.0, form.y + 34.0, 100.0, 24.0), "Line width:");
                value_box(
                    out,
                    R::new(form.x + 208.0, form.y + 34.0, 64.0, 24.0),
                    format!("{:.2}", f.width),
                    FieldId::DialogAmount,
                );
                out.text(R::new(form.x + 292.0, form.y + 34.0, 30.0, 24.0), "px", TEXT, th.text, Align::Left);
                label(out, R::new(form.x + 100.0, form.y + 68.0, 100.0, 24.0), "Anti-aliasing:");
                let aa = R::new(form.x + 208.0, form.y + 68.0, 80.0, 24.0);
                out.rect(aa, th.list);
                out.text(aa.inset(4.0), "None", TEXT, th.text_disabled, Align::Left);
            }
            Dialog::ConvertLayer(c) if c.vector_open.is_some() => {
                // measured: the widest line (px) and the correction with their arrows, all in black,
                // white included, anti-aliasing, the density threshold; OK and Cancel at the right
                let v = c.vector_open.unwrap_or_default();
                let (buttons, form) = body.split_right(90.0);
                button(out, R::new(buttons.x + 4.0, buttons.y + 4.0, 80.0, 22.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 4.0, buttons.y + 34.0, 80.0, 22.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                let (lx, cx) = (form.x, form.x + 134.0);
                let row = |i: f32| form.y + 6.0 + i * 30.0;
                let number = |out: &mut Out, i: f32, name: &str, k: u8, unit: Option<&str>, n: f32| {
                    label(out, R::new(lx, row(i), 130.0, 22.0), name);
                    value_box(out, R::new(cx, row(i), 64.0, 22.0), format!("{n}"), FieldId::Adjust(k));
                    let more = R::new(cx + 68.0, row(i) + 3.0, 16.0, 16.0);
                    out.icon(more, super::icons::Icon::ChevronRight, 11.0, th.icon);
                    if let Some(u) = unit {
                        out.text(R::new(cx + 88.0, row(i), 30.0, 22.0), u, TEXT, th.text, Align::Left);
                    }
                };
                number(out, 0.0, "Maximum line width:", 0, Some("px"), v.max_width);
                number(out, 1.0, "Correction(S):", 1, None, v.correction);
                checkbox(out, form.x - 2.0, row(2.0) + 4.0, v.black, "Export all in black", ToggleId::ConvertBlack);
                checkbox(
                    out,
                    form.x - 2.0,
                    row(3.0) + 4.0,
                    v.include_white,
                    "Include white in conversion",
                    ToggleId::ConvertWhite,
                );
                label(out, R::new(lx, row(4.0) + 4.0, 130.0, 22.0), "Anti-aliasing:");
                dropdown(
                    out,
                    R::new(cx, row(4.0) + 4.0, 100.0, 22.0),
                    VECTOR_AA_NAMES.get(usize::from(v.anti_aliasing)).copied().unwrap_or("None").to_owned(),
                    ChoiceId::AdjustList(VECTOR_AA_LIST),
                );
                number(out, 5.0 + 4.0 / 30.0, "Density threshold:", 2, None, v.threshold);
            }
            // GUESS: laid out as Change Layer Name (measured)
            Dialog::GroupName(name) | Dialog::AutoSet { name, .. } => {
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
                out.text(at(12.0, 51.0, 80.0, 38.0), "Name:", TEXT, th.text, Align::Right);
                value_box(out, at(101.0, 51.0, 300.0, 38.0), name.clone(), FieldId::DialogName);
                button(out, at(423.0, 51.0, 120.0, 38.0), "OK", Action::DialogOk, true);
                button(out, at(423.0, 96.0, 120.0, 38.0), "Cancel", Action::DialogCancel, false);
            }
            // GUESS (no facts on its look): the name, where it goes (our one folder), OK over Cancel
            Dialog::RegisterMaterial(m) => {
                let (buttons, form) = body.split_right(96.0);
                button(out, R::new(buttons.x + 8.0, buttons.y, 80.0, 25.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 8.0, buttons.y + 31.0, 80.0, 25.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                let (lw, x) = (104.0, form.x + 108.0);
                label(out, R::new(form.x, form.y, lw, 25.0), "Material name:");
                value_box(out, R::new(x, form.y, form.right() - x - 6.0, 25.0), m.name.clone(), FieldId::DialogName);
                label(out, R::new(form.x, form.y + 36.0, lw, 25.0), "Save location:");
                let list = R::new(x, form.y + 36.0, form.right() - x - 6.0, form.bottom() - form.y - 36.0);
                out.rect(list, th.list);
                out.outline(list, th.splitter, 1.0, 0.0);
                let line = R::new(list.x + 1.0, list.y + 1.0, list.w - 2.0, super::tool_materials::ROW - 2.0);
                out.rect(line, th.chosen_row);
                let words = R::new(line.x + 6.0, line.y, line.w - 12.0, line.h);
                // a picture: the material palette's folder it goes to
                let folder = m.picture.as_deref().unwrap_or(super::tool_materials::FOLDER);
                out.text(words, folder, TEXT, th.text, Align::Left);
            }
            // GUESS (no facts on its look): the tool materials' list, Add to palette (lit with one
            // chosen) and Cancel under it
            Dialog::AddTool(a) => {
                let (foot, list) = body.split_bottom(36.0);
                out.rect(list, th.list);
                out.outline(list, th.splitter, 1.0, 0.0);
                out.clip(list);
                if a.names.is_empty() {
                    let none = R::new(list.x + 8.0, list.y + 2.0, list.w - 16.0, super::tool_materials::ROW);
                    out.text(none, "No tool materials", TEXT, th.text_disabled, Align::Left);
                }
                for (i, name) in a.names.iter().enumerate() {
                    let row = R::new(
                        list.x + 1.0,
                        list.y + 1.0 + i as f32 * super::tool_materials::ROW,
                        list.w - 2.0,
                        super::tool_materials::ROW - 1.0,
                    );
                    if row.y > list.bottom() {
                        break;
                    }
                    if a.chosen == Some(i) {
                        out.rect(row, th.chosen_row);
                    }
                    out.text(R::new(row.x + 8.0, row.y, row.w - 16.0, row.h), name.clone(), TEXT, th.text, Align::Left);
                    if let Ok(i) = u8::try_from(i) {
                        out.hit(row, Hit::Act(Action::ToolMaterial(i)));
                    }
                }
                out.unclip();
                let by = foot.y + 10.0;
                let cancel = R::new(foot.right() - 80.0, by, 80.0, 25.0);
                let add = R::new(cancel.x - 8.0 - 110.0, by, 110.0, 25.0);
                if a.chosen.is_some_and(|i| i < a.names.len()) {
                    button(out, add, "Add to palette", Action::DialogOk, true);
                } else {
                    out.round(add, th.field, 2.0);
                    out.text(add, "Add to palette", TEXT, th.text_disabled, Align::Centre);
                }
                button(out, cancel, "Cancel", Action::DialogCancel, false);
            }
            // GUESS (no facts on its look): the tool in hand's default groups in a list, the group's
            // sub tools under it, OK (lit with one chosen) and Cancel
            Dialog::AddDefault(a) => {
                let (foot, rest) = body.split_bottom(36.0);
                label(out, R::new(rest.x, rest.y, 80.0, 24.0), "Tool group:");
                let shown = a.groups.get(a.group).map_or(String::new(), |g| g.0.clone());
                dropdown(
                    out,
                    R::new(rest.x + 88.0, rest.y, rest.w - 88.0, 24.0),
                    shown,
                    ChoiceId::AdjustList(super::tool_materials::DEFAULT_GROUP_LIST),
                );
                let list = R::new(rest.x, rest.y + 34.0, rest.w, rest.h - 34.0);
                out.rect(list, th.list);
                out.outline(list, th.splitter, 1.0, 0.0);
                out.clip(list);
                for (i, name) in a.names().iter().enumerate() {
                    let row = R::new(list.x + 1.0, list.y + 1.0 + i as f32 * 24.0, list.w - 2.0, 23.0);
                    if row.y > list.bottom() {
                        break;
                    }
                    if a.chosen == Some(i) {
                        out.rect(row, th.chosen_row);
                    }
                    out.text(R::new(row.x + 8.0, row.y, row.w - 16.0, row.h), name.clone(), TEXT, th.text, Align::Left);
                    if let Ok(i) = u8::try_from(i) {
                        out.hit(row, Hit::Act(Action::DefaultSubTool(i)));
                    }
                }
                out.unclip();
                let by = foot.y + 10.0;
                let cancel = R::new(foot.right() - 80.0, by, 80.0, 25.0);
                let ok = R::new(cancel.x - 8.0 - 80.0, by, 80.0, 25.0);
                if a.chosen.is_some_and(|i| i < a.names().len()) {
                    button(out, ok, "OK", Action::DialogOk, true);
                } else {
                    out.round(ok, th.field, 2.0);
                    out.text(ok, "OK", TEXT, th.text_disabled, Align::Centre);
                }
                button(out, cancel, "Cancel", Action::DialogCancel, false);
            }
            Dialog::LayerName(name) => {
                // measured (px at 150 % from the window's top left): the field 300 × 38 at (101, 51)
                // with "Name:" before it; OK 120 × 38 at (423, 51), Cancel under it at (423, 96)
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
                let field_box = at(101.0, 51.0, 300.0, 38.0);
                out.text(at(12.0, 51.0, 80.0, 38.0), "Name:", TEXT, th.text, Align::Right);
                value_box(out, field_box, name.clone(), FieldId::DialogName);
                button(out, at(423.0, 51.0, 120.0, 38.0), "OK", Action::DialogOk, true);
                button(out, at(423.0, 96.0, 120.0, 38.0), "Cancel", Action::DialogCancel, false);
            }
            Dialog::Reading { target, text } => {
                // GUESS (not measured): laid out as Change Layer Name, the characters it reads over
                // the field, Delete under Cancel
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
                out.text(at(2.0, 51.0, 150.0, 38.0), "Target string:", TEXT, th.text, Align::Right);
                out.text(at(160.0, 51.0, 240.0, 38.0), target.clone(), TEXT, th.text, Align::Left);
                out.text(at(2.0, 96.0, 150.0, 38.0), "Reading string:", TEXT, th.text, Align::Right);
                value_box(out, at(160.0, 96.0, 240.0, 38.0), text.clone(), FieldId::DialogName);
                button(out, at(423.0, 51.0, 120.0, 38.0), "OK", Action::DialogOk, true);
                button(out, at(423.0, 96.0, 120.0, 38.0), "Cancel", Action::DialogCancel, false);
                button(out, at(423.0, 141.0, 120.0, 38.0), "Delete", Action::ReadingDelete, false);
            }
            Dialog::ColourName(name) => {
                // measured (px at 150 % from the window's top left): "Name:" around (67, 70), the field
                // from 101 to 401 across and 52 to 89 down; OK from 423 to 543 across and 52 to 82
                // down, Cancel under it from 90 to 119
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
                out.text(at(27.0, 51.0, 80.0, 38.0), "Name:", TEXT, th.text, Align::Centre);
                value_box(out, at(101.0, 52.0, 300.0, 37.0), name.clone(), FieldId::DialogName);
                button(out, at(423.0, 52.0, 120.0, 30.0), "OK", Action::DialogOk, true);
                button(out, at(423.0, 90.0, 120.0, 29.0), "Cancel", Action::DialogCancel, false);
            }
            Dialog::ConvertLayer(c) => {
                // measured: Name, Type, Expression color, Blending Mode, Vector settings (greyed
                // unless a vector layer), Keep original layer; OK and Cancel at the right
                let (buttons, form) = body.split_right(90.0);
                button(out, R::new(buttons.x + 4.0, buttons.y + 4.0, 80.0, 22.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 4.0, buttons.y + 34.0, 80.0, 22.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                let (lx, cx, cw) = (form.x, form.x + 122.0, 184.0);
                let row = |i: f32| form.y + 6.0 + i * 35.0;
                label(out, R::new(lx, row(0.0), 116.0, 22.0), "Name:");
                value_box(out, R::new(cx, row(0.0), cw, 22.0), c.name.clone(), FieldId::DialogName);
                label(out, R::new(lx, row(1.0), 116.0, 22.0), "Type:");
                dropdown(
                    out,
                    R::new(cx, row(1.0), cw, 22.0),
                    CONVERT_KINDS.get(c.kind).copied().unwrap_or("Raster layer").to_owned(),
                    ChoiceId::AdjustList(CONVERT_KIND_LIST),
                );
                label(out, R::new(lx, row(2.0), 116.0, 22.0), "Expression color:");
                dropdown(
                    out,
                    R::new(cx, row(2.0), cw, 22.0),
                    CONVERT_EXPRESSIONS.get(c.expression).copied().unwrap_or("Color").to_owned(),
                    ChoiceId::AdjustList(CONVERT_EXPRESSION_LIST),
                );
                label(out, R::new(lx, row(3.0), 116.0, 22.0), "Blending Mode:");
                let mode = craftstudiopaint_engine::document::LAYER_MODES.get(c.blend).map_or("Normal", |m| m.name());
                dropdown(
                    out,
                    R::new(cx, row(3.0), cw, 22.0),
                    mode.to_owned(),
                    ChoiceId::AdjustList(CONVERT_BLEND_LIST),
                );
                let vector = R::new(cx, row(4.0), cw, 22.0);
                if c.kind == 1 {
                    button(out, vector, "Vector settings...", Action::ConvertVectorSettings, false);
                } else {
                    out.round(vector, th.field, 2.0);
                    out.text(vector, "Vector settings...", TEXT, th.text_disabled, Align::Centre);
                }
                checkbox(out, form.x, row(5.6), c.keep, "Keep original layer", ToggleId::ConvertKeep);
            }
            Dialog::ExportTools { as_group } => {
                // measured: two choices, separate files first; OK and Cancel at the right
                let (buttons, form) = body.split_right(90.0);
                button(out, R::new(buttons.x + 4.0, buttons.y - 4.0, 80.0, 22.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 4.0, buttons.y + 22.0, 80.0, 22.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                for (i, (name, group)) in
                    [("Export tools as separate files", false), ("Export as one group file", true)]
                        .into_iter()
                        .enumerate()
                {
                    let row = R::new(form.x, form.y + i as f32 * 25.0, 260.0, 22.0);
                    out.ring(row.x + 8.0, row.y + 11.0, 7.0, th.icon, 1.0);
                    if *as_group == group {
                        out.disc(row.x + 8.0, row.y + 11.0, 4.0, th.text);
                    }
                    out.text(R::new(row.x + 22.0, row.y, row.w - 22.0, row.h), name, TEXT, th.text, Align::Left);
                    out.hit(row, Hit::Toggle(ToggleId::ExportAsGroup(group)));
                }
            }
            Dialog::Perspective { points, new_layer } => {
                // measured: Type with three choices, Fisheye perspective (greyed), Create new layer;
                // OK and Cancel at the right
                let (buttons, form) = body.split_right(90.0);
                button(out, R::new(buttons.x + 4.0, buttons.y, 80.0, 26.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 4.0, buttons.y + 32.0, 80.0, 26.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                label(out, R::new(form.x, form.y, 52.0, 22.0), "Type:");
                for (i, name) in
                    ["1-point perspective", "2-point perspective", "3-point perspective"].iter().enumerate()
                {
                    let n = i as u8 + 1;
                    let row = R::new(form.x + 60.0, form.y + i as f32 * 25.0, 170.0, 22.0);
                    out.ring(row.x + 8.0, row.y + 11.0, 7.0, th.icon, 1.0);
                    if *points == n {
                        out.disc(row.x + 8.0, row.y + 11.0, 4.0, th.text);
                    }
                    out.text(R::new(row.x + 22.0, row.y, row.w - 22.0, row.h), *name, TEXT, th.text, Align::Left);
                    out.hit(row, Hit::Toggle(ToggleId::PerspectiveType(n)));
                }
                let fisheye = R::new(form.x + 8.0, form.y + 84.0, 14.0, 14.0);
                out.outline(fisheye, th.icon_disabled, 1.0, 0.0);
                out.text(
                    R::new(fisheye.x + 20.0, fisheye.y - 4.0, 160.0, 22.0),
                    "Fisheye perspective",
                    TEXT,
                    th.text_disabled,
                    Align::Left,
                );
                checkbox(out, form.x + 8.0, form.y + 112.0, *new_layer, "Create new layer", ToggleId::PerspectiveLayer);
            }
            Dialog::Resolution(rs) => super::size_dialogs::resolution(out, r, rs, th, field),
            Dialog::CanvasSize(cs) => super::size_dialogs::canvas_size(out, r, cs, th, field),
            Dialog::GridSettings(g) => {
                // measured at 150 %: the start point's six choices (Custom's point greyed until it
                // is chosen), the gap and the divisions; OK, Cancel and Save as default (greyed until
                // a value changes)
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
                button(out, at(491.0, 51.0, 180.0, 38.0), "OK", Action::DialogOk, true);
                button(out, at(491.0, 96.0, 180.0, 38.0), "Cancel", Action::DialogCancel, false);
                let save = at(491.0, 186.0, 180.0, 38.0);
                if g.changed {
                    button(out, save, "Save as default", Action::GridSaveDefault, false);
                } else {
                    out.round(save, th.field, 2.0);
                    out.text(save, "Save as default", TEXT, th.text_disabled, Align::Centre);
                }
                super::adjust::group(out, at(18.0, 62.0, 449.0, 213.0), "Start point of grid/ruler bar", th);
                super::adjust::group(out, at(18.0, 310.0, 449.0, 115.0), "Grid settings", th);
                let names = ["Top left", "Top right", "Center", "Bottom left", "Bottom right", "Custom"];
                let centres =
                    [(45.0, 94.0), (255.0, 94.0), (150.0, 123.0), (45.0, 153.0), (255.0, 153.0), (45.0, 198.0)];
                for (k, ((name, (cx, cy)), o)) in names.iter().zip(centres).zip(GridOrigin::ALL).enumerate() {
                    let (x, y) = (r.x + cx / 1.5, r.y + cy / 1.5);
                    out.ring(x, y, 6.7, th.icon, 1.0);
                    if o == g.origin {
                        out.disc(x, y, 3.0, th.text);
                    }
                    let w = super::build::text_width(name, TEXT);
                    out.text(R::new(x + 11.0, y - 10.0, w + 4.0, 20.0), *name, TEXT, th.text, Align::Left);
                    out.hit(R::new(x - 8.0, y - 10.0, w + 23.0, 20.0), Hit::Toggle(ToggleId::GridOrigin(k as u8)));
                }
                let custom = g.origin == GridOrigin::Custom;
                let rows = [
                    ("W(H):", 179.0, custom, true),
                    ("H(V):", 224.0, custom, true),
                    ("Gap(D):", 329.0, true, true),
                    ("Number of divisions:", 374.0, true, false),
                ];
                for (i, (name, y, live, px)) in rows.into_iter().enumerate() {
                    let id = FieldId::Adjust(i as u8);
                    let f = at(266.0, y, 96.0, 37.0);
                    let ink = if live { th.text } else { th.text_disabled };
                    out.text(R::new(r.x, f.y, f.x - r.x - 5.0, f.h), name, TEXT, ink, Align::Right);
                    if live {
                        value_box(out, f, self.field(id), id);
                    } else {
                        out.rect(f, th.field);
                        out.text(R::new(f.x + 5.0, f.y, f.w - 8.0, f.h), self.field(id), TEXT, ink, Align::Left);
                    }
                    let arrow = if live { th.icon } else { th.icon_disabled };
                    out.icon(at(378.0, y, 24.0, 37.0), super::icons::Icon::ChevronRight, 12.0, arrow);
                    if px {
                        out.text(at(417.0, y, 40.0, 37.0), "px", TEXT, th.text, Align::Left);
                    }
                }
            }
            Dialog::DisplayResolution(d) => {
                // measured (px at 150 % from the window's corner): the track x 27 to 598 at y 150 to
                // 162 with its knob, the number and its arrows right of it, the unit, a ruler drawn
                // at that resolution from x 19; OK over Cancel at the right (x 757 to 876)
                let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x / 1.5, r.y + y / 1.5, w / 1.5, h / 1.5);
                button(out, at(757.0, 51.0, 119.0, 37.0), "OK", Action::DialogOk, true);
                button(out, at(757.0, 96.0, 119.0, 37.0), "Cancel", Action::DialogCancel, false);
                for (line, top) in DISPLAY_HELP.into_iter().zip([44.0, 71.0, 98.0]) {
                    out.text(at(20.0, top, 720.0, 24.0), line, TEXT, th.text, Align::Left);
                }
                let (lo, hi) = crate::prefs::DISPLAY_DPI;
                let track = at(27.0, 150.0, 571.0, 12.0);
                out.rect(track, th.field);
                let knob = track.x + ((d.dpi - lo) / (hi - lo)).clamp(0.0, 1.0) * track.w;
                // the knob: a thin upright bar (measured about 5 px wide)
                out.rect(R::new(knob - 2.5 / 1.5, r.y + 141.0 / 1.5, 5.0 / 1.5, 29.0 / 1.5), th.text);
                out.hit(at(27.0, 141.0, 571.0, 29.0), Hit::Slider(SliderId::DisplayDpi));
                // the number is plain text with no box round it (measured), typed into where it
                // stands; its two arrows right of it step it, and go on while held
                let number = at(620.0, 143.0, 84.0, 28.0);
                if field != Some(FieldId::DialogDpi) {
                    let text = R::new(number.x + 5.0, number.y, number.w - 8.0, number.h);
                    out.text(text, format!("{:.1}dpi", d.dpi), TEXT, th.text, Align::Left);
                }
                out.hit(number, Hit::Field(FieldId::DialogDpi));
                let arrows =
                    [(144.0, super::icons::Icon::ChevronUp, true), (157.0, super::icons::Icon::ChevronDown, false)];
                for (top, icon, up) in arrows {
                    let arrow = at(705.0, top, 16.0, 13.0);
                    out.icon(arrow, icon, 8.0, th.icon);
                    out.hit(arrow, Hit::Spin(SliderId::DisplayDpi, up));
                }
                out.text(at(20.0, 195.0, 200.0, 22.0), "Unit : cm", TEXT, th.text, Align::Left);
                // a centimetre of the ruler is the resolution over 2.54 of the screen's pixels
                let tenth = (d.dpi / 25.4 / d.unit.max(0.01)).max(0.5);
                let (x0, y0) = (r.x + 19.0 / 1.5, r.y + 228.0 / 1.5);
                let mut k = 0_u16;
                while x0 + f32::from(k) * tenth <= r.x + 740.0 / 1.5 {
                    let x = x0 + f32::from(k) * tenth;
                    let long = if k.is_multiple_of(10) {
                        14.0
                    } else if k.is_multiple_of(5) {
                        9.0
                    } else {
                        5.0
                    };
                    out.line(x, y0, x, y0 + long, th.text, 1.0);
                    if k.is_multiple_of(10) {
                        let number = R::new(x + 3.0, y0 + 10.0, 28.0, 14.0);
                        out.text(number, (k / 10).to_string(), 11.0, th.text, Align::Left);
                    }
                    k += 1;
                }
            }
            Dialog::DivideEqually(dv) => {
                // measured: the two counts with their ticks and › buttons, Fit to Side Direction
                // of Frame (greyed), Divide folder's three choices, a preview of the parts; OK
                // and Cancel at the right
                let (buttons, form) = body.split_right(96.0);
                button(out, R::new(buttons.x + 4.0, buttons.y, 86.0, 26.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 4.0, buttons.y + 30.0, 86.0, 26.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                let rows: [(bool, &str, u32, ToggleId, FieldId); 2] = [
                    (dv.cols_on, "Number of vertical divisions:", dv.cols, ToggleId::DivideCols, FieldId::DialogWidth),
                    (
                        dv.rows_on,
                        "Number of horizontal divisions:",
                        dv.rows,
                        ToggleId::DivideRows,
                        FieldId::DialogHeight,
                    ),
                ];
                for (i, (on, name, n, toggle, id)) in rows.into_iter().enumerate() {
                    let y = form.y + i as f32 * 32.0;
                    checkbox(out, form.x, y + 5.0, on, name, toggle);
                    value_box(out, R::new(form.x + 196.0, y, 40.0, 26.0), n.to_string(), id);
                    out.icon(R::new(form.x + 240.0, y, 18.0, 26.0), super::icons::Icon::ChevronRight, 12.0, th.icon);
                }
                let fit = R::new(form.x, form.y + 70.0, 14.0, 14.0);
                out.outline(fit, th.icon_disabled, 1.0, 0.0);
                out.text(
                    R::new(fit.x + 20.0, fit.y - 4.0, 200.0, 22.0),
                    "Fit to Side Direction of Frame",
                    TEXT,
                    th.text_disabled,
                    Align::Left,
                );
                out.text(R::new(form.x, form.y + 90.0, 90.0, 22.0), "Divide folder:", TEXT, th.text, Align::Right);
                for (i, name) in ["Duplicate Layer", "Create empty folder", "Do not change"].iter().enumerate() {
                    let row = R::new(form.x + 96.0, form.y + 90.0 + i as f32 * 20.0, 150.0, 20.0);
                    out.ring(row.x + 8.0, row.y + 11.0, 7.0, th.icon, 1.0);
                    if usize::from(dv.mode) == i {
                        out.disc(row.x + 8.0, row.y + 11.0, 4.0, th.text);
                    }
                    out.text(R::new(row.x + 22.0, row.y, row.w - 22.0, row.h), *name, TEXT, th.text, Align::Left);
                    out.hit(row, Hit::Toggle(ToggleId::DivideMode(i as u8)));
                }
                // the preview: the parts of a frame on white
                let pv = R::new(form.x + 272.0, form.y, form.right() - form.x - 276.0, form.h);
                out.rect(pv, 0xFFFFFF);
                let (cols, rws) = (if dv.cols_on { dv.cols } else { 1 }, if dv.rows_on { dv.rows } else { 1 });
                let inner = pv.inset(8.0);
                let (gx, gy) = (4.0, 6.0);
                let cw = (inner.w - gx * (cols as f32 - 1.0)) / cols as f32;
                let ch = (inner.h - gy * (rws as f32 - 1.0)) / rws as f32;
                if cw > 1.0 && ch > 1.0 {
                    for r in 0..rws {
                        for c in 0..cols {
                            let cell = R::new(inner.x + c as f32 * (cw + gx), inner.y + r as f32 * (ch + gy), cw, ch);
                            out.outline(cell, 0x000000, 1.0, 0.0);
                        }
                    }
                }
            }
            Dialog::SavePrompt { .. }
            | Dialog::QuitAsk { .. }
            | Dialog::Adjust(_)
            | Dialog::Working(_)
            | Dialog::ToolProps(_)
            | Dialog::Confirm { .. }
            | Dialog::TurnAsk(_)
            | Dialog::DeleteGroupAsk(_)
            | Dialog::AutoDelete { .. }
            | Dialog::CompAsk { .. }
            | Dialog::RevertAsk
            | Dialog::SaveElsewhere { .. }
            | Dialog::WorkAsk { .. }
            | Dialog::ChangedOutside { .. }
            | Dialog::DeleteLayerAsk { .. }
            | Dialog::MergeMaskAsk
            | Dialog::LapseOff(_)
            | Dialog::PrintSizeAsk
            | Dialog::ExportSettings(_)
            | Dialog::BatchExport(_)
            | Dialog::Story(_)
            | Dialog::PdfInfo(_)
            | Dialog::ExportPreview(_)
            | Dialog::ColourPick(_)
            | Dialog::ColourGamut(_)
            | Dialog::LinesTones(_)
            | Dialog::ModifierKeys(_)
            | Dialog::Shortcuts(_)
            | Dialog::Licences
            | Dialog::BarSettings(_)
            | Dialog::ColourSets(_)
            | Dialog::Workspace(_)
            | Dialog::NewCanvas(_)
            | Dialog::Preferences { .. } => {}
            Dialog::About => {
                let (foot, text) = body.split_bottom(28.0);
                out.text(
                    R::new(text.x, text.y + 10.0, text.w, 22.0),
                    format!("{} {}", crate::APP_NAME, env!("CRAFTSTUDIOPAINT_VERSION")),
                    TEXT + 2.0,
                    th.text,
                    Align::Centre,
                );
                out.text(
                    R::new(text.x, text.y + 36.0, text.w, 20.0),
                    "MIT OR Apache-2.0",
                    TEXT,
                    th.text_dim,
                    Align::Centre,
                );
                // the licences of the icons and the font it carries, in full, a page of their own
                let mid = foot.x + foot.w / 2.0;
                button(out, R::new(mid - 94.0, foot.y + 1.0, 88.0, 26.0), "Licenses...", Action::Licences, false);
                button(out, R::new(mid + 6.0, foot.y + 1.0, 88.0, 26.0), "OK", Action::DialogOk, true);
            }
            Dialog::Message(m) if tablet => {
                // the tablet's words and default button as its questions' (measured: 200 x 50 px,
                // rimmed, rounded, the default's blue)
                let (foot, text) = body.split_bottom(28.0);
                lines(out, text, &message_lines(m, r.w, true), TABLET_TEXT, th.text, Align::Centre);
                let ok = foot.centred(TABLET_ASK_BUTTON.0, TABLET_ASK_BUTTON.1);
                // (on whole pixels, its rim crisp)
                let l = super::layout::DEVICE_LINE;
                let ok = R::new((ok.x / l).round() * l, (ok.y / l).round() * l, ok.w, ok.h);
                let look = ask_look(th);
                tablet_rimmed(out, ok, look.rim, look.default);
                out.text(ok, "OK", TABLET_TEXT, look.default_text, Align::Centre);
                out.hit(ok, Hit::Act(Action::DialogOk));
            }
            Dialog::Message(m) => {
                let (foot, text) = body.split_bottom(28.0);
                lines(out, text, &message_lines(m, r.w, false), TEXT, th.text, Align::Centre);
                button(out, foot.centred(88.0, 26.0), "OK", Action::DialogOk, true);
            }
        }
    }
}

/// How far under one another a text's lines are.
const LINE: f32 = 15.0;

/// A notice's text in the lines it takes in a box `w` units wide.
fn message_lines(text: &str, w: f32, tablet: bool) -> Vec<String> {
    let size = if tablet { TABLET_TEXT } else { TEXT };
    // (the box's body's margins, and some room)
    super::mobile::form::wrapped_at(text, size, w - 40.0)
}

/// `text`'s lines about the middle of `r`.
fn lines(out: &mut Out, r: R, text: &[String], size: f32, colour: u32, align: Align) {
    let up = (text.len().max(1) - 1) as f32 * LINE / 2.0;
    for (i, line) in text.iter().enumerate() {
        out.text(R::new(r.x, r.y - up + i as f32 * LINE, r.w, r.h), line.clone(), size, colour, align);
    }
}

/// The save prompt's line (our own words) naming document `name`.
pub fn prompt_text(name: &str) -> String {
    format!("Save the changes to {name}?")
}

/// Revert's question (our own words).
const REVERT_TEXT: &str = "Go back to the file as last saved? The changes since then are lost.";

/// The question before a merge onto a layer with a mask (our own words), and its answers.
const MERGE_MASK_TEXT: &str = "The layer below has a mask. Work it into the layer, or keep it as a mask over both?";
const MERGE_MASK_BUTTONS: [(&str, Action, bool); 3] = [
    ("Apply", Action::DialogOk, true),
    ("Keep", Action::DialogDiscard, false),
    ("Cancel", Action::DialogCancel, false),
];

/// The question before the canvas is turned with text layers in it (our own words).
const TURN_TEXT: &str = "Text layers will be made raster layers first. Go on?";

/// The question before tool group `name` is deleted (our own words).
/// A question's box for `text`: as wide as its line needs, at least as the canvas turn's.
fn ask_size(text: &str) -> (f32, f32) {
    let text = super::build::text_width(text, TEXT);
    ((PROMPT_TEXT_X + text + PROMPT_PAD).max(626.0 / 1.5), 164.0 / 1.5)
}

fn delete_group_text(name: &str) -> String {
    format!("Delete the tool group '{name}' with all its tools?")
}

/// The question before the print size view without a display resolution (our own words).
const PRINT_SIZE_LINES: [&str; 2] = ["The display resolution isn't set yet.", "Set it now for the print size view?"];

/// A tablet message box's size around its one line `line` (measured on the save question): the line
/// from 135 px in to 29 px short of the right, never narrower than the Delete question, 269 px tall.
pub(crate) fn tablet_ask_size(line: &str) -> (f32, f32) {
    let (left, right) = TABLET_SAVE_MARGINS;
    let text = super::build::text_width(line, TABLET_TEXT);
    (((left + right) / 2.5 + text).max(DELETE_ASK.0 / 2.5), DELETE_ASK.1 / 2.5)
}

/// The quit question's two lines (our own words).
pub fn quit_text(count: usize) -> (String, String) {
    let n = if count == 1 { "1 canvas has".to_owned() } else { format!("{count} canvases have") };
    (format!("{n} changes that weren't saved."), "Go through them before quitting?".to_owned())
}

/// The save prompt's measured places (screen px at 150 % / 1.5): its line from the window's left,
/// the room after it, the icon's corner and size, the buttons' size, gap and margins, the frame.
const PROMPT_TEXT_X: f32 = 82.0 / 1.5;
const PROMPT_PAD: f32 = 18.0 / 1.5;
const PROMPT_ICON: (f32, f32, f32) = (21.0 / 1.5, 18.0 / 1.5, 42.0 / 1.5);
const PROMPT_BUTTON: (f32, f32) = (80.0, 29.0 / 1.5);
const PROMPT_GAP: f32 = 15.0 / 1.5;
const PROMPT_MARGIN: f32 = 16.0 / 1.5;
const PROMPT_FRAME: f32 = 2.0;

/// The prompt to save before a document is closed (measured: its own window's dark title bar and
/// frame, a question icon, the line, and Save (the default), Do Not Save, Cancel).
fn save_prompt(out: &mut Out, r: R, name: &str, th: &Theme) {
    let buttons = [
        ("Save", Action::DialogOk, true),
        ("Do Not Save", Action::DialogDiscard, false),
        ("Cancel", Action::DialogCancel, false),
    ];
    prompt_buttons(out, r, &prompt_text(name), &buttons, th);
}

/// Where a question over a dialog stands (its line `line`, `n` buttons): as the tablet's message
/// boxes (see [`Dialog::rect_on`]), else as the desktop's save prompt, as wide as its line and
/// buttons need, centred `lift` units above the area's middle.
fn question_rect(area: R, lift: f32, line: &str, tablet: bool, n: usize) -> R {
    if tablet {
        let (w, h) = tablet_ask_size(line);
        let l = super::layout::DEVICE_LINE;
        let x = area.x + ((area.w - w).max(0.0) / 2.0 / l + 1e-3).floor() * l;
        let y = area.y + ((area.h - h).max(0.0) / 3.0 / l + 1e-3).floor() * l;
        return R::new(x, y, w, h);
    }
    let (bw, _) = PROMPT_BUTTON;
    let buttons = 2.0 * PROMPT_MARGIN + n as f32 * bw + n.saturating_sub(1) as f32 * PROMPT_GAP;
    let text = super::build::text_width(line, TEXT);
    let w = (PROMPT_TEXT_X + text + PROMPT_PAD).max(459.0 / 1.5).max(buttons);
    let r = area.centred(w.min(area.w), (164.0 / 1.5_f32).min(area.h));
    R::new(r.x, (r.y - lift).max(area.y), r.w, r.h)
}

/// The buttons of the question about a file another program changed, the default (never the one that
/// writes over it) first: saved elsewhere, written over, nothing done.
fn changed_buttons(work: bool) -> [(&'static str, Action, bool); 3] {
    [
        (if work { "New work" } else { "Save as" }, Action::DialogOk, true),
        ("Overwrite", Action::DialogDiscard, false),
        ("Cancel", Action::DialogCancel, false),
    ]
}

/// The desktop's question box (the save prompt's, measured): its one line beside the question
/// mark, `buttons` in a row at the right of its foot.
fn prompt_buttons(out: &mut Out, r: R, line: &str, buttons: &[(&str, Action, bool)], th: &Theme) {
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    let (title, rest) = r.split_top(24.0);
    out.system_words(title, crate::APP_NAME, TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    let body = R::new(rest.x + PROMPT_FRAME, rest.y, rest.w - 2.0 * PROMPT_FRAME, rest.h - PROMPT_FRAME);
    out.rect(body, th.bar);
    let (ix, iy, is) = PROMPT_ICON;
    let icon = R::new(r.x + ix, body.y + iy, is, is);
    out.icon(icon, super::icons::Icon::Question, is, th.icon);
    let line_r = R::new(r.x + PROMPT_TEXT_X, icon.y, body.right() - r.x - PROMPT_TEXT_X, is);
    lines(out, line_r, &super::mobile::form::wrapped_at(line, TEXT, line_r.w), TEXT, th.text, Align::Left);
    let (bw, bh) = PROMPT_BUTTON;
    let n = buttons.len() as f32;
    let mut x = body.right() - PROMPT_MARGIN - n * bw - (n - 1.0).max(0.0) * PROMPT_GAP;
    let y = body.bottom() - PROMPT_MARGIN - bh;
    for (label, action, default) in buttons {
        let b = R::new(x, y, bw, bh);
        out.rect(b, if *default { th.default_button_rim } else { th.button_rim });
        out.rect(b.inset(1.0 / 1.5), if *default { th.default_button } else { th.field });
        out.text(b, *label, TEXT, th.text, Align::Centre);
        out.hit(b, Hit::Act(*action));
        x += bw + PROMPT_GAP;
    }
}

/// The question before quitting with documents not saved (measured: the save prompt's window,
/// two lines, and Confirm changes (the default), Discard changes, Cancel).
fn quit_prompt(out: &mut Out, r: R, count: usize, th: &Theme) {
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    let (title, rest) = r.split_top(24.0);
    out.system_words(title, crate::APP_NAME, TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    let body = R::new(rest.x + PROMPT_FRAME, rest.y, rest.w - 2.0 * PROMPT_FRAME, rest.h - PROMPT_FRAME);
    out.rect(body, th.bar);
    let (ix, iy, is) = PROMPT_ICON;
    let icon = R::new(r.x + ix, body.y + iy, is, is);
    out.icon(icon, super::icons::Icon::Question, is, th.icon);
    let (first, second) = quit_text(count);
    let line = R::new(r.x + PROMPT_TEXT_X, icon.y - 7.0, body.right() - r.x - PROMPT_TEXT_X, is);
    out.text(line, first, TEXT, th.text, Align::Left);
    out.text(R::new(line.x, line.y + 14.0, line.w, line.h), second, TEXT, th.text, Align::Left);
    let (_, bh) = PROMPT_BUTTON;
    let widths = [128.0 / 1.5, 128.0 / 1.5, 117.0 / 1.5];
    let total: f32 = widths.iter().sum::<f32>() + 2.0 * PROMPT_GAP;
    let mut x = body.right() - PROMPT_MARGIN - total;
    let y = body.bottom() - PROMPT_MARGIN - bh;
    for ((label, action, default), bw) in [
        ("Confirm changes", Action::QuitConfirm, true),
        ("Discard changes", Action::QuitDiscard, false),
        ("Cancel", Action::DialogCancel, false),
    ]
    .into_iter()
    .zip(widths)
    {
        let b = R::new(x, y, bw, bh);
        out.rect(b, if default { th.default_button_rim } else { th.button_rim });
        out.rect(b.inset(1.0 / 1.5), if default { th.default_button } else { th.field });
        out.text(b, label, TEXT, th.text, Align::Centre);
        out.hit(b, Hit::Act(action));
        x += bw + PROMPT_GAP;
    }
}

/// The question before a sub tool is deleted or reset (measured: its own window with a question
/// icon, the sub tool's name in quotes, "Do not show again" (not built: greyed), then Delete or OK
/// (the default) and Cancel).
fn confirm(out: &mut Out, r: R, delete: bool, name: &str, several: usize, th: &Theme) {
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    let (title, rest) = r.split_top(24.0);
    out.system_words(title, crate::APP_NAME, TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    let body = R::new(rest.x + PROMPT_FRAME, rest.y, rest.w - 2.0 * PROMPT_FRAME, rest.h - PROMPT_FRAME);
    out.rect(body, th.bar);
    let (ix, iy, is) = PROMPT_ICON;
    out.icon(R::new(r.x + ix, body.y + iy, is, is), super::icons::Icon::Question, is, th.icon);
    let line = match (delete, several > 1) {
        (true, true) => "Delete the ticked tools?",
        (true, false) => "Delete this tool?",
        _ => "Put this tool back to its default settings?",
    };
    let text_w = r.w - PROMPT_TEXT_X - 8.0;
    out.text(R::new(r.x + PROMPT_TEXT_X, body.y + 6.0, text_w, 20.0), line, TEXT, th.text, Align::Left);
    let what = if several > 1 { format!("{several} tools") } else { format!("'{name}'") };
    out.text(R::new(r.x + PROMPT_TEXT_X, body.y + 32.0, text_w, 20.0), what, TEXT, th.text, Align::Left);
    let (bw, bh) = PROMPT_BUTTON;
    let by = r.bottom() - PROMPT_MARGIN - bh;
    let cancel = R::new(r.right() - PROMPT_MARGIN - bw, by, bw, bh);
    let ok = R::new(cancel.x - PROMPT_GAP - bw, by, bw, bh);
    super::adjust::button(out, ok, if delete { "Delete" } else { "OK" }, Some(Action::DialogOk), true, th);
    super::adjust::button(out, cancel, "Cancel", Some(Action::DialogCancel), false, th);
    let b = R::new(r.x + 12.0, by + 3.0, 14.0, 14.0);
    out.rect(b, th.field);
    out.outline(b, th.button_rim, 0.7, 0.0);
    out.text(R::new(b.right() + 4.0, by, 120.0, bh), "Do not show again", TEXT, th.text_disabled, Align::Left);
}

/// The question before the canvas is turned with text layers in it (measured: its own window
/// with a question icon, "Do not show again", OK (the default) and Cancel).
/// A question with OK and Cancel (the canvas turn's measured box), with a greyed "Do not show
/// again" when `dont_show`.
/// With `yes_no` its buttons are Yes (the default) and No, 16 px inside the frame (measured on
/// Revert's question).
fn ask(out: &mut Out, r: R, th: &Theme, question: &str, dont_show: bool, yes_no: bool) {
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    let (title, rest) = r.split_top(24.0);
    out.system_words(title, crate::APP_NAME, TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    let body = R::new(rest.x + PROMPT_FRAME, rest.y, rest.w - 2.0 * PROMPT_FRAME, rest.h - PROMPT_FRAME);
    out.rect(body, th.bar);
    let (ix, iy, is) = PROMPT_ICON;
    out.icon(R::new(r.x + ix, body.y + iy, is, is), super::icons::Icon::Question, is, th.icon);
    let text_w = r.w - PROMPT_TEXT_X - 8.0;
    let line = R::new(r.x + PROMPT_TEXT_X, body.y + iy, text_w, is);
    match question.split_once('\n') {
        // two lines, placed as the quit question's
        Some((first, second)) => {
            out.text(R::new(line.x, line.y - 7.0, line.w, line.h), first, TEXT, th.text, Align::Left);
            out.text(R::new(line.x, line.y + 7.0, line.w, line.h), second, TEXT, th.text, Align::Left);
        }
        None => out.text(line, question, TEXT, th.text, Align::Left),
    }
    let (bw, bh) = PROMPT_BUTTON;
    let (edge, yes, no) = if yes_no { (body, "Yes", "No") } else { (r, "OK", "Cancel") };
    let by = edge.bottom() - PROMPT_MARGIN - bh;
    let cancel = R::new(edge.right() - PROMPT_MARGIN - bw, by, bw, bh);
    let ok = R::new(cancel.x - PROMPT_GAP - bw, by, bw, bh);
    super::adjust::button(out, ok, yes, Some(Action::DialogOk), true, th);
    super::adjust::button(out, cancel, no, Some(Action::DialogCancel), false, th);
    if !dont_show {
        return;
    }
    let b = R::new(r.x + 12.0, by + 3.0, 14.0, 14.0);
    out.rect(b, th.field);
    out.outline(b, th.button_rim, 0.7, 0.0);
    out.text(R::new(b.right() + 4.0, by, 120.0, bh), "Do not show again", TEXT, th.text_disabled, Align::Left);
}

/// The tablet app's question before a layer is deleted, measured on the tablet (2.5 px a unit, from
/// the box's top left, its frame included): 783 x 269 px, a 3 px `#383838` frame and a 60 px title
/// bar with the app's name centred (`#A1A1A1`, capitals 25 px) and the close mark (21 px of ink) its
/// middle 24.5 px from the right; the body `#4E4E4E`; the question mark (`#B2B2B2`, 74 px) its middle 67.5 x
/// 126.5 px in; the line (ours) from 135 px in, its middle 124 px down; "Do not show again" with its
/// 40 px box (`#676767`, rim `#979797`) 28 x 195 px in, the words 46 px after the box's left;
/// Cancel and Delete 200 x 50 px with that rim from 329 and 554 px in, 190 px down, Delete the
/// default (`#6879A0`, words `#DBEBF0`); the box and the buttons with rounded corners.
pub(crate) const DELETE_ASK: (f32, f32) = (783.0, 269.0);
pub(crate) const DELETE_ASK_LINE: &str = "Delete the chosen layer?";
pub(super) const ASK_FRAME: u32 = 0x383838;
pub(super) const ASK_BODY: u32 = 0x4E4E4E;
pub(super) const ASK_TITLE: u32 = 0xA1A1A1;
pub(super) const ASK_TITLE_BOLD: f32 = 1.1;
/// How much of its drawing our close mark's ink spans (its two strokes, 5.1 to 18.9 of 24).
pub(super) const CLOSE_INK: f32 = 13.8 / 24.0;
pub(super) const ASK_BUTTON: u32 = 0x676767;
pub(super) const ASK_RIM: u32 = 0x979797;
pub(super) const ASK_DEFAULT: u32 = 0x6879A0;
pub(super) const ASK_DEFAULT_TEXT: u32 = 0xDBEBF0;

/// A question's colours: its frame, its body, its title, its buttons and boxes, their rim, the default
/// button and its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AskLook {
    pub frame: u32,
    pub body: u32,
    pub title: u32,
    pub button: u32,
    pub rim: u32,
    pub default: u32,
    pub default_text: u32,
}

/// The questions' colours in `th`: as measured in the dark interface; the light one's its dialogs'
/// (GUESS: only its Preferences and New are measured).
pub(super) fn ask_look(th: &Theme) -> AskLook {
    AskLook {
        frame: th.pick(ASK_FRAME, th.header),
        body: th.pick(ASK_BODY, th.bar),
        title: th.pick(ASK_TITLE, th.text_dim),
        button: th.pick(ASK_BUTTON, th.field),
        rim: th.pick(ASK_RIM, th.button_rim),
        default: th.pick(ASK_DEFAULT, th.default_button),
        default_text: th.pick(ASK_DEFAULT_TEXT, th.text_chosen),
    }
}
/// The tablet's questions' buttons, units (measured: 200 x 50 px, as the layer delete question's).
pub(super) const TABLET_ASK_BUTTON: (f32, f32) = (200.0 / 2.5, 50.0 / 2.5);

fn delete_layer_ask(out: &mut Out, r: R, never: bool, th: &Theme) {
    let buttons = [("Cancel", Action::DialogCancel, false), ("Delete", Action::DialogOk, true)];
    tablet_ask(out, r, DELETE_ASK_LINE, Some(Never::Live(never)), &buttons, th);
}

/// The tablet app's save question (measured upright, 2.5 px a unit, on the reference's own line): the
/// Delete question's box, as wide as its line needs (the line from 135 px in to 29 px short of the
/// right; ours never narrower than the Delete question's); Do Not Save, Cancel and Save (the
/// default) 200 x 50 px, 25 px apart, the last 29 px short of the right, 190 px down (the box at
/// 320-1278 x 829-1097 with its 795 px line).
pub(crate) const TABLET_SAVE_MARGINS: (f32, f32) = (135.0, 29.0);

/// A tablet message box's line, its "Do not show again" and its buttons (each with its action and
/// whether it is the default).
type Question = (String, Option<Never>, Vec<(&'static str, Action, bool)>);

/// The "Do not show again" of a tablet message box: working (ticked or not), or greyed (not built).
#[derive(Clone, Copy)]
enum Never {
    Live(bool),
    Greyed,
}

/// The tablet app's message box in `r` (measured on its Delete and save questions, see
/// [`DELETE_ASK`] and [`TABLET_SAVE_MARGINS`]): the title bar with the app's name, the close mark,
/// the question mark and `line`; with `never`, "Do not show again" and its box (ticked or not, or
/// greyed); `buttons` 200 x 50 px from the left, 25 px apart, the last 29 px short of the right, each
/// with its action and whether it is the default (the blue one).
fn tablet_ask(out: &mut Out, r: R, line: &str, never: Option<Never>, buttons: &[(&str, Action, bool)], th: &Theme) {
    let u = |px: f32| px / 2.5;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + u(x), r.y + u(y), u(w), u(h));
    let (w, h) = (r.w * 2.5, r.h * 2.5);
    let look = ask_look(th);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, look.frame);
    // the title bold (measured: stems 4.5 px against our face's 3.3): the words twice, 1.1 px apart
    for dx in [-ASK_TITLE_BOLD / 2.0, ASK_TITLE_BOLD / 2.0] {
        out.text(at(dx, 0.0, w, 60.0), crate::APP_NAME, 13.6, look.title, Align::Centre);
    }
    // the close mark's ink 21 px across, its middle 24.5 px from the right and 25.5 down (measured:
    // 1156-1176 x 844-864 in the box at 408-1190 x 829)
    let close = at(w - 24.5 - 30.0, 0.0, 60.0, 51.0);
    out.icon(close, super::icons::Icon::Close, u(21.0) / (super::draw::GLYPH_SCALE * CLOSE_INK), th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    out.rect(at(3.0, 60.0, w - 6.0, h - 63.0), look.body);
    out.icon(at(67.5 - 37.0, 126.5 - 37.0, 74.0, 74.0), super::icons::Icon::Question, u(74.0), th.icon);
    // (a line longer than the screen is wide goes on under it)
    let words = at(135.0, 104.0, w - 150.0, 40.0);
    lines(out, words, &super::mobile::form::wrapped_at(line, TABLET_TEXT, words.w), TABLET_TEXT, th.text, Align::Left);
    let tick = at(28.0, 195.0, 40.0, 40.0);
    let words = at(74.0, 195.0, 250.0, 40.0);
    match never {
        Some(Never::Live(ticked)) => {
            tablet_rimmed(out, tick, look.rim, look.button);
            if ticked {
                out.icon(tick, super::icons::Icon::Check, u(30.0), th.text);
            }
            out.text(words, "Do not show again", TABLET_TEXT, th.text, Align::Left);
            // the box and its words turn it (ours: the words' width as drawn)
            out.hit(at(28.0, 190.0, 290.0, 50.0), Hit::Toggle(ToggleId::DoNotAsk));
        }
        // greyed as the tablet's other greyed boxes (measured in New and Command Bar Settings: a flat
        // face with no rim, the words dim)
        Some(Never::Greyed) => {
            out.round(tick, th.tablet_greyed, super::layout::TABLET_CORNER);
            out.text(words, "Do not show again", TABLET_TEXT, th.text_disabled, Align::Left);
        }
        None => {}
    }
    let (_, right) = TABLET_SAVE_MARGINS;
    let n = buttons.len();
    for (i, (label, action, default)) in buttons.iter().enumerate() {
        let x = w - right - 200.0 - 225.0 * (n - 1 - i) as f32;
        let b = at(x, 190.0, 200.0, 50.0);
        let (fill, ink) = if *default { (look.default, look.default_text) } else { (look.button, th.text) };
        tablet_rimmed(out, b, look.rim, fill);
        out.text(b, *label, TABLET_TEXT, ink, Align::Centre);
        out.hit(b, Hit::Act(*action));
    }
}

/// The tablet app's rimmed box: a one device pixel rim, both it and the fill rounded as measured
/// ([`super::layout::TABLET_CORNER`]).
pub(super) fn tablet_rimmed(out: &mut Out, b: R, rim: u32, fill: u32) {
    use super::layout::{DEVICE_LINE, TABLET_CORNER, TABLET_CORNER_IN};
    out.rimmed(b, rim, fill, DEVICE_LINE, TABLET_CORNER, TABLET_CORNER_IN);
}

/// A question with no icon (measured on Print size's, 471 x 155 px at 150 %): two lines from 18 px
/// in, their middles 61 and 83 px down, OK (the default) and Cancel 16 px inside the frame.
fn ask_plain(out: &mut Out, r: R, th: &Theme, lines: [&str; 2]) {
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    let (title, rest) = r.split_top(24.0);
    out.system_words(title, crate::APP_NAME, TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    let body = R::new(rest.x + PROMPT_FRAME, rest.y, rest.w - 2.0 * PROMPT_FRAME, rest.h - PROMPT_FRAME);
    out.rect(body, th.bar);
    for (text, middle) in lines.into_iter().zip([61.0, 83.0]) {
        let line = R::new(r.x + PROMPT_PAD, r.y + middle / 1.5 - 10.0, r.w - 2.0 * PROMPT_PAD, 20.0);
        out.text(line, text, TEXT, th.text, Align::Left);
    }
    let (bw, bh) = PROMPT_BUTTON;
    let by = body.bottom() - PROMPT_MARGIN - bh;
    let cancel = R::new(body.right() - PROMPT_MARGIN - bw, by, bw, bh);
    let ok = R::new(cancel.x - PROMPT_GAP - bw, by, bw, bh);
    super::adjust::button(out, ok, "OK", Some(Action::DialogOk), true, th);
    super::adjust::button(out, cancel, "Cancel", Some(Action::DialogCancel), false, th);
}

/// The tool properties (and duplicate tool) dialog, as measured: its name, the processes it uses,
/// its icon, and its icon colour, with OK and Cancel at the right.
fn tool_props(out: &mut Out, r: R, t: &ToolProps, title_text: &str, th: &Theme, field: Option<FieldId>) {
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    let (title, rest) = r.split_top(24.0);
    out.system_words(title, title_text.to_owned(), TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    let body = R::new(rest.x + PROMPT_FRAME, rest.y, rest.w - 2.0 * PROMPT_FRAME, rest.h - PROMPT_FRAME);
    out.rect(body, th.bar);
    // the labels end at 168 px, the values start at 176 px (measured)
    let label = |out: &mut Out, y: f32, text: &str| {
        out.text(R::new(r.x, r.y + y - 10.0, 112.0, 20.0), text.to_owned(), TEXT, th.text, Align::Right);
    };
    let value = |out: &mut Out, y: f32, text: &str| {
        out.text(R::new(r.x + 117.3, r.y + y - 10.0, 200.0, 20.0), text.to_owned(), TEXT, th.text, Align::Left);
    };
    label(out, 46.7, "Name:");
    let name = R::new(r.x + 117.3, r.y + 34.7, 199.3, 24.0);
    out.rect(name, th.button_rim);
    out.rect(name.inset(1.0 / 1.5), th.field);
    if field != Some(FieldId::DialogName) {
        out.text(R::new(name.x + 4.0, name.y, name.w - 8.0, name.h), t.name.clone(), TEXT, th.text, Align::Left);
    }
    out.hit(name, Hit::Field(FieldId::DialogName));
    label(out, 77.3, "Output process:");
    if t.create {
        // Create custom tool: the kinds ours come in, in a list (GUESS: the reference's whole list
        // of processes not known)
        let list = R::new(r.x + 117.3, r.y + 66.0, 199.3, 22.7);
        out.round(list, th.field, 2.0);
        out.text(R::new(list.x + 6.0, list.y, list.w - 24.0, list.h), t.output, TEXT, th.text, Align::Left);
        out.icon(R::new(list.right() - 18.0, list.y, 16.0, list.h), super::icons::Icon::ChevronDown, 12.0, th.icon);
        out.hit(list, Hit::Choice(ChoiceId::AdjustList(super::tool_materials::CUSTOM_OUTPUT_LIST)));
    } else {
        value(out, 77.3, t.output);
    }
    label(out, 106.7, "Input process:");
    value(out, 106.7, t.input);
    label(out, 136.7, "Tool icon:");
    // the icon as it shows (on its colour when one is set)
    let shown = R::new(r.x + 120.0, r.y + 126.7, 20.0, 20.0);
    if let Some(c) = t.colour {
        out.rect(shown, c);
        out.icon(shown, t.icon, 16.0, 0x202020);
    } else {
        out.icon(shown, t.icon, 16.0, th.icon);
    }
    out.disc(r.x + 160.0, r.y + 136.7, 7.0, th.field);
    out.disc(r.x + 160.0, r.y + 136.7, 3.0, th.text);
    let list = R::new(r.x + 172.0, r.y + 124.0, 199.3, 24.7);
    out.round(list, th.field, 2.0);
    out.icon(R::new(list.x + 60.0, list.y, 20.0, list.h), t.icon, 14.0, th.icon);
    out.text(R::new(list.x + 84.0, list.y, list.w - 104.0, list.h), t.tool.clone(), TEXT, th.text, Align::Left);
    out.icon(R::new(list.right() - 18.0, list.y, 16.0, list.h), super::icons::Icon::ChevronDown, 12.0, th.icon);
    out.disc(r.x + 160.0, r.y + 166.7, 7.0, th.field);
    let custom = R::new(r.x + 172.0, r.y + 155.3, 199.3, 24.7);
    out.rect(custom, th.pick(0x484848, th.tablet_greyed));
    out.text(custom, "Custom image", TEXT, th.text_disabled, Align::Centre);
    // the icon colour: its check and its swatch (a press takes the main colour)
    let b = R::new(r.x + 52.0, r.y + 189.3, 15.3, 15.3);
    out.rect(b, th.field);
    out.outline(b, th.button_rim, 0.7, 0.0);
    if t.colour.is_some() {
        out.icon(b, super::icons::Icon::Check, 13.0, th.text);
    }
    out.text(R::new(b.right() + 3.0, b.y - 2.0, 80.0, 20.0), "Icon color", TEXT, th.text, Align::Left);
    out.hit(R::new(b.x - 2.0, b.y - 3.0, 100.0, 21.0), Hit::Toggle(ToggleId::IconColour));
    let swatch = R::new(r.x + 217.3, r.y + 185.3, 90.0, 23.3);
    out.rect(swatch, th.button_rim);
    match t.colour {
        Some(c) => {
            out.rect(swatch.inset(3.0), c);
            out.hit(swatch, Hit::Act(Action::IconMainColour));
        }
        None => out.rect(swatch.inset(3.0), th.pick(0x484848, th.tablet_greyed)),
    }
    let bx = r.right() - 14.7 - 80.0;
    super::adjust::button(out, R::new(bx, r.y + 34.7, 80.0, 24.0), "OK", Some(Action::DialogOk), true, th);
    super::adjust::button(out, R::new(bx, r.y + 64.7, 80.0, 24.0), "Cancel", Some(Action::DialogCancel), false, th);
}

/// The Edit color sets dialog (measured, units = px / 1.5): a 24-unit title bar and a 5.3-unit
/// frame; the sets' list at the left (from 15.3, 179 wide with its scroll bar, 279 tall, rows 34.7
/// with a ≡ handle at the right, the shown set chosen); at the right buttons 158.7 × 24, 30 apart:
/// OK, Cancel | Create new set, Add standard set, Duplicate set, Delete | Rename. A set's name is
/// renamed in its row's field.
fn colour_sets(out: &mut Out, r: R, d: &ColourSets, th: &Theme, field: Option<FieldId>) {
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    let (title, rest) = r.split_top(24.0);
    out.system_words(title, "Edit color sets", TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    let body = R::new(rest.x + PROMPT_FRAME, rest.y, rest.w - 2.0 * PROMPT_FRAME, rest.h - PROMPT_FRAME);
    out.rect(body, th.bar);
    let list = R::new(r.x + 15.3, r.y + 34.7, 179.3, 279.3);
    out.rect(list, th.list);
    out.rect(R::new(list.right() - 8.0, list.y, 8.0, list.h), th.scroll_track);
    let row_h = 34.7;
    out.clip(list);
    for (i, s) in d.colours.sets.iter().enumerate() {
        let row = R::new(list.x, list.y + i as f32 * (row_h + 1.0), list.w - 9.0, row_h);
        if row.y > list.bottom() {
            break;
        }
        if i == d.colours.current {
            out.rect(row, th.chosen_row);
        }
        if i == d.colours.current && field == Some(FieldId::DialogName) {
            let f = R::new(row.x + 3.0, row.y + 6.0, row.w - 30.0, row.h - 12.0);
            out.rect(f, th.field);
            out.hit(f, Hit::Field(FieldId::DialogName));
        } else {
            out.text(R::new(row.x + 6.0, row.y, row.w - 34.0, row.h), s.name.clone(), TEXT, th.text, Align::Left);
        }
        for k in 0..3 {
            let y = row.y + row.h / 2.0 - 3.0 + k as f32 * 3.0;
            out.rect(R::new(row.right() - 22.0, y, 9.0, 1.0), 0xBBBBBB);
        }
        out.hit(row, Hit::ColourSetRow(i.min(255) as u8));
        out.hit(R::new(row.right() - 30.0, row.y, 30.0, row.h), Hit::ColourSetHandle(i.min(255) as u8));
    }
    // a set dragged by its handle: a red line where it will land, its name at the pointer (ours,
    // as a sub tool dragged along its list)
    if let Some((from, y)) = d.drag
        && let Some(s) = d.colours.sets.get(from)
    {
        let n = d.colours.sets.len();
        let slot = (0..n).filter(|k| y >= list.y + *k as f32 * (row_h + 1.0) + row_h / 2.0).count();
        let line_y = list.y + slot as f32 * (row_h + 1.0) - 1.0;
        out.rect(R::new(list.x, line_y - 1.0, list.w - 9.0, 2.0), 0xDC5A5F);
        let ghost = R::new(list.x, y - row_h / 2.0, list.w - 9.0, row_h);
        out.rect_a(ghost, 0x8080_8080, 0.0);
        out.text(R::new(ghost.x + 6.0, ghost.y, ghost.w - 34.0, ghost.h), s.name.clone(), TEXT, th.text, Align::Left);
    }
    out.unclip();
    let bx = r.right() - PROMPT_FRAME - 15.3 - 158.7;
    let button = |out: &mut Out, y: f32, label: &str, action: Action, default: bool, on: bool| {
        let b = R::new(bx, r.y + y, 158.7, 24.0);
        super::adjust::button(out, b, label, on.then_some(action), default, th);
    };
    let many = d.colours.sets.len() > 1;
    button(out, 34.7, "OK", Action::DialogOk, true, true);
    button(out, 64.7, "Cancel", Action::DialogCancel, false, true);
    button(out, 100.0, "Create new set", Action::ColourSetsNew, false, true);
    button(out, 130.0, "Add standard set", Action::ColourSetsStandard, false, true);
    button(out, 160.0, "Duplicate set", Action::ColourSetsDuplicate, false, true);
    button(out, 190.0, "Delete", Action::ColourSetsDelete, false, many);
    button(out, 224.7, "Rename", Action::ColourSetsRename, false, true);
}

/// An export settings field's text.
pub(super) fn export_field(x: &ExportSettings, id: FieldId) -> String {
    if let Some(text) = super::export_size::field(x, id) {
        return text;
    }
    match id {
        FieldId::Adjust(0) if x.kind == FileKind::Webp => x.options.webp_quality.to_string(),
        FieldId::Adjust(0) => x.options.quality.to_string(),
        _ => String::new(),
    }
}

/// An export settings field typed in.
pub(super) fn set_export_field(x: &mut ExportSettings, id: FieldId, text: &str) {
    let Some(v) = crate::numbers::number(text).filter(|v| *v > 0.0) else {
        return;
    };
    if super::export_size::set_field(x, id, v) {
        return;
    }
    let o = &mut x.options;
    match id {
        FieldId::Adjust(0) if x.kind == FileKind::Webp => o.webp_quality = (v.round() as u32).clamp(1, 100) as u8,
        FieldId::Adjust(0) => o.quality = (v.round() as u32).clamp(1, 100) as u8,
        _ => {}
    }
}

/// The export settings dialog, laid out as measured (the rows' places at 150 %, the format's own
/// block after the preview's moving the rest down).
/// The New dialog as measured (1006 x 1066 px at 150 %, positions in its own pixels at 150 %):
/// the project kinds (the illustration chosen; the others greyed), the file name, the preset and
/// unit, the canvas block (orientation, width and height with the sizes list, resolution, the
/// expression colour, paper colour, template, the canvas's shape), the colour profile, the
/// animation option (not built) and timelapse recording (Off only).
/// Narrower than that (the tablet's screen, measured at 640 units), the left part stays where it
/// is, the right column (OK, Cancel, the unit, the preset's buttons) moves left by what is missing
/// and the fields and the canvas block narrow by as much, the block keeping a scroll track 5.2
/// units wide at its right and the canvas's shape fitted from 374.8 units in to 19.6 short of the
/// track.
fn new_canvas(out: &mut Out, r: R, n: &NewCanvas, th: &Theme, field: Option<FieldId>, tablet: bool) {
    // (with Add to presets open the field typed is its name)
    let field = field.filter(|_| n.user.add.is_none());
    let px = |v: f32| v / 1.5;
    // the tablet's title bar is shorter: what stands under the project row moves up by as much
    let dy = if tablet { TABLET_TITLE - px(38.0) } else { 0.0 };
    // Canvas Properties: the change layout's rows higher than New's by `lift` units while they are
    // drawn (see [`PROPERTIES_UP`])
    let props = n.properties;
    let lift = std::cell::Cell::new(0.0_f32);
    let head = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + px(x), r.y + px(y), px(w), px(h));
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + px(x), r.y + px(y) + dy - lift.get(), px(w), px(h));
    // the tablet's lines one device pixel; its fields on the canvas block darker (measured)
    let rim = if tablet { super::layout::DEVICE_LINE } else { 1.0 / 1.5 };
    let block_field = if tablet { th.segment } else { th.field };
    // the tablet's rims lighter, the block's fields' a little darker; its words smaller (measured)
    let rim_of = |fill: u32| match (tablet, fill == block_field) {
        (false, _) => th.button_rim,
        (true, true) => th.tablet_block_rim,
        (true, false) => th.tablet_rim,
    };
    // a rimmed box: the tablet's rounded (measured), the desktop's square
    let boxed = |out: &mut Out, b: R, fill: u32| {
        if tablet {
            tablet_rimmed(out, b, rim_of(fill), fill);
        } else {
            out.rect(b, fill);
            out.outline(b, rim_of(fill), rim, 0.0);
        }
    };
    let ts = if tablet { TABLET_TEXT } else { TEXT };
    // a group's heading on the desktop: its letters at seven eighths of their width, as tall as the
    // other words' (measured at 150 %: "Canvas" 53 px of ink for 60, "Color profile" 84 for 96,
    // "Create animated illustration" 189 for 216)
    let heading_room = |text: &str| super::build::text_width(text, ts) * if tablet { 1.0 } else { NEW_HEADING_FIT };
    // what the dialog lacks of its measured width, in the 150 % pixels `at` takes
    let short = (NEW_SIZE.0 - r.w).max(0.0) * 1.5;
    // and of its height (ours: a screen lower than it is tall): the block's empty foot goes first, then
    // room between its groups, so that Record timelapse stays in the dialog
    let low = ((if tablet { TABLET_NEW_HEIGHT } else { NEW_SIZE.1 }) - r.h).max(0.0);
    let spare = NEW_FOOT_ROOM + if props { PROPERTIES_UP[1] } else { 0.0 };
    let closer = std::cell::Cell::new((low - spare).max(0.0));
    let close_up = |most: f32| {
        let by = closer.get().min(most);
        closer.set(closer.get() - by);
        lift.set(lift.get() + by);
    };
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, if tablet { TABLET_FRAME } else { 1.0 }, 0.0);
    let title = if tablet { R::new(r.x, r.y, r.w, TABLET_TITLE) } else { at(0.0, 0.0, 1006.0 - short, 38.0) };
    out.rect(title, th.header);
    let words = if props { "Canvas Properties" } else { "New" };
    out.system_words(title, words, if tablet { TABLET_TITLE_TEXT } else { TEXT }, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, title.h);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    out.clip(r);
    let label = |out: &mut Out, right: f32, cy: f32, text: &str, live: bool| {
        let w = super::build::text_width(text, ts) + 4.0;
        let b = R::new(r.x + px(right) - w, r.y + px(cy) + dy - lift.get() - 9.0, w, 18.0);
        out.text(b, text, ts, if live { th.text } else { th.text_disabled }, Align::Right);
    };
    let button = |out: &mut Out, b: R, text: &str, action: Action, chosen: bool| {
        let fill = if chosen { th.default_button } else { th.field };
        if tablet {
            tablet_rimmed(out, b, th.tablet_rim, fill);
        } else {
            out.round(b, fill, 2.0);
            out.outline(b, if chosen { th.default_button_rim } else { th.button_rim }, rim, 2.0);
        }
        // the tablet's default button's words as its message boxes' (measured on OK: #DBEBF0)
        let words = if tablet && chosen { ask_look(th).default_text } else { th.text };
        out.text(b, text, ts, words, Align::Centre);
        out.hit(b, Hit::Act(action));
    };
    let value_box = |out: &mut Out, b: R, text: String, id: Option<FieldId>, fill: u32| {
        boxed(out, b, fill);
        if id.is_none() || field != id {
            let colour = if id.is_some() { th.text } else { th.text_disabled };
            out.text(R::new(b.x + 4.0, b.y, b.w - 6.0, b.h), text, ts, colour, Align::Left);
        }
        if let Some(id) = id {
            out.hit(b, Hit::Field(id));
        }
    };
    // (the tablet's chevron as measured, [`TABLET_LIST_MARK`]: its ink and place; centred in a box
    // with no words, as large as the box is tall)
    let dropdown = |out: &mut Out, b: R, text: &str, press: Option<Hit>, fill: u32, mark: (u32, f32)| {
        boxed(out, b, fill);
        let colour = if press.is_some() { th.text } else { th.text_disabled };
        out.text(R::new(b.x, b.y, b.w - 18.0, b.h), text, ts, colour, Align::Centre);
        if tablet {
            let [measured, _] = super::bar_settings::LIST_CHEVRON_BOX;
            let (ink, inset) = mark;
            let cx = if text.is_empty() { b.x + b.w / 2.0 } else { b.right() - inset / 2.5 };
            super::bar_settings::list_chevron(out, cx, b.y + b.h / 2.0, b.h * 2.5 / measured, ink);
        } else {
            out.icon(R::new(b.right() - 18.0, b.y, 16.0, b.h), Icon::ChevronDown, 12.0, th.icon);
        }
        out.hit(b, press.unwrap_or(Hit::Block));
    };
    let [lit_mark, mark, short_mark] = TABLET_LIST_MARK.map(|(ink, inset)| (th.pick(ink, th.icon), inset));
    // what isn't built yet but stands lit in the measured dialog: a press says so, the dialog kept
    let not_yet = Some(Hit::Act(Action::NotYet));
    // (the tablet's boxes 40 px on whole pixels at their measured places, `tablet_box`: px from the
    // dialog's left and top; their tick the sub tool rows' (measured the same); their words from
    // `TABLET_NEW_CHECK_WORDS` after the box)
    let check = |out: &mut Out, x: f32, cy: f32, on: bool, text: &str, press: Option<Hit>, tablet_box: [f32; 2]| {
        // (the checks stand on the canvas block: the tablet's in its fields' grey)
        let words_by = at(x, cy - 11.5, 23.0, 23.0);
        let ink = if press.is_some() { th.text } else { th.text_disabled };
        let b = if tablet {
            let [left, top] = tablet_box.map(|v| v / 2.5);
            let [_, size] = super::palettes::SUB_CHECK;
            R::new(r.x + left, r.y + top - lift.get(), size, size)
        } else {
            words_by
        };
        boxed(out, b, block_field);
        if on && tablet {
            super::palettes::sub_tick(out, b, super::palettes::SUB_TICK, ink);
        } else if on {
            out.icon(b, Icon::Check, 12.0, ink);
        }
        let colour = if press.is_some() { th.text } else { th.text_disabled };
        let (wx, wy) = if tablet {
            let [after, up] = TABLET_NEW_CHECK_WORDS;
            (b.right() + after, words_by.y - 2.0 - up)
        } else {
            (words_by.right() + 4.0, words_by.y - 2.0)
        };
        let t = R::new(wx, wy, super::build::text_width(text, ts) + 6.0, words_by.h + 4.0);
        // (a group's heading squeezed on the desktop as "Canvas" is)
        let room = if x < 46.0 { heading_room(text) } else { t.w };
        out.text_fitted(t, text, ts, colour, Align::Left, room);
        if let Some(press) = press {
            out.hit(R::new(b.x, b.y, t.right() - b.x, b.h), press);
        }
    };
    let rule = |out: &mut Out, x0: f32, x1: f32, y: f32| {
        out.hline(r.x + px(x0), r.x + px(x1), r.y + px(y) + dy - lift.get(), th.separator)
    };
    // the project kinds: the illustration chosen (the others: pages and animation aren't built)
    // (the project row and OK and Cancel stand where the desktop's do, under either title bar).
    // Canvas Properties hides the row (read: the dialog's builder hides the kinds list and its
    // label when a canvas's properties are changed), its room left empty
    if !props {
        label(out, 127.0, 90.0 - dy * 1.5, "Project:", true);
        let (kind, chevron, chosen) = if tablet {
            let [x, y, w, h] = TABLET_KINDS;
            (R::new(r.x + x, r.y + y, w, h), TABLET_KINDS_CHEVRON, th.segment_chosen)
        } else {
            (head(150.0, 52.0, 64.0, 74.0), px(21.0), th.default_button)
        };
        let kinds = NEW_KINDS;
        let across = kinds.len() as f32 * kind.w;
        let line = if tablet { rim } else { 0.0 };
        let strip = R::new(kind.x - line, kind.y - line, across + chevron + 2.0 * line, kind.h + 2.0 * line);
        if tablet {
            // the chosen kind's blue reaches under the strip's rim to its outer edge, and the rim's inside
            // corners show the blue, not the strip's grey (measured: the corner pixel #6B7280, its
            // neighbours #8F939D, the pixel inside them #8591AA, 60 % blue and 40 % rim; a rim over the
            // grey gives #626262): the blue under the rim, then the rimmed strip filled blue up to the
            // chosen kind's right edge and grey after it, each drawn whole and clipped at that edge (a
            // grey drawn over the blue left a blue tint in the right end's inside corners, #747883
            // where the reference has #7A7A7A)
            out.round(R::new(strip.x, strip.y, kind.w + line, strip.h), chosen, TABLET_KIND_UNDER * line);
            let split = kind.x + kind.w;
            out.clip(R::new(strip.x, strip.y, split - strip.x, strip.h));
            tablet_rimmed(out, strip, rim_of(th.field), chosen);
            out.unclip();
            out.clip(R::new(split, strip.y, strip.right() - split, strip.h));
            tablet_rimmed(out, strip, rim_of(th.field), th.field);
            out.unclip();
        } else {
            boxed(out, strip, th.field);
        }
        for (k, icon) in kinds.iter().enumerate() {
            let b = R::new(kind.x + kind.w * k as f32, kind.y, kind.w, kind.h);
            if k == 0 && !tablet {
                out.rect(b, chosen);
            }
            // the comic (a work of many pages) and the animation kinds: their own forms
            // (`ui::story`, `ui::animation::draw_new`)
            let comic = k == 2;
            let animation = k + 1 == kinds.len();
            if comic {
                out.hit(b, Hit::Act(Action::Story(super::story::StoryAction::Kind(2))));
            }
            if animation {
                out.hit(b, Hit::Act(Action::Anim(super::animation::AnimAction::NewKind(k as u8))));
            }
            let ink = match (k, comic || animation) {
                (0, _) => th.text_chosen,
                (_, true) => th.icon,
                _ => th.icon_disabled,
            };
            out.icon(b, *icon, 26.0, ink);
        }
        if tablet {
            let (ink, inset) = TABLET_KINDS_MARK;
            let ink = th.pick(ink, th.icon);
            super::bar_settings::list_chevron(out, strip.right() - inset / 2.5, strip.y + strip.h / 2.0, 1.0, ink);
        } else {
            let more = R::new(kind.x + across, kind.y, chevron, kind.h);
            out.icon(more, Icon::ChevronDown, 11.0, th.icon_disabled);
        }
    }
    // OK and Cancel (the tablet's on whole pixels as measured, see [`TABLET_NEW_BUTTONS`])
    let (ok_r, cancel_r) = if tablet {
        let p = super::layout::DEVICE_LINE;
        let [before, ok_top, cancel_top, w, h] = TABLET_NEW_BUTTONS;
        let at_top = |top: f32| R::new(r.right() - before * p, r.y + top * p, w * p, h * p);
        (at_top(ok_top), at_top(cancel_top))
    } else {
        (head(862.0 - short, 52.0, 120.0, 37.0), head(862.0 - short, 97.0, 120.0, 37.0))
    };
    button(out, ok_r, "OK", Action::DialogOk, true);
    button(out, cancel_r, "Cancel", Action::DialogCancel, false);
    // the file name's box, the preset's, its two buttons and the unit's list (the tablet's as measured:
    // see [`TABLET_NEW_NAME`])
    let [name_r, preset_r, save_r, delete_r, unit_r] = if tablet {
        let p = super::layout::DEVICE_LINE;
        let row = |[top, left, before]: [f32; 3]| {
            R::new(r.x + left * p, r.y + top * p, r.w - (left + before) * p, TABLET_NEW_BOX * p)
        };
        let from_right = |before: f32, w: f32| {
            R::new(r.right() - before * p, r.y + TABLET_NEW_PRESET[0] * p, w * p, TABLET_NEW_BOX * p)
        };
        let [save, delete, across] = TABLET_NEW_PRESET_BUTTONS;
        let [unit, unit_w] = TABLET_NEW_UNIT;
        [
            row(TABLET_NEW_NAME),
            row(TABLET_NEW_PRESET),
            from_right(save, across),
            from_right(delete, across),
            from_right(unit, unit_w),
        ]
    } else {
        [
            at(142.0, 136.0, 660.0 - short, 36.0),
            at(142.0, 226.0, 555.0 - short, 37.0),
            at(705.0 - short, 226.0, 37.0, 37.0),
            at(752.0 - short, 226.0, 37.0, 37.0),
            at(908.0 - short, 226.0, 75.0, 37.0),
        ]
    };
    // (Canvas Properties has neither the file name nor the preset rows)
    if !props {
        // the file's name
        label(out, 127.0, 154.0, "File name:", true);
        value_box(out, name_r, n.name.clone(), Some(FieldId::DialogName), th.field);
        // the preset: the one the values match, else Custom (see [`NewCanvas::preset`])
        label(out, 127.0, 245.0, "Preset:", true);
        let preset = n.preset().and_then(|i| n.preset_names().into_iter().nth(i));
        let preset = preset.unwrap_or_else(|| "Custom".to_owned());
        dropdown(out, preset_r, &preset, Some(Hit::Choice(ChoiceId::NewPreset)), th.field, lit_mark);
        boxed(out, save_r, th.field);
        out.icon(save_r, Icon::DownloadTray, 14.0, th.icon);
        // (Add to presets, lit as measured)
        out.hit(save_r, Hit::Toggle(ToggleId::NewPreset(super::new_presets::ADD)));
        // the delete button: lit while the box names a preset added (asked first), else greyed (the
        // tablet's a flat face with no rim, measured with UXGA named)
        if n.shown_user().is_some() {
            boxed(out, delete_r, th.field);
            out.icon(delete_r, Icon::Delete, 14.0, th.icon);
            out.hit(delete_r, Hit::Toggle(ToggleId::NewPreset(super::new_presets::DELETE)));
        } else {
            if tablet {
                out.round(delete_r, th.tablet_greyed, super::layout::TABLET_CORNER);
            } else {
                out.rect(delete_r, th.field);
                out.outline(delete_r, rim_of(th.field), rim, 0.0);
            }
            out.icon(delete_r, Icon::Delete, 14.0, th.icon_disabled);
        }
    }
    // the unit (the fields' lengths shown in it); Canvas Properties' higher (the tablet's on whole
    // pixels)
    let [unit_up, block_up] = if props { PROPERTIES_UP } else { [0.0, 0.0] };
    let unit_up = if tablet { (unit_up * 2.5).round() / 2.5 } else { unit_up };
    lift.set(unit_up);
    let unit_r = R::new(unit_r.x, unit_r.y - unit_up, unit_r.w, unit_r.h);
    label(out, 900.0 - short, 245.0, "Unit:", true);
    let unit = NEW_UNITS.get(n.unit).map_or("px", |u| u.0);
    dropdown(out, unit_r, unit, Some(Hit::Choice(ChoiceId::NewUnit)), th.field, mark);
    // the canvas block on its darker panel (the tablet's: its own measured top and foot, as far in
    // from either side); Canvas Properties' from higher to the same foot, all in it higher
    lift.set(block_up);
    let block = if tablet {
        let (top, foot) = TABLET_NEW_BLOCK;
        let x = TABLET_NEW_BLOCK_IN;
        R::new(r.x + x, r.y + top - block_up, r.w - 2.0 * x, foot - top + block_up - low)
    } else {
        let b = at(22.0, 274.0, 960.0 - short, 732.0);
        R::new(b.x, b.y, b.w, b.h + block_up - low)
    };
    out.rect(block, th.list);
    let track = R::new(block.right() - NEW_TRACK, block.y, NEW_TRACK, block.h);
    if short > 0.0 {
        out.rect(track, th.scroll_track);
    }
    let canvas = at(31.0, 278.0, 80.0, 24.0);
    out.text_fitted(canvas, "Canvas", ts, th.text, Align::Left, heading_room("Canvas"));
    rule(out, 99.0, 954.0 - short, 289.0);
    let swap = at(51.0, 315.0, 30.0, 61.0);
    boxed(out, swap, block_field);
    out.icon(swap, Icon::Swap, 16.0, th.icon);
    out.hit(swap, Hit::Act(Action::DialogSwap));
    // the tablet's block fields 63 px tall from their measured tops (see [`TABLET_NEW_FIELDS`])
    let field_at = |x: f32, y: f32, w: f32, h: f32, k: usize| {
        let b = at(x, y, w, h);
        let p = super::layout::DEVICE_LINE;
        // (the tablet's edges on whole pixels: measured, Width 403-614 and its list 702-926)
        let snap = |v: f32| (v / p).round() * p;
        match TABLET_NEW_FIELDS.get(k) {
            Some(top) if tablet => {
                R::new(snap(b.x), r.y + top * p - lift.get(), snap(b.right()) - snap(b.x), TABLET_NEW_BOX * p)
            }
            _ => b,
        }
    };
    label(out, 234.0, 326.0, "Width:", true);
    value_box(out, field_at(242.0, 307.0, 127.0, 37.0, 0), n.shown(0), Some(FieldId::DialogWidth), block_field);
    out.icon(field_at(385.0, 307.0, 20.0, 37.0, 0), Icon::ChevronRight, 11.0, th.icon);
    let size_name = SIZES.get(n.size).map_or("Custom", |s| s.0);
    dropdown(
        out,
        field_at(421.0, 307.0, 135.0, 37.0, 0),
        size_name,
        Some(Hit::Choice(ChoiceId::DialogSize)),
        block_field,
        mark,
    );
    label(out, 234.0, 371.0, "Height:", true);
    value_box(out, field_at(242.0, 352.0, 127.0, 37.0, 1), n.shown(1), Some(FieldId::DialogHeight), block_field);
    out.icon(field_at(385.0, 352.0, 20.0, 37.0, 1), Icon::ChevronRight, 11.0, th.icon);
    label(out, 234.0, 417.0, "Resolution:", true);
    value_box(out, field_at(242.0, 398.0, 127.0, 37.0, 2), n.dpi.to_string(), Some(FieldId::DialogDpi), block_field);
    // (the tablet's measured: rims 627 and 689 px)
    let (dpi_x, dpi_w) = if tablet { (376.0, 38.0) } else { (377.0, 37.0) };
    let dpi_list = field_at(dpi_x, 398.0, dpi_w, 37.0, 2);
    dropdown(out, dpi_list, "", Some(Hit::Choice(ChoiceId::DialogDpi)), block_field, mark);
    label(out, 234.0, 462.0, "Basic expression color:", true);
    // (the tablet's measured: rims 402 and 695 px)
    let expression = field_at(241.0, 443.0, if tablet { 176.5 } else { 176.0 }, 37.0, 3);
    let expression_name =
        craftstudiopaint_engine::fills::Expression::NAMES.get(n.expression).copied().unwrap_or("Color");
    let expression_press = Some(Hit::Choice(ChoiceId::NewExpression));
    if tablet {
        // its picture and its words side by side, centred as measured (see [`TABLET_EXPRESSION_BOX`])
        boxed(out, expression, block_field);
        let p = super::layout::DEVICE_LINE;
        let [slot, after, short] = TABLET_EXPRESSION_BOX.map(|v| v * p);
        let words = super::build::text_width(expression_name, ts);
        let left = expression.x + (expression.w - short) / 2.0 - (slot + after + words) / 2.0;
        let middle = expression.y + expression.h / 2.0;
        expression_picture(out, left + slot / 2.0, middle, n.expression, th);
        let words_at = R::new(left + slot + after, expression.y, words + 4.0, expression.h);
        out.text(words_at, expression_name, ts, th.text, Align::Left);
        let [measured, _] = super::bar_settings::LIST_CHEVRON_BOX;
        let (ink, inset) = lit_mark;
        super::bar_settings::list_chevron(
            out,
            expression.right() - inset / 2.5,
            middle,
            expression.h * 2.5 / measured,
            ink,
        );
        out.hit(expression, Hit::Choice(ChoiceId::NewExpression));
    } else {
        dropdown(out, expression, expression_name, expression_press, block_field, lit_mark);
    }
    // the canvas's shape
    let p = if short > 0.0 {
        let x = r.x + 374.8;
        R::new(x, r.y + px(318.0) + dy - lift.get(), (track.x - 19.6 - x).max(1.0), px(264.0))
    } else {
        at(575.0, 318.0, 352.0, 264.0)
    };
    out.rect(p, th.list);
    let s = (p.w / n.width.max(1) as f32).min(p.h / n.height.max(1) as f32);
    let shape = p.centred(n.width as f32 * s, n.height as f32 * s);
    out.rect(shape, if n.paper { n.paper_colour } else { th.surround });
    out.outline(shape, th.button_rim, rim, 0.0);
    check(out, 46.0, 552.5, n.paper, "Paper color", Some(Hit::Toggle(ToggleId::DialogPaper)), TABLET_NEW_CHECKS[0]);
    let swatch = field_at(241.0, 532.0, 173.0, 38.0, 4);
    boxed(out, swatch, block_field);
    if tablet {
        // measured: the white 11 px in, a one-pixel gap of the block's grey round it
        let [gap, white] = TABLET_SWATCH_IN;
        out.rect(swatch.inset(gap), th.list);
        out.rect(swatch.inset(white), n.paper_colour);
    } else {
        out.rect(swatch.inset(px(6.0)), n.paper_colour);
    }
    out.hit(swatch, Hit::Act(Action::NewPaperColour));
    // the template and the colour profile lit, as measured; what they do isn't built (no templates, sRGB
    // only): a press on one says so. Canvas Properties
    // hides the template's row (read: the canvas panel hides it when changing a project), its room
    // left empty (GUESS)
    if !props {
        check(out, 46.0, 595.5, false, "Template", not_yet, TABLET_NEW_CHECKS[1]);
    }
    close_up(10.0);
    // the colour profile (ours sRGB: shown, not changeable)
    check(out, 31.0, 643.5, true, "Color profile", not_yet, TABLET_NEW_CHECKS[2]);
    rule(out, 160.0, 954.0 - short, 643.0);
    // (the tablet's words a pixel higher, the list's right rim at 1050 px: measured)
    let [work_up, embed_up, embed_label_fit, embed_value_fit] =
        if tablet { TABLET_NEW_PROFILE } else { [0.0, 0.0, 1.0, 1.0] };
    label(out, 249.0, 682.0 - work_up * 1.5, "Working profile:", true);
    let work_w = if tablet { TABLET_NEW_WORKING_W } else { 373.0 };
    // its list: the profiles under their headings (ours sRGB only: another says it isn't built)
    let work_list = field_at(256.0, 664.0, work_w, 36.0, 5);
    let profiles = Some(Hit::Choice(ChoiceId::WorkingProfile));
    dropdown(out, work_list, WORKING_PROFILES[0], profiles, block_field, lit_mark);
    // the embedded profile's words 3 px higher and as wide as the tablet's (its face narrower than
    // ours: set a little smaller to take the measured room, as the palettes' tabs)
    let embed = "Embedded profile:";
    let ets = ts * embed_label_fit;
    let w = super::build::text_width(embed, ets) + 4.0;
    let b = R::new(r.x + px(249.0) - w, r.y + px(728.0 - embed_up * 1.5) + dy - lift.get() - 9.0, w, 18.0);
    out.text(b, embed, ets, th.text, Align::Right);
    let value = at(300.0, 716.0 - embed_up * 1.5, 286.0, 24.0);
    out.text(value, "sRGB IEC61966-2.1", ts * embed_value_fit, th.text, Align::Centre);
    close_up(20.0);
    // the link (the tablet's: blue, underlined, measured); it would go online: not built
    let link_up = if tablet { TABLET_NEW_LINK[0] * 1.5 } else { 0.0 };
    let link = at(46.0, 787.0 - link_up, 200.0, 24.0);
    let link_text = "About color profiles";
    let link_ink = th.pick(NEW_LINK, NEW_LINK_LIGHT);
    out.text(link, link_text, ts, link_ink, Align::Left);
    let link_w = super::build::text_width(link_text, ts);
    if tablet {
        let [_, top, thick, from] = TABLET_NEW_LINK;
        out.rect_a(R::new(r.x + from, r.y + top - lift.get(), link_w, thick), 0xFF00_0000 | link_ink, 0.0);
    } else {
        out.rect(R::new(link.x, link.bottom() - 2.0, link_w, 1.0 / 1.5), link_ink);
    }
    out.hit(R::new(link.x, link.y, link_w, link.h), Hit::Act(Action::NotYet));
    close_up(12.0);
    // the animated illustration: its note (our words), or while it is ticked its settings (GUESS: greyed
    // for a canvas made already)
    let tick = (!props).then_some(Hit::Toggle(ToggleId::Anim(super::animation::T_ILLUSTRATED)));
    let on = n.illustrated.on && !props;
    check(out, 31.0, 843.5, on, "Create animated illustration", tick, TABLET_NEW_CHECKS[3]);
    rule(out, 265.0, 954.0 - short, 843.0);
    if on {
        // (from the official help's picture: rows 45 px apart, the labels ending at 218 px, the number's
        // box and its list, the time, the rate's list; on a screen too low for them, one row in the
        // note's room: ours)
        let roomy = low <= NEW_CELS_LOW;
        let [cels, time, rate] = if roomy { [880.5, 925.5, 970.5] } else { [888.0; 3] };
        let a = n.illustrated;
        label(out, 218.0, cels, "Number of cels:", true);
        let id = FieldId::Anim(super::animation::F_CELS);
        value_box(out, at(226.0, cels - 18.5, 98.0, 37.0), a.cels.to_string(), Some(id), block_field);
        let list = |k: u8| Some(Hit::Choice(ChoiceId::Anim(k)));
        dropdown(out, at(332.0, cels - 18.5, 37.0, 37.0), "", list(super::animation::NEW_CELS), block_field, mark);
        let seconds = format!("{:.1} seconds", a.seconds());
        let (rate_x, time_x) = if roomy { (226.0, 226.0) } else { (500.0, 658.0) };
        if roomy {
            label(out, 218.0, time, "Playback time:", true);
        }
        out.text(at(time_x, time - 13.0, 200.0, 26.0), seconds, ts, th.text, Align::Left);
        label(out, rate_x - 8.0, rate, "Frame rate:", true);
        let fps = format!("{} fps", a.fps);
        dropdown(out, at(rate_x, rate - 18.5, 143.0, 37.0), &fps, list(super::animation::NEW_FPS), block_field, mark);
    } else if tablet {
        let [left, top, size, words, first, pitch] = TABLET_NEW_NOTE.map(|v| v / 2.5);
        super::bar_settings::info_mark(out, R::new(r.x + left, r.y + top - lift.get(), size, size), th.list, th);
        for (k, line) in NEW_ANIMATION_NOTE.iter().enumerate() {
            let b = R::new(r.x + words, r.y + first - lift.get() + pitch * k as f32, r.w - words, pitch);
            out.text(b, *line, ts, th.text, Align::Left);
        }
    } else {
        super::bar_settings::info_mark(out, at(34.0, 868.0, 42.0, 42.0), th.list, th);
        for (k, line) in NEW_ANIMATION_NOTE.iter().enumerate() {
            out.text(at(84.0, 866.0 + 24.0 * k as f32, 600.0, 24.0), *line, ts, th.text, Align::Left);
        }
    }
    // the timelapse: its list lit, Off ours (no recording yet: the others say so); the tablet's words
    // at the block's left and the list 20 units tall, both measured (read: where New's stands in
    // Canvas Properties too)
    lift.set(low);
    let timelapse = Some(Hit::Choice(ChoiceId::NewTimelapse));
    if tablet {
        let (y, h) = TABLET_NEW_TIMELAPSE;
        let y = y - low;
        let words = R::new(block.x, r.y + y, px(337.0) - (block.x - r.x), h);
        out.text(words, "Record timelapse:", ts, th.text, Align::Left);
        dropdown(
            out,
            R::new(r.x + px(337.0), r.y + y, px(270.0), h),
            NEW_TIMELAPSE.get(n.timelapse).copied().unwrap_or("Off"),
            timelapse,
            th.field,
            short_mark,
        );
    } else {
        // (its words from the block's left, as measured: their ink 24 px into the dialog)
        let words = at(22.5, 1021.0, 300.0, 24.0);
        out.text(words, "Record timelapse:", ts, th.text, Align::Left);
        dropdown(
            out,
            at(337.0, 1015.0, 270.0, 36.0),
            NEW_TIMELAPSE.get(n.timelapse).copied().unwrap_or("Off"),
            timelapse,
            th.field,
            mark,
        );
    }
    out.unclip();
}

/// The New dialog's measured size (1006 x 1066 px at 150 %, its title bar included), and the
/// scroll track its canvas block keeps when the dialog is narrower (measured on the tablet: 5.2
/// units, the scroll tracks' grey).
pub const NEW_SIZE: (f32, f32) = (1006.0 / 1.5, 1066.0 / 1.5);
const NEW_TRACK: f32 = 5.2;
/// The empty room under the animated illustration's note, but for a margin.
const NEW_FOOT_ROOM: f32 = 60.0;
/// How much lower than the dialog a screen may be for the animated illustration's three rows to show.
const NEW_CELS_LOW: f32 = 8.0;
/// How wide its groups' headings are set on the desktop, of their own width.
pub(crate) const NEW_HEADING_FIT: f32 = 0.875;

/// The project kinds' pictures in the New dialog's strip, in the reference's order (read: 1
/// Illustration, 2 Comic, 3 Printing of fanzine, 4 Show all comic settings, 5 Animation, 6 Webtoon).
pub const NEW_KINDS: [Icon; 6] =
    [Icon::New, Icon::FramePanels, Icon::FrameDivide, Icon::Open, Icon::LauncherSettings, Icon::KindAnimation];
/// How much higher than New's Canvas Properties' unit row and its canvas block start (read from
/// the tablet app's interface resource, units: the unit row from 70 against 125, the block's frame
/// from 105 against 155 down to the same 635; Record timelapse where New's is).
pub const PROPERTIES_UP: [f32; 2] = [55.0, 50.0];

/// The tablet app's dialogs (measured on its New dialog, 2.5 px a unit): a frame 13 px thick all
/// round and a title bar 60 px tall over it, both the title bar's grey (`#383838`).
pub const TABLET_FRAME: f32 = 5.2;
pub const TABLET_TITLE: f32 = 24.0;
/// The tablet app's New dialog's words (measured: capitals 20 px tall at 2.5 px a unit, "File name:"
/// 122 px across; the title's 25 px), in the size our faces set them so (capitals 0.733 of it).
pub const TABLET_TEXT: f32 = 20.0 / 2.5 / 0.733;
pub const TABLET_TITLE_TEXT: f32 = 25.0 / 2.5 / 0.733;
/// Its paper swatch (measured): a one-pixel gap of the block's grey 10 px in, the white from 11 px.
const TABLET_SWATCH_IN: [f32; 2] = [4.0, 4.4];

/// The tablet app's New dialog (measured, 2.5 px a unit, from its top): 1772 px tall; the project
/// kinds 103 px across from 244 px in and 86 px down, 123 px tall, with a 29 px chevron after the
/// sixth, all in a one-pixel rim; the canvas block from 448 to 1672 px down, 38 px in from either
/// side; "Record timelapse:" at the block's left with its list 50 px tall from 1692 px.
pub const TABLET_NEW_HEIGHT: f32 = 708.8;
const TABLET_KINDS: [f32; 4] = [97.6, 34.4, 41.2, 49.2];
const TABLET_KINDS_CHEVRON: f32 = 11.6;
/// The corner, in px, of the chosen kind's blue under the kinds strip's rim on the tablet: fitted to
/// the measured corner pixel #6B7280 and its neighbours #8F939D under the rim's 2.25 px corner (the
/// blue lights 35 % of the corner pixel, 90 % of its neighbours).
pub const TABLET_KIND_UNDER: f32 = 2.07;

/// The tablet's New dialog's check boxes, px from the dialog's left and top (measured upright in
/// `75-new`, the dialog's top at 443 px: Paper color 77-116 x 1340-1379, Template 77-116 x 1412-1451,
/// Color profile 52-91 x 1491-1530, Create animated illustration 52-91 x 1823-1862; ours were 38.3 px
/// boxes on half pixels, up to 3.4 px off).
pub const TABLET_NEW_CHECKS: [[f32; 2]; 4] = [[77.0, 897.0], [77.0, 969.0], [52.0, 1048.0], [52.0, 1380.0]];
/// The tablet's New dialog's check boxes' words: their start after the box's right edge and how much
/// higher than ours were, units (measured in `75-new`: the ink of "Paper color" from 123 px after its
/// box's 116, "Template" from 121, "Color profile" and "Create animated illustration" from 97 after
/// 91, a pixel higher than ours; ours were 4 px right: our faces' first letters start a pixel or two
/// into their advance).
pub const TABLET_NEW_CHECK_WORDS: [f32; 2] = [4.0 / 2.5, 1.0 / 2.5];
/// The tablet's New dialog's colour profile rows (measured in `75-new`, units): "Working profile:" a
/// pixel higher than ours (ink from 1564 px), "Embedded profile:" and its value three higher (1639 and
/// 1640); those two set at 0.957 and 0.912 of the dialog's size so they take the measured room (their
/// ink 225 and 218 px across; ours were 235 and 239: the tablet's face is narrower, its figures most).
pub const TABLET_NEW_PROFILE: [f32; 4] = [1.0 / 2.5, 3.0 / 2.5, 225.0 / 235.0, 218.0 / 239.0];
/// The working profile list's width at 150 % (measured: its right rim at 1050 px; ours at 1047).
const TABLET_NEW_WORKING_W: f32 = 374.5;
/// The working profiles a new canvas may take, by their fixed names: five RGB, then ten CMYK; the first
/// is ours (the others aren't built).
pub const WORKING_PROFILES: [&str; 15] = [
    "sRGB IEC61966-2.1 (Default)",
    "Adobe RGB (1998)",
    "Apple RGB",
    "ColorMatch RGB",
    "Display P3",
    "Europe ISO Coated FOGRA27",
    "Euroscale Uncoated v2",
    "Japan Color 2001 Coated",
    "Japan Color 2001 Uncoated",
    "Japan Color 2002 Newspaper",
    "Japan Web Coated (Ad)",
    "U.S. Sheetfed Coated v2",
    "U.S. Sheetfed Uncoated v2",
    "U.S. Web Coated (SWOP) v2",
    "U.S. Web Uncoated v2",
];
/// The tablet's working profile list's headings (measured): each before the profile at its place.
pub const WORKING_PROFILE_HEADINGS: [(usize, &str); 2] = [(0, "RGB"), (5, "CMYK")];
/// The tablet's New dialog's list chevrons (measured, see `bar_settings::LIST_CHEVRON`): their ink and
/// their middle's distance from the box's right edge in px: the preset's, the expression colour's and
/// the working profile's `#DADADA`, the unit's, the size's and the resolution's `#BFBFBF`, 22.5 px in
/// (the resolution's centred in its box with no words); the timelapse's `#BFBFBF`, 19.5 px in (its box
/// 50 px tall, the chevron 21 x 12 px of ink).
const TABLET_LIST_MARK: [(u32, f32); 3] = [(0xDADADA, 22.5), (0xBFBFBF, 22.5), (0xBFBFBF, 19.5)];
/// The tablet's basic expression colour box (measured in New, the box 402-695 px): its picture and its
/// words side by side, the pair centred in the box less 35 px at its right (Color's picture's ink
/// 474-512 px, its words' 525-588: the pair's middle at 531.5); `[slot, words after, short]` px: the
/// picture centred in a 39 px slot (Color's ink across), the words' box 11 px after it (our face's ink
/// a pixel into its box: 12 px clear, as measured).
pub const TABLET_EXPRESSION_BOX: [f32; 3] = [39.0, 11.0, 35.0];
/// The expression colour pictures (our own drawings, `tools/icons/draw_icons.py`), each drawn in
/// layers of one colour, in order: Color three discs chained red, green and blue; Gray a ring round
/// a disc split dark and light down its middle; Monochrome a frame round a solid half. The colours as
/// measured on the tablet (the discs `#CD5E5E`, `#75CD62`, `#609BCD`; the greys `#5C5C5C`, `#B2B2B2`).
pub const EXPRESSION_PICTURES: [&[(Icon, u32)]; 3] = [
    &[(Icon::ExpressionRed, 0xCD5E5E), (Icon::ExpressionGreen, 0x75CD62), (Icon::ExpressionBlue, 0x609BCD)],
    &[(Icon::ExpressionGreyDark, 0x5C5C5C), (Icon::ExpressionGreyLight, 0xB2B2B2)],
    &[(Icon::ExpressionMono, 0xB2B2B2)],
];
/// Their square in device px (measured: Gray's and Monochrome's ink 35 px across, Color's 39 x 37;
/// ours span 18 of the drawing's 24 units, Color's 20.06 x 19.03).
pub const EXPRESSION_PICTURE_PX: f32 = 24.0 * 35.0 / 18.0;

/// Expression colour `i`'s picture (see [`EXPRESSION_PICTURES`]) centred on (`cx`, `cy`).
/// (Monochrome's in the light interface its icons' grey: on white its own hardly showed.)
pub(crate) fn expression_picture(out: &mut Out, cx: f32, cy: f32, i: usize, th: &Theme) {
    let side = EXPRESSION_PICTURE_PX * super::layout::DEVICE_LINE;
    let r = R::new(cx - side / 2.0, cy - side / 2.0, side, side);
    for (icon, colour) in EXPRESSION_PICTURES.get(i).copied().unwrap_or(&[]) {
        let ink = if *icon == Icon::ExpressionMono { th.pick(*colour, th.icon) } else { *colour };
        out.icon(r, *icon, side / super::draw::GLYPH_SCALE, ink);
    }
}
/// The project kinds' chevron (measured): `#BFBFBF`, 27 x 15 px of ink halfway down the strip, its
/// middle 17.5 px from the strip's right edge.
const TABLET_KINDS_MARK: (u32, f32) = (0xBFBFBF, 17.5);
/// "About color profiles" (measured): blue, two pixels higher than ours stood (ink from 1758 px with
/// the dialog at 443); underlined 1.35 px from 1337.7 px under the dialog's top (a third of the pixel
/// row 1780, all of 1781, a twentieth of 1782), from 77 px in under the words; in units.
pub const TABLET_NEW_LINK: [f32; 4] = [2.0 / 2.5, 1337.7 / 2.5, 1.35 / 2.5, 77.0 / 2.5];
/// The link's blue (measured on the tablet).
pub const NEW_LINK: u32 = 0x7EAAD3;
/// (and in the light interface, measured on the phone)
pub const NEW_LINK_LIGHT: u32 = 0x139AE5;
/// The animated illustration's note on the tablet, px from the dialog's left and top (measured in
/// `75-new`): the info mark's 70 px square from 57 x 1438; its two lines' words from 138 px in, their
/// boxes 34 px tall from 1433.5 (the x-height's foot 25.5 px under the box's top, as in Command Bar
/// Settings' note: their last x-height rows 1902 and 1936 with the dialog at 443).
pub const TABLET_NEW_NOTE: [f32; 6] = [57.0, 1438.0, 70.0, 138.0, 1433.5, 34.0];
/// The animated illustration's note, in our words.
pub const NEW_ANIMATION_NOTE: [&str; 2] = ["Tick this box to draw an animated illustration", "of up to 24 cels."];
const TABLET_NEW_BLOCK: (f32, f32) = (179.2, 668.8);
const TABLET_NEW_BLOCK_IN: f32 = 15.2;
const TABLET_NEW_TIMELAPSE: (f32, f32) = (676.8, 20.0);
/// The tablet app's New dialog's file name and preset rows (measured in px, 2.5 a unit, from the
/// dialog's top and its left or right edge, rims included): every box 63 px tall; the file name's
/// from 223 px down, the preset row's from 373; the file name's box and the preset's from 238 px
/// in, ending 338 and 514 px before the dialog's right; the preset's two buttons 62 px across from
/// 500 and 425 px before the right (the second greyed); the unit's list 125 px across from 162 px
/// before the right.
pub const TABLET_NEW_BOX: f32 = 63.0;
/// The tablet app's New dialog's canvas block fields' tops (measured in px from the dialog's top,
/// rims included, each 63 px tall): Width 509, Height 584, Resolution 659, the basic expression
/// colour 734, the paper colour's swatch 884, the working profile 1101.
pub const TABLET_NEW_FIELDS: [f32; 6] = [509.0, 584.0, 659.0, 734.0, 884.0, 1101.0];
pub const TABLET_NEW_NAME: [f32; 3] = [223.0, 238.0, 338.0];
pub const TABLET_NEW_PRESET: [f32; 3] = [373.0, 238.0, 514.0];
pub const TABLET_NEW_PRESET_BUTTONS: [f32; 3] = [500.0, 425.0, 62.0];
/// The tablet app's New dialog's OK and Cancel (measured in px, 2.5 a unit, rims included): 200 x 63
/// px from 238 px before the dialog's right, OK from 85 px under its top, Cancel from 160 (1362-1561 x
/// 528-590 and 603-665 with the dialog at 443).
pub const TABLET_NEW_BUTTONS: [f32; 5] = [238.0, 85.0, 160.0, 200.0, 63.0];
pub const TABLET_NEW_UNIT: [f32; 2] = [162.0, 125.0];

/// The Preferences dialog's pages, as its list names them (measured; the last, a tablet
/// controller's page, left out).
pub const PREFERENCE_PAGES: [&str; 16] = [
    "Tools",
    "Tablet",
    "Touch gestures",
    "Command",
    "Interface",
    "Performance",
    "Cursor",
    "Layer/Frame",
    "Animation",
    "Ruler/Unit",
    "Canvas",
    "File",
    "Color conversion",
    "Story editor",
    "3D",
    "Smartphone connection",
];

/// The page of the Preferences list that holds the interface's settings.
pub const INTERFACE_PAGE: u8 = 4;
/// The page of the Preferences list that holds the canvas's settings.
pub const CANVAS_PAGE: u8 = 10;
/// The Preferences' typed numbers: the rotate commands' step, the scale beside the scale list.
pub const PREF_ROTATION_STEP: u8 = 0;
pub const PREF_SCALE: u8 = 1;
/// The Preferences' undo levels.
pub const PREF_UNDO_LEVELS: u8 = 2;
/// The Preferences' frame border gutters (Layer/Frame).
pub const PREF_VERTICAL_GUTTER: u8 = 3;
pub const PREF_HORIZONTAL_GUTTER: u8 = 4;
/// The Preferences' masked area's opacity (Layer/Frame › Mask).
pub const PREF_MASK_OPACITY: u8 = 5;
/// The Preferences' selection layers' first opacity (Layer/Frame › Layer).
pub const PREF_SELECTION_OPACITY: u8 = 20;
/// The page of the Preferences list that holds the performance's settings.
pub const PERFORMANCE_PAGE: u8 = 5;
/// The Preferences' checks: Performance › Clipboard (the tablet app's) › copied images on the
/// system's clipboard too.
pub const PREF_COPY_PICTURE: u8 = 40;
/// The page of the Preferences list that holds the files' settings.
pub const FILE_PAGE: u8 = 11;
/// The Preferences' lists: File › PNG compression level.
pub const PREF_PNG_LEVEL: u8 = 0;
/// The Preferences' lists: Layer/Frame › copy naming.
pub const PREF_COPY_NAMING: u8 = 1;
/// The Preferences' lists: Ruler/Unit › Length unit.
pub const PREF_LENGTH_UNIT: u8 = 2;
/// The Preferences' lists: Interface › the layout (ours).
pub const PREF_LAYOUT: u8 = 30;
/// The Preferences' lists: Ruler/Unit › Text unit.
pub const PREF_TEXT_UNIT: u8 = 12;
/// The page of the Preferences list that holds the rulers' and units' settings.
pub const RULER_PAGE: u8 = 9;
/// The page of the Preferences list that holds the layers' and frames' settings.
pub const LAYER_PAGE: u8 = 7;
/// The Preferences' checks: Layer/Frame › new layer folders in Through.
pub const PREF_FOLDERS_THROUGH: u8 = 0;
/// The page of the Preferences list that holds the commands' settings.
pub const COMMAND_PAGE: u8 = 3;
/// The Preferences' checks: Command › a double click or tap finishes a transform.
pub const PREF_DOUBLE_PRESS_FINISH: u8 = 1;
/// The Preferences' checks: Layer/Frame › Mask › a layer mask made shows its area.
pub const PREF_MASK_SHOWN: u8 = 2;
/// The page of the Preferences list that holds the tools' settings.
pub const TOOLS_PAGE: u8 = 0;
/// Touch gestures: whether fingers use the tools.
pub const TOUCH_PAGE: u8 = 2;
/// The Preferences' checks: Tools › Figure › a double click or tap finishes a shape.
pub const PREF_DOUBLE_PRESS_SHAPE: u8 = 3;
/// The Preferences' checks: Tools › the temporary tool switch.
pub const PREF_TOOL_HOLD: u8 = 4;
/// The Preferences' temporary tool switch's hold time (Tools).
pub const PREF_TOOL_HOLD_MS: u8 = 6;
/// The Preferences' Minimum drag distance (Tools › Options).
pub const PREF_MIN_DRAG: u8 = 7;
/// The Preferences' rulers', grid's and crop marks' opacity (Ruler/Unit).
pub const PREF_RULER_OPACITY: u8 = 8;
/// Ruler/Unit's colour wells (measured places, dialog pixels at 150 %: left, top, height) and
/// their labels (their right end and middle), in [`crate::prefs::RULER_COLOURS`]' order.
pub const RULER_WELLS: [(f32, f32, f32, f32, f32, &str); 6] = [
    (498.0, 105.0, 38.0, 481.0, 124.0, "Snapping ruler color:"),
    (843.0, 105.0, 38.0, 818.0, 124.0, "Non-snapping ruler color:"),
    (498.0, 158.0, 37.0, 481.0, 176.0, "Grid line color:"),
    (843.0, 158.0, 37.0, 826.0, 176.0, "Grid division color:"),
    (498.0, 210.0, 38.0, 481.0, 229.0, "Crop mark / inner border color:"),
    (843.0, 210.0, 38.0, 826.0, 229.0, "Safe area color:"),
];
/// The Preferences' checks: Tools › Color › the clear colour paints white on locked layers.
pub const PREF_TRANSPARENT_WHITE: u8 = 20;

/// The Preferences dialog where the window is narrower than it (measured on the tablet upright,
/// 2.5 px a unit: 1326 x 1423 px): the pages' list gives way to a dropdown at its place (375 x 63
/// px, 38 px in, 85 down), OK and Cancel stay 22 px (at 150 %) in from the right, and the page
/// sits under them from the list's left (its box from 235 px down). Sizes in units; the dropdown
/// and the page's shift in the dialog's own pixels at 150 %.
pub const PREFS_NARROW: (f32, f32) = (797.0 / 1.5, 853.0 / 1.5);
pub const PREFS_NARROW_PAGES: [f32; 4] = [22.8, 51.0, 225.0, 37.8];
pub const PREFS_NARROW_SHIFT: (f32, f32) = (22.8 - 218.0, 141.0 - 51.0);

/// Whether a window `width` units across takes the narrow Preferences dialog.
pub fn prefs_narrow(width: f32) -> bool {
    width < 1124.0 / 1.5 - 0.01
}

/// The Preferences dialog as measured (1124 x 763 px at 150 %; positions in its own pixels): the
/// pages' list at the left (Tools first and shown), the page's boxed groups, OK and Cancel. The
/// settings the app has are live (the interface's, the canvas's rotate step and scale list); the
/// others show greyed, as measured (`prefs.rs`), a page taller than its area scrolling (with `ui`;
/// without, at its top).
#[allow(clippy::too_many_arguments)]
pub(super) fn preferences(
    out: &mut Out,
    r: R,
    (theme, kind, size, scaling, page): (ThemeKind, LayoutKind, Option<InterfaceSize>, Option<Scaling>, u8),
    live: &PrefsEdit,
    th: &Theme,
    mut ui: Option<&mut super::Ui>,
    field: Option<FieldId>,
) {
    let px = |v: f32| v / 1.5;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + px(x), r.y + px(y), px(w), px(h));
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let title = R::new(r.x, r.y, r.w, px(36.0));
    out.rect(title, th.header);
    out.system_words(title, "Preferences", TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, title.h);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    out.clip(r);
    let button = |out: &mut Out, b: R, text: &str, action: Action, chosen: bool| {
        out.round(b, if chosen { th.default_button } else { th.field }, 2.0);
        out.outline(b, if chosen { th.default_button_rim } else { th.button_rim }, 1.0 / 1.5, 2.0);
        out.text(b, text, TEXT, th.text, Align::Centre);
        out.hit(b, Hit::Act(action));
    };
    // OK and Cancel 22 px in from the right (the narrow dialog's too, measured)
    let ok_x = r.w * 1.5 - 22.0 - 120.0;
    button(out, at(ok_x, 51.0, 120.0, 37.0), "OK", Action::DialogOk, true);
    button(out, at(ok_x, 96.0, 120.0, 37.0), "Cancel", Action::DialogCancel, false);
    // the tablet app's (the desktop app's dialog is only clamped to its window)
    let app = ui.as_deref().is_some_and(|u| u.work.app);
    let narrow = app && r.w < PREFS_NARROW.0 + 0.01;
    if narrow {
        // too narrow for the list (measured on the tablet upright): the pages in a dropdown
        let [x, y, w, h] = PREFS_NARROW_PAGES;
        let b = at(x, y, w, h);
        out.rect(b, th.field);
        out.outline(b, th.tablet_rim, 1.0 / 2.5, 0.0);
        let name = PREFERENCE_PAGES.get(usize::from(page)).copied().unwrap_or_default();
        out.text(R::new(b.x, b.y, b.w - 18.0, b.h), name, TEXT, th.text, Align::Centre);
        out.icon(R::new(b.right() - 20.0, b.y, 16.0, b.h), Icon::ChevronDown, 12.0, th.icon);
        out.hit(b, Hit::Choice(ChoiceId::PrefsPage));
    } else {
        // the pages' list (words too long for a row squeezed sideways into it, their letters keeping
        // their height: measured, "Smartphone connection" capitals 13 px and x-height 9 as the others)
        let list = at(22.0, 51.0, 180.0, 689.0);
        out.rect(list, th.list);
        for (i, name) in PREFERENCE_PAGES.iter().enumerate() {
            let row = at(24.0, 54.0 + 32.0 * i as f32, 176.0, 30.0);
            if i == usize::from(page) {
                out.rect(row, th.chosen_row);
            }
            let room = row.w - 2.0 * px(6.0);
            out.text_fitted(R::new(row.x + px(6.0), row.y, row.w, row.h), *name, TEXT, th.text, Align::Left, room);
            out.hit(row, Hit::Act(Action::PreferencesPage(i as u8)));
        }
    }
    // the page (in the narrow dialog under the dropdown, from the list's left: measured)
    let dialog = r;
    let r = if narrow { R::new(r.x + px(PREFS_NARROW_SHIFT.0), r.y + px(PREFS_NARROW_SHIFT.1), r.w, r.h) } else { r };
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + px(x), r.y + px(y), px(w), px(h));
    // a sheet taller than its area scrolls (measured: the scroll bar at x 958-968)
    out.rect(at(218.0, 51.0, 740.0, 689.0), th.list);
    let (vx, vy, vw, vh) = super::prefs::VIEW;
    let view = at(vx, vy, vw, vh);
    // the tablet app's own Performance page (read)
    let table = if app { super::prefs::app_page(page) } else { super::prefs::page(page) };
    let content = px(table.map_or(0.0, |t| t.1) - vy).max(view.h);
    let offset = ui.as_deref_mut().map_or(0.0, |ui| {
        super::palettes::scroll_list(out, ui, super::hits::ScrollId::Preferences, view, content, th) * 1.5
    });
    out.clip(view);
    if let Some((items, _)) = table {
        super::prefs::draw(out, r, items, offset, th);
    }
    super::prefs::draw_live(out, r, &super::prefs::live(page, live, app), offset, th, field);
    if page == INTERFACE_PAGE {
        use super::prefs::{INTERFACE_TOUCH, INTERFACE_TOUCH_APP, L, SMALL_SCALING};
        // the settings the app has, where measured (the page scrolled)
        let at = |x: f32, y: f32, w: f32, h: f32| at(x, y - offset, w, h);
        let name = if theme == ThemeKind::Dark { "Dark mode" } else { "Light mode" };
        let colour = [
            L::Label(474.0, 235.0, "Interface color:"),
            L::Drop(483.0, 216.0, 150.0, 38.0, name.to_owned(), ChoiceId::Theme),
        ];
        super::prefs::draw_live(out, r, &colour, offset, th, field);
        // the layout's group moves up under the tablet app's shorter touch operations group
        let mut lift = 0.0;
        if let Some(size) = size {
            super::prefs::draw(out, r, if app { INTERFACE_TOUCH_APP } else { INTERFACE_TOUCH }, offset, th);
            let on = live.layout.touch_sized(kind, size);
            // (the tablet layout on the tablet app always in the touch sizes: the check greyed)
            let touch = (!app || kind == LayoutKind::Desktop).then_some(ToggleId::TouchSize);
            let check = L::Check(255.0, 353.5, on, "Make the interface suit touch input", touch);
            super::prefs::draw_live(out, r, &[check], offset, th, field);
            // Interface Scaling: its buttons (measured: Default 60 x 30, Large 80 x 40, the chosen one
            // filled; Small before them in newer versions), greyed with the touch option off
            let now = scaling.unwrap_or_default();
            let [x, y, w, h] = SMALL_SCALING;
            let colour = if on { th.text } else { th.text_disabled };
            let words = at(x - 10.0 - 300.0, 408.0 - 13.5, 300.0, 27.0);
            out.text(words, "Interface Scaling:", TEXT, colour, Align::Right);
            for (s, b) in [
                (Scaling::Small, at(x, y, w, h)),
                (Scaling::Default, at(496.0, 391.0, 60.0, 30.0)),
                (Scaling::Large, at(563.0, 385.0, 80.0, 40.0)),
            ] {
                let chosen = now == s && on;
                let (fill, rim) =
                    if chosen { (th.scaling_chosen, th.scaling_chosen_rim) } else { (th.pref_box, th.pref_box_rim) };
                out.round(b, fill, 2.0);
                out.outline(b, rim, 1.0 / 1.5, 2.0);
                // squeezed sideways into the small button, its letters keeping their height
                // (measured: capitals 13 px and x-height 9, as in Large)
                out.text_fitted(b, s.name(), TEXT, colour, Align::Centre, b.w - 6.0);
                if on {
                    out.hit(b, Hit::Toggle(ToggleId::Scaling(s)));
                }
            }
            if app {
                lift = 605.0 - super::prefs::INTERFACE_LAYOUT_APP_TOP;
            }
        } else {
            lift = 605.0 - 311.0;
        }
        // the list of every layout (ours): beside the desktop's measured check, in its place on the
        // tablet, which has no such check
        let (items, label_right) =
            if app { (super::prefs::INTERFACE_LAYOUT_APP, 474.0) } else { (super::prefs::INTERFACE_LAYOUT, 692.0) };
        super::prefs::draw(out, r, items, offset + lift, th);
        let mut group = vec![
            L::Label(label_right, 632.5, "Layout:"),
            L::Drop(
                label_right + 9.0,
                613.5,
                222.0,
                38.0,
                live.layout.choice.label().to_owned(),
                ChoiceId::Pref(PREF_LAYOUT),
            ),
        ];
        if !app {
            let tablet = kind == LayoutKind::Tablet;
            group.push(L::Check(255.0, 632.5, tablet, "Use the tablet layout", Some(ToggleId::TabletLayout)));
        }
        super::prefs::draw_live(out, r, &group, offset + lift, th, field);
    }
    if page == CANVAS_PAGE {
        scale_list(out, r, live, th, ui);
    }
    out.unclip();
    out.unclip();
    // Minimum drag distance's pop-up slider over the whole dialog
    if page == TOOLS_PAGE {
        width_popup(out, dialog, live.drag_popup, Some(min_drag_place(live.prefs.min_drag)), th);
    }
}

/// A Preferences check box `b` (24 px at 150 %): its fill in a 1 px rim, in whole pixels, its
/// corners rounded as measured (see [`super::theme::CHECK_ROUNDING`]).
pub(super) fn pref_check(out: &mut Out, b: R, th: &Theme) {
    let p = b.w / 24.0;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(b.x + x * p, b.y + y * p, w * p, h * p);
    let (fill, rim) = (th.pref_box & 0xFF_FFFF, th.pref_box_rim & 0xFF_FFFF);
    // the fill and the rim, each less the pixels the corners blend
    for part in [at(2.0, 1.0, 20.0, 1.0), at(1.0, 2.0, 22.0, 20.0), at(2.0, 22.0, 20.0, 1.0)] {
        out.rect(part, fill);
    }
    for side in [at(2.0, 0.0, 20.0, 1.0), at(2.0, 23.0, 20.0, 1.0), at(0.0, 2.0, 1.0, 20.0), at(23.0, 2.0, 1.0, 20.0)] {
        out.rect(side, rim);
    }
    let [corner, beside, inside] = super::theme::CHECK_ROUNDING;
    for (x, y, [f, r]) in [(0.0, 0.0, corner), (1.0, 0.0, beside), (0.0, 1.0, beside), (1.0, 1.0, inside)] {
        for (x, y) in [(x, y), (23.0 - x, y), (x, 23.0 - y), (23.0 - x, 23.0 - y)] {
            out.rect_a(at(x, y, 1.0, 1.0), (f << 24) | fill, 0.0);
            out.rect_a(at(x, y, 1.0, 1.0), (r << 24) | rim, 0.0);
        }
    }
}

/// A Preferences page's live number field `id` at `b` showing `text` (measured: #585858 inside a
/// #7B7B7B rim), its words hidden while it is typed into.
pub(super) fn pref_box(out: &mut Out, b: R, text: String, id: FieldId, field: Option<FieldId>, th: &Theme) {
    out.rect(b, th.pref_box);
    out.outline(b, th.pref_box_rim, 1.0 / 1.5, 0.0);
    if field != Some(id) {
        out.text(R::new(b.x + 4.0, b.y, b.w - 6.0, b.h), text, TEXT, th.text, Align::Left);
    }
    out.hit(b, Hit::Field(id));
}

/// The canvas page's scale list (its page doesn't scroll; largest first, a row chosen) with its
/// buttons (measured places).
fn scale_list(out: &mut Out, r: R, live: &PrefsEdit, th: &Theme, ui: Option<&mut super::Ui>) {
    let px = |v: f32| v / 1.5;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + px(x), r.y + px(y), px(w), px(h));
    // the scale list: dark, without a rim, 32 px rows from 2 px down, scrolling (measured)
    let (row, list) = (px(32.0), at(250.0, 300.0, 150.0, 300.0));
    out.rect(list, th.list_box);
    let count = live.prefs.zoom_steps.len();
    let content = row * count as f32 + px(4.0);
    let offset = ui.map_or(0.0, |ui| {
        super::palettes::scroll_list(out, ui, super::hits::ScrollId::PreferencesScales, list, content, th)
    });
    out.clip(list);
    for (i, z) in live.scales().enumerate() {
        let b = R::new(list.x, list.y + px(2.0) + row * i as f32 - offset, list.w - 26.0 / 3.0, row);
        if b.bottom() < list.y || b.y > list.bottom() {
            continue;
        }
        if live.scale_row == Some(i as u8) {
            out.rect(b, th.chosen_row);
        }
        out.text(
            R::new(b.x + px(6.0), b.y, b.w - px(12.0), b.h),
            crate::prefs::zoom_label(z),
            TEXT,
            th.text,
            Align::Left,
        );
        out.hit(b, Hit::Act(Action::PreferencesScale(i.min(usize::from(u8::MAX)) as u8)));
    }
    out.unclip();
    // Add and Change need a scale typed, Delete and Change a row chosen, Delete more than one row
    let typed = crate::prefs::parse_percent(&live.scale_text).is_some();
    let chosen = live.scale_row.is_some();
    for (n, (name, y, on)) in [
        ("Add", 353.0, typed),
        ("Delete", 398.0, chosen && count > 1),
        ("Change", 443.0, typed && chosen),
        ("Revert", 503.0, true),
    ]
    .into_iter()
    .enumerate()
    {
        let b = at(407.0, y, 150.0, 38.0);
        out.round(b, th.pref_box, 2.0);
        out.outline(b, th.pref_box_rim, 1.0 / 1.5, 2.0);
        out.text(b, name, TEXT, if on { th.text } else { th.text_disabled }, Align::Centre);
        out.hit(b, if on { Hit::Act(Action::PreferencesScaleButton(n as u8)) } else { Hit::Block });
    }
}

fn export_settings(out: &mut Out, r: R, x: &ExportSettings, th: &Theme, field: Option<FieldId>) {
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let (title, _) = r.split_top(21.0);
    out.rect(title, th.header);
    out.system_words(title, x.title(), TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 22.0, title.y, 22.0, 21.0);
    out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    // on a low screen the body scrolls under the title, OK and Cancel staying beside it
    let body = R::new(r.x, r.y + 21.0, r.w, r.h - 21.0);
    out.clip(body);
    if let Some((off, content)) = x.scroll {
        let id = super::hits::ScrollId::Dialog;
        out.hit(body, Hit::Scroll(id));
        let bar = R::new(body.right() - 9.0, body.y, 8.0, body.h);
        out.rect(bar, th.scroll_track);
        let h = (body.h * body.h / content).max(16.0);
        let y = bar.y + (bar.h - h) * (off / (content - body.h).max(1.0)).min(1.0);
        out.round(R::new(bar.x + 1.0, y, 6.0, h), th.scroll_thumb, 2.0);
        out.hit(bar, Hit::Slider(super::hits::SliderId::List(id)));
    }
    let o = &x.options;
    let (x0, top) = (r.x + 21.0, r.y - x.scroll.map_or(0.0, |s| s.0));
    // a box or list from `cx`, `w` across, its middle `mid` down the dialog
    let ctl = |cx: f32, mid: f32, w: f32| R::new(cx, top + mid - EXPORT_CONTROL_H / 2.0, w, EXPORT_CONTROL_H);
    let button = |out: &mut Out, b: R, label: &str, action: Option<Action>, chosen: bool| {
        out.round(b, if chosen { th.chosen } else { th.field }, 2.0);
        out.text(b, label, TEXT, if action.is_some() { th.text } else { th.text_disabled }, Align::Centre);
        match action {
            Some(a) => out.hit(b, Hit::Act(a)),
            None => out.hit(b, Hit::Block),
        }
    };
    let header = |out: &mut Out, y: f32, label: &str| {
        out.text(R::new(r.x + 10.0, top + y - 9.0, 200.0, 18.0), label, TEXT, th.text, Align::Left);
        out.hline(r.x + 10.0 + super::build::text_width(label, TEXT) + 6.0, r.x + 440.0, top + y, th.separator);
    };
    let check = |out: &mut Out, cx: f32, y: f32, on: bool, label: &str, id: Option<u8>| {
        let b = R::new(cx, top + y - 7.0, 14.0, 14.0);
        let live = id.is_some();
        out.rect(b, th.list);
        out.outline(b, th.separator, 1.0, 0.0);
        if on {
            out.icon(b, super::icons::Icon::Check, 12.0, if live { th.text } else { th.text_disabled });
        }
        let colour = if live { th.text } else { th.text_disabled };
        out.text(R::new(cx + 20.0, top + y - 9.0, 300.0, 18.0), label, TEXT, colour, Align::Left);
        if let Some(k) = id {
            out.hit(
                R::new(cx, top + y - 9.0, 22.0 + super::build::text_width(label, TEXT), 18.0),
                Hit::Toggle(ToggleId::Export(k)),
            );
        }
    };
    let radio = |out: &mut Out, cx: f32, y: f32, on: bool, label: &str, k: u8| {
        out.ring(cx + 7.0, top + y, 6.5, th.icon, 1.0);
        if on {
            out.disc(cx + 7.0, top + y, 3.5, th.text);
        }
        out.text(R::new(cx + 18.0, top + y - 9.0, 200.0, 18.0), label, TEXT, th.text, Align::Left);
        out.hit(
            R::new(cx, top + y - 9.0, 22.0 + super::build::text_width(label, TEXT), 18.0),
            Hit::Toggle(ToggleId::Export(k)),
        );
    };
    let number = |out: &mut Out, b: R, id: FieldId, live: bool| {
        out.rect(b, th.list);
        out.outline(b, th.splitter, 1.0, 0.0);
        if field != Some(id) {
            let colour = if live { th.text } else { th.text_disabled };
            out.text(R::new(b.x + 5.0, b.y, b.w - 8.0, b.h), export_field(x, id), TEXT, colour, Align::Left);
        }
        if live {
            out.hit(b, Hit::Field(id));
        }
    };
    let dropdown = |out: &mut Out, b: R, text: &str, id: Option<ChoiceId>| {
        out.round(b, th.field, 2.0);
        let colour = if id.is_some() { th.text } else { th.text_disabled };
        out.text(R::new(b.x, b.y, b.w - 18.0, b.h), text, TEXT, colour, Align::Centre);
        out.icon(R::new(b.right() - 20.0, b.y, 18.0, b.h), super::icons::Icon::ChevronDown, 14.0, th.icon);
        match id {
            Some(c) => out.hit(b, Hit::Choice(c)),
            None => out.hit(b, Hit::Block),
        }
    };
    // a box's pop-up slider button: 10 units after its box, 25 across (read: the boxes' rows'
    // layout records), greyed with the box
    let more = |out: &mut Out, b: R, n: u8| {
        let arrow = R::new(b.right() + 10.0, b.y, 25.0, b.h);
        let live = super::export_popup::slider(x, n).is_some();
        out.icon(arrow, super::icons::Icon::ChevronRight, 12.0, if live { th.icon } else { th.icon_disabled });
        out.hit(arrow, if live { Hit::Toggle(ToggleId::Export(super::export_popup::OPEN + n)) } else { Hit::Block });
    };
    // the preset row and OK / Cancel
    // (measured: the label 25 units in, the list from 89 to 324)
    out.text(R::new(r.x + 25.0, top + 41.0, 60.0, 18.0), "Preset:", TEXT, th.text, Align::Left);
    let shown = x.preset_shown().and_then(|i| x.presets.get(i)).map_or("Custom", |p| p.name.as_str());
    let list = ChoiceId::AdjustList(super::export_presets::PRESET_LIST);
    dropdown(out, ctl(r.x + 89.0, 50.0, 235.0), shown, Some(list));
    // Add to presets and Edit preset (their names read; the icons and places ours)
    for (bx, icon, k) in [
        (330.0, super::icons::Icon::DownloadTray, super::export_presets::ADD),
        (354.0, super::icons::Icon::Wrench, super::export_presets::EDIT),
    ] {
        let b = R::new(r.x + bx, top + 40.0, 22.0, 20.0);
        out.round(b, th.field, 2.0);
        out.icon(b, icon, 15.0, th.icon);
        out.hit(b, Hit::Toggle(ToggleId::Export(k)));
    }
    button(out, R::new(r.x + 469.0, r.y + 39.0, 78.0, 21.0), "OK", Some(Action::DialogOk), true);
    button(out, R::new(r.x + 469.0, r.y + 63.0, 78.0, 21.0), "Cancel", Some(Action::DialogCancel), false);
    let pdf = x.kind == FileKind::Pdf;
    if !pdf {
        header(out, 81.0, "Preview");
        check(out, x0, 107.0, o.preview, "Preview rendering result on output", Some(EXPORT_PREVIEW));
    }
    // the format's own block (a PDF has no preview's: its rows 52.7 units higher, measured)
    let mut y = if pdf { 107.0 - 52.7 } else { 107.0 };
    match x.kind {
        FileKind::Jpeg => {
            header(out, y + 26.0, "JPEG settings");
            // in the group (measured on the comparison sheet: the label ending 97 units in, the
            // field from 108 to 173, its pop-up slider's button beside it)
            out.text(R::new(r.x + 37.0, top + y + 46.0, 60.0, 18.0), "Quality:", TEXT, th.text, Align::Right);
            let quality = ctl(r.x + 108.0, y + 55.0, 65.0);
            number(out, quality, FieldId::Adjust(0), true);
            more(out, quality, super::export_popup::QUALITY);
        }
        FileKind::Psd | FileKind::Psb => {
            header(out, y + 26.0, "Photoshop file settings");
            check(out, x0, y + 54.0, o.background, "Output as background", Some(EXPORT_BACKGROUND));
        }
        FileKind::Webp => {
            header(out, y + 26.0, "WebP Settings");
            radio(out, x0, y + 54.0, !o.small_webp, "Prioritize quality", EXPORT_WEBP_QUALITY);
            radio(out, x0, y + 78.0, o.small_webp, "Prioritize file size", EXPORT_WEBP_SIZE);
            // the quality: live once the file's size comes first (the lossy file's)
            let colour = if o.small_webp { th.text } else { th.text_disabled };
            // (read: the label 60 units, its box 10 after it and 65 across, the button beside it)
            out.text(R::new(r.x + 200.0, top + y + 69.0, 60.0, 18.0), "Quality:", TEXT, colour, Align::Right);
            let quality = ctl(r.x + 270.0, y + 78.0, 65.0);
            number(out, quality, FieldId::Adjust(0), o.small_webp);
            more(out, quality, super::export_popup::QUALITY);
        }
        _ => {}
    }
    y += x.block();
    // what goes out
    header(out, y + 26.0, "Output image");
    let (c2, c3) = (r.x + 164.0, r.x + 293.0);
    check(out, x0, y + 52.0, o.draft, "Draft", Some(EXPORT_DRAFT));
    check(out, c2, y + 52.0, false, "Crop marks", None);
    check(out, c3, y + 52.0, false, "Inner border", None);
    check(out, x0, y + 72.0, o.text, "Text", Some(EXPORT_TEXT));
    // (live for a work's pages)
    let pages = x.range.is_some();
    check(out, c2, y + 72.0, pages && o.story, "Story Information", pages.then_some(EXPORT_STORY));
    check(out, c3, y + 72.0, pages && o.folio, "Folio", pages.then_some(EXPORT_FOLIO));
    check(out, x0, y + 92.0, false, "Camera path", None);
    check(out, c2, y + 92.0, false, "Safety margin", None);
    out.text(R::new(x0, top + y + 107.0, 90.0, 18.0), "Export range:", TEXT, th.text, Align::Right);
    let range = x.range.and_then(|k| EXPORT_RANGES.get(usize::from(k)).copied());
    dropdown(
        out,
        ctl(r.x + 120.0, y + 116.0, 280.0),
        range.unwrap_or("All pages"),
        x.range.map(|_| ChoiceId::AdjustList(EXPORT_RANGE_LIST)),
    );
    // the colours
    header(out, y + 141.0, "Color");
    out.text(R::new(x0, top + y + 160.0, 128.0, 18.0), "Expression color:", TEXT, th.text, Align::Right);
    dropdown(out, ctl(r.x + 154.0, y + 169.0, 288.0), o.colour.name(), Some(ChoiceId::AdjustList(EXPORT_COLOUR_LIST)));
    let advanced = R::new(r.x + 257.0, top + y + 188.0, 170.0, 20.0);
    button(out, advanced, "", None, false);
    out.text(advanced, "Advanced color settings", TEXT, th.text, Align::Centre);
    out.hit(advanced, Hit::Toggle(ToggleId::Export(super::export_colour::OPEN)));
    check(out, x0 + 12.0, y + 233.0, o.icc, "Embed ICC profile", Some(EXPORT_ICC));
    out.text(R::new(r.x + 245.0, top + y + 224.0, 180.0, 18.0), "sRGB IEC61966-2.1", TEXT, th.text, Align::Left);
    if x.has_transparency() {
        check(out, x0 + 12.0, y + 257.0, o.transparency, "Export transparency", Some(EXPORT_TRANSPARENCY));
    }
    // a PDF's size block straight under its profile's row (measured: 20 units on, no
    // transparency row between)
    if pdf {
        y -= 29.0;
    }
    // the size
    header(out, y + 282.0, "Output size");
    let mode = match o.size {
        OutputSize::Scale(_) => 0,
        OutputSize::Pixels(..) => 1,
        OutputSize::Dpi(_) => 2,
    };
    // the boxes 65 units across, each with its pop-up slider's button 10 after it and its unit 35
    // after the box (read: the rows' layout records; the boxes' left edges measured)
    radio(out, x0, y + 312.0, mode == 0, "Scale ratio from original data", EXPORT_SCALE);
    let scale = ctl(r.x + 245.0, y + 312.0, 65.0);
    number(out, scale, FieldId::DialogAmount, mode == 0);
    more(out, scale, super::export_popup::SCALE);
    out.text(R::new(scale.right() + 40.0, top + y + 303.0, 20.0, 18.0), "%", TEXT, th.text, Align::Left);
    radio(out, x0, y + 341.0, mode == 1, "Specify output size", EXPORT_PIXELS);
    // the labels greyed with their boxes (measured)
    let label = if mode == 1 { th.text } else { th.text_disabled };
    out.text(R::new(r.x + 190.0, top + y + 332.0, 50.0, 18.0), "Width:", TEXT, label, Align::Right);
    let width = ctl(r.x + 245.0, y + 341.0, 65.0);
    number(out, width, FieldId::DialogWidth, mode == 1);
    more(out, width, super::export_popup::WIDTH);
    out.text(R::new(r.x + 190.0, top + y + 362.0, 50.0, 18.0), "Height:", TEXT, label, Align::Right);
    let height = ctl(r.x + 245.0, y + 371.0, 65.0);
    number(out, height, FieldId::DialogHeight, mode == 1);
    more(out, height, super::export_popup::HEIGHT);
    // the unit list in its place between the two rows (read: 65 across, 105 after the boxes'
    // left), live with the boxes (measured: cm, mm, in, px, pt)
    let unit = NEW_UNITS.get(super::export_size::shown_unit(x)).map_or("px", |u| u.0);
    let units = (mode == 1).then_some(ChoiceId::AdjustList(super::export_size::UNIT_LIST));
    dropdown(out, ctl(width.x + 105.0, y + 356.0, 65.0), unit, units);
    radio(out, x0, y + 401.0, mode == 2, "Specify resolution", EXPORT_DPI);
    let dpi = ctl(r.x + 245.0, y + 401.0, 65.0);
    number(out, dpi, FieldId::DialogDpi, mode == 2);
    more(out, dpi, super::export_popup::DPI);
    out.text(R::new(dpi.right() + 40.0, top + y + 392.0, 30.0, 18.0), "dpi", TEXT, th.text_dim, Align::Left);
    // scaling
    header(out, y + 426.0, "Process when scaling");
    out.text(R::new(x0, top + y + 445.0, 128.0, 18.0), "Process:", TEXT, th.text, Align::Right);
    dropdown(
        out,
        ctl(r.x + 154.0, y + 454.0, 288.0),
        if o.comic { "For comic" } else { "For illustration" },
        Some(ChoiceId::AdjustList(EXPORT_PROCESS_LIST)),
    );
    out.text(
        R::new(r.x + 60.0, top + y + 474.0, 300.0, 18.0),
        "Scaled as one picture, or each layer's own.",
        TEXT,
        th.text_dim,
        Align::Left,
    );
    out.text(R::new(x0, top + y + 531.0, 128.0, 18.0), "Rasterize:", TEXT, th.text, Align::Right);
    dropdown(out, ctl(r.x + 154.0, y + 540.0, 288.0), "Prefer quality", None);
    // the watermark: its check, the noise pattern's and the watermark's settings
    header(out, y + 569.0, "Watermark");
    check(out, x0, y + 596.0, o.watermark.on, "Watermark", Some(super::export_watermark::ON));
    check(out, x0, y + 625.0, o.noise.on, "Noise pattern", Some(super::export_watermark::NOISE));
    let settings = R::new(x0, top + y + 648.0, 400.0, 20.0);
    out.round(settings, th.field, 2.0);
    out.text(settings, "Watermark settings", TEXT, th.text, Align::Centre);
    out.hit(settings, Hit::Toggle(ToggleId::Export(super::export_watermark::OPEN)));
    out.unclip();
    super::export_popup::draw(out, r, x, th);
    if let Some(page) = &x.preset_page {
        super::export_presets::draw_page(out, r, page, &x.presets, x.kind, th, field);
    }
    if x.watermark_before.is_some() {
        super::export_watermark::draw_page(out, r, x, th, field);
    }
    if x.colour_before.is_some() {
        super::export_colour::draw_page(out, r, x, th);
    }
    if x.no_picture_ask {
        super::export_watermark::draw_ask(out, r, th);
    }
}

/// Where the colour settings' pictures stand (measured at 150 % in the dialog, the pictures inside their
/// rims): the square and the hue bar; the hue ring (385 px, its middle at (231, 340)) and the square
/// inside it (212 px), the disc (364 px, its middle at (205, 340)) and its value bar (the hue bar's
/// place), the tiles' box (x 21-406 from y 157) and the strip of them beside it; a measured pixel's size.
pub(super) struct PickPlaces {
    pub square: R,
    pub bar: R,
    pub ring: R,
    pub inner: R,
    pub disc: R,
    pub value: R,
    pub tiles: R,
    pub strip: R,
    pub p: f32,
}

/// [`PickPlaces`] for a dialog whose corner is at (`x`, `y`), `p` units to a measured pixel.
pub(super) fn pick_places(x: f32, y: f32, p: f32) -> PickPlaces {
    let at = |dx: f32, dy: f32, w: f32, h: f32| R::new(x + dx * p, y + dy * p, w * p, h * p);
    PickPlaces {
        square: at(23.0, 159.0, 363.0, 363.0),
        bar: at(411.0, 159.0, 29.0, 363.0),
        ring: at(38.5, 147.5, 385.0, 385.0),
        inner: at(126.0, 234.0, 212.0, 212.0),
        disc: at(23.0, 158.0, 364.0, 364.0),
        value: at(411.0, 159.0, 29.0, 363.0),
        tiles: at(21.0, 157.0, 385.0, 367.0),
        strip: at(415.0, 155.0, 30.0, 377.0),
        p,
    }
}

/// The ring's band, a share of its radius (measured: 32 px of 192.5).
pub(super) const PICK_RING_BAND: f32 = 32.0 / 192.5;

/// The tiles' pitch and how many to a row in the tiles' box (measured at 150 %: 34.5 px, 11).
const TILE_PITCH: f32 = 34.5;
const TILES_ACROSS: usize = 11;

/// What the colour settings dialog's ways show besides the colour: the pictures' versions (the square,
/// the hue bar, the ring, the disc, the value bar) and the colour set's and history's tiles.
pub(super) struct PickShown<'a> {
    pub pictures: [u64; 5],
    pub set: &'a [u32],
    pub set_name: &'a str,
    pub history: &'a [u32],
}

/// The colour settings dialog, as measured at 150 % (px / 1.5): a 36 px title bar and a 3 px frame;
/// the colour's swatch 88 px square at (22, 52) with the eyedropper beside its foot; the ways of
/// picking (five 30 px buttons and a 24 px arrow, the first chosen) at (268, 52), 36 px tall; "Hue
/// Circle(W):" and its list at (324, 97); OK and Cancel 103 x 36 px at (714, 52) and (714, 97); the
/// square 363 px at (23, 159) in a 2 px rim, the hue bar 29 px wide at (411, 159) with its marker
/// at its left; the numbers' panel at (473, 156), 345 x 330 px: rows 45 px apart from 163 (the RGB
/// rows 9 px lower), each field 82 x 38 px with a 1 px rim, H S V and R G B with their round buttons
/// at 499.5 and their fields at 542, L a b with theirs at 672.5 and C M Y K's fields at 715, the
/// hex code under B. The other ways of picking (measured too): the hue ring round a square, the disc
/// and its value bar, the colour set's tiles and the history's (each pressed or dragged). Only what is
/// built takes the pointer: the ways and their list, their pictures and tiles, the nine round buttons
/// (each its own square and bar, measured), the H S V, R G B, hex, L a b and C M Y K fields, the hue circle's
/// list (HSV, HLS) and the eyedropper. The swatch shows the colour as it opened over it as it is.
pub(super) fn colour_pick(
    out: &mut Out,
    area: R,
    lift: f32,
    c: &ColourPick,
    th: &Theme,
    field: Option<FieldId>,
    shown: &PickShown,
) {
    let p = 1.0 / 1.5;
    // with the eyedropper on, a press anywhere else takes the colour there
    out.hit(area, if c.dropper { Hit::PickScreen } else { Hit::Block });
    let r = Dialog::ColourPick(Box::new(ColourPick { back: None, ..c.clone() })).rect_in(area, lift);
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x * p, r.y + y * p, w * p, h * p);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    let title = R::new(r.x, r.y, r.w, 36.0 * p);
    out.system_words(title, "Color settings", TEXT, th.text_dim, Align::Centre);
    out.hit(R::new(title.x, title.y, title.w - 24.0, title.h), Hit::DialogMove);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    out.rect(at(3.0, 36.0, 833.0, 510.0), th.bar);
    // the colour as it opened (the swatch's top half) and as it is now (its foot), in a 1 px rim
    // (measured), and the eyedropper (lit while on)
    out.rect(at(21.0, 51.0, 90.0, 90.0), th.pick(PICK_RIM_INNER, th.splitter));
    out.rect(at(22.0, 52.0, 88.0, 44.0), c.start);
    out.rect(at(22.0, 96.0, 88.0, 44.0), c.colour);
    let dropper = at(110.0, 110.0, 30.0, 30.0);
    if c.dropper {
        out.rect(dropper, th.segment_chosen);
    }
    out.icon(dropper, Icon::ToolEyedropper, 16.0, th.icon);
    out.hit(dropper, Hit::Act(Action::PickDropper));
    // the ways of picking: the square and bar, a ring, a disc, a colour set's tiles, the history's;
    // the arrow (its list not built)
    let strip = at(268.0, 52.0, 174.0, 36.0);
    out.rect(strip, th.segment_rim);
    out.rect(strip.inset(p), th.field);
    let way = c.way.min(4);
    out.rect(at(269.0 + 30.0 * f32::from(way), 53.0, 29.0, 34.0), th.segment_chosen);
    // the ring's icon round a triangle under HLS (measured)
    let ring_icon = if c.hls { Icon::PickWheelHls } else { Icon::PickWheel };
    let ways = [Icon::PickSquare, ring_icon, Icon::PickDisc, Icon::PickGrid, Icon::PickStrip];
    for (k, icon) in ways.into_iter().enumerate() {
        let colour = if k == usize::from(way) { th.icon } else { th.icon_dim };
        let b = at(268.0 + 30.0 * k as f32, 52.0, 30.0, 36.0);
        out.icon(b, icon, 19.0, colour);
        out.hit(b, Hit::Act(Action::PickWay(k as u8)));
    }
    let arrow = at(418.0, 52.0, 24.0, 36.0);
    out.icon(arrow, Icon::ChevronDown, 12.0, th.icon);
    out.hit(arrow, Hit::Choice(super::hits::ChoiceId::PickWays));
    if way < 3 {
        out.text(at(130.0, 97.0, 188.0, 36.0), "Hue Circle(W):", TEXT, th.text, Align::Right);
        let list = at(324.0, 97.0, 118.0, 36.0);
        out.rect(list, th.segment_rim);
        out.rect(list.inset(p), th.field);
        out.text(at(324.0, 97.0, 94.0, 36.0), if c.hls { "HLS" } else { "HSV" }, TEXT, th.text, Align::Centre);
        out.icon(at(418.0, 97.0, 24.0, 36.0), Icon::ChevronDown, 12.0, th.icon);
        out.hit(list, Hit::Choice(super::hits::ChoiceId::PickHueCircle));
    } else {
        // the colour set's list (measured: 240 px wide at 203; greyed with the history)
        let list = at(203.0, 97.0, 240.0, 36.0);
        out.rect(list, th.segment_rim);
        out.rect(list.inset(p), th.field);
        let ink = if way == 3 { th.text } else { th.text_disabled };
        out.text(at(203.0, 97.0, 216.0, 36.0), shown.set_name, TEXT, ink, Align::Centre);
        out.icon(at(419.0, 97.0, 24.0, 36.0), Icon::ChevronDown, 12.0, if way == 3 { th.icon } else { th.icon_dim });
    }
    super::adjust::button(out, at(714.0, 52.0, 103.0, 36.0), "OK", Some(Action::DialogOk), true, th);
    super::adjust::button(out, at(714.0, 97.0, 103.0, 36.0), "Cancel", Some(Action::DialogCancel), false, th);
    pick_pictures(out, c, shown, &pick_places(r.x, r.y, p), th);
    // the numbers
    out.rect(at(473.0, 156.0, 345.0, 330.0), th.list);
    let (n, hex) = c.numbers();
    const TOPS: [f32; 7] = [163.0, 208.0, 253.0, 307.0, 352.0, 397.0, 442.0];
    let top = |row: usize| TOPS.get(row).copied().unwrap_or(163.0);
    let number_field =
        |out: &mut Out, x: f32, row: usize, text: Option<String>, id: Option<u8>, chevron: Option<f32>| {
            let f = at(x, top(row), 82.0, 38.0);
            out.rect(f, th.segment_rim);
            out.rect(f.inset(p), th.segment);
            let shown = id.is_none_or(|i| field != Some(FieldId::Adjust(i)));
            if let Some(t) = text.filter(|_| shown) {
                out.text(R::new(f.x + 3.0, f.y, f.w - 6.0, f.h), t, TEXT, th.text, Align::Right);
            }
            if let Some(i) = id {
                out.hit(f, Hit::Field(FieldId::Adjust(i)));
            }
            if let Some(cx) = chevron {
                let b = at(cx - 9.0, top(row), 18.0, 38.0);
                let live = id.is_some_and(|i| ColourPick::steps(usize::from(i)));
                out.icon(b, Icon::ChevronRight, 12.0, if live { th.icon } else { th.icon_dim });
                if let Some(i) = id.filter(|i| ColourPick::steps(usize::from(*i))) {
                    out.hit(b, Hit::Act(Action::PickStepper(i)));
                }
            }
        };
    let radio = |out: &mut Out, cx: f32, row: usize, k: u8| {
        let chosen = c.axis == k;
        let (x, y) = (r.x + cx * p, r.y + (top(row) + 19.0) * p);
        out.disc(x, y, 10.5 * p, if chosen { th.icon } else { th.icon_disabled });
        out.disc(x, y, 9.5 * p, th.segment);
        if chosen {
            out.disc(x, y, 5.0 * p, th.text);
        }
        out.hit(R::new(x - 12.0 * p, y - 12.0 * p, 24.0 * p, 24.0 * p), Hit::Act(Action::PickAxis(k)));
    };
    let label = |out: &mut Out, x: f32, row: usize, text: &str, align: Align, live: bool| {
        let (lx, w) = if align == Align::Right { (x - 60.0, 60.0) } else { (x, 60.0) };
        out.text(at(lx, top(row), w, 38.0), text, TEXT, if live { th.text } else { th.text_disabled }, align);
    };
    // H, S, V (H, L, S under HLS) and R, G, B at the left (hue chosen: the square and bar show it)
    let (second, third) = if c.hls { ("L:", "S:") } else { ("S:", "V:") };
    for (row, (name, k)) in
        [("H:", 0usize), (second, 1), (third, 2), ("R:", 3), ("G:", 4), ("B:", 5)].into_iter().enumerate()
    {
        radio(out, 499.5, row, k as u8);
        label(out, 519.0, row, name, Align::Left, true);
        number_field(out, 542.0, row, n.get(k).map(|v| v.to_string()), Some(k as u8), Some(637.5));
    }
    label(out, 495.0, 6, "HEX:", Align::Left, true);
    number_field(out, 542.0, 6, Some(hex), Some(PICK_HEX as u8), None);
    // L, a, b and C, M, Y, K at the right, each typed in or stepped
    for (row, (name, k)) in [("L:", 6usize), ("a:", 7), ("b:", 8)].into_iter().enumerate() {
        radio(out, 672.5, row, k as u8);
        label(out, 693.0, row, name, Align::Left, true);
        number_field(out, 715.0, row, n.get(k).map(|v| v.to_string()), Some((PICK_LAB + row) as u8), Some(810.5));
    }
    let inks = c.inks();
    for (i, (row, name)) in [(3usize, "C:"), (4, "M:"), (5, "Y:"), (6, "K:")].into_iter().enumerate() {
        label(out, 709.0, row, name, Align::Right, true);
        let k = (PICK_INKS + i) as u8;
        number_field(out, 715.0, row, inks.get(i).map(|v| v.to_string()), Some(k), Some(810.5));
    }
    // the open stepper beside its field's arrow (the left column's at 637.5 px, the right's at 810.5)
    if let Some(k) = c.stepper.map(usize::from).filter(|k| ColourPick::steps(*k)) {
        let (row, arrow) = match k {
            k if k < PICK_HEX => (k, 637.5),
            k if k >= PICK_LAB => (k - PICK_LAB, 810.5),
            k => (k - PICK_INKS + 3, 810.5),
        };
        stepper(out, r, k as u8, (arrow - 15.5, top(row)), c.field_number(k), th);
    }
}

/// The colour settings' way's picture at its places `w`: the square and the bar, the hue ring round its
/// square or triangle, the disc and its value bar, or a colour set's tiles, each with its markers.
pub(super) fn pick_pictures(out: &mut Out, c: &ColourPick, shown: &PickShown<'_>, w: &PickPlaces, th: &Theme) {
    use super::images::{PICK_DISC, PICK_HUE, PICK_RING, PICK_SQUARE, PICK_VALUE};
    let pictures = (shown.pictures[0], shown.pictures[1]);
    let (p, way) = (w.p, c.way.min(4));
    let rimmed = |out: &mut Out, pic: R| {
        out.rect(
            R::new(pic.x - 2.0 * p, pic.y - 2.0 * p, pic.w + 4.0 * p, pic.h + 4.0 * p),
            th.pick(PICK_RIM_OUTER, th.header),
        );
        out.rect(R::new(pic.x - p, pic.y - p, pic.w + 2.0 * p, pic.h + 2.0 * p), th.pick(PICK_RIM_INNER, th.splitter));
    };
    let marker = |out: &mut Out, within: R, mx: f32, my: f32| {
        out.clip(R::new(within.x - 6.0, within.y - 6.0, within.w + 12.0, within.h + 12.0));
        // black from 4.5 units out to 6.7, white over its inner unit (as the desktop showed it)
        out.ring(mx, my, 5.6, 0x000000, 2.2);
        out.ring(mx, my, 5.0, 0xFFFFFF, 1.0);
        out.unclip();
    };
    // a bar's marker: a small white triangle pointing at it, its rim dark
    let triangle = |out: &mut Out, bar: R, t: f32| {
        let hy = bar.y + t.clamp(0.0, 1.0) * bar.h;
        let (tx, tw) = (bar.x - 12.0 * p, 9.0 * p);
        for k in 0..=6 {
            let f = k as f32 / 6.0;
            let half = tw * 0.62 * (1.0 - f);
            out.vline(tx + f * tw, hy - half, hy + half, 0xFFFFFF);
        }
        out.line(tx, hy - tw * 0.62, tx + tw, hy, 0x000000, p);
        out.line(tx, hy + tw * 0.62, tx + tw, hy, 0x000000, p);
        out.line(tx, hy - tw * 0.62, tx, hy + tw * 0.62, 0x000000, p);
    };
    let (h, s, v) = c.hsv;
    match way {
        0 => {
            // the square and the bar, each in a 2 px rim: for H saturation across and value down
            // with the hues up the bar, for the other round buttons theirs (measured)
            let (square, bar) = (w.square, w.bar);
            rimmed(out, square);
            rimmed(out, bar);
            let (sq_id, bar_id) = if c.axis == 0 && !c.hls {
                (PICK_SQUARE, PICK_HUE)
            } else {
                (super::images::PICK_AXIS_SQUARE, super::images::PICK_AXIS_BAR)
            };
            out.image(square, sq_id, pictures.0);
            out.hit(square, Hit::PickSquare);
            out.image(bar, bar_id, pictures.1);
            out.hit(R::new(bar.x - 12.0 * p, bar.y, bar.w + 12.0 * p, bar.h), Hit::PickHue);
            let ((mx, my), t) = c.places();
            marker(out, square, square.x + mx * square.w, square.y + my * square.h);
            triangle(out, bar, t);
        }
        1 => {
            // the hue ring round the square of saturation and value (red at the left, as the
            // colour wheel's)
            out.image(w.ring, PICK_RING, shown.pictures[2]);
            out.hit(w.ring, Hit::PickRing);
            let a = super::images::hue_angle(h).to_radians();
            let mid = w.ring.w / 2.0 * (1.0 - PICK_RING_BAND / 2.0);
            let (cx, cy) = (w.ring.x + w.ring.w / 2.0, w.ring.y + w.ring.h / 2.0);
            marker(out, w.ring, cx + a.cos() * mid, cy + a.sin() * mid);
            if c.hls {
                // under HLS the colour wheel's triangle, as far round as the square's corners
                let tri = pick_triangle(w.inner);
                out.image(tri, super::images::TRIANGLE, pictures.0);
                out.hit(tri, Hit::PickSquare);
                let (_, hl, hs) = c.hls_numbers();
                let (mx, my) = (tri.x + hs * (1.0 - (2.0 * hl - 1.0).abs()) * tri.w, tri.y + (1.0 - hl) * tri.h);
                marker(out, tri, mx, my);
            } else {
                rimmed(out, w.inner);
                out.image(w.inner, PICK_SQUARE, pictures.0);
                out.hit(w.inner, Hit::PickSquare);
                marker(out, w.inner, w.inner.x + s * w.inner.w, w.inner.y + (1.0 - v) * w.inner.h);
            }
        }
        2 => {
            // the disc (hue round it, saturation outward, at the colour's value) and its value bar
            out.image(w.disc, PICK_DISC, shown.pictures[3]);
            out.hit(w.disc, Hit::PickDisc);
            rimmed(out, w.value);
            out.image(w.value, PICK_VALUE, shown.pictures[4]);
            out.hit(R::new(w.value.x - 12.0 * p, w.value.y, w.value.w + 12.0 * p, w.value.h), Hit::PickValue);
            let a = super::images::hue_angle(h).to_radians();
            let rr = w.disc.w / 2.0 * s;
            let (cx, cy) = (w.disc.x + w.disc.w / 2.0, w.disc.y + w.disc.h / 2.0);
            marker(out, w.disc, cx + a.cos() * rr, cy + a.sin() * rr);
            triangle(out, w.value, 1.0 - v);
        }
        _ => {
            // a colour set's tiles or the history's in a box, a strip of them beside it
            let tiles = if way == 3 { shown.set } else { shown.history };
            let b = w.tiles;
            out.rect(b, th.pick(PICK_RIM_INNER, th.splitter));
            out.rect(b.inset(2.0 * p), th.bar);
            out.clip(b.inset(2.0 * p));
            for (i, &rgb) in tiles.iter().enumerate() {
                let (col, row) = (i % TILES_ACROSS, i / TILES_ACROSS);
                let t = R::new(
                    b.x + (2.0 + col as f32 * TILE_PITCH) * p,
                    b.y + (2.0 + row as f32 * TILE_PITCH) * p,
                    TILE_PITCH * p,
                    TILE_PITCH * p,
                );
                if t.y > b.bottom() {
                    break;
                }
                out.rect(t, TILE_RIM);
                out.rect(t.inset(2.0 * p), rgb);
                out.hit(t, Hit::PickTile(i.min(u16::MAX as usize) as u16));
            }
            out.unclip();
            let strip = w.strip;
            out.rect(strip, 0x000000);
            out.rect(strip.inset(p), 0xCECECE);
            out.rect(strip.inset(2.0 * p), 0xFFFFFF);
            let inside = strip.inset(3.0 * p);
            out.rect(inside, th.bar);
            if !tiles.is_empty() {
                let band = inside.h / tiles.len() as f32;
                for (i, &rgb) in tiles.iter().enumerate() {
                    out.rect(R::new(inside.x, inside.y + i as f32 * band, inside.w, band + 0.05), rgb);
                }
            }
        }
    }
}

/// The ring way's triangle under HLS: its bounding box, as far round as square `inner`'s corners.
pub(super) fn pick_triangle(inner: R) -> R {
    let rad = inner.w / std::f32::consts::SQRT_2;
    let (cx, cy) = (inner.x + inner.w / 2.0, inner.y + inner.h / 2.0);
    R::new(cx - rad / 2.0, cy - rad * 0.866_025_4, rad * 1.5, rad * 1.732_050_8)
}

/// A selection dialog's width pop-up slider over the dialog `r` when open (`popup`), its knob at
/// `place` (0 the least, 1 the most): the [`popup_slider`].
fn width_popup(out: &mut Out, r: R, popup: Option<SliderPopup>, place: Option<f32>, th: &Theme) {
    let steps = [0u8, 1, 2, 3].map(|k| Hit::Toggle(ToggleId::WidthStep(k)));
    let (outside, track) = (Hit::Toggle(ToggleId::WidthPopup), Hit::Slider(SliderId::WidthPopup));
    slider_popup(out, r, popup, place.unwrap_or(0.0), (outside, track, steps), th);
}

/// An open [`SliderPopup`] over the dialog `r`, its knob at `place`: the [`popup_slider`], the tap
/// kind with its step buttons (`hits`: a press beside it, the track, the steps), the hold kind
/// without.
pub(super) fn slider_popup(
    out: &mut Out,
    r: R,
    popup: Option<SliderPopup>,
    place: f32,
    hits: (Hit, Hit, [Hit; 4]),
    th: &Theme,
) {
    let Some(SliderPopup { at: (left, top), hold }) = popup else { return };
    let (outside, track, steps) = hits;
    let steps = (!hold).then_some(steps);
    popup_slider(out, r, (left * 1.5, top * 1.5), place, (outside, track, steps), th);
}

/// A field's stepper (measured at 150 %, px / 1.5, beside the H field): a [`popup_slider`] its
/// left 15.5 px before the arrow's middle and its top 28 px above the field's, the knob at the
/// number, the least at the foot, the double buttons by ten.
fn stepper(out: &mut Out, r: R, k: u8, (left, field_top): (f32, f32), now: i32, th: &Theme) {
    let (lo, hi) = ColourPick::number_range(usize::from(k));
    let t = ((now - lo) as f32 / (hi - lo).max(1) as f32).clamp(0.0, 1.0);
    let steps = [10i8, 1, -1, -10].map(|by| Hit::Act(Action::PickStepBy(k, by)));
    let outside = Hit::Act(Action::PickStepper(u8::MAX));
    popup_slider(out, r, (left, field_top - 28.0), t, (outside, Hit::PickStep(k), Some(steps)), th);
}

/// A pop-up slider at `at` (its top left in the dialog `r`'s pixels at 150 %; measured beside the
/// colour settings' fields): a popup 57 x 114 px in a 1 px `#313131` rim with a 4 px shadow; a
/// slider (a 6 x 90 px `#313131` track 15 px in and 12 px down, a round 18 px `#BFBFBF` knob `t` of
/// the way up from its foot) and four buttons down its right side (two chevrons up, one up, one
/// down, two down, 10 px wide, `#BFBFBF`), pressed as `steps` in that order; without `steps` (the
/// hold kind, read: 18 units wide) only the slider, 27 px wide. A press elsewhere in the dialog is
/// `outside` (it closes the popup).
pub(super) fn popup_slider(
    out: &mut Out,
    r: R,
    at: (f32, f32),
    t: f32,
    (outside, track, steps): (Hit, Hit, Option<[Hit; 4]>),
    th: &Theme,
) {
    let [rim, fill, ink] =
        [th.pick(STEPPER_RIM, th.track), th.pick(STEPPER_FILL, th.bar), th.pick(STEPPER_INK, th.icon)];
    let p = 1.0 / 1.5;
    let (left, top) = (at.0 / 1.5, at.1 / 1.5);
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + left + x * p, r.y + top + y * p, w * p, h * p);
    out.hit(r, outside);
    let wide = if steps.is_some() { WIDTH_POPUP.0 } else { WIDTH_POPUP_HOLD };
    let panel = at(0.0, 0.0, wide * 1.5, 114.0);
    for (d, a) in [(4.0, 0x1800_0000u32), (3.0, 0x2000_0000), (2.0, 0x2800_0000), (1.0, 0x3000_0000)] {
        out.rect_a(R::new(panel.x + d * p, panel.y + d * p, panel.w, panel.h), a, 0.0);
    }
    out.rect(panel, rim);
    out.rect(panel.inset(p), fill);
    out.hit(panel, Hit::Block);
    // the slider
    let bar = at(15.0, 12.0, 6.0, 90.0);
    out.round(bar, rim, 3.0 * p);
    out.disc(bar.x + bar.w / 2.0, bar.bottom() - t.clamp(0.0, 1.0) * bar.h, 9.0 * p, ink);
    out.hit(R::new(bar.x - 9.0 * p, bar.y, bar.w + 18.0 * p, bar.h), track);
    let Some(steps) = steps else { return };
    // the buttons: their chevrons' tops (px from the popup's top)
    let chevron = |out: &mut Out, y: f32, up: bool| {
        let (x0, x1, xm) = (r.x + left + 35.0 * p, r.x + left + 45.0 * p, r.x + left + 40.0 * p);
        let (yt, yb) = (r.y + top + (y + 0.5) * p, r.y + top + (y + 5.5) * p);
        let (tip, foot) = if up { (yt, yb) } else { (yb, yt) };
        out.line(x0, foot, xm, tip, ink, p);
        out.line(xm, tip, x1, foot, ink, p);
    };
    for ((y0, h, ys, up), hit) in [
        (1.0, 30.0, &[11.0, 19.0][..], true),
        (31.0, 26.0, &[41.0][..], true),
        (57.0, 26.0, &[67.0][..], false),
        (83.0, 30.0, &[89.0, 97.0][..], false),
    ]
    .into_iter()
    .zip(steps)
    {
        for &y in ys {
            chevron(out, y, up);
        }
        out.hit(at(30.0, y0, 26.0, h), hit);
    }
}

/// The stepper's rim and track, its fill, its knob and chevrons (measured).
pub(super) const STEPPER_RIM: u32 = 0x313131;
pub(super) const STEPPER_FILL: u32 = 0x4E4E4E;
pub(super) const STEPPER_INK: u32 = 0xBFBFBF;

/// The colour settings dialog's square's and bar's rims (measured: 1 px `#414141` round 1 px
/// `#313131`).
const PICK_RIM_OUTER: u32 = 0x414141;
const PICK_RIM_INNER: u32 = 0x313131;
/// The tiles' rim (measured: 2 px `#808080`).
const TILE_RIM: u32 = 0x808080;

/// Select › Color Gamut, measured at 150 % (591 x 257 px with its title bar): "Error margin of
/// color:" right-aligned to x 230 with its field 90 x 36 px at (243, 53) and a › at 360; "Selection
/// type:" with three 36 px eyedroppers (new, add, remove) at x 236, 276 and 316, y 107; Refer
/// multiple's checkbox at x 26 and its list 236..430 (greyed while off); Reset 119 x 37 px at
/// (18, 208); OK and Cancel 119 px wide at (438, 50) and (438, 97). Modeless: a press anywhere off
/// it goes to the canvas, picking the colour there and selecting at once.
fn colour_gamut(out: &mut Out, area: R, r: R, g: &ColourGamut, th: &Theme, field: Option<FieldId>) {
    use craftstudiopaint_engine::selection::SelectMode;
    out.hit(area, Hit::PickScreen);
    out.hit(r, Hit::Block);
    let p = 1.0 / 1.5;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x * p, r.y + y * p, w * p, h * p);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let title = R::new(r.x, r.y, r.w, 24.0);
    out.rect(title, th.header);
    out.system_words(title, "Select Color Gamut", TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    out.text(at(0.0, 53.0, 230.0, 36.0), "Error margin of color:", TEXT, th.text, Align::Right);
    super::adjust::value_field(
        out,
        at(243.0, 53.0, 90.0, 36.0),
        format!("{:.2}", g.margin),
        FieldId::DialogAmount,
        field,
        th,
    );
    let more = at(348.0, 53.0, 24.0, 36.0);
    out.icon(more, Icon::ChevronRight, 12.0, th.icon);
    out.hit(more, Hit::Toggle(ToggleId::GamutPopup));
    out.text(at(0.0, 107.0, 230.0, 36.0), "Selection type:", TEXT, th.text, Align::Right);
    for (i, mode) in [SelectMode::New, SelectMode::Add, SelectMode::Remove].into_iter().enumerate() {
        let b = at(236.0 + i as f32 * 40.0, 107.0, 36.0, 36.0);
        if g.mode == mode {
            out.rect(b, th.chosen);
        }
        out.icon(b, Icon::ToolEyedropper, 15.0, th.icon);
        // the add and remove badges at the foot's right
        let (cx, cy) = (b.x + b.w * 0.72, b.y + b.h * 0.72);
        if i > 0 {
            out.disc(cx, cy, 4.0, th.icon);
            out.line(cx - 2.2, cy, cx + 2.2, cy, th.bar, 1.0);
            if i == 1 {
                out.line(cx, cy - 2.2, cx, cy + 2.2, th.bar, 1.0);
            }
        }
        out.hit(b, Hit::Toggle(ToggleId::GamutMode(i as u8)));
    }
    super::adjust::checkbox(
        out,
        r.x + 26.0 * p,
        r.y + 167.0 * p,
        g.refer_multiple,
        "Refer multiple",
        ToggleId::GamutRefer,
        th,
    );
    let list = at(236.0, 159.0, 194.0, 36.0);
    let (text, icon) = if g.refer_multiple { (th.text, th.icon) } else { (th.text_disabled, th.icon_disabled) };
    out.rect(list, th.field);
    let name = craftstudiopaint_engine::optools::Refer::ALL
        .iter()
        .position(|r| *r == g.refer)
        .and_then(|i| GAMUT_REFER.get(i))
        .copied()
        .unwrap_or("");
    out.text(R::new(list.x, list.y, list.w - 18.0, list.h), name, TEXT, text, Align::Centre);
    out.icon(R::new(list.right() - 20.0, list.y, 18.0, list.h), Icon::ChevronDown, 14.0, icon);
    if g.refer_multiple {
        out.hit(list, Hit::Choice(ChoiceId::AdjustList(0)));
    }
    let button = |out: &mut Out, b: R, label: &str, hit: Hit, chosen: bool| {
        out.round(b, if chosen { th.chosen } else { th.field }, 2.0);
        out.text(b, label, TEXT, th.text, Align::Centre);
        out.hit(b, hit);
    };
    button(out, at(18.0, 208.0, 119.0, 37.0), "Reset", Hit::Toggle(ToggleId::GamutReset), false);
    button(out, at(438.0, 50.0, 119.0, 38.0), "OK", Hit::Act(Action::DialogOk), true);
    button(out, at(438.0, 97.0, 119.0, 36.0), "Cancel", Hit::Act(Action::DialogCancel), false);
    if g.popup.is_some() {
        // a press anywhere else only closes the popup (measured)
        out.hit(area, Hit::Toggle(ToggleId::GamutPopup));
    }
    let steps = [0u8, 1, 2, 3].map(|k| Hit::Toggle(ToggleId::GamutStep(k)));
    let hits = (Hit::Toggle(ToggleId::GamutPopup), Hit::Slider(SliderId::GamutMargin), steps);
    slider_popup(out, r, g.popup, g.place(), hits, th);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resolution_dialog_lists_its_methods_in_order_with_average_chosen() {
        use craftstudiopaint_engine::transform::Interp;
        assert_eq!(INTERPS.map(|(m, _)| m), [Interp::Bilinear, Interp::Nearest, Interp::Bicubic, Interp::Average]);
        let mut d = Dialog::Resolution(Resolution::new(1200, 800, 600));
        assert_eq!(d.choices(ChoiceId::Interp).1, Some(3));
        d.choose(ChoiceId::Interp, 0);
        assert!(matches!(&d, Dialog::Resolution(r) if r.interp == Interp::Bilinear));
        // 400 typed across: the dialog shows 400 x 267, OK makes 401 x 267 (measured)
        d.set_field(FieldId::DialogWidth, "400");
        let Dialog::Resolution(r) = &d else { panic!() };
        assert_eq!(((r.width, r.height), r.applied()), ((400, 267), (401, 267)));
        // a size that divides evenly comes out as shown
        d.set_field(FieldId::DialogWidth, "600");
        let Dialog::Resolution(r) = &d else { panic!() };
        assert_eq!(r.applied(), (600, 400));
    }

    #[test]
    fn colour_gamut_dialog_keeps_its_margin_in_range_and_resets() {
        use craftstudiopaint_engine::optools::Refer;
        use craftstudiopaint_engine::selection::SelectMode;
        let mut d = Dialog::ColourGamut(ColourGamut::default());
        assert_eq!(d.field(FieldId::DialogAmount), "10.00");
        assert_eq!((d.title(), d.size()), ("Select Color Gamut", (591.0 / 1.5, 257.0 / 1.5)));
        // measured: 999 typed becomes 100.00, the most
        d.set_field(FieldId::DialogAmount, "999");
        assert_eq!(d.field(FieldId::DialogAmount), "100.00");
        d.set_field(FieldId::DialogAmount, "12.345");
        assert_eq!(d.field(FieldId::DialogAmount), "12.35");
        d.set_field(FieldId::DialogAmount, "-3");
        assert_eq!(d.field(FieldId::DialogAmount), "0.00");
        d.toggle(ToggleId::GamutMode(2));
        d.toggle(ToggleId::GamutRefer);
        d.choose(ChoiceId::AdjustList(0), 2);
        let Dialog::ColourGamut(g) = &mut d else { panic!("the gamut dialog") };
        assert_eq!((g.mode, g.refer(), g.margin), (SelectMode::Remove, Some(Refer::Selected), 0.0));
        g.steps = 2;
        assert_eq!(d.choices(ChoiceId::AdjustList(0)).1, Some(2));
        // Reset puts the values back, the presses' steps kept for Cancel
        d.toggle(ToggleId::GamutReset);
        assert_eq!(d, Dialog::ColourGamut(ColourGamut { steps: 2, ..ColourGamut::default() }));
    }

    #[test]
    fn colour_gamut_popup_steps_to_the_tens_and_opens_level_with_the_field() {
        let mut g = ColourGamut { margin: 50.0, ..ColourGamut::default() };
        let mut seen = vec![];
        for k in [1, 0, 2, 3, 3, 0, 0] {
            g.step(k);
            seen.push(g.margin);
        }
        // measured: 50 up 51, double up 60, down 59, double down 50; then ours on from there
        assert_eq!(seen, [51.0, 60.0, 59.0, 50.0, 40.0, 50.0, 60.0]);
        for (from, k, to) in [(100.0, 0, 100.0), (99.5, 1, 100.0), (0.0, 3, 0.0), (0.4, 2, 0.0), (10.2, 0, 20.0)] {
            g.margin = from;
            g.step(k);
            assert_eq!(g.margin, to, "{from} by {k}");
        }
        // the popup's top: 14 px down at 50, 22 px above the dialog at 10, its left at 347 px
        // (measured, the ">" let go at its middle, 360 x 71 px: read, 9 units left of the release
        // and the knob level with it)
        for (m, top) in [(50.0, 14.0), (10.0, -22.0)] {
            g.margin = m;
            let open = SliderPopup::opened((360.0 / 1.5, 71.0 / 1.5), g.place(), false);
            assert!((open.at.1 * 1.5 - top).abs() < 0.01, "{m}: {open:?}");
            assert!((open.at.0 * 1.5 - 347.0).abs() <= 0.5, "{m}: {open:?}");
        }
        // read: hundredths, the track linear
        g.slide(0.25);
        assert_eq!(g.margin, 75.0);
        g.slide(0.5 / 90.0);
        assert!((g.margin - 99.44).abs() < 1e-4, "{}", g.margin);
        g.margin = 37.37;
        g.step(1);
        assert_eq!(g.margin, 38.0);
    }

    #[test]
    fn the_new_dialog_starts_as_measured_and_takes_sizes() {
        let Dialog::NewCanvas(n) = Dialog::new_canvas("x", None) else { panic!("not new") };
        assert_eq!((n.width, n.height, n.dpi, n.paper), (1600, 1200, 72, true));
        assert!(n.name.starts_with("Illustration 20") && n.name.len() == "Illustration 20261129".len());
        let mut d = Dialog::NewCanvas(n);
        // A4 at 350 dpi
        d.choose(ChoiceId::DialogDpi, 3);
        d.choose(ChoiceId::DialogSize, 3);
        assert_eq!((d.field(FieldId::DialogWidth), d.field(FieldId::DialogHeight)), ("2894".into(), "4093".into()));
        // typed sizes make it Custom; nonsense is ignored; the swap swaps
        d.set_field(FieldId::DialogWidth, "800");
        d.set_field(FieldId::DialogHeight, "abc");
        d.swap();
        assert_eq!((d.field(FieldId::DialogWidth), d.field(FieldId::DialogHeight)), ("4093".into(), "800".into()));
        assert_eq!(d.choices(ChoiceId::DialogSize).1, Some(SIZES.len() - 1));
        d.toggle(ToggleId::DialogPaper);
        assert!(matches!(d, Dialog::NewCanvas(NewCanvas { paper: false, .. })));
        // the next New starts from these values (a fresh name)
        let Dialog::NewCanvas(last) = d else { panic!("not new") };
        let Dialog::NewCanvas(again) = Dialog::new_canvas("y", Some(&last)) else { panic!("not new") };
        assert_eq!((again.width, again.height, again.dpi, again.paper), (4093, 800, 350, false));
        assert!(again.name.starts_with("Illustration "));
    }

    #[test]
    fn the_new_canvas_dialog_draws_its_own_form_on_the_desktop_and_the_tablet() {
        // the New dialog draws through its own form: the name, size and resolution fields, the size
        // and resolution lists, the swap, the paper toggle and Cancel
        let d = Dialog::new_canvas("x", None);
        for tablet in [false, true] {
            let mut out = Out::default();
            let area = R::new(0.0, 0.0, 1400.0, 1000.0);
            d.draw(&mut out, area, DIALOG_LIFT, ThemeKind::Dark.colours(), None, tablet);
            let drawn = |want: Hit| out.hits.iter().any(|(_, h)| *h == want);
            for want in [
                Hit::Field(FieldId::DialogName),
                Hit::Field(FieldId::DialogWidth),
                Hit::Field(FieldId::DialogHeight),
                Hit::Field(FieldId::DialogDpi),
                Hit::Choice(ChoiceId::DialogSize),
                Hit::Choice(ChoiceId::DialogDpi),
                Hit::Act(Action::DialogSwap),
                Hit::Toggle(ToggleId::DialogPaper),
                Hit::Act(Action::DialogCancel),
            ] {
                assert!(drawn(want), "{want:?} on the {}", if tablet { "tablet" } else { "desktop" });
            }
        }
    }

    #[test]
    fn preferences_choose_the_colours_and_layout() {
        let mut d = Dialog::preferences(
            ThemeKind::Dark,
            LayoutKind::Desktop,
            Some(InterfaceSize::Touch),
            Some(Scaling::Default),
        );
        assert_eq!(d.choices(ChoiceId::Theme), (vec!["Light mode".to_owned(), "Dark mode".to_owned()], Some(1)));
        d.choose(ChoiceId::Theme, 0);
        d.toggle(ToggleId::TabletLayout);
        // Large while the touch option is on; greyed (unchanged) once it is off
        d.toggle(ToggleId::Scaling(Scaling::Large));
        d.toggle(ToggleId::TouchSize);
        d.toggle(ToggleId::Scaling(Scaling::Default));
        assert_eq!(
            d,
            Dialog::Preferences {
                theme: ThemeKind::Light,
                kind: LayoutKind::Tablet,
                size: Some(InterfaceSize::Mouse),
                scaling: Some(Scaling::Large),
                page: 0,
                // (the list beside the check says so too)
                live: Box::new(PrefsEdit {
                    layout: super::super::layouts::LayoutPick { choice: LayoutChoice::Tablet, ..Default::default() },
                    ..PrefsEdit::default()
                })
            }
        );
        // where the option isn't offered, nothing to switch
        let mut t = Dialog::preferences(ThemeKind::Dark, LayoutKind::Tablet, None, None);
        t.toggle(ToggleId::TouchSize);
        t.toggle(ToggleId::Scaling(Scaling::Large));
        assert_eq!(
            t,
            Dialog::Preferences {
                theme: ThemeKind::Dark,
                kind: LayoutKind::Tablet,
                size: None,
                scaling: None,
                page: 0,
                live: Box::default()
            }
        );
        assert_eq!(today().len(), 8);
    }

    #[test]
    fn the_save_prompt_is_as_measured_and_widens_for_a_long_name() {
        // measured: 459 × 164 px at 150 % with a seven-letter name (a longer line's box 564 wide)
        let d = Dialog::save_prompt("lt_test", Pending::Quit);
        let (w, h) = d.size();
        assert!((w * 1.5 - 459.0).abs() < 1e-3 && (h * 1.5 - 164.0).abs() < 1e-3, "{w} {h}");
        // a longer line: its own width between the measured margins (82 px before it, 18 after)
        let name = "x".repeat(120);
        let long = Dialog::save_prompt(&name, Pending::New);
        let text = crate::ui::build::text_width(&prompt_text(&name), TEXT);
        assert!(long.size().0 * 1.5 > 564.0 && (long.size().0 * 1.5 - (82.0 + text * 1.5 + 18.0)).abs() < 1e-2);
        assert_eq!(d.title(), crate::APP_NAME);
        // the buttons: 120 × 29 px, 15 px apart, 16 px from the body's right and bottom edges
        let mut out = Out::default();
        let area = R::new(0.0, 0.0, 1000.0, 800.0);
        d.draw(&mut out, area, DIALOG_LIFT, ThemeKind::Dark.colours(), None, false);
        let hits: Vec<R> = out
            .hits
            .iter()
            .filter(|(_, h)| matches!(h, Hit::Act(Action::DialogOk | Action::DialogDiscard)))
            .map(|(r, _)| *r)
            .collect();
        assert_eq!(hits.len(), 2);
        assert!(((hits[0].w * 1.5) - 120.0).abs() < 0.01 && ((hits[0].h * 1.5) - 29.0).abs() < 0.01);
        assert!(((hits[1].x - hits[0].right()) * 1.5 - 15.0).abs() < 0.01);
    }

    #[test]
    fn reverts_question_is_as_wide_as_its_line_and_answers_yes_or_no() {
        // measured: 825 × 164 px at 150 % around its one line (82 px before it, 18 after)
        let d = Dialog::RevertAsk;
        let (w, h) = d.size();
        let text = crate::ui::build::text_width(REVERT_TEXT, TEXT);
        assert!((w * 1.5 - (82.0 + text * 1.5 + 18.0)).abs() < 1e-2 && (h * 1.5 - 164.0).abs() < 1e-3, "{w} {h}");
        let mut out = Out::default();
        let area = R::new(0.0, 0.0, 1000.0, 800.0);
        d.draw(&mut out, area, DIALOG_LIFT, ThemeKind::Dark.colours(), None, false);
        // measured: Yes (the default) and No, 120 × 29 px, 15 px apart, 16 px inside the 3 px frame
        let said =
            |t: &str| out.shapes.iter().any(|s| matches!(s, crate::ui::draw::Shape::Text { text, .. } if text == t));
        assert!(said("Yes") && said("No") && !said("OK") && !said("Cancel"));
        let at =
            |a: Action| out.hits.iter().rev().find(|(_, h)| *h == Hit::Act(a)).map(|(r, _)| *r).expect("its button");
        let (yes, no, r) = (at(Action::DialogOk), at(Action::DialogCancel), d.rect_in(area, DIALOG_LIFT));
        assert!((yes.w * 1.5 - 120.0).abs() < 0.01 && (yes.h * 1.5 - 29.0).abs() < 0.01 && (no.w - yes.w).abs() < 1e-3);
        assert!(((no.x - yes.right()) * 1.5 - 15.0).abs() < 0.01);
        assert!(((r.right() - no.right()) * 1.5 - 19.0).abs() < 0.01, "{}", (r.right() - no.right()) * 1.5);
        assert!(((r.bottom() - no.bottom()) * 1.5 - 19.0).abs() < 0.01, "{}", (r.bottom() - no.bottom()) * 1.5);
    }

    #[test]
    fn the_selection_dialogs_start_as_measured_and_take_their_width() {
        let mut d = Dialog::selection_change(true);
        assert_eq!(d.field(FieldId::DialogAmount), "1");
        d.set_field(FieldId::DialogAmount, "12,5");
        d.set_field(FieldId::DialogAmount, "nonsense");
        d.toggle(ToggleId::DialogRound(true));
        d.toggle(ToggleId::DialogEdge);
        // read: whole pixels, rounded half away from zero
        assert_eq!(
            d,
            Dialog::Selection(SelectionChange {
                shrink: true,
                width: 13.0,
                unit: LengthUnit::Px,
                round: true,
                at_edge: false,
                popup: None,
            })
        );
        d.set_field(FieldId::DialogAmount, "-4");
        assert_eq!(d.field(FieldId::DialogAmount), "1");
    }
}
