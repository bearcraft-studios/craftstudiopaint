//! Layer › Convert to lines and tones...: its dialog's two pages (Lines and Tone), measured at
//! 150 % (811 x 975 px with its title bar).

use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, SliderId, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use craftstudiopaint_engine::fills::{NOISE_FACTOR_RANGE, NOISE_SIZE_RANGE, ToneShape};
use craftstudiopaint_engine::linetone::{Bands, FREQUENCY_RANGE, LineTone, MAX_SPLITS, THICKNESS_MAX};

/// The dialog's size at 100 % (measured: 811 x 975 px at 150 %).
pub const SIZE: (f32, f32) = (811.0 / 1.5, 975.0 / 1.5);

// Its toggles (`ToggleId::LineTone`).
pub const TAB_LINES: u8 = 0;
pub const TAB_TONE: u8 = 1;
/// The Tone tab's tick.
pub const TONE_TICK: u8 = 2;
pub const PREVIEW: u8 = 3;
pub const MODE_GRAY: u8 = 4;
pub const MODE_MONO: u8 = 5;
/// The four direction arrows: up, left, right, down.
pub const DIRECTION: u8 = 6;
pub const POSTERIZE: u8 = 10;
pub const BLACK_FILL: u8 = 11;
pub const TONE_POSTERIZE: u8 = 12;
pub const GRAYSCALE: u8 = 13;

// Its numbers (`SliderId::LineTone`, `FieldId::LineTone`); the densities' fields follow.
pub const THICKNESS: u8 = 0;
pub const STRENGTH: u8 = 1;
pub const THRESHOLD: u8 = 2;
pub const ANGLE: u8 = 3;
pub const FREQUENCY: u8 = 4;
/// The shown page's tone densities' fields (up to four), darkest band first.
pub const DENSITY: u8 = 5;
/// The split carets under the posterization bar (a drag along them).
pub const SPLITS: u8 = 11;
/// The noise type's Size(M) and Factor(Q) (measured: in place of the frequency).
pub const NOISE_SIZE: u8 = 12;
pub const NOISE_FACTOR: u8 = 13;
/// Monochrome mode's Line density and Remove fragments (0..10, two decimals).
pub const LINE_DENSITY: u8 = 9;
pub const FRAGMENTS: u8 = 10;

/// The tone types the Type list offers.
pub const TYPES: [&str; 3] = ["Circle", "Line", "Noise"];

/// The Frequency list's values, lines per inch (measured: ten, one decimal, none lit).
pub const FREQUENCIES: [f32; 10] = [27.5, 30.0, 32.5, 42.5, 50.0, 55.0, 60.0, 65.0, 70.0, 85.0];

/// The Frequency list's choice id (the Type list is 0).
pub const FREQUENCY_LIST: u8 = 1;

/// The dialog's state: the settings, the page shown and Preview.
#[derive(Clone, Debug, PartialEq)]
pub struct LinesTones {
    pub s: LineTone,
    /// The Tone page shown (measured: the Lines page at first).
    pub tone_page: bool,
    /// Measured: off at first.
    pub preview: bool,
    /// The split caret being dragged.
    pub grab: Option<usize>,
}

impl LinesTones {
    pub fn new(s: LineTone) -> LinesTones {
        LinesTones { s, tone_page: false, preview: false, grab: None }
    }

    /// The bands the page shown edits (measured: each page keeps its own).
    pub fn bands(&self) -> &Bands {
        if self.tone_page { &self.s.tone_bands } else { &self.s.lines_bands }
    }

    fn bands_mut(&mut self) -> &mut Bands {
        if self.tone_page { &mut self.s.tone_bands } else { &mut self.s.lines_bands }
    }

    /// Whether the page shown posterizes (its bar shows the bands; else an empty box, measured).
    pub fn posterized(&self) -> bool {
        if self.tone_page { self.s.tone_posterize } else { self.s.posterize }
    }

