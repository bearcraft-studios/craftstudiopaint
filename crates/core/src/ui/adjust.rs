//! The colour correction and filter dialogs (Edit › Tonal Correction, Filter): their settings,
//! drawn as measured (a dark title bar, a frame, number fields over slider tracks with a wedge,
//! OK, Cancel, Preview at the right), moved by their title bar, and what they change.
//!
//! The change shows on the canvas as it is set while Preview is on (the editor works it on the
//! layer as it was when the dialog opened); OK keeps it as one undo step, Cancel puts the layer
//! back.

use std::sync::Arc;

use craftstudiopaint_engine::adjust::{Correction, Curve, Levels};
use craftstudiopaint_engine::filters::{Direction, Filter};

use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, SliderId, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::editor::Change;

/// The corrections and filters a menu item starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AdjustKind {
    BrightnessContrast,
    HueSaturation,
    Posterize,
    Reverse,
    Levels,
    ToneCurve,
    ColourBalance,
    Binarize,
    Blur,
    BlurStrong,
    Gaussian,
    Motion,
    Radial,
    Sharpen,
    SharpenMore,
    LineWidth,
}

impl AdjustKind {
    /// Whether it opens a dialog (else it works at once).
    pub fn has_dialog(self) -> bool {
        !matches!(
            self,
            AdjustKind::Reverse
                | AdjustKind::Blur
                | AdjustKind::BlurStrong
                | AdjustKind::Sharpen
                | AdjustKind::SharpenMore
        )
    }

    /// The dialog's title (the menu item's name).
    pub fn title(self) -> &'static str {
        match self {
            AdjustKind::BrightnessContrast => "Brightness/Contrast",
            AdjustKind::HueSaturation => "Hue/Saturation/Luminosity",
            AdjustKind::Posterize => "Posterization",
            AdjustKind::Reverse => "Reverse Gradient",
            AdjustKind::Levels => "Level Correction",
            AdjustKind::ToneCurve => "Tone Curve",
            AdjustKind::ColourBalance => "Color balance",
            AdjustKind::Binarize => "Binarization",
            AdjustKind::Blur => "Blur",
            AdjustKind::BlurStrong => "Blur (strong)",
            AdjustKind::Gaussian => "Gaussian blur",
            AdjustKind::Motion => "Motion blur",
            AdjustKind::Radial => "Radial blur",
            AdjustKind::Sharpen => "Sharpen",
            AdjustKind::SharpenMore => "Sharpen more",
            AdjustKind::LineWidth => "Adjust line width",
        }
    }

    /// The dialog's window size, units (its title bar and frame included; measured at 150 %).
    pub fn size(self) -> (f32, f32) {
        let px = |w: f32, h: f32| (w / 1.5, h / 1.5);
        match self {
            AdjustKind::BrightnessContrast => px(488.0, 209.0),
            AdjustKind::HueSaturation => px(728.0, 288.0),
            AdjustKind::Posterize => px(456.0, 159.0),
            AdjustKind::Levels => px(582.0, 446.0),
            AdjustKind::ToneCurve => px(623.0, 554.0),
            AdjustKind::ColourBalance => px(756.0, 429.0),
            AdjustKind::Binarize => px(569.0, 162.0),
            AdjustKind::Gaussian => px(906.0, 159.0),
            AdjustKind::Motion => px(906.0, 296.0),
            AdjustKind::Radial => px(906.0, 216.0),
            AdjustKind::LineWidth => px(906.0, 206.0),
            _ => px(456.0, 159.0),
        }
    }

    /// Its index among the dialogs (where each was last moved to is kept by it).
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A number setting: its label, range, value at first and the decimals it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub start: f32,
    pub decimals: usize,
}

const fn num(label: &'static str, min: f32, max: f32, start: f32, decimals: usize) -> Number {
    Number { label, min, max, start, decimals }
}

