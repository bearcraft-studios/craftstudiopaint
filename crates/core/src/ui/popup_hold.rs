//! The pop-up sliders' presses (read): a ">" held half a second without moving opens the hold
//! kind under the press, already dragging its knob, and letting go closes it; a step button steps
//! at its press and repeats while held; a press on the knob drags it without a jump.

use super::Ui;
use super::dialog::Dialog;
use super::draw::R;
use super::export_popup;
use super::hits::{Hit, SliderId, ToggleId};

/// How long a press on a ">" or a step button is held before it acts again (read: 0.5 s).
pub(super) const HOLD: f64 = 0.5;
/// How far a press on a ">" may move, across or down, and still open the hold kind (read: 5 units).
pub(super) const HOLD_SLOP: f32 = 5.0;
/// How often a held step button repeats after the first half second (read: every 0.1 s).
pub(super) const REPEAT: f64 = 0.1;
/// The knob's half width, units (read: 12 across): a press within it drags it from where it is.
const KNOB_RADIUS: f32 = 6.0;

/// A press on a pop-up slider being held: on its ">" (`step` none: the hold kind opens when it has
/// lasted) or on a step button (repeating), when the hold began by the session's clock (none until
/// the clock is next read) and the repeats made so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PopupHold {
    pub step: Option<ToggleId>,
    pub since: Option<f64>,
    pub done: u32,
}

/// The repeats a step button has made `held` seconds into its hold.
fn repeats(held: f64) -> u32 {
    if held < HOLD { 0 } else { 1 + ((held - HOLD) / REPEAT + 1e-6) as u32 }
}

/// When (seconds into the hold) the next thing a hold does comes, after `done` repeats.
fn next_at(done: u32) -> f64 {
    HOLD + f64::from(done) * REPEAT
}

/// The slider a ">" opens.
fn slider_of(hit: Hit) -> Option<SliderId> {
    match hit {
        Hit::Toggle(ToggleId::WidthPopup) => Some(SliderId::WidthPopup),
        Hit::Toggle(ToggleId::GamutPopup) => Some(SliderId::GamutMargin),
        Hit::Toggle(ToggleId::Export(k)) if (export_popup::OPEN..export_popup::CLOSE).contains(&k) => {
            Some(SliderId::ExportPopup)
        }
        _ => None,
    }
}

/// The step button `hit` is, if one.
fn step_of(hit: Hit) -> Option<ToggleId> {
    match hit {
        Hit::Toggle(id @ (ToggleId::WidthStep(_) | ToggleId::GamutStep(_))) => Some(id),
        Hit::Toggle(id @ ToggleId::Export(export_popup::STEP..=export_popup::LAST)) => Some(id),
        _ => None,
    }
}

impl Ui {
    /// A press went down on `hit`: a ">" whose pop-up is shut starts its hold; a step button steps
    /// at once and starts repeating; a press on the knob takes the track as if pressed at the
    /// knob's middle, so the knob doesn't jump (read).
    pub(super) fn popup_press(&mut self, hit: Hit, y: f32) {
        if slider_of(hit).is_some() {
            let shut = self.dialog.as_ref().and_then(|d| d.slider_popup()).is_some_and(|p| p.0.is_none());
            if shut {
                self.popup_hold = Some(PopupHold { step: None, since: None, done: 0 });
            }
        } else if let Some(id) = step_of(hit) {
            if let Some(d) = self.dialog.as_mut() {
                d.toggle(id);
            }
            self.popup_hold = Some(PopupHold { step: Some(id), since: None, done: 0 });
        } else if let Hit::Slider(SliderId::WidthPopup | SliderId::GamutMargin | SliderId::ExportPopup) = hit {
            let place = self.dialog.as_ref().and_then(|d| d.slider_popup()).map(|p| p.1);
            if let (Some(place), Some(p)) = (place, self.press.as_mut()) {
                let knob = p.rect.y + (1.0 - place) * p.rect.h;
                if (y - knob).abs() <= KNOB_RADIUS {
                    p.rect.y += y - knob;
                }
            }
        }
    }

    /// The press moved to (x, y): a ">" moved more than 5 units across or down from where it went
    /// down opens the tap kind when let go, not the hold kind (read).
    pub(super) fn popup_press_moved(&mut self, x: f32, y: f32) {
        if let (Some(h), Some(p)) = (self.popup_hold, self.press)
            && h.step.is_none()
            && ((x - p.start.0).abs() > HOLD_SLOP || (y - p.start.1).abs() > HOLD_SLOP)
        {
            self.popup_hold = None;
        }
    }