    /// Number `i`'s range.
    pub fn range(i: u8) -> (f32, f32) {
        match i {
            THICKNESS => (0.0, f32::from(THICKNESS_MAX)),
            STRENGTH | THRESHOLD => (0.0, 255.0),
            LINE_DENSITY | FRAGMENTS => (0.0, 10.0),
            ANGLE => (0.0, 360.0),
            FREQUENCY => FREQUENCY_RANGE,
            NOISE_SIZE => NOISE_SIZE_RANGE,
            NOISE_FACTOR => NOISE_FACTOR_RANGE,
            _ => (0.0, 100.0),
        }
    }

    /// Number `i` now.
    pub fn value(&self, i: u8) -> f32 {
        let s = &self.s;
        match i {
            THICKNESS => f32::from(s.thickness),
            STRENGTH => f32::from(s.strength),
            THRESHOLD => f32::from(s.black_threshold),
            LINE_DENSITY => s.line_density,
            FRAGMENTS => s.fragments,
            ANGLE => s.angle,
            FREQUENCY => s.frequency,
            NOISE_SIZE => s.noise.size,
            NOISE_FACTOR => s.noise.factor,
            _ => self.bands().densities().get(usize::from(i.saturating_sub(DENSITY))).map_or(0.0, |d| f32::from(*d)),
        }
    }

    /// Number `i` set to `v`, kept in its range (whole numbers; the frequency to a tenth).
    pub fn set(&mut self, i: u8, v: f32) {
        if !v.is_finite() {
            return;
        }
        let (lo, hi) = Self::range(i);
        let v = v.clamp(lo, hi);
        let whole = v.round() as u8;
        let s = &mut self.s;
        match i {
            THICKNESS => s.thickness = whole,
            STRENGTH => s.strength = whole,
            THRESHOLD => s.black_threshold = whole,
            LINE_DENSITY => s.line_density = (v * 100.0).round() / 100.0,
            FRAGMENTS => s.fragments = (v * 100.0).round() / 100.0,
            ANGLE => s.angle = v.round(),
            FREQUENCY => s.frequency = (v * 10.0).round() / 10.0,
            NOISE_SIZE => s.noise.size = v.round(),
            NOISE_FACTOR => s.noise.factor = v.round(),
            _ => self.bands_mut().set_density(usize::from(i.saturating_sub(DENSITY)), whole),
        }
    }

    /// Field `i`'s text.
    pub fn field(&self, i: u8) -> String {
        match i {
            FREQUENCY => format!("{:.1}", self.value(i)),
            LINE_DENSITY | FRAGMENTS => format!("{:.2}", self.value(i)),
            _ => format!("{}", self.value(i).round()),
        }
    }

    /// Field `i` typed in: a number sets it, anything else leaves it.
    pub fn type_in(&mut self, i: u8, text: &str) {
        if let Ok(v) = text.trim().replace(',', ".").parse::<f32>() {
            self.set(i, v);
        }
    }

    /// Slider `i` dragged to `t` (0..1 along it).
    pub fn slide(&mut self, i: u8, t: f32) {
        if i == SPLITS {
            self.drag_split(t);
            return;
        }
        let (lo, hi) = Self::range(i);
        self.set(i, lo + t.clamp(0.0, 1.0) * (hi - lo));
    }

    /// The split carets pressed or dragged at `t` (0..1 along the bar): the caret nearest the
    /// press is taken (of two at one place, the one on the side pressed) and follows, kept
    /// between its neighbours (ours: the reference's drag isn't measured).
    pub fn drag_split(&mut self, t: f32) {
        if !t.is_finite() {
            return;
        }
        let v = (t.clamp(0.0, 1.0) * 256.0).round().min(255.0) as u8;
        let splits = self.bands().splits().to_vec();
        let k = *self.grab.get_or_insert_with(|| {
            (0..splits.len())
                .min_by_key(|k| {
                    let at = splits.get(*k).copied().unwrap_or(0);
                    let side = if v > at { -(*k as i32) } else { *k as i32 };
                    ((i32::from(at) - i32::from(v)).abs(), side)
                })
                .unwrap_or(0)
        });
        self.bands_mut().set_split(k, v);
    }

