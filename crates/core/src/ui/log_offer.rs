//! After a run that crashed, one quiet notice over the canvas offers its log. It holds nothing up:
//! it goes when answered, or after [`STAYS`] seconds without a dialog over it.

use super::Ui;
use super::build::text_width;
use super::draw::{Align, Out, R};
use super::hits::{Action, Hit};
use super::mobile::form::wrapped_at;
use super::theme::Theme;

/// How long it stays, seconds.
pub(crate) const STAYS: f64 = 30.0;
const WORDS: &str = "The app crashed last time. Its log can help fix it.";
const SHARE: &str = "Share Log...";
const CLOSE: &str = "Close";
const TEXT: f32 = 13.0;
const PAD: f32 = 12.0;
/// A button's height: a finger's.
const BUTTON: f32 = 32.0;

/// The offer, and when it goes (none: the clock hasn't come by since it came, or a dialog is open).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LogOffer {
    until: Option<f64>,
}

impl Ui {
    /// The run before crashed: its log is offered.
    pub(crate) fn offer_log(&mut self) {
        self.log_offer = Some(LogOffer::default());
        self.bump();
    }

    /// The offer goes once it stood long enough.
    pub(super) fn mind_log_offer(&mut self) {
        let Some(offer) = self.log_offer.as_mut() else { return };
        if self.dialog.is_some() {
            offer.until = None;
        } else if self.clock >= *offer.until.get_or_insert(self.clock + STAYS) {
            self.log_offer = None;
            self.bump();
        }
    }

    /// Seconds from `now` until the offer goes.
    pub(super) fn log_offer_wake(&self, now: f64) -> Option<f64> {
        self.log_offer.and_then(|o| o.until).map(|t| (t - now).max(0.01))
    }

    /// The layout, the mode and the sizes of the interface, for the log.
    pub(crate) fn interface_said(&self) -> String {
        let kind = super::layouts::layout_key(self.work.kind);
        let how = if self.work.kind == self.layouts.auto() { "the device's own" } else { "chosen" };
        let mode = if self.simple { "Simple Mode" } else { "Studio Mode" };
        format!("the {kind} layout ({how}), {mode}, {:?} sizes, {} scaling", self.work.size, self.scaling.name())
    }
}

/// Draws the offer near the top of the canvas window.
pub(super) fn draw(out: &mut Out, ui: &Ui, th: &Theme) {
    if ui.log_offer.is_none() || ui.dialog.is_some() {
        return;
    }
    let canvas = ui.canvas_rect();
    let words = text_width(WORDS, TEXT) + 4.0;
    let w = (words + 2.0 * PAD).min(ui.area.w);
    // (on a narrower screen its words go on under one another)
    let lines = if words + 2.0 * PAD > w { wrapped_at(WORDS, TEXT, w - 2.0 * PAD) } else { vec![WORDS.to_owned()] };
    let h = 20.0 * lines.len() as f32 + BUTTON + 2.5 * PAD;
    let x = (canvas.x + (canvas.w - w) / 2.0).clamp(ui.area.x, (ui.area.right() - w).max(ui.area.x));
    let r = R::new(x, canvas.y + 44.0, w, h);
    out.round(r, th.bar, 8.0);
    out.outline(r, th.menu_rim, 1.0, 8.0);
    out.hit(r, Hit::Block);
    for (i, line) in lines.into_iter().enumerate() {
        let y = r.y + PAD + i as f32 * 20.0;
        out.text(R::new(r.x + PAD, y, w - 2.0 * PAD, 20.0), line, TEXT, th.text, Align::Left);
    }
    let mut right = r.right() - PAD;
    for (label, share) in [(CLOSE, false), (SHARE, true)] {
        let bw = text_width(label, TEXT) + 2.0 * PAD;
        let b = R::new(right - bw, r.bottom() - PAD - BUTTON, bw, BUTTON);
        out.round(b, if share { th.default_button } else { th.field }, 4.0);
        out.text(b, label, TEXT, th.text, Align::Centre);
        out.hit(b, Hit::Act(Action::LogOffer(share)));
        right = b.x - PAD / 2.0;
    }
}
