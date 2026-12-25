//! What stands over the canvas after a correction's or a filter's OK while a big canvas is still being
//! worked out (ours): everything but Cancel is held, and past a moment a box says how far it got.

use super::Ui;
use super::adjust::button;
use super::auto_action::Step;
use super::dialog::Dialog;
use super::draw::{Align, Out, R};
use super::hits::{Action, Hit};
use super::layout::TEXT;
use super::theme::Theme;
use crate::editor::{Change, Editor};
use crate::touch::Touches;

/// Its size, units (its title bar included).
pub(super) const SIZE: (f32, f32) = (300.0, 106.0);
/// Nothing shows for this long, seconds: most are done by then.
const SHOWS_AFTER: f64 = 0.3;
/// How often what shows is read again while something is worked out, seconds.
pub(super) const EVERY: f64 = 0.03;

/// A change its OK was pressed for, kept as soon as all of it is worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct Working {
    pub(super) change: Change,
    since: f64,
    /// 0..1, never going back.
    done: f32,
    /// What is recorded into an auto action once it is kept.
    pub(super) step: Option<Step>,
}

impl Working {
    pub fn title(&self) -> &'static str {
        self.change.name()
    }

    /// Whether its box shows at `now`.
    pub(super) fn shows(&self, now: f64) -> bool {
        now - self.since >= SHOWS_AFTER
    }

    /// Its box's inside, `r` the box: how far it got, and Cancel.
    pub(super) fn draw(&self, out: &mut Out, r: R, th: &Theme) {
        out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
        out.rect(r, th.bar);
        out.outline(r, th.menu_rim, 1.0, 0.0);
        let (title, body) = r.split_top(24.0);
        out.rect(title, th.header);
        out.system_words(title, self.title(), TEXT, th.text_dim, Align::Centre);
        let body = body.inset(14.0);
        let track = R::new(body.x, body.y + 4.0, body.w, 8.0);
        out.round(track, th.field, 2.0);
        out.round(R::new(track.x, track.y, track.w * self.done, track.h), th.chosen, 2.0);
        let cancel = R::new(body.right() - 80.0, body.bottom() - 24.0, 80.0, 24.0);
        button(out, cancel, "Cancel", Some(Action::DialogCancel), false, th);
        out.hit(r, Hit::Block);
        out.hit(cancel, Hit::Act(Action::DialogCancel));
    }
}

impl Ui {
    /// The change set in the dialog just closed (or one with no dialog) kept, at once or as soon as it is
    /// worked out.
    pub(super) fn adjust_kept(&mut self, e: &mut Editor, change: Change) {
        e.adjust_show(Some(&change));
        if e.adjust_ready(&change) {
            e.adjust_keep(&change);
        } else {
            let w = Working { change, since: self.clock, done: 0.0, step: None };
            self.dialog = Some(Dialog::Working(Box::new(w)));
        }
    }

    /// What was worked out since the last call shows; one its OK was pressed for is kept once it is all
    /// there. The apps look again while anything is worked out: they read what shows again only when it
    /// says it changed.
    pub(crate) fn follow_work(&mut self, e: &mut Editor, t: &mut Touches, now: f64) {
        let new = e.adjust_follow();
        let mut ready = false;
        if let Some(Dialog::Working(w)) = &mut self.dialog {
            w.done = w.done.max(e.adjust_done());
            ready = e.adjust_ready(&w.change);
        }
        if ready && let Some(Dialog::Working(w)) = self.dialog.take() {
            e.adjust_keep(&w.change);
            self.auto_worked(e, w.step);
            self.auto_resume(e, t);
        }
        let waits = e.adjust_working() || self.export_look.working();
        if new || ready || (waits && !(0.0..EVERY / 2.0).contains(&(now - self.looked))) {
            self.looked = now;
            self.bump();
        }
    }
}