    /// Number `i`'s spin arrows: a step up or down (a tenth for the frequency).
    pub fn spin(&mut self, i: u8, up: bool) {
        let step = if i == FREQUENCY { 0.1 } else { 1.0 };
        self.set(i, self.value(i) + if up { step } else { -step });
    }

    pub fn toggle(&mut self, id: u8) {
        let s = &mut self.s;
        match id {
            TAB_LINES => self.tone_page = false,
            TAB_TONE => self.tone_page = true,
            TONE_TICK => s.tones = !s.tones,
            PREVIEW => self.preview = !self.preview,
            MODE_GRAY => s.monochrome = false,
            MODE_MONO => s.monochrome = true,
            POSTERIZE => s.posterize = !s.posterize,
            BLACK_FILL => s.black_fill = !s.black_fill,
            TONE_POSTERIZE => s.tone_posterize = !s.tone_posterize,
            GRAYSCALE => s.grayscale = !s.grayscale,
            _ => {
                if let Some(d) = s.directions.get_mut(usize::from(id.wrapping_sub(DIRECTION))) {
                    *d = !*d;
                }
            }
        }
    }

    /// The Type list's items and which is chosen.
    pub fn types(&self) -> (Vec<String>, Option<usize>) {
        let at = match self.s.shape {
            ToneShape::Circle => 0,
            ToneShape::Line => 1,
            ToneShape::Noise => 2,
        };
        (TYPES.iter().map(|t| (*t).to_owned()).collect(), Some(at))
    }

    pub fn choose_type(&mut self, i: usize) {
        self.s.shape = match i {
            1 => ToneShape::Line,
            2 => ToneShape::Noise,
            _ => ToneShape::Circle,
        };
    }

    /// The Frequency list's values; none lit, whatever the frequency (measured).
    pub fn frequencies(&self) -> (Vec<String>, Option<usize>) {
        (FREQUENCIES.iter().map(|f| format!("{f:.1}")).collect(), None)
    }

    /// The frequency set to the list's value `i`.
    pub fn choose_frequency(&mut self, i: usize) {
        if let Some(f) = FREQUENCIES.get(i) {
            self.set(FREQUENCY, *f);
        }
    }
}

