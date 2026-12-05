//! Layer › Convert to lines and tones...: its dialog's two pages (Lines and Tone), measured at
//! 150 % (811 x 975 px with its title bar).

use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, SliderId, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use craftstudiopaint_engine::fills::{NOISE_FACTOR_RANGE, NOISE_SIZE_RANGE, Noise, ToneShape};
use craftstudiopaint_engine::linetone::{Bands, FREQUENCY_RANGE, LineTone, MAX_SPLITS, THICKNESS_MAX};
use serde_json::{Value, json};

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
/// The Edit preset page's handles: a drag up or down the rows moves the row pressed.
pub const ROWS: u8 = 14;
/// The chosen preset's name (its field on the Edit preset page).
pub const PRESET_NAME: u8 = 15;

// The Preset row's buttons and the Edit preset page's (`ToggleId::LineTone`).
pub const REGISTER: u8 = 14;
pub const EDIT: u8 = 15;
pub const CONFIRM: u8 = 16;
pub const DISCARD: u8 = 17;
pub const DELETE: u8 = 18;
pub const RENAME: u8 = 19;
/// The Edit preset page's rows, `ROW + k`.
pub const ROW: u8 = 20;

/// The Preset list's choice id.
pub const PRESET_LIST: u8 = 2;

/// A preset: a name and every setting of both pages.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub s: LineTone,
}

/// The stock presets in the measured order, with our own names: the values measured, those a
/// preset hides too (measured: Strength 155 under the first's Monochrome; Line density 1.50 and
/// Remove fragments 10.00 under every Gray; an unposterized Lines page's bands and a greyed type,
/// angle and frequency as they start; the noise preset's hidden frequency is ours).
pub fn stock_presets() -> Vec<Preset> {
    let d = LineTone::default();
    let dots = Bands::new(&[89, 157, 219], &[50, 30, 15]);
    let grain = Bands::new(&[70, 135, 209], &[75, 35, 15]);
    let stock = [
        (
            "Manga dots",
            LineTone {
                monochrome: true,
                thickness: 3,
                strength: 155,
                line_density: 1.5,
                fragments: 10.0,
                posterize: false,
                black_threshold: 50,
                tone_bands: dots,
                ..d
            },
        ),
        (
            "Manga greys",
            LineTone {
                thickness: 2,
                strength: 128,
                line_density: 1.5,
                fragments: 10.0,
                lines_bands: Bands::new(&[51, 91, 129, 170], &[75, 50, 30, 15]),
                black_fill: false,
                tone_bands: Bands::new(&[52, 92, 128, 168], &[75, 50, 30, 15]),
                grayscale: true,
                ..d
            },
        ),
        (
            "Strong contrast",
            LineTone {
                thickness: 3,
                strength: 100,
                line_density: 1.5,
                fragments: 10.0,
                directions: [false, false, false, true],
                lines_bands: Bands::new(&[73], &[50]),
                black_threshold: 150,
                tone_bands: Bands::new(&[133], &[50]),
                grayscale: true,
                ..d
            },
        ),
        (
            "Grain shading",
            LineTone {
                thickness: 3,
                strength: 128,
                line_density: 1.5,
                fragments: 10.0,
                posterize: false,
                black_threshold: 18,
                tone_bands: grain,
                shape: ToneShape::Noise,
                angle: 160.0,
                ..d
            },
        ),
    ];
    stock.into_iter().map(|(name, s)| Preset { name: name.to_owned(), s }).collect()
}

/// A preset as kept in the settings.
pub fn preset_json(p: &Preset) -> Value {
    let s = &p.s;
    let bands = |b: &Bands| json!({ "splits": b.splits(), "densities": b.densities() });
    let shape = match s.shape {
        ToneShape::Circle => "circle",
        ToneShape::Line => "line",
        ToneShape::Noise => "noise",
    };
    json!({
        "name": p.name,
        "monochrome": s.monochrome,
        "thickness": s.thickness,
        "strength": s.strength,
        "directions": s.directions,
        "lineDensity": s.line_density,
        "fragments": s.fragments,
        "posterize": s.posterize,
        "linesBands": bands(&s.lines_bands),
        "blackFill": s.black_fill,
        "blackThreshold": s.black_threshold,
        "tones": s.tones,
        "tonePosterize": s.tone_posterize,
        "toneBands": bands(&s.tone_bands),
        "grayscale": s.grayscale,
        "shape": shape,
        "angle": s.angle,
        "frequency": s.frequency,
        "noiseSize": s.noise.size,
        "noiseFactor": s.noise.factor,
    })
}