/// The number settings of each dialog, in order (measured: names, ranges, values at first).
pub fn numbers(kind: AdjustKind) -> &'static [Number] {
    const BC: [Number; 2] = [num("Brightness:", -100.0, 100.0, 0.0, 0), num("Contrast:", -100.0, 100.0, 0.0, 0)];
    const HSL: [Number; 3] = [
        num("Hue:", -180.0, 180.0, 0.0, 0),
        num("Saturation:", -100.0, 100.0, 0.0, 0),
        num("Luminosity(V):", -100.0, 100.0, 0.0, 0),
    ];
    const POSTER: [Number; 1] = [num("Levels(N):", 2.0, 20.0, 8.0, 0)];
    const BIN: [Number; 1] = [num("Threshold(A):", 1.0, 255.0, 127.0, 0)];
    const GAUSS: [Number; 1] = [num("Strength:", 0.0, 200.0, 6.0, 2)];
    const MOTION: [Number; 2] = [num("Strength:", 0.0, 100.0, 10.0, 2), num("Angle(D):", -180.0, 180.0, 0.0, 0)];
    const RADIAL: [Number; 1] = [num("Strength:", 0.0, 100.0, 5.0, 2)];
    const WIDTH: [Number; 1] = [num("Scale(V):", 0.0, 100.0, 2.0, 2)];
    match kind {
        AdjustKind::BrightnessContrast => &BC,
        AdjustKind::HueSaturation => &HSL,
        AdjustKind::Posterize => &POSTER,
        AdjustKind::Binarize => &BIN,
        AdjustKind::Gaussian => &GAUSS,
        AdjustKind::Motion => &MOTION,
        AdjustKind::Radial => &RADIAL,
        AdjustKind::LineWidth => &WIDTH,
        _ => &[],
    }
}

/// A dialog's lists (beside the channel list): their label and items.
fn options(kind: AdjustKind) -> &'static [(&'static str, &'static [&'static str])] {
    const BLUR: [(&str, &[&str]); 2] =
        [("Direction:", &["Both directions", "Forward", "Backward"]), ("Mode(H):", &["Box", "Smooth"])];
    const WIDTH: [(&str, &[&str]); 1] = [("Process:", &["Thicken", "Narrow"])];
    match kind {
        AdjustKind::Motion | AdjustKind::Radial => &BLUR,
        AdjustKind::LineWidth => &WIDTH,
        _ => &[],
    }
}

/// The check box a dialog has besides Preview, and whether it starts ticked.
fn check(kind: AdjustKind) -> Option<(&'static str, bool)> {
    match kind {
        AdjustKind::ColourBalance => Some(("Keep brightness(V)", true)),
        AdjustKind::Binarize => Some(("Leave transparency(U)", false)),
        AdjustKind::LineWidth => Some(("At least 1 pixel(R)", false)),
        _ => None,
    }
}

/// The channel list of the level correction and the tone curve.
pub const CHANNELS: [&str; 4] = ["RGB", "Red", "Green", "Blue"];
/// The colour balance's ranges and its colour pairs.
pub const RANGES: [&str; 3] = ["Shadow", "Half tone(D)", "Highlight"];
const PAIRS: [(&str, &str); 3] = [("Cyan", "Red"), ("Magenta", "Green"), ("Yellow", "Blue")];

/// Slider ids inside a dialog: the numbers by their index, then these.
pub const WEDGE: u8 = 10;
pub const CURVE: u8 = 20;

/// An open correction or filter dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct AdjustDialog {
    pub kind: AdjustKind,
    pub values: Vec<f32>,
    pub preview: bool,
    /// The dialog's own check box (see [`check`]).
    pub check: bool,
    /// The level correction's and tone curve's channel (0 all).
    pub channel: usize,
    pub levels: [Levels; 4],
    pub curves: [Curve; 4],
    /// The colour balance's range (0 shadow, 1 half tone, 2 highlight) and each range's levels.
    pub range: usize,
    pub balance: [[f32; 3]; 3],
    /// The lists' choices.
    pub options: [usize; 2],
    /// The layer's histogram as it was (the level correction's).
    pub histogram: Option<Arc<[[u32; 256]; 4]>>,
    /// The tone curve's point being dragged.
    pub grab: Option<usize>,
    /// Moved this far from where it opens (by its title bar).
    pub at: (f32, f32),
}

impl AdjustDialog {
    pub fn new(kind: AdjustKind, at: (f32, f32), histogram: Option<[[u32; 256]; 4]>) -> AdjustDialog {
        AdjustDialog {
            kind,
            values: numbers(kind).iter().map(|n| n.start).collect(),
            preview: true,
            check: check(kind).is_some_and(|c| c.1),
            channel: 0,
            levels: [Levels::default(); 4],
            curves: [Curve::default(), Curve::default(), Curve::default(), Curve::default()],
            range: 1,
            balance: [[0.0; 3]; 3],
            options: [0, 0],
            histogram: histogram.map(Arc::new),
            grab: None,
            at,
        }
    }

    fn value(&self, i: usize) -> f32 {
        self.values.get(i).copied().unwrap_or(0.0)
    }

