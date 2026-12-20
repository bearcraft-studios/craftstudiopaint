//! The full pages' pop-up slider (measured on the phone): twice the tablet's, in the page's colours,
//! placed by its ">" and not by the press, its knob level with the press. The tap kind (opened by a
//! press let go, closed by a press beside it) has four step buttons beside the track; the hold kind
//! (opened by a press held half a second) has none, its knob follows the press and letting go closes
//! it. One for every page: the number it sets is a field of the page's dialog.

use super::super::Ui;
use super::super::dialog::{self, ColourPick, Dialog, NEW_MAX_SIDE, slider_at, slider_step};
use super::super::draw::{Out, R};
use super::super::export_popup::{self, Slider};
use super::super::hits::{FieldId, Hit, SliderId, ToggleId};
use super::super::icons::Icon;
use super::super::{animation, export_watermark};
use super::form::{CORNER, Look, RIM, shadow};
use super::px;

/// The panel (measured: 195 x 391 px with its step buttons, 93 px wide without them) and its left
/// before its ">"'s middle (120 px, the hold kind's 12).
pub const PANEL: (f32, f32) = (px(195.0), px(391.0));
pub const HOLD_PANEL: f32 = px(93.0);
pub const LEFT: (f32, f32) = (px(120.0), px(12.0));
/// The knob's travel (measured: from 31 px under the panel's top, the most, 329 px down, the least),
/// its middle 40 px in; the knob 46 px across, the track 15 px.
pub const TRAVEL: (f32, f32) = (px(31.0), px(329.0));
const KNOB_X: f32 = px(40.0);
pub const KNOB: f32 = px(23.0);
const TRACK: f32 = px(15.0);
/// The step buttons' middles (measured: 133 px in, 68.5, 153.5, 239.5 and 324.5 px down), their chevrons
/// (ink 31 x 18 px) and how far from the middle the big steps' two stand (13 px either side).
const STEP_X: f32 = px(133.0);
const STEPS: [(f32, Icon, &[f32]); 4] = [
    (px(68.5), Icon::ChevronUp, &[-STEP_PAIR, STEP_PAIR]),
    (px(153.5), Icon::ChevronUp, &[0.0]),
    (px(239.5), Icon::ChevronDown, &[0.0]),
    (px(324.5), Icon::ChevronDown, &[-STEP_PAIR, STEP_PAIR]),
];
const STEP_PAIR: f32 = px(13.0);
const STEP_INK: f32 = px(59.0);

/// A page's pop-up slider while open: the number it sets, its top left (units from the page's corner)
/// and its kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSlider {
    pub id: FieldId,
    pub at: (f32, f32),
    pub hold: bool,
}

impl PageSlider {
    /// Opened by the ">" whose middle is at `mid` (units across from the page's corner), its knob, at
    /// `place` (0 the least, 1 the most), level with `y`: kept on a page `size` large (measured: one
    /// whose ">" is near the page's right ends at its edge; ours at the top and the foot).
    pub fn opened(id: FieldId, mid: f32, y: f32, place: f32, hold: bool, size: (f32, f32)) -> PageSlider {
        let (top, travel) = TRAVEL;
        let (left, w) = if hold { (LEFT.1, HOLD_PANEL) } else { (LEFT.0, PANEL.0) };
        let x = (mid - left).min(size.0 - w).max(0.0);
        let y = (y - top - (1.0 - place.clamp(0.0, 1.0)) * travel).min(size.1 - PANEL.1).max(0.0);
        PageSlider { id, at: (x, y), hold }
    }

    /// The panel on the page `a`.
    pub fn panel(&self, a: R) -> R {
        R::new(a.x + self.at.0, a.y + self.at.1, if self.hold { HOLD_PANEL } else { PANEL.0 }, PANEL.1)
    }

    /// Where the track takes presses: as wide as the knob, its top the most, its foot the least.
    pub fn track(&self, a: R) -> R {
        let p = self.panel(a);
        R::new(p.x + KNOB_X - KNOB, p.y + TRAVEL.0, 2.0 * KNOB, TRAVEL.1)
    }
}