/// A kept preset read back leniently: none without a name; anything else missing or unreadable
/// keeps its default, and every number comes back in range.
pub fn preset_of(v: &Value) -> Option<Preset> {
    let name = v.get("name")?.as_str()?.trim();
    if name.is_empty() {
        return None;
    }
    let d = LineTone::default();
    let flag = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
    let num = |k: &str, d: f32| v.get(k).and_then(Value::as_f64).map_or(d, |x| x as f32);
    let byte = |k: &str, d: u8| v.get(k).and_then(Value::as_u64).map_or(d, |x| x.min(255) as u8);
    let bands = |k: &str, d: Bands| {
        let list = |b: &Value, k: &str| {
            b.get(k)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_u64).map(|x| x.min(255) as u8).collect::<Vec<u8>>())
        };
        match v.get(k).map(|b| (list(b, "splits"), list(b, "densities"))) {
            Some((Some(s), Some(ds))) if !s.is_empty() => Bands::new(&s, &ds),
            _ => d,
        }
    };
    let mut directions = d.directions;
    if let Some(a) = v.get("directions").and_then(Value::as_array) {
        for (o, x) in directions.iter_mut().zip(a) {
            if let Some(x) = x.as_bool() {
                *o = x;
            }
        }
    }
    let shape = match v.get("shape").and_then(Value::as_str) {
        Some("line") => ToneShape::Line,
        Some("noise") => ToneShape::Noise,
        _ => ToneShape::Circle,
    };
    let s = LineTone {
        monochrome: flag("monochrome", d.monochrome),
        thickness: byte("thickness", d.thickness),
        strength: byte("strength", d.strength),
        directions,
        line_density: num("lineDensity", d.line_density),
        fragments: num("fragments", d.fragments),
        posterize: flag("posterize", d.posterize),
        lines_bands: bands("linesBands", d.lines_bands),
        black_fill: flag("blackFill", d.black_fill),
        black_threshold: byte("blackThreshold", d.black_threshold),
        tones: flag("tones", d.tones),
        tone_posterize: flag("tonePosterize", d.tone_posterize),
        tone_bands: bands("toneBands", d.tone_bands),
        grayscale: flag("grayscale", d.grayscale),
        shape,
        angle: num("angle", d.angle),
        frequency: num("frequency", d.frequency),
        noise: Noise { size: num("noiseSize", d.noise.size), factor: num("noiseFactor", d.noise.factor) },
    }
    .clamped();
    Some(Preset { name: name.to_owned(), s })
}

/// The Edit preset page (measured: the same window, titled Edit preset): the presets as they'll
/// be kept, the row chosen and the row being dragged.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct EditPresets {
    pub rows: Vec<Preset>,
    pub chosen: Option<usize>,
    pub grab: Option<usize>,
}

/// A new preset's name: "Preset N", the lowest N not taken (measured: "Preset 1" first).
fn new_name(rows: &[Preset]) -> String {
    (1..).map(|n| format!("Preset {n}")).find(|n| !rows.iter().any(|p| p.name == *n)).unwrap_or_default()
}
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
    /// The presets kept (the Preset list's, Custom after them).
    pub presets: Vec<Preset>,
    /// The Edit preset page, while it shows.
    pub edit: Option<EditPresets>,
    /// The chosen preset's name wants typing (Register and Rename preset ask it of the window).
    pub ask_name: bool,
}

impl LinesTones {
    pub fn new(s: LineTone) -> LinesTones {
        LinesTones {
            s,
            tone_page: false,
            preview: false,
            grab: None,
            presets: stock_presets(),
            edit: None,
            ask_name: false,
        }
    }