    /// What the dialog's settings change.
    pub fn change(&self) -> Change {
        let v = |i| self.value(i);
        match self.kind {
            AdjustKind::BrightnessContrast => {
                Change::Correction(Correction::BrightnessContrast { brightness: v(0), contrast: v(1) })
            }
            AdjustKind::HueSaturation => {
                Change::Correction(Correction::HueSaturation { hue: v(0), saturation: v(1), luminosity: v(2) })
            }
            AdjustKind::Posterize => Change::Correction(Correction::Posterize { levels: v(0).round() as u32 }),
            AdjustKind::Reverse => Change::Correction(Correction::Reverse),
            AdjustKind::Levels => Change::Correction(Correction::Levels(self.levels)),
            AdjustKind::ToneCurve => Change::Correction(Correction::ToneCurve(self.curves.clone())),
            AdjustKind::ColourBalance => {
                Change::Correction(Correction::ColourBalance { levels: self.balance, keep: self.check })
            }
            AdjustKind::Binarize => {
                Change::Correction(Correction::Binarize { threshold: v(0).round() as u32, keep_alpha: self.check })
            }
            AdjustKind::Blur => Change::Filter(Filter::Blur),
            AdjustKind::BlurStrong => Change::Filter(Filter::BlurStrong),
            AdjustKind::Gaussian => Change::Filter(Filter::Gaussian { strength: v(0) }),
            AdjustKind::Motion => Change::Filter(Filter::Motion {
                strength: v(0),
                angle: v(1),
                direction: direction(self.options[0]),
                smooth: self.options[1] == 1,
            }),
            AdjustKind::Radial => Change::Filter(Filter::Radial {
                strength: v(0),
                direction: direction(self.options[0]),
                smooth: self.options[1] == 1,
            }),
            AdjustKind::Sharpen => Change::Filter(Filter::Sharpen),
            AdjustKind::SharpenMore => Change::Filter(Filter::SharpenMore),
            AdjustKind::LineWidth => Change::Filter(Filter::LineWidth {
                thicken: self.options[0] == 0,
                scale: v(0),
                at_least_one: self.check,
            }),
        }
    }

    /// Number `i` (or, in the colour balance, the range's level `i`) set, kept in its range.
    pub fn set(&mut self, i: usize, v: f32) {
        if !v.is_finite() {
            return;
        }
        if self.kind == AdjustKind::ColourBalance {
            if let Some(l) = self.balance.get_mut(self.range).and_then(|b| b.get_mut(i)) {
                *l = v.round().clamp(-100.0, 100.0);
            }
            return;
        }
        let Some(n) = numbers(self.kind).get(i) else { return };
        let scale = 10f32.powi(n.decimals as i32);
        if let Some(x) = self.values.get_mut(i) {
            *x = ((v * scale).round() / scale).clamp(n.min, n.max);
        }
    }

    /// Number `i`'s value as its field shows it.
    pub fn field(&self, i: usize) -> String {
        if self.kind == AdjustKind::ColourBalance {
            let v = self.balance.get(self.range).and_then(|b| b.get(i)).copied().unwrap_or(0.0);
            return format!("{v:.0}");
        }
        let d = numbers(self.kind).get(i).map_or(0, |n| n.decimals);
        format!("{:.*}", d, self.value(i))
    }

    /// A step of the spin arrows on number `i`.
    pub fn spin(&mut self, i: usize, up: bool) {
        let sign = if up { 1.0 } else { -1.0 };
        if self.kind == AdjustKind::ColourBalance {
            let now = self.balance.get(self.range).and_then(|b| b.get(i)).copied().unwrap_or(0.0);
            self.set(i, now + sign);
            return;
        }
        // a whole step, also on the two-decimal numbers
        self.set(i, self.value(i) + sign);
    }

    /// Slider `id` dragged to `t` (0..1 along its track; for the tone curve, `t` and `u` the graph's
    /// across and up, 0..1).
    pub fn slide(&mut self, id: u8, t: f32, u: f32) {
        if id == CURVE {
            let (x, y) = (t * 255.0, u * 255.0);
            let Some(curve) = self.curves.get_mut(self.channel) else { return };
            let i = match self.grab {
                Some(i) => i,
                None => {
                    // a point near the press is taken, else one is added there
                    let near = curve.points.iter().position(|p| (p.0 - x).abs() < 8.0 && (p.1 - y).abs() < 12.0);
                    let i = near.unwrap_or_else(|| curve.add(x, y));
                    self.grab = Some(i);
                    i
                }
            };
            curve.move_point(i, x, y);
            return;
        }
        if id >= WEDGE {
            let level = (t * 255.0).clamp(0.0, 255.0);
            let Some(l) = self.levels.get_mut(self.channel) else { return };
            match id - WEDGE {
                0 => l.shadow = level.min(l.highlight - 2.0),
                1 => {
                    let span = (l.highlight - l.shadow).max(1.0);
                    l.middle = ((level - l.shadow) / span).clamp(0.01, 0.99);
                }
                2 => l.highlight = level.max(l.shadow + 2.0),
                3 => l.out_low = level,
                _ => l.out_high = level,
            }
            return;
        }
        let i = usize::from(id);
        let (min, max) = if self.kind == AdjustKind::ColourBalance {
            (-100.0, 100.0)
        } else {
            numbers(self.kind).get(i).map_or((0.0, 1.0), |n| (n.min, n.max))
        };
        self.set(i, min + t.clamp(0.0, 1.0) * (max - min));
    }