/// The dialog drawn in `r` (px measured at 150 % from its top left, its title bar included).
pub fn draw(out: &mut Out, r: R, d: &LinesTones, th: &Theme, field: Option<FieldId>) {
    let p = 1.0 / 1.5;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x * p, r.y + y * p, w * p, h * p);
    out.hit(r, Hit::Block);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let title = at(0.0, 0.0, 811.0, 36.0);
    out.rect(title, th.header);
    out.text(title, "Convert to lines and tones", TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, title.h);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    // Preset: a list and two buttons (the presets themselves aren't built)
    out.text(at(38.0, 67.0, 95.0, 36.0), "Preset:", TEXT, th.text, Align::Left);
    let preset = at(137.0, 67.0, 351.0, 36.0);
    out.rect(preset, th.field);
    out.text(R::new(preset.x, preset.y, preset.w - 18.0, preset.h), "Custom", TEXT, th.text, Align::Centre);
    out.icon(R::new(preset.right() - 20.0, preset.y, 18.0, preset.h), Icon::ChevronDown, 14.0, th.icon);
    for (x, icon) in [(496.0, Icon::DownloadTray), (541.0, Icon::Wrench)] {
        let b = at(x, 67.0, 36.0, 36.0);
        out.rect(b, th.field);
        out.icon(b, icon, 15.0, th.icon);
    }
    let button = |out: &mut Out, b: R, label: &str, action: Action, default: bool| {
        out.rect(b, if default { th.default_button } else { th.field });
        out.text(b, label, TEXT, th.text, Align::Centre);
        out.hit(b, Hit::Act(action));
    };
    button(out, at(669.0, 52.0, 118.0, 36.0), "OK", Action::DialogOk, true);
    button(out, at(669.0, 97.0, 118.0, 36.0), "Cancel", Action::DialogCancel, false);
    super::adjust::checkbox(out, r.x + 669.0 * p, r.y + 142.0 * p, d.preview, "Preview", toggle(PREVIEW), th);
    // the two tabs, the Tone tab with its tick
    for (x, label, chosen, id) in [(23.0, "Lines", !d.tone_page, TAB_LINES), (234.0, "Tone", d.tone_page, TAB_TONE)] {
        let tab = at(x, 127.0, 194.0, 51.0);
        out.rect(tab, if chosen { th.chosen } else { th.field });
        if chosen {
            out.outline(tab, th.segment_chosen_rim, 0.7, 0.0);
        }
        out.text(tab, label, TEXT, th.text, Align::Centre);
        out.hit(tab, toggle_hit(id));
    }
    let tick = at(239.0, 142.0, 22.0, 22.0);
    out.rect(tick, th.field);
    out.outline(tick, th.button_rim, 0.7, 0.0);
    if d.s.tones {
        out.icon(tick, Icon::Check, 13.0, th.text);
    }
    out.hit(tick, toggle_hit(TONE_TICK));
    out.rect(at(23.0, 194.0, 630.0, 668.0), th.list);
    // ours, in our words (the measured line says the same)
    out.text(at(23.0, 871.0, 620.0, 24.0), "Holding Esc stops the preview.", TEXT, th.text, Align::Left);
    let page = Page { out, r, th, field };
    if d.tone_page { page.tone(d) } else { page.lines(d) }
}

fn toggle(id: u8) -> ToggleId {
    ToggleId::LineTone(id)
}

fn toggle_hit(id: u8) -> Hit {
    Hit::Toggle(toggle(id))
}

/// One page's drawing (px at 150 % from the dialog's top left).
struct Page<'a> {
    out: &'a mut Out,
    r: R,
    th: &'a Theme,
    field: Option<FieldId>,
}