    /// The preset the settings match, which the Preset list shows, or none: Custom (measured:
    /// Custom at first).
    pub fn shown(&self) -> Option<usize> {
        self.presets.iter().position(|p| p.s == self.s)
    }

    /// The Preset list's items (the presets, then Custom) and which is lit.
    pub fn preset_list(&self) -> (Vec<String>, Option<usize>) {
        let mut items: Vec<String> = self.presets.iter().map(|p| p.name.clone()).collect();
        items.push("Custom".to_owned());
        (items, Some(self.shown().unwrap_or(self.presets.len())))
    }

    /// Preset `i` chosen: every setting of both pages set from it (Custom keeps them).
    pub fn choose_preset(&mut self, i: usize) {
        if let Some(p) = self.presets.get(i) {
            self.s = p.s;
        }
    }

    /// The Edit preset page's chosen row.
    fn chosen_row(&mut self) -> Option<&mut Preset> {
        let e = self.edit.as_mut()?;
        e.rows.get_mut(e.chosen?)
    }

    /// A row's handle pressed or dragged at `t` (0..1 down the rows): the row pressed is chosen
    /// and follows the drag, the others making room.
    pub fn drag_row(&mut self, t: f32) {
        let Some(e) = self.edit.as_mut() else { return };
        let n = e.rows.len();
        if n == 0 || !t.is_finite() {
            return;
        }
        let at = ((t.clamp(0.0, 1.0) * n as f32) as usize).min(n - 1);
        let from = *e.grab.get_or_insert(at);
        if from != at && from < n {
            let row = e.rows.remove(from);
            e.rows.insert(at, row);
        }
        e.grab = Some(at);
        e.chosen = Some(at);
    }