    pub fn toggle(&mut self, id: ToggleId) {
        match id {
            ToggleId::AdjustPreview => self.preview = !self.preview,
            ToggleId::AdjustCheck => self.check = !self.check,
            ToggleId::AdjustRange(r) => self.range = usize::from(r).min(2),
            _ => {}
        }
    }

    pub fn choices(&self, id: ChoiceId) -> (Vec<String>, Option<usize>) {
        match id {
            ChoiceId::AdjustList(0) if matches!(self.kind, AdjustKind::Levels | AdjustKind::ToneCurve) => {
                (CHANNELS.iter().map(|s| (*s).to_owned()).collect(), Some(self.channel))
            }
            ChoiceId::AdjustList(i) => {
                let list = options(self.kind).get(usize::from(i)).map_or(&[][..], |o| o.1);
                (list.iter().map(|s| (*s).to_owned()).collect(), self.options.get(usize::from(i)).copied())
            }
            _ => (Vec::new(), None),
        }
    }

    pub fn choose(&mut self, id: ChoiceId, i: usize) {
        if let ChoiceId::AdjustList(n) = id {
            if matches!(self.kind, AdjustKind::Levels | AdjustKind::ToneCurve) && n == 0 {
                self.channel = i.min(3);
            } else if let Some(o) = self.options.get_mut(usize::from(n)) {
                *o = i;
            }
        }
    }

    /// The tone curve back to straight (all channels).
    pub fn reset(&mut self) {
        self.curves = [Curve::default(), Curve::default(), Curve::default(), Curve::default()];
        self.grab = None;
    }

    /// The window's rectangle, centred on `over` (the canvas window) and moved by `at`.
    pub fn rect(&self, over: R) -> R {
        let (w, h) = self.kind.size();
        let r = over.centred(w, h);
        R::new(r.x + self.at.0, r.y + self.at.1, w, h)
    }

    /// The tone curve's graph inside window `r`.
    pub fn graph(r: R) -> R {
        R::new(r.x + 94.0 / 1.5, r.y + 98.0 / 1.5, 371.0 / 1.5, 414.0 / 1.5)
    }

    /// The level correction's histogram and the wedges' track inside window `r`.
    pub fn histogram_track(r: R) -> R {
        R::new(r.x + 34.0 / 1.5, r.y + 122.0 / 1.5, 380.0 / 1.5, 190.0 / 1.5)
    }