impl Page<'_> {
    fn at(&self, x: f32, y: f32, w: f32, h: f32) -> R {
        let p = 1.0 / 1.5;
        R::new(self.r.x + x * p, self.r.y + y * p, w * p, h * p)
    }

    /// A group's heading at text middle `y` and its rule at `rule` to the page's right.
    fn heading(&mut self, y: f32, rule: f32, text: &str) {
        let t = self.at(33.0, y - 12.0, 300.0, 24.0);
        self.out.text(t, text, TEXT, self.th.text, Align::Left);
        let x0 = t.x + super::build::text_width(text, TEXT) + 2.0;
        let y = self.at(0.0, rule, 0.0, 0.0).y;
        self.out.line(x0, y, self.at(640.0, 0.0, 0.0, 0.0).x, y, self.th.separator, 0.7);
    }

    fn label(&mut self, y: f32, text: &str) {
        let t = self.at(56.0, y - 12.0, 240.0, 24.0);
        self.out.text(t, text, TEXT, self.th.text, Align::Left);
    }

    fn checkbox(&mut self, x: f32, y: f32, on: bool, text: &str, id: u8) {
        let b = self.at(x, y, 0.0, 0.0);
        super::adjust::checkbox(self.out, b.x, b.y, on, text, toggle(id), self.th);
    }

    /// Number `i`: its slider (a sunk track filled to the value), its value right-aligned to
    /// `right` at text middle `vy` and its spin arrows.
    fn number(&mut self, d: &LinesTones, i: u8, track: R, vy: f32, right: f32) {
        let (lo, hi) = LinesTones::range(i);
        let t = ((d.value(i) - lo) / (hi - lo)).clamp(0.0, 1.0);
        let tr = self.at(track.x, track.y, track.w, track.h);
        let th = self.th;
        self.out.rect(R::new(tr.x, tr.y, tr.w * t, tr.h), th.segment);
        self.out.line(tr.x, tr.bottom(), tr.right(), tr.bottom(), th.separator, 0.7);
        self.out.line(tr.right(), tr.y + tr.h * 0.5, tr.right(), tr.bottom(), th.separator, 0.7);
        self.out.hit(R::new(tr.x - 4.0, tr.y - 4.0, tr.w + 8.0, tr.h + 8.0), Hit::Slider(SliderId::LineTone(i)));
        let id = FieldId::LineTone(i);
        let v = self.at(right - 80.0, vy - 12.0, 80.0, 24.0);
        if self.field != Some(id) {
            self.out.text(v, d.field(i), TEXT, th.text, Align::Right);
        }
        self.out.hit(v, Hit::Field(id));
        let (up, down) = self.at(right + 1.0, vy - 12.0, 16.0, 24.0).split_top(12.0 / 1.5);
        self.out.icon(up, Icon::ChevronUp, 9.0, th.icon);
        self.out.icon(down, Icon::ChevronDown, 9.0, th.icon);
        self.out.hit(up, Hit::Spin(SliderId::LineTone(i), true));
        self.out.hit(down, Hit::Spin(SliderId::LineTone(i), false));
    }

    /// The posterization bar with its top at `y`: the densities' fields over its stops (one to
    /// four), its bands in their greys and the split carets under it; the page not posterizing,
    /// an empty box (measured).
    fn stops(&mut self, d: &LinesTones, y: f32) {
        let th = self.th;
        let bar = self.at(341.0, y, 283.0, 15.0);
        if !d.posterized() {
            self.out.outline(bar, th.text_dim, 0.7, 0.0);
            return;
        }
        let bands = d.bands();
        let n = bands.splits().len();
        let mut x0 = bar.x;
        for (k, split) in bands.splits().iter().chain(std::iter::once(&255)).enumerate() {
            let x1 = if k == n { bar.right() } else { bar.x + bar.w * f32::from(*split) / 256.0 };
            let g = bands.densities().get(k).map_or(1.0, |v| f32::from(100 - (*v).min(100)) / 100.0);
            let c = (g * 255.0).round() as u32;
            self.out.rect(R::new(x0, bar.y, (x1 - x0).max(0.0), bar.h), c << 16 | c << 8 | c);
            if k < n.min(MAX_SPLITS) {
                let id = FieldId::LineTone(DENSITY + k as u8);
                let f = R::new(x1 - 40.0 / 1.5, self.at(0.0, y - 26.0, 0.0, 0.0).y, 40.0 / 1.5, 24.0 / 1.5);
                self.out.line(f.x, f.y, f.right(), f.y, th.text, 0.7);
                self.out.line(f.right(), f.y, f.right(), f.bottom(), th.text, 0.7);
                if self.field != Some(id) {
                    self.out.text(
                        R::new(f.x, f.y, f.w - 2.0, f.h),
                        d.field(DENSITY + k as u8),
                        TEXT,
                        th.text,
                        Align::Right,
                    );
                }
                self.out.hit(f, Hit::Field(id));
                let cy = bar.bottom() + 9.0 / 1.5;
                self.out.line(x1 - 7.0, cy + 5.0, x1, cy, th.text, 1.0);
                self.out.line(x1, cy, x1 + 7.0, cy + 5.0, th.text, 1.0);
            }
            x0 = x1;
        }
        // the carets' strip: a press takes the nearest caret, a drag moves it along the bar
        self.out.hit(R::new(bar.x, bar.bottom(), bar.w, 14.0), Hit::Slider(SliderId::LineTone(SPLITS)));
    }

    /// The Lines page: Mode, Extract lines (thickness; Gray: strength and the four directions;
    /// Monochrome, measured: Line density and Remove fragments in their place) and
    /// Posterization (before extracting, black fill threshold).
    fn lines(mut self, d: &LinesTones) {
        let th = self.th;
        self.heading(215.0, 214.0, "Mode");
        for (x, w, label, chosen, id) in [
            (100.0, 254.0, "Gray", !d.s.monochrome, MODE_GRAY),
            (354.0, 256.0, "Monochrome", d.s.monochrome, MODE_MONO),
        ] {
            let b = self.at(x, 236.0, w, 36.0);
            self.out.rect(b, if chosen { th.segment_chosen } else { th.segment });
            self.out.text(R::new(b.x + 2.0, b.y, b.w - 2.0, b.h), label, TEXT, th.text, Align::Left);
            self.out.hit(b, toggle_hit(id));
        }
        self.heading(295.0, 294.0, "Extract lines");
        self.label(326.0, "Line thickness(U):");
        self.number(d, THICKNESS, R::new(310.0, 337.0, 235.0, 13.0), 329.0, 611.0);
        if d.s.monochrome {
            self.label(371.0, "Line density:");
            self.number(d, LINE_DENSITY, R::new(310.0, 383.0, 235.0, 13.0), 375.0, 611.0);
            self.label(416.0, "Remove fragments(H):");
            self.number(d, FRAGMENTS, R::new(310.0, 428.0, 235.0, 13.0), 419.0, 611.0);
        } else {
            self.directions(d);
        }
        self.heading(530.0, 528.0, "Posterization");
        self.checkbox(55.0, 550.0, d.s.posterize, "Posterize before extracting", POSTERIZE);
        self.stops(d, 574.0);
        self.checkbox(55.0, 625.0, d.s.black_fill, "Black fill threshold", BLACK_FILL);
        self.number(d, THRESHOLD, R::new(310.0, 648.0, 235.0, 13.0), 639.0, 611.0);
    }

    /// Gray mode's Strength and the four Direction arrows.
    fn directions(&mut self, d: &LinesTones) {
        let th = self.th;
        self.label(371.0, "Strength:");
        self.number(d, STRENGTH, R::new(310.0, 383.0, 235.0, 13.0), 375.0, 611.0);
        self.label(415.0, "Direction:");
        let arrows = [
            (336.0, 404.0, Icon::ChevronUp),
            (301.0, 439.0, Icon::ChevronLeft),
            (370.0, 439.0, Icon::ChevronRight),
            (336.0, 473.0, Icon::ChevronDown),
        ];
        for (k, (x, y, icon)) in arrows.into_iter().enumerate() {
            let b = self.at(x, y, 34.0, 34.0);
            let on = d.s.directions.get(k).copied().unwrap_or(false);
            self.out.rect(b, if on { th.chosen_row } else { th.segment });
            self.out.icon(b, icon, 12.0, th.icon);
            self.out.hit(b, toggle_hit(DIRECTION + k as u8));
        }
    }

    /// The Tone page: Tone settings (posterization, grayscale, type, angle, frequency).
    fn tone(mut self, d: &LinesTones) {
        let th = self.th;
        self.heading(215.0, 213.0, "Tone settings");
        self.checkbox(55.0, 234.0, d.s.tone_posterize, "Posterization", TONE_POSTERIZE);
        self.stops(d, 258.0);
        self.checkbox(55.0, 309.0, d.s.grayscale, "Grayscale(F)", GRAYSCALE);
        self.label(351.0, "Type(G):");
        let list = self.at(301.0, 339.0, 330.0, 36.0);
        self.out.rect(list, th.field);
        let name = TYPES.get(d.types().1.unwrap_or(0)).copied().unwrap_or("");
        self.out.text(R::new(list.x, list.y, list.w - 18.0, list.h), name, TEXT, th.text, Align::Centre);
        self.out.icon(R::new(list.right() - 20.0, list.y, 18.0, list.h), Icon::ChevronDown, 14.0, th.icon);
        self.out.hit(list, Hit::Choice(ChoiceId::AdjustList(0)));
        self.label(395.0, "Angle(K):");
        self.number(d, ANGLE, R::new(310.0, 408.0, 235.0, 11.0), 399.0, 611.0);
        if d.s.shape == ToneShape::Noise {
            // measured: Size(M) and Factor(Q) in the frequency's place, no list button (the
            // second row's place is ours)
            self.label(440.0, "Size(M):");
            self.number(d, NOISE_SIZE, R::new(310.0, 453.0, 235.0, 11.0), 443.0, 611.0);
            self.label(485.0, "Factor(Q):");
            self.number(d, NOISE_FACTOR, R::new(310.0, 498.0, 235.0, 11.0), 488.0, 611.0);
            return;
        }
        self.label(440.0, "Frequency(J):");
        self.number(d, FREQUENCY, R::new(310.0, 453.0, 183.0, 11.0), 443.0, 558.0);
        // the frequencies' list button
        let more = self.at(593.0, 428.0, 38.0, 37.0);
        self.out.rect(more, th.field);
        self.out.icon(more, Icon::ChevronDown, 14.0, th.icon);
        self.out.hit(more, Hit::Choice(ChoiceId::AdjustList(FREQUENCY_LIST)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frequency_list_offers_the_ten_measured_values_and_sets_one() {
        let mut d = LinesTones::new(LineTone::default());
        let (items, lit) = d.frequencies();
        assert_eq!(items.len(), 10);
        assert_eq!((items[0].as_str(), items[3].as_str(), items[9].as_str(), lit), ("27.5", "42.5", "85.0", None));
        d.choose_frequency(0);
        assert_eq!((d.s.frequency, d.field(FREQUENCY)), (27.5, "27.5".to_owned()));
        d.choose_frequency(9);
        assert_eq!(d.s.frequency, 85.0);
        // past the end: left as it was
        d.choose_frequency(10);
        assert_eq!(d.s.frequency, 85.0);
    }

    #[test]
    fn the_noise_type_takes_size_and_factor_in_the_frequencys_place() {
        let mut d = LinesTones::new(LineTone::default());
        let (items, _) = d.types();
        assert_eq!(items, ["Circle", "Line", "Noise"]);
        d.choose_type(2);
        assert_eq!((d.s.shape, d.types().1), (ToneShape::Noise, Some(2)));
        // measured in a preset: 50 and 1000
        assert_eq!((d.field(NOISE_SIZE), d.field(NOISE_FACTOR)), ("50".into(), "1000".into()));
        d.type_in(NOISE_SIZE, "500");
        d.type_in(NOISE_FACTOR, "12.6");
        assert_eq!((d.s.noise.size, d.s.noise.factor), (100.0, 13.0));
        d.slide(NOISE_FACTOR, 0.5);
        d.spin(NOISE_SIZE, false);
        assert_eq!((d.s.noise.size, d.s.noise.factor), (99.0, 500.0));
        d.choose_type(0);
        assert_eq!(d.s.shape, ToneShape::Circle);
    }

    #[test]
    fn monochrome_takes_line_density_and_remove_fragments_to_two_places() {
        // measured: 2.00 and 6.00 at first, 10.00 the most of both
        let mut d = LinesTones::new(LineTone::default());
        assert_eq!((d.field(LINE_DENSITY), d.field(FRAGMENTS)), ("2.00".into(), "6.00".into()));
        d.type_in(LINE_DENSITY, "999");
        d.type_in(FRAGMENTS, "3.456");
        assert_eq!((d.field(LINE_DENSITY), d.field(FRAGMENTS)), ("10.00".into(), "3.46".into()));
        assert_eq!((d.s.line_density, d.s.fragments), (10.0, 3.46));
        d.type_in(FRAGMENTS, "-4");
        assert_eq!(d.s.fragments, 0.0);
    }

    #[test]
    fn lines_and_tones_dialog_keeps_its_numbers_in_range_and_flips_its_toggles() {
        let mut d = LinesTones::new(LineTone::default());
        assert!(!d.tone_page && !d.preview);
        assert_eq!(
            (d.field(STRENGTH), d.field(THRESHOLD), d.field(FREQUENCY)),
            ("165".into(), "40".into(), "60.0".into())
        );
        assert_eq!(d.field(DENSITY), "70");
        d.type_in(STRENGTH, "300");
        d.type_in(THRESHOLD, "x");
        d.type_in(DENSITY + 2, "25");
        d.type_in(FREQUENCY, "61,25");
        assert_eq!((d.s.strength, d.s.black_threshold, d.s.frequency), (255, 40, 61.3));
        assert_eq!(d.s.lines_bands.densities(), &[70, 50, 25]);
        d.slide(THICKNESS, 0.5);
        d.slide(ANGLE, 2.0);
        assert_eq!((d.s.thickness, d.s.angle), (5, 360.0));
        d.spin(FREQUENCY, false);
        d.spin(THICKNESS, true);
        assert_eq!((d.s.frequency, d.s.thickness), (61.2, 6));
        for id in [TAB_TONE, TONE_TICK, PREVIEW, MODE_MONO, DIRECTION + 1, POSTERIZE, BLACK_FILL, GRAYSCALE] {
            d.toggle(id);
        }
        assert!(d.tone_page && d.preview && d.s.monochrome && d.s.grayscale);
        assert!(!d.s.tones && !d.s.posterize && !d.s.black_fill);
        assert_eq!(d.s.directions, [true, false, true, true]);
        d.choose_type(1);
        assert_eq!(d.types().1, Some(1));
        d.toggle(TAB_LINES);
        d.toggle(MODE_GRAY);
        assert!(!d.tone_page && !d.s.monochrome);
    }

    #[test]
    fn a_split_caret_follows_the_drag_between_its_neighbours() {
        let mut d = LinesTones::new(LineTone::default());
        // a press near 128 takes the middle caret; the drag can't pass its neighbours
        d.slide(SPLITS, 140.0 / 256.0);
        assert_eq!((d.grab, d.s.lines_bands.splits()), (Some(1), &[64, 140, 192][..]));
        d.slide(SPLITS, 1.0);
        assert_eq!(d.s.lines_bands.splits(), &[64, 192, 192]);
        d.slide(SPLITS, 0.0);
        assert_eq!(d.s.lines_bands.splits(), &[64, 64, 192]);
        // let go, two carets at one place: the side pressed picks which one moves
        d.grab = None;
        d.slide(SPLITS, 70.0 / 256.0);
        assert_eq!((d.grab, d.s.lines_bands.splits()), (Some(1), &[64, 70, 192][..]));
        d.grab = None;
        d.slide(SPLITS, 2.0);
        assert_eq!((d.grab, d.s.lines_bands.splits()), (Some(2), &[64, 70, 255][..]));
        d.slide(SPLITS, f32::NAN);
        assert_eq!(d.s.lines_bands.splits(), &[64, 70, 255]);
        // the bands follow the moved splits
        assert_eq!([d.s.band(69), d.s.band(70), d.s.band(254)], [1, 2, 2]);
        // the Tone page's carets and densities are its own (measured: the pages differ)
        d.toggle(TAB_TONE);
        d.grab = None;
        d.slide(SPLITS, 0.0);
        d.type_in(DENSITY, "90");
        assert_eq!((d.s.tone_bands.splits(), d.s.tone_bands.densities()), (&[0, 128, 192][..], &[90, 50, 30][..]));
        assert_eq!((d.s.lines_bands.splits(), d.s.lines_bands.densities()), (&[64, 70, 255][..], &[70, 50, 30][..]));
        assert_eq!(d.field(DENSITY), "90");
        // a fourth density's field takes nothing while the page has three bands
        d.type_in(DENSITY + 3, "10");
        assert_eq!(d.bands().densities().len(), 3);
        assert!(d.posterized());
        d.toggle(TONE_POSTERIZE);
        assert!(!d.posterized());
    }
}
