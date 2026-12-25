//! A palette or a menu coming up on the phone (measured from a screen recording): faded in evenly over
//! 0.15 s, nothing sliding; it goes at once. The frame names the shapes and how far they have come, so an
//! app paints them as one picture.

use super::super::Ui;
use super::super::layout::Palette;

/// How long it takes, seconds (measured: 9 % at 50 ms after the press's first changed frame, 57 % at 108
/// ms, all of it at 192, the first 40 ms unchanged).
pub const TIME: f64 = 0.15;
/// How soon a frame follows another while it lasts.
const FRAME: f64 = 0.016;

/// What fades in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faded {
    Palette,
    Menu,
}

/// The fade as it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fade {
    /// What showed when last laid out: the palette bar's open button or a palette without one, a menu.
    shown: ((Option<u8>, Option<Palette>), bool),
    /// What is coming up, and since when by the session's clock (none until it is next read).
    of: Option<(Faded, Option<f64>)>,
    /// Its shapes in the frame being laid out.
    shapes: (u32, u32),
}

impl Ui {
    /// What shows now against what did: a palette or a menu that wasn't there starts its fade.
    pub(super) fn follow_fade(&mut self) {
        // (a tool page comes up as the main menu does)
        let now =
            ((self.mobile.open, self.mobile.other), self.mobile.menu.is_some() || self.mobile.tool_page.is_some());
        let popped = self.popped_any();
        let f = &mut self.mobile.fade;
        let was = std::mem::replace(&mut f.shown, now);
        f.shapes = (0, 0);
        if now.1 && !was.1 {
            f.of = Some((Faded::Menu, None));
        } else if popped && now.0 != was.0 {
            f.of = Some((Faded::Palette, None));
        } else if (!now.1 && f.is(Faded::Menu)) || (!popped && f.is(Faded::Palette)) {
            f.of = None;
        }
    }

    /// The clock reads `now`: the fade goes on, or is over.
    pub(crate) fn fade_clock(&mut self, now: f64) {
        let Some((what, since)) = self.mobile.fade.of else { return };
        let from = since.unwrap_or(now);
        let over = !(0.0..TIME).contains(&(now - from));
        self.mobile.fade.of = (!over).then_some((what, Some(from)));
        self.bump();
    }

    /// Seconds until the fade's next frame (none: nothing fades).
    pub(crate) fn fade_wake(&self) -> Option<f64> {
        self.mobile.fade.of.map(|_| FRAME)
    }

    /// What is coming up is there at once (for a picture of the interface).
    pub fn settle_fade(&mut self) {
        self.mobile.fade.of = None;
    }

    /// The shapes fading in (from, to) and how far they have come (0 nothing, 1 all of it) by the clock
    /// at `now`.
    pub(crate) fn fading(&self, now: f64) -> (u32, u32, f32) {
        let f = &self.mobile.fade;
        match f.of {
            Some((_, since)) if f.shapes.1 > f.shapes.0 => {
                let come = since.map_or(0.0, |s| ((now - s) / TIME).clamp(0.0, 1.0));
                (f.shapes.0, f.shapes.1, come as f32)
            }
            _ => (0, 0, 1.0),
        }
    }
}

impl Fade {
    fn is(&self, what: Faded) -> bool {
        self.of.is_some_and(|o| o.0 == what)
    }

    /// Shapes `from` to `to` are `what`'s.
    pub(super) fn covers(&mut self, what: Faded, from: usize, to: usize) {
        if self.is(what) {
            self.shapes = (from as u32, to as u32);
        }
    }
}