    /// A drag let go.
    pub fn let_go(&mut self) {
        self.grab = None;
        if let Some(e) = self.edit.as_mut() {
            e.grab = None;
        }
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
            PRESET_NAME => self
                .edit
                .as_ref()
                .and_then(|e| e.chosen.and_then(|k| e.rows.get(k)))
                .map(|p| p.name.clone())
                .unwrap_or_default(),
            FREQUENCY => format!("{:.1}", self.value(i)),
            LINE_DENSITY | FRAGMENTS => format!("{:.2}", self.value(i)),
            _ => format!("{}", self.value(i).round()),
        }
    }

    /// Field `i` typed in: a number sets it, anything else leaves it.
    pub fn type_in(&mut self, i: u8, text: &str) {
        if i == PRESET_NAME {
            // a name left empty keeps the old one (ours)
            let name = text.trim();
            if let Some(p) = self.chosen_row().filter(|_| !name.is_empty()) {
                p.name = name.to_owned();
            }
            return;
        }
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
        if i == ROWS {
            self.drag_row(t);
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
            // measured: Register adds the settings as a preset at once, on top, and opens Edit
            // preset with its name ready for typing; kept only on Confirm and return
            REGISTER => {
                let mut rows = self.presets.clone();
                rows.insert(0, Preset { name: new_name(&rows), s: self.s });
                self.edit = Some(EditPresets { rows, chosen: Some(0), grab: None });
                self.ask_name = true;
            }
            EDIT => {
                let chosen = self.shown().or((!self.presets.is_empty()).then_some(0));
                self.edit = Some(EditPresets { rows: self.presets.clone(), chosen, grab: None });
            }
            CONFIRM => {
                if let Some(e) = self.edit.take() {
                    self.presets = e.rows;
                }
            }
            DISCARD => self.edit = None,
            DELETE => {
                if let Some(e) = self.edit.as_mut()
                    && let Some(k) = e.chosen.filter(|k| *k < e.rows.len())
                {
                    e.rows.remove(k);
                    e.chosen = e.rows.len().checked_sub(1).map(|last| k.min(last));
                }
            }
            RENAME => self.ask_name = self.edit.as_ref().is_some_and(|e| e.chosen.is_some()),
            id if id >= ROW => {
                if let Some(e) = self.edit.as_mut() {
                    let k = usize::from(id - ROW);
                    if k < e.rows.len() {
                        e.chosen = Some(k);
                    }
                }
            }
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
    let name = if d.edit.is_some() { "Edit preset" } else { "Convert to lines and tones" };
    out.text(title, name, TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, title.h);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    if let Some(e) = &d.edit {
        edit_page(out, r, e, th, field);
        return;
    }
    // Preset: the list (the preset the settings match, else Custom) and its two buttons
    out.text(at(38.0, 67.0, 95.0, 36.0), "Preset:", TEXT, th.text, Align::Left);
    let preset = at(137.0, 67.0, 351.0, 36.0);
    out.rect(preset, th.field);
    let (names, lit) = d.preset_list();
    let shown = lit.and_then(|i| names.get(i)).map_or("Custom", String::as_str);
    out.text(R::new(preset.x, preset.y, preset.w - 18.0, preset.h), shown, TEXT, th.text, Align::Centre);
    out.icon(R::new(preset.right() - 20.0, preset.y, 18.0, preset.h), Icon::ChevronDown, 14.0, th.icon);
    out.hit(preset, Hit::Choice(ChoiceId::AdjustList(PRESET_LIST)));
    for (x, icon, id) in [(496.0, Icon::DownloadTray, REGISTER), (541.0, Icon::Wrench, EDIT)] {
        let b = at(x, 67.0, 36.0, 36.0);
        out.rect(b, th.field);
        out.icon(b, icon, 15.0, th.icon);
        out.hit(b, toggle_hit(id));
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
    let page = Page { out, r, th, field, off: false };
    if d.tone_page { page.tone(d) } else { page.lines(d) }
}

/// The Edit preset page (px measured at 150 %): the presets as rows 53 px apart with drag
/// handles, the chosen one lit; its four buttons on the right; an info box under the rows.
fn edit_page(out: &mut Out, r: R, e: &EditPresets, th: &Theme, field: Option<FieldId>) {
    let p = 1.0 / 1.5;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x * p, r.y + y * p, w * p, h * p);
    let list = at(23.0, 50.0, 510.0, 797.0);
    out.rect(list, th.list);
    let name_id = FieldId::LineTone(PRESET_NAME);
    let mut shown = 0;
    for (k, row) in e.rows.iter().enumerate() {
        let b = at(24.0, 51.0 + 53.0 * k as f32, 496.0, 53.0);
        if b.bottom() > list.bottom() || k + usize::from(ROW) > usize::from(u8::MAX) {
            break;
        }
        shown = k + 1;
        let chosen = e.chosen == Some(k);
        out.rect(b, if chosen { th.chosen_row } else { th.list });
        out.line(b.x, b.bottom(), b.right(), b.bottom(), th.separator, 0.7);
        out.hit(b, toggle_hit(ROW + k as u8));
        let text = R::new(b.x + 4.0, b.y, b.w - 40.0, b.h);
        if chosen && field == Some(name_id) {
            out.rect(text, th.field);
            out.hit(text, Hit::Field(name_id));
        } else {
            out.text(text, &row.name, TEXT, th.text, Align::Left);
        }
        // the drag handle: three bars
        let hx = b.x + 460.0 * p;
        for j in [-1.0f32, 0.0, 1.0] {
            let y = b.y + b.h * 0.5 + j * 6.0 * p;
            out.line(hx, y, hx + 16.0 * p, y, th.icon, 1.0);
        }
    }
    // the handles' column: a press takes the row, a drag moves it up or down
    if shown > 0 {
        let col = at(470.0, 51.0, 50.0, 53.0 * shown as f32);
        out.hit(col, Hit::Slider(SliderId::LineTone(ROWS)));
    }
    for (y, label, id, lit) in [
        (51.0, "Confirm and return", CONFIRM, true),
        (96.0, "Discard and return", DISCARD, false),
        (156.0, "Delete(R)", DELETE, false),
        (201.0, "Rename preset", RENAME, false),
    ] {
        let b = at(548.0, y, 240.0, 37.0);
        out.rect(b, if lit { th.default_button } else { th.field });
        out.outline(b, th.button_rim, 0.7, 0.0);
        out.text(b, label, TEXT, th.text, Align::Centre);
        out.hit(b, toggle_hit(id));
    }
    // the info box (ours, in our words)
    let info = at(23.0, 862.0, 510.0, 95.0);
    out.outline(info, th.separator, 0.7, 0.0);
    let i = at(41.0, 880.0, 42.0, 42.0);
    out.rect(i, th.segment);
    out.text(i, "i", TEXT, th.text, Align::Centre);
    out.text(at(98.0, 872.0, 420.0, 30.0), "Drag a handle to move a preset.", TEXT, th.text, Align::Left);
    out.text(at(98.0, 902.0, 420.0, 30.0), "Delete or rename the chosen one.", TEXT, th.text, Align::Left);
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
    /// The rows drawn next are greyed (measured: dim labels, no value, no fill, not pressable).
    off: bool,
}

impl Page<'_> {
    fn at(&self, x: f32, y: f32, w: f32, h: f32) -> R {
        let p = 1.0 / 1.5;
        R::new(self.r.x + x * p, self.r.y + y * p, w * p, h * p)
    }

    /// A group's heading at text middle `y` and its rule at `rule` to the page's right.
    fn heading(&mut self, y: f32, rule: f32, text: &str) {
        let t = self.at(33.0, y - 12.0, 300.0, 24.0);
        self.out.text(t, text, TEXT, self.ink(), Align::Left);
        let x0 = t.x + super::build::text_width(text, TEXT) + 2.0;
        let y = self.at(0.0, rule, 0.0, 0.0).y;
        self.out.line(x0, y, self.at(640.0, 0.0, 0.0, 0.0).x, y, self.th.separator, 0.7);
    }

    fn label(&mut self, y: f32, text: &str) {
        let t = self.at(56.0, y - 12.0, 240.0, 24.0);
        self.out.text(t, text, TEXT, self.ink(), Align::Left);
    }

    /// A label's colour: greyed, dimmer than a disabled list's text (measured 121 against 218).
    fn ink(&self) -> u32 {
        if self.off { self.th.icon_dim } else { self.th.text }
    }

    fn checkbox(&mut self, x: f32, y: f32, on: bool, text: &str, id: u8) {
        let b = self.at(x, y, 0.0, 0.0);
        if !self.off {
            super::adjust::checkbox(self.out, b.x, b.y, on, text, toggle(id), self.th);
            return;
        }
        let th = self.th;
        let tick = R::new(b.x, b.y, 14.0, 14.0);
        self.out.rect(tick, th.scroll_track);
        self.out.outline(tick, th.icon_disabled, 0.7, 0.0);
        if on {
            self.out.icon(tick, Icon::Check, 13.0, th.icon_dim);
        }
        let w = super::build::text_width(text, TEXT) + 4.0;
        self.out.text(R::new(b.x + 18.0, b.y - 3.0, w, 20.0), text, TEXT, th.icon_dim, Align::Left);
    }

    /// A list box or list button: greyed, darker with dim text and arrow and not pressable
    /// (measured: fill 68 against 88, text 152 against 218).
    fn list(&mut self, b: R, text: &str, hit: Hit) {
        let th = self.th;
        let (fill, ink, arrow) =
            if self.off { (th.scroll_track, th.text_disabled, th.icon_disabled) } else { (th.field, th.text, th.icon) };
        self.out.rect(b, fill);
        if text.is_empty() {
            self.out.icon(b, Icon::ChevronDown, 14.0, arrow);
        } else {
            self.out.text(R::new(b.x, b.y, b.w - 18.0, b.h), text, TEXT, ink, Align::Centre);
            self.out.icon(R::new(b.right() - 20.0, b.y, 18.0, b.h), Icon::ChevronDown, 14.0, arrow);
        }
        if !self.off {
            self.out.hit(b, hit);
        }
    }

    /// Number `i`: its slider (a sunk track filled to the value), its value right-aligned to
    /// `right` at text middle `vy` and its spin arrows.
    fn number(&mut self, d: &LinesTones, i: u8, track: R, vy: f32, right: f32) {
        let (lo, hi) = LinesTones::range(i);
        let t = ((d.value(i) - lo) / (hi - lo)).clamp(0.0, 1.0);
        let tr = self.at(track.x, track.y, track.w, track.h);
        let th = self.th;
        if self.off {
            // greyed: the track's box alone, no value or arrows (measured)
            self.out.outline(tr, th.icon_disabled, 0.7, 0.0);
            return;
        }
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
        if !d.posterized() || self.off {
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
        // measured: unticked, the threshold's row greys
        self.off = !d.s.black_fill;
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

    /// The Tone page: Tone settings (posterization, grayscale, type, angle, frequency). Measured:
    /// the whole page greys while the Tone tab's tick is off, and Grayscale greys the type,
    /// angle and frequency rows.
    fn tone(mut self, d: &LinesTones) {
        self.off = !d.s.tones;
        self.heading(215.0, 213.0, "Tone settings");
        self.checkbox(55.0, 234.0, d.s.tone_posterize, "Posterization", TONE_POSTERIZE);
        self.stops(d, 258.0);
        self.checkbox(55.0, 309.0, d.s.grayscale, "Grayscale(F)", GRAYSCALE);
        self.off = !d.s.tones || d.s.grayscale;
        self.label(351.0, "Type(G):");
        let list = self.at(301.0, 339.0, 330.0, 36.0);
        let name = TYPES.get(d.types().1.unwrap_or(0)).copied().unwrap_or("");
        self.list(list, name, Hit::Choice(ChoiceId::AdjustList(0)));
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
        self.list(more, "", Hit::Choice(ChoiceId::AdjustList(FREQUENCY_LIST)));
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
        // measured: Size 10..1000, Factor 0..1000 (99999 and 0 typed)
        d.type_in(NOISE_SIZE, "99999");
        d.type_in(NOISE_FACTOR, "12.6");
        assert_eq!((d.s.noise.size, d.s.noise.factor), (1000.0, 13.0));
        d.slide(NOISE_FACTOR, 0.5);
        d.spin(NOISE_SIZE, false);
        assert_eq!((d.s.noise.size, d.s.noise.factor), (999.0, 500.0));
        d.type_in(NOISE_SIZE, "0");
        d.type_in(NOISE_FACTOR, "0");
        assert_eq!((d.s.noise.size, d.s.noise.factor), (10.0, 0.0));
        d.choose_type(0);
        assert_eq!(d.s.shape, ToneShape::Circle);
    }

    #[test]
    fn the_preset_list_shows_four_stock_presets_then_custom_and_a_choice_sets_both_pages() {
        let mut d = LinesTones::new(LineTone::default());
        let (items, lit) = d.preset_list();
        assert_eq!((items.len(), items[4].as_str(), lit), (5, "Custom", Some(4)));
        // the measured values
        d.choose_preset(1);
        assert_eq!(d.preset_list().1, Some(1));
        assert_eq!((d.s.thickness, d.s.strength, d.s.grayscale, d.s.black_fill), (2, 128, true, false));
        assert_eq!(
            (d.s.lines_bands.splits(), d.s.tone_bands.splits()),
            (&[51, 91, 129, 170][..], &[52, 92, 128, 168][..])
        );
        assert_eq!(d.s.tone_bands.densities(), &[75, 50, 30, 15]);
        d.choose_preset(2);
        assert_eq!((d.s.lines_bands.splits(), d.s.tone_bands.splits()), (&[73][..], &[133][..]));
        assert_eq!((d.s.directions, d.s.black_threshold, d.s.strength), ([false, false, false, true], 150, 100));
        d.choose_preset(3);
        assert_eq!((d.s.shape, d.s.angle, d.s.black_threshold, d.s.posterize), (ToneShape::Noise, 160.0, 18, false));
        assert_eq!((d.s.noise.size, d.s.noise.factor, d.s.tone_bands.splits()), (50.0, 1000.0, &[70, 135, 209][..]));
        d.choose_preset(0);
        assert!(d.s.monochrome && !d.s.posterize && d.s.tones && d.s.tone_posterize && !d.s.grayscale);
        assert_eq!((d.s.line_density, d.s.fragments, d.s.black_threshold), (1.5, 10.0, 50));
        assert_eq!(d.s.tone_bands.splits(), &[89, 157, 219]);
        // measured, the values a preset hides: Gray's strength and directions under Monochrome,
        // the unposterized Lines page's bands as they start, Monochrome's rows under Gray and
        // the greyed type, angle and frequency
        let start = LineTone::default();
        assert_eq!((d.s.strength, d.s.directions, d.s.lines_bands), (155, [true; 4], start.lines_bands));
        d.choose_preset(3);
        assert_eq!((d.s.line_density, d.s.fragments, d.s.lines_bands), (1.5, 10.0, start.lines_bands));
        d.choose_preset(1);
        assert_eq!(
            (d.s.line_density, d.s.fragments, d.s.shape, d.s.angle, d.s.frequency),
            (1.5, 10.0, ToneShape::Circle, 45.0, 60.0)
        );
        d.choose_preset(0);
        // a change shows Custom; choosing Custom keeps the settings
        d.type_in(THICKNESS, "5");
        assert_eq!(d.preset_list().1, Some(4));
        d.choose_preset(4);
        assert_eq!(d.s.thickness, 5);
        // kept and read back whole; leniently with keys missing; none without a name
        for p in stock_presets() {
            assert_eq!(preset_of(&preset_json(&p)), Some(p));
        }
        assert_eq!(preset_of(&json!({ "name": " x " })), Some(Preset { name: "x".into(), s: LineTone::default() }));
        let odd =
            preset_of(&json!({ "name": "y", "thickness": 99, "toneBands": { "splits": [9, 3], "densities": [] } }));
        assert_eq!(odd.map(|p| (p.s.thickness, p.s.tone_bands.splits().to_vec())), Some((10, vec![9, 9])));
        assert_eq!(preset_of(&json!({ "thickness": 3 })), None);
    }

    #[test]
    fn register_and_edit_preset_add_rename_move_and_delete_kept_only_on_confirm() {
        let mut d = LinesTones::new(LineTone::default());
        d.toggle(REGISTER);
        assert!(d.ask_name);
        let rows = |d: &LinesTones| d.edit.as_ref().map(|e| e.rows.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
        assert_eq!(rows(&d).map(|r| (r.len(), r[0].clone())), Some((5, "Preset 1".to_owned())));
        assert_eq!((d.presets.len(), d.field(PRESET_NAME)), (4, "Preset 1".to_owned()));
        d.type_in(PRESET_NAME, "  Mine ");
        d.type_in(PRESET_NAME, "  ");
        assert_eq!(d.field(PRESET_NAME), "Mine");
        // its handle dragged down three rows, the others making room
        d.slide(ROWS, 0.05);
        d.slide(ROWS, 0.65);
        d.let_go();
        assert_eq!(rows(&d).map(|r| r[3].clone()), Some("Mine".to_owned()));
        assert_eq!(d.edit.as_ref().map(|e| (e.chosen, e.grab)), Some((Some(3), None)));
        d.toggle(ROW);
        d.toggle(DELETE);
        assert_eq!(rows(&d).map(|r| r.len()), Some(4));
        d.toggle(CONFIRM);
        assert!(d.edit.is_none());
        assert_eq!((d.presets.len(), d.presets[2].name.as_str()), (4, "Mine"));
        // the settings are Mine's: the list shows it
        assert_eq!(d.preset_list().1, Some(2));
        // Discard and return drops a registration
        d.toggle(REGISTER);
        d.toggle(DISCARD);
        assert_eq!((d.presets.len(), d.edit.is_none()), (4, true));
        // the wrench: no new row, the shown preset chosen; Rename asks for its name
        d.toggle(EDIT);
        assert_eq!(d.edit.as_ref().map(|e| (e.rows.len(), e.chosen)), Some((4, Some(2))));
        d.ask_name = false;
        d.toggle(RENAME);
        assert!(d.ask_name);
        // every row deleted: none chosen, Rename asks nothing
        for _ in 0..5 {
            d.toggle(DELETE);
        }
        d.ask_name = false;
        d.toggle(RENAME);
        assert_eq!((rows(&d).map(|r| r.len()), d.ask_name), (Some(0), false));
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