/// The range, the big and the small step of field `id`'s pop-up slider in dialog `d`: the box's own
/// range (read: it wins as the pop-up opens). None where the field has no ">" or can't be used.
/// Measured or read: the selection dialogs', New's pixels, the export's, Minimum drag distance's;
/// GUESS: the steps of the others, 10 and 1.
pub fn range(d: &Dialog, id: FieldId) -> Option<Slider> {
    use crate::{prefs as p, prefs_more as more};
    let whole = |lo: i64, hi: i64, big: i64, small: i64| Some(Slider { per_unit: 1, lo, hi, big, small });
    let tens = |(lo, hi): (u32, u32)| whole(i64::from(lo), i64::from(hi), 10, 1);
    match (d, id) {
        (Dialog::BlurBorder(..) | Dialog::Selection(_), FieldId::DialogAmount) => {
            let (blur, unit) = match d {
                Dialog::BlurBorder(_, unit, _) => (true, *unit),
                Dialog::Selection(c) => (false, c.unit),
                _ => return None,
            };
            let (scale, lo, hi, big, small) = dialog::width_slider(blur, unit);
            Some(Slider { per_unit: scale.round() as i64, lo, hi, big, small })
        }
        (Dialog::NewCanvas(n), FieldId::DialogWidth | FieldId::DialogHeight) => {
            let most = i64::from(NEW_MAX_SIDE);
            match n.per_inch() {
                None => whole(1, most, 100, 1),
                // (as the export's lengths: hundredths, by 1.00 and 0.10)
                Some(per_inch) => {
                    let at = |px: f64| px * per_inch / f64::from(n.dpi.max(1)) * 100.0;
                    let (lo, hi) = (at(1.0).ceil() as i64, at(most as f64).floor() as i64);
                    Some(Slider { per_unit: 100, lo, hi: hi.max(lo + 1), big: 100, small: 10 })
                }
            }
        }
        (Dialog::NewCanvas(n), FieldId::Anim(k)) if n.animation.is_some() => match k {
            animation::F_OUT_W | animation::F_OUT_H => whole(1, 30_000, 100, 1),
            animation::F_FRAMES => whole(1, i64::from(craftstudiopaint_engine::animation::MAX_FRAMES), 10, 1),
            animation::F_SCENE | animation::F_SHOT => whole(0, 9999, 10, 1),
            animation::F_DIVISION => whole(1, 999, 10, 1),
            k if (animation::F_BLANK..animation::F_BLANK + 4).contains(&k) => whole(0, 30_000, 100, 1),
            _ => None,
        },
        (Dialog::Preferences { .. }, FieldId::Pref(k)) => match k {
            dialog::PREF_ROTATION_STEP => {
                let (lo, hi) = p::ROTATION_STEP_RANGE;
                whole(lo as i64, hi as i64, 10, 1)
            }
            // (percent to hundredths, as its box shows it)
            dialog::PREF_SCALE => {
                let (lo, hi) = (crate::editor::MIN_ZOOM_STEP, crate::editor::MAX_ZOOM_STEP);
                let at = |z: f32| (z * 10_000.0).round() as i64;
                Some(Slider { per_unit: 100, lo: at(lo), hi: at(hi), big: 10_000, small: 100 })
            }
            dialog::PREF_UNDO_LEVELS => tens(p::UNDO_RANGE),
            dialog::PREF_VERTICAL_GUTTER | dialog::PREF_HORIZONTAL_GUTTER => {
                let (lo, hi) = p::GUTTER_RANGE;
                let at = |v: f32| (v * 100.0).round() as i64;
                Some(Slider { per_unit: 100, lo: at(lo), hi: at(hi), big: 1000, small: 100 })
            }
            dialog::PREF_MASK_OPACITY => tens(p::MASK_OPACITY_RANGE),
            dialog::PREF_SELECTION_OPACITY => whole(1, 100, 10, 1),
            dialog::PREF_RULER_OPACITY => tens(p::RULER_OPACITY_RANGE),
            dialog::PREF_TOOL_HOLD_MS => {
                let (lo, hi) = p::TOOL_HOLD_RANGE;
                whole(i64::from(lo), i64::from(hi), 100, 10)
            }
            dialog::PREF_MIN_DRAG => {
                let ((lo, hi), (big, small)) = (p::MIN_DRAG_RANGE, dialog::MIN_DRAG_STEPS);
                whole(i64::from(lo), i64::from(hi), big, small)
            }
            more::MEMORY_SHARE => tens(more::MEMORY_RANGE),
            more::UNDO_GAP => {
                let (lo, hi) = more::UNDO_GAP_RANGE;
                whole(i64::from(lo), i64::from(hi), 100, 10)
            }
            // (seconds to hundredths, as its box shows it)
            more::SHAPE_TIME => {
                let (lo, hi) = more::SHAPE_TIME_RANGE;
                Some(Slider { per_unit: 100, lo: i64::from(lo / 10), hi: i64::from(hi / 10), big: 100, small: 5 })
            }
            more::RECOVERY_MINUTES => {
                let (lo, hi) = more::RECOVERY_RANGE;
                whole(i64::from(lo), i64::from(hi), 10, 1)
            }
            _ => None,
        },
        (Dialog::ExportSettings(x), _) if x.watermark_before.is_some() => match id {
            FieldId::Adjust(export_watermark::OPACITY) => whole(0, 100, 10, 1),
            FieldId::Adjust(export_watermark::STRENGTH) if x.options.noise.on => {
                let (lo, hi) = export_watermark::STRENGTH_RANGE;
                whole(i64::from(lo), i64::from(hi), 10, 1)
            }
            _ => None,
        },
        (Dialog::ExportSettings(x), _) => {
            let n = match id {
                FieldId::Adjust(0) => export_popup::QUALITY,
                FieldId::DialogAmount => export_popup::SCALE,
                FieldId::DialogWidth => export_popup::WIDTH,
                FieldId::DialogHeight => export_popup::HEIGHT,
                FieldId::DialogDpi => export_popup::DPI,
                _ => return None,
            };
            export_popup::slider(x, n)
        }
        (Dialog::ColourPick(_), FieldId::Adjust(k)) if ColourPick::steps(usize::from(k)) => {
            let (lo, hi) = ColourPick::number_range(usize::from(k));
            whole(i64::from(lo), i64::from(hi), 10, 1)
        }
        _ => None,
    }
}