    /// Draws the dialog over `area` (everything else held), centred on `over`.
    pub fn draw(&self, out: &mut Out, area: R, over: R, th: &Theme, field: Option<FieldId>) {
        out.hit(area, Hit::Block);
        let r = self.rect(over);
        out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
        out.rect(r, th.header);
        let (title, _) = r.split_top(24.0);
        out.text(title, self.kind.title(), TEXT, th.text_dim, Align::Centre);
        out.hit(title, Hit::DialogMove);
        let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
        out.icon(close, Icon::Close, 12.0, th.icon);
        out.hit(close, Hit::Act(Action::DialogCancel));
        // the frame (2 units) round the body
        let body = R::new(r.x + 2.0, r.y + 24.0, r.w - 4.0, r.h - 26.0);
        out.rect(body, th.bar);
        // the buttons' column: OK, Cancel, Preview, and Auto adjust or Reset
        let bx = r.right() - 8.7 - 80.0;
        let top = r.y + 30.0;
        button(out, R::new(bx, top, 80.0, 19.3), "OK", Some(Action::DialogOk), true, th);
        button(out, R::new(bx, top + 25.3, 80.0, 19.3), "Cancel", Some(Action::DialogCancel), false, th);
        checkbox(out, bx, top + 53.0, self.preview, "Preview", ToggleId::AdjustPreview, th);
        match self.kind {
            AdjustKind::BrightnessContrast | AdjustKind::Levels => {
                button(out, R::new(bx, top + 81.3, 80.0, 19.3), "Auto adjust", None, false, th);
            }
            AdjustKind::ToneCurve => {
                button(out, R::new(bx, top + 81.3, 80.0, 19.3), "Reset", Some(Action::AdjustReset), false, th);
            }
            _ => {}
        }
        let slider_right = bx - 12.7;
        match self.kind {
            AdjustKind::Levels => self.draw_levels(out, r, th),
            AdjustKind::ToneCurve => self.draw_curve(out, r, th),
            AdjustKind::ColourBalance => self.draw_balance(out, r, th, field),
            _ => {
                let wide = r.w >= 480.0;
                let right = slider_right;
                let list_row = |out: &mut Out, k: usize, y: f32, label_w: f32| {
                    let Some((label, list)) = options(self.kind).get(k) else { return };
                    // the label from the frame's edge, the list from 56 units (measured)
                    out.text(R::new(r.x + 6.0, y, label_w + 10.0, 22.0), *label, TEXT, th.text, Align::Left);
                    let d = R::new(r.x + 6.0 + label_w, y, right - (r.x + 6.0 + label_w), 22.0);
                    let chosen = self.options.get(k).and_then(|i| list.get(*i)).copied().unwrap_or("");
                    dropdown(out, d, chosen, ChoiceId::AdjustList(k as u8), th);
                };
                let mut y = top;
                if self.kind == AdjustKind::LineWidth {
                    // its Process list first (measured)
                    list_row(out, 0, y, 50.0);
                    y += 30.0;
                }
                for (i, n) in numbers(self.kind).iter().enumerate() {
                    let fw = if wide { 80.0 } else { 66.7 };
                    let spin_x = right - 14.0;
                    let f = R::new(spin_x - 4.0 - fw, y, fw, 25.3);
                    out.text(R::new(r.x + 9.3, y, f.x - r.x - 12.0, f.h), n.label, TEXT, th.text, Align::Left);
                    value_field(out, f, self.field(i), FieldId::Adjust(i as u8), field, th);
                    spin(out, R::new(spin_x, y, 14.0, f.h), i as u8, th);
                    let track = R::new(r.x + 14.7, f.bottom() + 7.3, right - (r.x + 14.7), 9.3);
                    let t = if n.max > n.min { (self.value(i) - n.min) / (n.max - n.min) } else { 0.0 };
                    slider(out, track, t, i as u8, th);
                    y += 53.3;
                }
                if matches!(self.kind, AdjustKind::Motion | AdjustKind::Radial) {
                    // Direction and Mode under the numbers, the list from the label's end (measured)
                    for k in 0..2 {
                        list_row(out, k, y - 2.7, 50.0);
                        y += 29.3;
                    }
                }
                if let Some((label, _)) = check(self.kind) {
                    checkbox(out, r.x + 9.3, y - 4.0, self.check, label, ToggleId::AdjustCheck, th);
                }
            }
        }
    }

    fn draw_levels(&self, out: &mut Out, r: R, th: &Theme) {
        let name = CHANNELS.get(self.channel).copied().unwrap_or("RGB");
        dropdown(out, R::new(r.x + 8.0, r.y + 30.7, 99.3, 24.0), name, ChoiceId::AdjustList(0), th);
        group(out, R::new(r.x + 8.0, r.y + 69.3, 278.7, 164.7), "Input", th);
        let hb = AdjustDialog::histogram_track(r);
        out.rect(hb, 0xFFFFFF);
        if let Some(h) = &self.histogram {
            // black bars, the tallest reaching the top
            let bins = h.get(self.channel).map_or(&[0u32; 256][..], |b| &b[..]);
            let top = bins.iter().copied().max().unwrap_or(0).max(1) as f32;
            let bw = hb.w / 256.0;
            for (i, n) in bins.iter().enumerate() {
                if *n == 0 {
                    continue;
                }
                let bh = (*n as f32 / top * hb.h).max(0.7);
                out.rect(R::new(hb.x + i as f32 * bw, hb.bottom() - bh, bw.max(0.7), bh), 0x000000);
            }
        }
        let l = self.levels.get(self.channel).copied().unwrap_or_default();
        let track = R::new(hb.x, hb.bottom() + 2.0, hb.w, 10.0);
        let at = |v: f32| track.x + v / 255.0 * track.w;
        let mid = l.shadow + l.middle * (l.highlight - l.shadow);
        for (k, v) in [l.shadow, mid, l.highlight].into_iter().enumerate() {
            wedge(out, at(v), track.y + 2.0, th.icon);
            out.hit(R::new(at(v) - 6.0, track.y, 12.0, 12.0), Hit::Slider(SliderId::Adjust(WEDGE + k as u8)));
        }
        group(out, R::new(r.x + 8.0, r.y + 248.0, 278.7, 28.7), "Output", th);
        let bar = R::new(hb.x, r.y + 266.0, hb.w, 9.3);
        // black to white in steps
        for s in 0..128 {
            let g = (s * 255 / 127) as u32;
            out.rect(R::new(bar.x + s as f32 * bar.w / 128.0, bar.y, bar.w / 128.0 + 0.3, bar.h), g << 16 | g << 8 | g);
        }
        for (k, v) in [l.out_low, l.out_high].into_iter().enumerate() {
            wedge(out, at(v), bar.bottom() + 2.0, th.icon);
            out.hit(R::new(at(v) - 6.0, bar.bottom(), 12.0, 12.0), Hit::Slider(SliderId::Adjust(WEDGE + 3 + k as u8)));
        }
    }

