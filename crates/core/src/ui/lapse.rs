//! File › Timelapse: the recording turned on and off (asked first when that lets a recording go), and
//! the dialog its video is exported with. What the canvas records is `crate::timelapse`'s.
//!
//! Read in the reference's public help: the lines' and lists' names, the order of the settings (length,
//! size, aspect ratio) and their choices, that turning it off deletes what was recorded after a question.
//! GUESS: the dialog's form, the choices it opens with, and that Size is the video's longer side. Ours:
//! the words, the line telling how long the video gets, the progress with its Cancel. The reference's
//! logo isn't ours to put on a video: no such setting.

use std::sync::Arc;

use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, Hit};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use super::{Dialog, Ui, UiRequest};
use crate::editor::Editor;
use crate::timelapse::{FPS, LapseMode, TimelapseFilm, video_frames, video_size};

/// Length: the video's seconds (none: all of what was recorded).
pub const LENGTHS: [(&str, Option<u32>); 7] = [
    ("15 seconds", Some(15)),
    ("30 seconds", Some(30)),
    ("60 seconds", Some(60)),
    ("120 seconds", Some(120)),
    ("180 seconds", Some(180)),
    ("300 seconds", Some(300)),
    ("All", None),
];
/// Size: the video's longer side, pixels.
pub const SIZES: [(&str, u32); 3] = [("1280 px", 1280), ("1080 px", 1080), ("720 px", 720)];
/// Aspect ratio (none: the canvas's own).
pub const ASPECTS: [(&str, Option<(u32, u32)>); 6] = [
    ("16:9", Some((16, 9))),
    ("4:3", Some((4, 3))),
    ("1:1", Some((1, 1))),
    ("4:5", Some((4, 5))),
    ("9:16", Some((9, 16))),
    ("Original", None),
];
/// The dialog's lists (`ChoiceId::AdjustList`).
pub const LENGTH_LIST: u8 = 0;
pub const SIZE_LIST: u8 = 1;
pub const ASPECT_LIST: u8 = 2;

/// The dialog's size and the progress's, units.
pub const SIZE: (f32, f32) = (380.0, 186.0);
pub const MAKING_SIZE: (f32, f32) = (320.0, 122.0);

/// The export's choices: each a place in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choices {
    pub length: usize,
    pub size: usize,
    pub aspect: usize,
}

impl Default for Choices {
    fn default() -> Choices {
        Choices { length: 0, size: 0, aspect: ASPECTS.len() - 1 }
    }
}

impl Choices {
    pub fn secs(self) -> Option<u32> {
        LENGTHS.get(self.length).and_then(|l| l.1)
    }

    pub fn side(self) -> u32 {
        SIZES.get(self.size).map_or(SIZES[0].1, |s| s.1)
    }

    pub fn aspect(self) -> Option<(u32, u32)> {
        ASPECTS.get(self.aspect).and_then(|a| a.1)
    }
}

/// The export dialog: its choices, how many frames were recorded and the canvas's shape.
#[derive(Clone, Debug, PartialEq)]
pub struct LapseExport {
    pub choices: Choices,
    pub frames: usize,
    pub shape: (u32, u32),
}

impl LapseExport {
    pub fn list(&self, id: u8) -> (Vec<String>, Option<usize>) {
        let names = |l: Vec<&str>| l.into_iter().map(str::to_owned).collect();
        match id {
            LENGTH_LIST => (names(LENGTHS.iter().map(|l| l.0).collect()), Some(self.choices.length)),
            SIZE_LIST => (names(SIZES.iter().map(|l| l.0).collect()), Some(self.choices.size)),
            _ => (names(ASPECTS.iter().map(|l| l.0).collect()), Some(self.choices.aspect)),
        }
    }

    pub fn choose(&mut self, id: u8, i: usize) {
        match id {
            LENGTH_LIST => self.choices.length = i.min(LENGTHS.len() - 1),
            SIZE_LIST => self.choices.size = i.min(SIZES.len() - 1),
            _ => self.choices.aspect = i.min(ASPECTS.len() - 1),
        }
    }