/// Field `id`'s number in the slider's steps (its least where it holds no number).
fn value(d: &Dialog, id: FieldId, s: Slider) -> i64 {
    let text = d.field(id).trim().replace(',', ".");
    text.parse::<f64>().ok().filter(|v| v.is_finite()).map_or(s.lo, |v| (v * s.per_unit as f64).round() as i64)
}

/// Field `id` set to `steps` of its slider, as if typed.
fn set(d: &mut Dialog, id: FieldId, steps: i64, s: Slider) {
    let v = steps.clamp(s.lo, s.hi);
    let text = match s.per_unit {
        1 => v.to_string(),
        10 => format!("{:.1}", v as f64 / 10.0),
        n => format!("{:.2}", v as f64 / n as f64),
    };
    d.set_field(id, &text);
}

/// Field `id`'s place on its slider: 0 at its least, 1 at its most.
pub fn place(d: &Dialog, id: FieldId) -> f32 {
    let Some(s) = range(d, id) else { return 0.0 };
    ((value(d, id, s) - s.lo) as f32 / (s.hi - s.lo).max(1) as f32).clamp(0.0, 1.0)
}

/// The track pressed or dragged `t` from its top (the most) to its foot (the least).
fn slide(d: &mut Dialog, id: FieldId, t: f32) {
    if let Some(s) = range(d, id) {
        set(d, id, slider_at(t, s.lo, s.hi), s);
    }
}

/// Step button `k` (0 up by the big step, 1 by the small one, 2 down by the small one, 3 by the big
/// one): the next whole step; a length kept in whole pixels goes on until its pixels change (as the
/// export's).
fn step(d: &mut Dialog, id: FieldId, k: u8) {
    let Some(s) = range(d, id) else { return };
    let was = value(d, id, s);
    let mut v = was;
    for _ in 0..1000 {
        let to = slider_step(v, k, s.big, s.small, s.lo, s.hi);
        set(d, id, to, s);
        if value(d, id, s) != was || to <= s.lo || to >= s.hi {
            break;
        }
        v = to;
    }
}