    fn draw_curve(&self, out: &mut Out, r: R, th: &Theme) {
        let name = CHANNELS.get(self.channel).copied().unwrap_or("RGB");
        dropdown(out, R::new(r.x + 8.0, r.y + 30.7, 80.0, 24.0), name, ChoiceId::AdjustList(0), th);
        let g = AdjustDialog::graph(r);
        out.rect(g, th.bar);
        out.outline(R::new(g.x - 0.7, g.y - 0.7, g.w + 1.4, g.h + 1.4), th.splitter, 0.7, 0.0);
        for k in 1..4 {
            let x = g.x + g.w * k as f32 / 4.0;
            let y = g.y + g.h * k as f32 / 4.0;
            out.line(x, g.y, x, g.bottom(), 0xC8C8C8, 0.7);
            out.line(g.x, y, g.right(), y, 0xC8C8C8, 0.7);
        }
        out.text(R::new(r.x, g.y - 6.0, g.x - r.x - 2.0, 14.0), "255", TEXT, th.text, Align::Right);
        out.text(R::new(r.x, g.y + g.h / 2.0 - 7.0, g.x - r.x - 2.0, 14.0), "Output", TEXT, th.text, Align::Right);
        out.text(R::new(r.x, g.bottom() - 8.0, g.x - r.x - 2.0, 14.0), "0", TEXT, th.text, Align::Right);
        let foot = R::new(g.x, g.bottom() + 2.0, g.w, 14.0);
        out.text(foot, "0", TEXT, th.text, Align::Left);
        out.text(foot, "Input", TEXT, th.text, Align::Centre);
        out.text(foot, "255", TEXT, th.text, Align::Right);
        let to = |p: (f32, f32)| (g.x + p.0 / 255.0 * g.w, g.bottom() - p.1 / 255.0 * g.h);
        if let Some(c) = self.curves.get(self.channel) {
            // the control polygon, thin blue; the curve; the points
            for w in c.points.windows(2) {
                if let [a, b] = w {
                    let (p, q) = (to(*a), to(*b));
                    out.line(p.0, p.1, q.0, q.1, 0x8080FF, 0.7);
                }
            }
            let path = c.path();
            for w in path.windows(2) {
                if let [a, b] = w {
                    let (p, q) = (to(*a), to(*b));
                    out.line(p.0, p.1, q.0, q.1, 0xFFFFFF, 1.3);
                }
            }
            for (i, p) in c.points.iter().enumerate() {
                let (x, y) = to(*p);
                let colour = if self.grab == Some(i) { 0xFF8080 } else { 0x9C9CFF };
                out.rect(R::new(x - 3.0, y - 3.0, 6.0, 6.0), colour);
            }
        }
        out.hit(R::new(g.x - 4.0, g.y - 4.0, g.w + 8.0, g.h + 8.0), Hit::Slider(SliderId::Adjust(CURVE)));
    }