    /// What the video will be: its size and how long it plays.
    pub fn tells(&self) -> String {
        let (w, h) = video_size(self.choices.side(), self.choices.aspect().unwrap_or(self.shape));
        let frames = video_frames(self.frames, self.choices.secs());
        let secs = frames as f64 / f64::from(FPS);
        let long = match secs {
            s if s < 1.0 => "less than a second".to_owned(),
            s if s < 60.0 => format!("{} s", s.round()),
            s => format!("{} min {} s", (s.round() / 60.0).floor(), s.round() % 60.0),
        };
        format!("{w} x {h} pixels, {long}")
    }
}

/// The question before a recording goes.
pub fn off_text(frames: usize) -> String {
    let n = if frames == 1 { "1 frame".to_owned() } else { format!("{frames} frames") };
    format!("Turning the timelapse off deletes what it recorded ({n}).")
}
/// Its buttons: words, what each does, whether it is the default.
pub const OFF_BUTTONS: [(&str, Action, bool); 2] =
    [("Cancel", Action::DialogCancel, false), ("Delete and turn off", Action::DialogOk, true)];

/// A list's box with its words and mark.
fn list(out: &mut Out, r: R, text: &str, id: u8, th: &Theme) {
    out.round(r, th.field, 2.0);
    out.text(R::new(r.x, r.y, r.w - 18.0, r.h), text, TEXT, th.text, Align::Centre);
    out.icon(R::new(r.right() - 20.0, r.y, 18.0, r.h), Icon::ChevronDown, 14.0, th.icon);
    out.hit(r, Hit::Choice(ChoiceId::AdjustList(id)));
}

fn button(out: &mut Out, r: R, label: &str, action: Action, chosen: bool, th: &Theme) {
    out.round(r, if chosen { th.chosen } else { th.field }, 2.0);
    out.text(r, label, TEXT, th.text, Align::Centre);
    out.hit(r, Hit::Act(action));
}

/// The dialog's rows in `body`: the three lists under one another, OK over Cancel at the right.
pub fn draw(out: &mut Out, body: R, x: &LapseExport, th: &Theme) {
    let (buttons, form) = body.split_right(96.0);
    button(out, R::new(buttons.x + 8.0, buttons.y, 88.0, 26.0), "OK", Action::DialogOk, true, th);
    button(out, R::new(buttons.x + 8.0, buttons.y + 32.0, 88.0, 26.0), "Cancel", Action::DialogCancel, false, th);
    let words = 84.0;
    for (k, (name, id)) in
        [("Length:", LENGTH_LIST), ("Size:", SIZE_LIST), ("Aspect ratio:", ASPECT_LIST)].into_iter().enumerate()
    {
        let y = form.y + k as f32 * 34.0;
        out.text(R::new(form.x, y, words, 26.0), name, TEXT, th.text, Align::Right);
        let (names, at) = x.list(id);
        let shown = at.and_then(|i| names.get(i)).map_or("", String::as_str);
        list(out, R::new(form.x + words + 8.0, y, form.w - words - 8.0, 26.0), shown, id, th);
    }
    out.text(R::new(form.x, form.y + 106.0, body.w, 22.0), x.tells(), TEXT, th.text_dim, Align::Left);
}

/// The progress: how much of the video is made, and Cancel.
pub fn draw_making(out: &mut Out, body: R, percent: u8, th: &Theme) {
    out.text(
        R::new(body.x, body.y - 4.0, body.w, 22.0),
        format!("Making the video: {percent} %"),
        TEXT,
        th.text,
        Align::Left,
    );
    let bar = R::new(body.x, body.y + 24.0, body.w, 6.0);
    out.round(bar, th.field, 3.0);
    if percent > 0 {
        out.round(R::new(bar.x, bar.y, (bar.w * f32::from(percent.min(100)) / 100.0).max(6.0), bar.h), th.chosen, 3.0);
    }
    let cancel = R::new(body.right() - 88.0, body.bottom() - 26.0, 88.0, 26.0);
    button(out, cancel, "Cancel", Action::DialogCancel, false, th);
}

/// A video under way.
pub(crate) struct Making {
    film: Arc<TimelapseFilm>,
}

impl Making {
    fn percent(&self) -> u8 {
        (u64::from(self.film.done()) * 100 / u64::from(self.film.frames().max(1))).min(100) as u8
    }
}