    /// The press let go or taken away: the hold kind closes (read) and a held step button stops.
    /// Whether a step button was held (it stepped at its press: it doesn't step again).
    pub(super) fn popup_press_done(&mut self) -> bool {
        if let Some(d) = self.dialog.as_mut() {
            d.end_held_popup();
        }
        self.popup_hold.take().is_some_and(|h| h.step.is_some())
    }

    /// What a held press does by `now` on the session's clock: the ">" held half a second opens
    /// the hold kind at the press, the press then dragging its knob; a step button's repeats.
    pub(super) fn popup_held(&mut self, now: f64) {
        let Some(mut h) = self.popup_hold else { return };
        let Some(p) = self.press else {
            self.popup_hold = None;
            return;
        };
        let since = *h.since.get_or_insert(now);
        let (lift, tablet, area, density) = (self.dialog_lift(), !self.desktop, self.area, self.density);
        let page = self.dialog.as_ref().is_some_and(|d| super::mobile::page::shows(self, d));
        let Some(d) = self.dialog.as_mut() else {
            self.popup_hold = None;
            return;
        };
        match h.step {
            None if now - since >= HOLD => {
                self.popup_hold = None;
                let r = d.rect_on(area, lift, tablet);
                let Some(slider) = slider_of(p.hit) else { return };
                let at = (p.start.0 - r.x, p.start.1 - r.y);
                let opened = match (p.hit, &mut *d) {
                    (Hit::Toggle(ToggleId::Export(k)), Dialog::ExportSettings(x)) => {
                        export_popup::hold(x, k.saturating_sub(export_popup::OPEN), at)
                    }
                    // the phone's: by its button, twice the tablet's (measured)
                    (_, d) if page => {
                        let place = d.slider_popup().map_or(0.0, |s| s.1);
                        let (_, left) = super::mobile::page::popup_lefts(area);
                        let y = p.start.1 - area.y;
                        let scale = super::mobile::page::POPUP_SCALE;
                        d.hold_slider_popup_by(left - area.x, y, scale).map(|track| (track, place))
                    }
                    (_, d) => {
                        let place = d.slider_popup().map_or(0.0, |s| s.1);
                        d.hold_slider_popup(at).map(|track| (track, place))
                    }
                };
                let Some((track, place)) = opened else { return };
                // the knob under the press gives the value again, on whole pixels (measured: a hold
                // that never moved turned 2340 into 2310)
                let pixels = (track.h * density).max(1.0);
                let t = ((1.0 - place) * pixels).round() / pixels;
                match (slider, &mut *d) {
                    (SliderId::GamutMargin, Dialog::ColourGamut(g)) => g.slide(t),
                    (SliderId::ExportPopup, Dialog::ExportSettings(x)) => export_popup::slide(x, t),
                    (SliderId::WidthPopup, d) => d.slide_width(t),
                    _ => {}
                }
                if let Some(q) = self.press.as_mut() {
                    q.hit = Hit::Slider(slider);
                    // (the phone page's from the page's corner)
                    let (ox, oy) = if page { (area.x, area.y) } else { (r.x, r.y) };
                    q.rect = R::new(ox + track.x, oy + track.y, track.w, track.h);
                }
                self.bump();
                return;
            }
            None => {}
            Some(id) => {
                let due = repeats(now - since);
                if due > h.done {
                    // never more than the whole range in one reading (a clock that jumped)
                    for _ in 0..(due - h.done).min(20_000) {
                        d.toggle(id);
                    }
                    self.bump();
                }
                h.done = h.done.max(due);
            }
        }
        self.popup_hold = Some(h);
    }

    /// Seconds until a held press acts next (none: no press is held).
    pub(super) fn popup_wake(&self, now: f64) -> Option<f64> {
        self.popup_hold.map(|h| match h.since {
            Some(since) => (since + next_at(h.done) - now).clamp(0.01, HOLD),
            None => 0.01,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_step_button_repeats_after_half_a_second_then_ten_times_a_second() {
        assert_eq!([0.0, 0.49, 0.5, 0.59, 0.6, 1.0, 2.0].map(repeats), [0, 0, 1, 1, 2, 6, 16]);
        assert_eq!([0, 1, 5].map(next_at), [0.5, 0.6, 1.0]);
        for done in 0..30 {
            assert_eq!(repeats(next_at(done)), done + 1, "{done}");
        }
    }
}