/// The open pop-up over the page.
pub(super) fn draw(out: &mut Out, ui: &mut Ui, d: &Dialog, lk: &Look) {
    let Some(s) = ui.mobile.slider else { return };
    if range(d, s.id).is_none() {
        ui.mobile.slider = None;
        return;
    }
    let a = ui.area;
    let panel = s.panel(a);
    // a press beside it closes it
    out.hit(a, Hit::Toggle(ToggleId::PageSlider(s.id)));
    shadow(out, panel);
    out.rimmed(panel, lk.panel_rim, lk.panel, RIM, CORNER, CORNER - RIM);
    out.hit(panel, Hit::Block);
    let t = s.track(a);
    let x = t.x + t.w / 2.0;
    out.round(R::new(x - TRACK / 2.0, t.y, TRACK, t.h), lk.track, TRACK / 2.0);
    out.disc(x, t.y + (1.0 - place(d, s.id)) * t.h, KNOB, lk.knob);
    // (the knob's own room over and under the track too: the place is held to the track)
    out.hit(t, Hit::Slider(SliderId::PageSlider));
    if s.hold {
        return;
    }
    for (k, (y, icon, at)) in STEPS.into_iter().enumerate() {
        let side = px(84.0);
        let b = R::new(panel.x + STEP_X - side / 2.0, panel.y + y - side / 2.0, side, side);
        for dy in at {
            out.icon(R::new(b.x, b.y + dy, b.w, b.h), icon, STEP_INK, lk.knob);
        }
        out.hit(b, Hit::Toggle(ToggleId::PageStep(k as u8)));
    }
}

impl Ui {
    /// The middle of field `id`'s ">" across, units from the page's corner.
    fn page_slider_mid(&self, id: FieldId) -> Option<f32> {
        let hit = Hit::Toggle(ToggleId::PageSlider(id));
        self.hits.iter().rev().find(|(_, h)| *h == hit).map(|(r, _)| r.x + r.w / 2.0 - self.area.x)
    }

    fn open_page_slider(&mut self, id: FieldId, y: f32, hold: bool) {
        let place = match self.dialog.as_ref() {
            Some(d) if range(d, id).is_some() => place(d, id),
            _ => return,
        };
        let Some(mid) = self.page_slider_mid(id) else { return };
        let size = (self.area.w, self.area.h);
        self.mobile.slider = Some(PageSlider::opened(id, mid, y - self.area.y, place, hold, size));
        self.bump();
    }

    /// Field `id`'s ">" let go: its pop-up opens by it, the knob level with the release, or the open one
    /// closes (a press beside it).
    pub(crate) fn flip_page_slider(&mut self, id: FieldId) {
        if self.mobile.slider.take().is_none() {
            self.open_page_slider(id, self.release.1, false);
        }
        self.bump();
    }

    /// Field `id`'s ">" held: the hold kind opens, the press then dragging its knob from where it is (read:
    /// the value is taken from the knob's own pixel at once).
    pub(crate) fn hold_page_slider(&mut self, id: FieldId) {
        let Some(p) = self.press else { return };
        self.open_page_slider(id, p.start.1, true);
        let (Some(s), Some(d)) = (self.mobile.slider, self.dialog.as_mut()) else { return };
        let mut track = s.track(self.area);
        let pixels = (track.h * self.density).max(1.0);
        let t = ((1.0 - place(d, id)) * pixels).round() / pixels;
        // (a pop-up kept on the page stands away from the press: its knob goes by how far the press moves)
        track.y = p.start.1 - t * track.h;
        slide(d, id, t);
        if let Some(q) = self.press.as_mut() {
            q.hit = Hit::Slider(SliderId::PageSlider);
            q.rect = track;
        }
    }

    /// The open pop-up's track pressed or dragged, `t` of the way down it.
    pub(crate) fn slide_page_slider(&mut self, t: f32) {
        if let (Some(s), Some(d)) = (self.mobile.slider, self.dialog.as_mut()) {
            slide(d, s.id, t);
        }
    }

    /// The open pop-up's step button `k`.
    pub(crate) fn step_page_slider(&mut self, k: u8) {
        if let (Some(s), Some(d)) = (self.mobile.slider, self.dialog.as_mut()) {
            step(d, s.id, k);
        }
    }

    /// The open pop-up's knob's place, for a press near it.
    pub(crate) fn page_slider_place(&self) -> Option<f32> {
        let s = self.mobile.slider?;
        self.dialog.as_ref().map(|d| place(d, s.id))
    }

    /// The press holding the hold kind open let go: it closes, the value kept.
    pub(crate) fn end_held_page_slider(&mut self) {
        if self.mobile.slider.is_some_and(|s| s.hold) {
            self.mobile.slider = None;
        }
    }
}