    fn draw_balance(&self, out: &mut Out, r: R, th: &Theme, field: Option<FieldId>) {
        let u = |px: f32| px / 1.5;
        group(out, R::new(r.x + 8.0, r.y + 37.3, 388.0, 148.0), "Color balance", th);
        out.text(R::new(r.x + u(51.0), r.y + 51.3, u(90.0), 23.3), "Color level:", TEXT, th.text, Align::Left);
        let levels = self.balance.get(self.range).copied().unwrap_or_default();
        for (i, x) in [207.0, 314.0, 420.0].into_iter().enumerate() {
            let f = R::new(r.x + u(x), r.y + 51.3, u(98.0), 23.3);
            value_field(out, f, self.field(i), FieldId::Adjust(i as u8), field, th);
        }
        for (i, (left, right)) in PAIRS.iter().enumerate() {
            let y = r.y + [90.0, 125.3, 160.0].get(i).copied().unwrap_or(90.0);
            out.text(R::new(r.x + 8.0, y - 6.0, 56.0, 20.0), *left, TEXT, th.text, Align::Right);
            let track = R::new(r.x + 72.0, y, 258.7, 8.0);
            let t = (levels.get(i).copied().unwrap_or(0.0) + 100.0) / 200.0;
            slider(out, track, t, i as u8, th);
            out.text(R::new(track.right() + 9.3, y - 6.0, 50.0, 20.0), *right, TEXT, th.text, Align::Left);
        }
        group(out, R::new(r.x + 8.0, r.y + 201.3, 388.0, 75.3), "Gradient balance", th);
        for (i, name) in RANGES.iter().enumerate() {
            let cx = r.x + [34.0, 159.3, 284.0].get(i).copied().unwrap_or(34.0);
            let cy = r.y + 224.7;
            out.disc(cx, cy, 7.3, th.field);
            out.ring(cx, cy, 7.3, th.button_rim, 0.7);
            if self.range == i {
                out.disc(cx, cy, 3.3, th.text);
            }
            let w = super::build::text_width(name, TEXT) + 4.0;
            out.text(R::new(cx + 11.0, cy - 10.0, w, 20.0), *name, TEXT, th.text, Align::Left);
            out.hit(R::new(cx - 8.0, cy - 10.0, w + 20.0, 20.0), Hit::Toggle(ToggleId::AdjustRange(i as u8)));
        }
        if let Some((label, _)) = check(self.kind) {
            checkbox(out, r.x + 26.7, r.y + 249.3, self.check, label, ToggleId::AdjustCheck, th);
        }
    }
}

fn direction(i: usize) -> Direction {
    match i {
        1 => Direction::Forward,
        2 => Direction::Backward,
        _ => Direction::Both,
    }
}

/// A button: the default one in the chosen blue with its rim (measured), the others grey; none
/// greyed (a button not built).
pub(super) fn button(out: &mut Out, r: R, label: &str, action: Option<Action>, default: bool, th: &Theme) {
    out.rect(r, if default { th.default_button_rim } else { th.button_rim });
    out.rect(r.inset(1.0 / 1.5), if default { th.default_button } else { th.field });
    let colour = if action.is_some() { th.text } else { th.text_disabled };
    out.text(r, label, TEXT, colour, Align::Centre);
    if let Some(a) = action {
        out.hit(r, Hit::Act(a));
    }
}

pub(super) fn checkbox(out: &mut Out, x: f32, y: f32, on: bool, label: &str, id: ToggleId, th: &Theme) {
    let b = R::new(x, y, 14.0, 14.0);
    out.rect(b, th.field);
    out.outline(b, th.button_rim, 0.7, 0.0);
    if on {
        out.icon(b, Icon::Check, 13.0, th.text);
    }
    let w = super::build::text_width(label, TEXT) + 4.0;
    out.text(R::new(x + 18.0, y - 3.0, w, 20.0), label, TEXT, th.text, Align::Left);
    out.hit(R::new(x - 2.0, y - 3.0, w + 22.0, 20.0), Hit::Toggle(id));
}

pub(super) fn value_field(out: &mut Out, r: R, text: String, id: FieldId, typing: Option<FieldId>, th: &Theme) {
    out.rect(r, th.button_rim);
    out.rect(r.inset(1.0 / 1.5), th.field);
    if typing != Some(id) {
        out.text(R::new(r.x + 4.0, r.y, r.w - 9.0, r.h), text, TEXT, th.text, Align::Right);
    }
    out.hit(r, Hit::Field(id));
}

fn spin(out: &mut Out, r: R, i: u8, th: &Theme) {
    let (up, down) = r.split_top(r.h / 2.0);
    out.icon(up, Icon::ChevronUp, 14.0, th.icon);
    out.icon(down, Icon::ChevronDown, 14.0, th.icon);
    out.hit(up, Hit::Spin(SliderId::Adjust(i), true));
    out.hit(down, Hit::Spin(SliderId::Adjust(i), false));
}

/// A slider track with the wedge under it at `t` (0..1).
fn slider(out: &mut Out, track: R, t: f32, i: u8, th: &Theme) {
    out.rect(track, th.button_rim);
    out.rect(track.inset(1.0 / 1.5), th.field);
    let x = track.x + t.clamp(0.0, 1.0) * track.w;
    wedge(out, x, track.bottom() + 1.0, th.icon);
    out.hit(R::new(track.x - 4.0, track.y - 4.0, track.w + 8.0, track.h + 12.0), Hit::Slider(SliderId::Adjust(i)));
}