impl Ui {
    /// The canvas records as `mode` from now on; asked first when that lets a recording go.
    pub(super) fn record_as(&mut self, e: &mut Editor, mode: LapseMode) {
        if mode == LapseMode::Off && e.lapse().recording() && e.lapse().frames() > 0 {
            self.dialog = Some(Dialog::LapseOff(e.lapse().frames()));
        } else {
            e.record_lapse(mode);
        }
    }

    /// File › Timelapse › Record timelapse: on (GUESS: as "Prioritize quality", the list's first) or off.
    pub(super) fn toggle_lapse(&mut self, e: &mut Editor) {
        let on = e.lapse().recording();
        self.record_as(e, if on { LapseMode::Off } else { LapseMode::Quality });
    }

    /// File › Timelapse › Export timelapse: its dialog, once something was recorded.
    pub(super) fn ask_lapse_export(&mut self, e: &Editor) {
        let lapse = e.lapse();
        let (frames, shape) = (lapse.frames(), lapse.shape());
        self.dialog = Some(match shape.filter(|_| frames > 0 && self.lapse_making.is_none()) {
            Some(shape) => Dialog::LapseExport(LapseExport { choices: self.lapse_choices, frames, shape }),
            None if self.lapse_making.is_some() => Dialog::Message("A timelapse video is still being made.".to_owned()),
            None => Dialog::Message("Nothing is recorded yet: draw with Record timelapse on.".to_owned()),
        });
    }

    /// The export dialog's OK: the app asks where the video goes, then makes it
    /// (`Session::timelapse_begin`).
    pub(super) fn lapse_export_ok(&mut self, x: &LapseExport) {
        self.lapse_choices = x.choices;
        self.requests.push(UiRequest::ExportTimelapse { name: format!("{}.mp4", self.name) });
    }

    /// The video's frames are being asked for: how far it is shows, with Cancel.
    pub(crate) fn lapse_begins(&mut self, film: Arc<TimelapseFilm>) {
        self.lapse_making = Some(Making { film });
        self.dialog = Some(Dialog::LapseMaking(0));
        self.bump();
    }

    /// The video was written as `name`, or wasn't (`error`), or was stopped (nothing is said then).
    pub(crate) fn lapse_ends(&mut self, name: &str, error: Option<&str>) {
        let Some(m) = self.lapse_making.take() else { return };
        if matches!(self.dialog, Some(Dialog::LapseMaking(_))) {
            self.dialog = None;
        }
        self.bump();
        if m.film.stopped() {
            return;
        }
        let said = match error {
            None => format!("{name} is saved."),
            Some(why) => format!("The timelapse couldn't be saved: {why}"),
        };
        // (over a dialog opened meanwhile, which stays)
        if self.dialog.is_some() {
            self.tell_over(said);
        } else {
            self.dialog = Some(Dialog::Message(said));
        }
    }

    /// Cancel on the progress: the video isn't wanted any more.
    pub(super) fn lapse_stop(&mut self) {
        if let Some(m) = &self.lapse_making {
            m.film.stop();
        }
    }

    /// The progress as it is now.
    pub(super) fn collect_lapse(&mut self) {
        let Some(now) = self.lapse_making.as_ref().map(Making::percent) else { return };
        if let Some(Dialog::LapseMaking(shown)) = self.dialog.as_mut()
            && *shown != now
        {
            *shown = now;
            self.bump();
        }
    }

    /// One of the timelapse's dialogs as with something recorded: for the pictures drawn to be looked at
    /// (0 the export, 1 the progress, 2 the question before it is turned off).
    #[doc(hidden)]
    pub fn lapse_scene(&mut self, k: u8) {
        self.dialog = Some(match k {
            0 => Dialog::LapseExport(LapseExport { choices: Choices::default(), frames: 2480, shape: (1280, 905) }),
            1 => Dialog::LapseMaking(42),
            _ => Dialog::LapseOff(2480),
        });
    }

    /// Seconds until the progress is looked at again.
    pub(super) fn lapse_wake(&self) -> Option<f64> {
        self.lapse_making.is_some().then_some(0.1)
    }
}