/// A small ^ pointing up at (x, y).
fn wedge(out: &mut Out, x: f32, y: f32, colour: u32) {
    out.line(x - 4.0, y + 4.0, x, y, colour, 1.0);
    out.line(x, y, x + 4.0, y + 4.0, colour, 1.0);
}

fn dropdown(out: &mut Out, r: R, text: &str, id: ChoiceId, th: &Theme) {
    out.rect(r, th.button_rim);
    out.rect(r.inset(1.0 / 1.5), th.field);
    out.text(R::new(r.x, r.y, r.w - 18.0, r.h), text, TEXT, th.text, Align::Centre);
    out.icon(R::new(r.right() - 20.0, r.y, 18.0, r.h), Icon::ChevronDown, 14.0, th.icon);
    out.hit(r, Hit::Choice(id));
}

/// A group's frame with its title on its top line.
fn group(out: &mut Out, r: R, title: &str, th: &Theme) {
    out.outline(r, th.separator, 0.7, 0.0);
    let w = super::build::text_width(title, TEXT) + 8.0;
    out.rect(R::new(r.x + 6.0, r.y - 8.0, w, 16.0), th.bar);
    out.text(R::new(r.x + 10.0, r.y - 8.0, w, 16.0), title, TEXT, th.text, Align::Left);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialogs_start_as_measured_and_keep_their_numbers_in_range() {
        let mut d = AdjustDialog::new(AdjustKind::BrightnessContrast, (0.0, 0.0), None);
        assert_eq!(d.values, vec![0.0, 0.0]);
        assert!(d.preview);
        d.set(0, 250.0);
        assert_eq!(d.field(0), "100");
        d.slide(1, 0.25, 0.0);
        assert_eq!(d.value(1), -50.0);
        assert_eq!(
            d.change(),
            Change::Correction(Correction::BrightnessContrast { brightness: 100.0, contrast: -50.0 })
        );
        let g = AdjustDialog::new(AdjustKind::Gaussian, (0.0, 0.0), None);
        assert_eq!(g.field(0), "6.00");
        let p = AdjustDialog::new(AdjustKind::Posterize, (0.0, 0.0), None);
        assert_eq!(p.field(0), "8");
        let mut b = AdjustDialog::new(AdjustKind::Binarize, (0.0, 0.0), None);
        assert_eq!(b.field(0), "127");
        b.set(0, 0.0);
        assert_eq!(b.field(0), "1");
        // the dialogs' sizes as measured
        assert_eq!(AdjustKind::BrightnessContrast.size(), (488.0 / 1.5, 209.0 / 1.5));
        assert!(!AdjustKind::Reverse.has_dialog() && AdjustKind::Motion.has_dialog());
    }

    #[test]
    fn the_colour_balance_keeps_a_level_set_per_range() {
        let mut d = AdjustDialog::new(AdjustKind::ColourBalance, (0.0, 0.0), None);
        assert!(d.check && d.range == 1);
        d.set(0, 50.0);
        d.toggle(ToggleId::AdjustRange(0));
        assert_eq!(d.field(0), "0");
        d.spin(2, false);
        assert_eq!(d.balance, [[0.0, 0.0, -1.0], [50.0, 0.0, 0.0], [0.0; 3]]);
    }

    #[test]
    fn level_wedges_and_curve_points_follow_the_pointer() {
        let mut d = AdjustDialog::new(AdjustKind::Levels, (0.0, 0.0), None);
        d.slide(WEDGE, 0.2, 0.0);
        d.slide(WEDGE + 2, 0.8, 0.0);
        assert_eq!((d.levels[0].shadow, d.levels[0].highlight), (51.0, 204.0));
        // the middle wedge sits between the ends
        d.slide(WEDGE + 1, 0.5, 0.0);
        assert!((d.levels[0].middle - 0.5).abs() < 1e-3);
        d.choose(ChoiceId::AdjustList(0), 2);
        d.slide(WEDGE + 4, 0.5, 0.0);
        assert_eq!(d.levels[2].out_high, 127.5);
        let mut c = AdjustDialog::new(AdjustKind::ToneCurve, (0.0, 0.0), None);
        c.slide(CURVE, 0.5, 0.75);
        assert_eq!(c.curves[0].points.len(), 3);
        c.slide(CURVE, 0.6, 0.8);
        assert_eq!(c.curves[0].points[1], (153.0, 204.0));
        c.grab = None;
        c.reset();
        assert!(c.curves[0].is_identity());
    }
}
