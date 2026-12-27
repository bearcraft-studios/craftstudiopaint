//! Layer › New Layer › Share › Foil layer: the window that shows the picture as a printed card with
//! its foil catching the light, tilting by itself or by a drag, over its colour and its finish. OK makes
//! the layer from the selection, or changes the one on top of everything.
//!
//! Read in the reference's public guide and seen in a recording of it: where the command is, that it
//! needs a selection, the names, the seven finishes and their order, Flat and the drawing colour to start
//! with, the picture over the two settings, that it tilts slowly by itself, turns by a drag and grows by
//! its edges, and that its colour goes through the colour settings dialog. GUESS (none of it measured):
//! the sizes, how far and how fast it tilts, that a drag's turn eases back once let go, and where OK and
//! Cancel stand. Ours: how the metal looks, the words when nothing is selected, and that the finish is
//! kept with the layer.

use std::sync::Arc;

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::LayerId;
use craftstudiopaint_engine::foil::{Card, Finish, MOST_TILT, Pose, Relief};
use parking_lot::Mutex;

use super::dialog::ColourTarget;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, Hit, SliderId, WindowEdge};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use super::{Dialog, Ui, dialog};
use crate::editor::{Editor, FoilPlace};

/// The finish's list (`ChoiceId::AdjustList`).
pub const FINISH_LIST: u8 = 0;
pub const TITLE: &str = "New foil layer";
/// Said when nothing is selected, and when the layer can't be changed.
pub const SELECT_FIRST: &str = "A foil layer goes where something is selected. Select an area, then try again.";
pub const LOCKED: &str = "This foil layer is locked, so it wasn't changed.";

/// The window's size to start with and its smallest, units.
pub const SIZE: (f32, f32) = (560.0, 540.0);
pub const LEAST: (f32, f32) = (320.0, 320.0);
/// How near an edge drags it, by a mouse and by a finger.
const EDGE: (f32, f32) = (6.0, 14.0);

/// The most pixels its picture is drawn at while it moves, and standing still.
const MOVING_PIXELS: f32 = 640_000.0;
const STILL_PIXELS: f32 = 1_600_000.0;
const LEAST_PIXELS: f32 = 40_000.0;
/// A picture that took longer makes the next ones smaller, milliseconds.
const SLOW_MS: f64 = 33.0;
/// Between two pictures of the tilt, seconds.
const EVERY: f64 = 1.0 / 30.0;
/// The tilt's furthest either way (radians) and how long it takes there and back (seconds), across and
/// down.
const SWAY: [(f32, f64); 2] = [(0.36, 7.0), (0.16, 11.0)];
/// How it stands where motion isn't wanted.
const STILL: (f32, f32) = (-0.2, 0.1);
/// How far a drag across the picture's shorter side turns it, radians, and how long its turn takes to
/// ease away to a third, seconds.
const TURN: f32 = 2.2;
const EASE: f64 = 1.2;

/// The window's settings: a new layer, or the one looked at again.
#[derive(Clone, Debug, PartialEq)]
pub struct FoilDialog {
    pub layer: Option<LayerId>,
    /// `0xRRGGBB`.
    pub colour: u32,
    pub finish: Finish,
    pub size: (f32, f32),
    /// Its picture (none: still being made).
    pub image: Option<(u64, u64)>,
}

impl FoilDialog {
    pub fn list(&self) -> (Vec<String>, Option<usize>) {
        (Finish::ALL.iter().map(|f| f.name().to_owned()).collect(), Some(self.finish.index()))
    }

    pub fn choose(&mut self, i: usize) {
        if let Some(f) = Finish::ALL.get(i) {
            self.finish = *f;
        }
    }
}

/// Where the window's parts stand in its body (under the title, inside its margin).
#[derive(Clone, Copy, Debug)]
pub struct Places {
    pub view: R,
    colour: R,
    finish: R,
    ok: R,
    cancel: R,
}

pub fn places(body: R) -> Places {
    let row = 26.0;
    let (buttons, rest) = body.split_bottom(row);
    let (form, rest) = rest.split_bottom(2.0 * row + 8.0 + 12.0);
    let (_, view) = rest.split_bottom(10.0);
    let w = 88.0;
    Places {
        view,
        colour: R::new(form.x, form.y, form.w, row),
        finish: R::new(form.x, form.y + row + 8.0, form.w, row),
        ok: R::new(buttons.right() - 2.0 * w - 8.0, buttons.y, w, row),
        cancel: R::new(buttons.right() - w, buttons.y, w, row),
    }
}

/// The body of the window at `r`, as every such dialog has it.
pub fn body(r: R) -> R {
    r.split_top(24.0).1.inset(14.0)
}

fn button(out: &mut Out, r: R, label: &str, action: Action, chosen: bool, th: &Theme) {
    out.round(r, if chosen { th.chosen } else { th.field }, 2.0);
    out.text(r, label, TEXT, th.text, Align::Centre);
    out.hit(r, Hit::Act(action));
}

pub fn draw(out: &mut Out, body: R, d: &FoilDialog, th: &Theme) {
    let p = places(body);
    out.rect(p.view, th.surround);
    match d.image {
        Some((id, v)) => out.image(p.view, id, v),
        None => out.text(p.view, "Preparing the picture...", TEXT, th.text_dim, Align::Centre),
    }
    out.hit(p.view, Hit::Slider(SliderId::FoilTurn));
    let words = 78.0;
    let beside = |r: R| R::new(r.x + words + 8.0, r.y, r.w - words - 8.0, r.h);
    out.text(R::new(p.colour.x, p.colour.y, words, p.colour.h), "Color:", TEXT, th.text, Align::Right);
    let swatch = beside(p.colour);
    let swatch = R::new(swatch.x, swatch.y, swatch.w.min(96.0), swatch.h);
    out.round(swatch, th.field, 2.0);
    out.rect(swatch.inset(3.0), d.colour);
    out.hit(swatch, Hit::Act(Action::FoilColour));
    out.text(R::new(p.finish.x, p.finish.y, words, p.finish.h), "Print style:", TEXT, th.text, Align::Right);
    let list = beside(p.finish);
    out.round(list, th.field, 2.0);
    out.text(R::new(list.x, list.y, list.w - 18.0, list.h), d.finish.name(), TEXT, th.text, Align::Centre);
    out.icon(R::new(list.right() - 20.0, list.y, 18.0, list.h), Icon::ChevronDown, 14.0, th.icon);
    out.hit(list, Hit::Choice(ChoiceId::AdjustList(FINISH_LIST)));
    button(out, p.ok, "OK", Action::DialogOk, true, th);
    button(out, p.cancel, "Cancel", Action::DialogCancel, false, th);
}

/// The edges the window at `r` grows by: which sides move (1 left, 2 right, 4 top, 8 foot).
fn edges(out: &mut Out, r: R, e: f32) {
    let c = 2.0 * e;
    for (at, sides) in [
        (R::new(r.x - e, r.y, e + 2.0, r.h), 1),
        (R::new(r.right() - 2.0, r.y, e + 2.0, r.h), 2),
        (R::new(r.x, r.y - e, r.w, e + 2.0), 4),
        (R::new(r.x, r.bottom() - 2.0, r.w, e + 2.0), 8),
        (R::new(r.x - e, r.y - e, c, c), 5),
        (R::new(r.right() - e, r.y - e, c, c), 6),
        (R::new(r.x - e, r.bottom() - e, c, c), 9),
        (R::new(r.right() - e, r.bottom() - e, c, c), 10),
    ] {
        out.hit(at, Hit::Slider(SliderId::FoilEdge(sides)));
    }
}

/// The way sides `k` of the window are dragged, for the pointer's shape.
pub(super) fn edge_of(k: u8) -> WindowEdge {
    match k {
        1 => WindowEdge::West,
        2 => WindowEdge::East,
        4 => WindowEdge::North,
        5 => WindowEdge::NorthWest,
        6 => WindowEdge::NorthEast,
        9 => WindowEdge::SouthWest,
        10 => WindowEdge::SouthEast,
        _ => WindowEdge::South,
    }
}

/// What the window's picture is drawn from.
#[derive(Clone, Debug)]
pub(super) struct Shot {
    card: Arc<Card>,
    relief: Arc<Relief>,
    colour: Rgba,
    yaw: f32,
    pitch: f32,
}

impl Shot {
    pub fn draw(&self, width: u32, height: u32) -> Vec<u8> {
        self.card.draw(&self.relief, self.colour, Pose { width, height, yaw: self.yaw, pitch: self.pitch })
    }
}

/// What a card is made from: the document's change, the layer, about how many dots its longer side has.
type Key = (u64, Option<LayerId>, u32);

/// The card being tilted.
#[derive(Default)]
pub(super) struct FoilView {
    /// The window's size as last left (none: never changed).
    size: Option<(f32, f32)>,
    /// The system asks for less motion: it tilts by a drag alone.
    pub still: bool,
    card: Option<(Key, Arc<Card>)>,
    /// Being made, and where it is put when it is.
    working: Option<(Key, Arc<Mutex<Option<Card>>>)>,
    relief: Option<(Finish, Arc<Relief>)>,
    /// How long it has been tilting, seconds, and what a drag turned it by, across and down.
    at: f64,
    turned: (f32, f32),
    /// The clock at the last tilt, when the next is due, and how late they come on this machine.
    last: Option<f64>,
    due: f64,
    late: f64,
    /// The most pixels it is drawn at while it moves (none yet: [`MOVING_PIXELS`]).
    most: Option<f32>,
    /// The picture's version, and what it was drawn from.
    version: u64,
    drawn: Option<(f32, f32, u32, Finish, Key)>,
}

impl FoilView {
    /// Without a card, for the next window: what it learnt of the machine stays, and its pictures'
    /// versions go on (an app keeps a picture by its version).
    fn emptied(&self) -> FoilView {
        FoilView { size: self.size, still: self.still, most: self.most, version: self.version, ..FoilView::default() }
    }

    /// How the card stands now.
    fn pose(&self) -> (f32, f32) {
        let (yaw, pitch) = if self.still {
            STILL
        } else {
            let wave = |(most, takes): (f32, f64), from: f64| {
                most * (std::f64::consts::TAU * self.at / takes + from).sin() as f32
            };
            (wave(SWAY[0], 0.0), wave(SWAY[1], 1.0))
        };
        let within = |v: f32| v.clamp(-MOST_TILT, MOST_TILT);
        (within(yaw + self.turned.0), within(pitch + self.turned.1))
    }

    /// The card for `key`: asked for when it isn't there yet, one at a time, in a thread of its own.
    fn follow(&mut self, e: &Editor, key: Key, held: bool) {
        let have = self.card.as_ref().map(|c| c.0);
        // (while the window is being dragged larger the one there does)
        if have == Some(key) || self.working.is_some() || (held && have.is_some()) {
            return;
        }
        let Some(stamp) = e.foil_stamp(key.1) else { return };
        let place = Arc::new(Mutex::new(None));
        let (doc, to) = (e.document().clone(), place.clone());
        let work = move || {
            let card = Card::new(&doc, &stamp, key.2);
            *to.lock() = Some(card);
        };
        match std::thread::Builder::new().name("foil".into()).spawn(work) {
            Ok(_) => self.working = Some((key, place)),
            Err(e) => log::warn!("the foil picture's thread: {e}"),
        }
    }

    /// Takes in a card made since; true when one was.
    fn collect(&mut self) -> bool {
        let Some((key, place)) = self.working.take() else { return false };
        let made = place.lock().take();
        match made {
            Some(card) => {
                self.card = Some((key, Arc::new(card)));
                self.relief = None;
                self.drawn = None;
                true
            }
            // (a thread that fell over leaves its place empty and to us alone)
            None if Arc::strong_count(&place) > 1 => {
                self.working = Some((key, place));
                false
            }
            None => {
                log::warn!("the foil's picture couldn't be made");
                false
            }
        }
    }

    /// The picture of `d` as it stands now, and its version.
    fn shot(&mut self, d: &FoilDialog) -> Option<(Shot, u64)> {
        let (key, card) = self.card.clone()?;
        let relief = match &self.relief {
            Some((f, r)) if *f == d.finish => r.clone(),
            _ => {
                let r = Arc::new(card.relief(d.finish));
                self.relief = Some((d.finish, r.clone()));
                r
            }
        };
        let (yaw, pitch) = self.pose();
        let from = (yaw, pitch, d.colour, d.finish, key);
        if self.drawn != Some(from) {
            self.drawn = Some(from);
            self.version += 1;
        }
        Some((Shot { card, relief, colour: Rgba::from_rgb_hex(d.colour), yaw, pitch }, self.version))
    }
}

/// The foil window itself, or under the colour settings dialog it opened.
fn window(d: &Option<Dialog>) -> Option<&FoilDialog> {
    match d {
        Some(Dialog::Foil(d)) => Some(d),
        Some(Dialog::ColourPick(c)) => match c.back.as_deref() {
            Some(Dialog::Foil(d)) => Some(d),
            _ => None,
        },
        _ => None,
    }
}

impl Ui {
    /// Layer › New Layer › Share › Foil layer.
    pub(super) fn open_foil(&mut self, e: &Editor) {
        let (layer, colour, finish) = match e.foil_place() {
            FoilPlace::NothingSelected => {
                self.dialog = Some(Dialog::Message(SELECT_FIRST.to_owned()));
                return;
            }
            FoilPlace::New => (None, e.colour().rgb_hex(), Finish::default()),
            FoilPlace::Again(id) => {
                let l = e.foil_layer();
                let colour = l.map_or(0, |l| l.fill.rgb_hex());
                (Some(id), colour, l.and_then(|l| l.foil).unwrap_or_default())
            }
        };
        let size = self.foil.size.unwrap_or(SIZE);
        self.foil = self.foil.emptied();
        self.dialog = Some(Dialog::Foil(FoilDialog { layer, colour, finish, size, image: None }));
    }

    /// The window's colour: the colour settings dialog, the window back when it closes.
    pub(super) fn foil_colour(&mut self) {
        if let Some(Dialog::Foil(d)) = &self.dialog {
            let start = d.colour;
            let back = self.dialog.take().map(Box::new);
            let pick = dialog::ColourPick::new(start, ColourTarget::Foil, back);
            self.dialog = Some(Dialog::ColourPick(Box::new(pick)));
        }
    }

    pub(super) fn foil_ok(&mut self, e: &mut Editor, d: &FoilDialog) {
        let colour = Rgba::from_rgb_hex(d.colour);
        match d.layer {
            None => {
                e.add_foil_layer(colour, d.finish);
            }
            Some(id) => {
                let l = e.document().layer(id);
                let same = l.is_some_and(|l| l.fill.rgb_hex() == d.colour && l.foil == Some(d.finish));
                if !same && !e.set_foil(id, colour, d.finish) {
                    self.dialog = Some(Dialog::Message(LOCKED.to_owned()));
                }
            }
        }
    }

    /// The window's picture asked for, for the frame being laid out.
    pub(super) fn foil_picture(&mut self, e: &Editor, d: &mut FoilDialog, view: R) {
        let dots = (view.w.max(view.h) * self.density).max(1.0);
        // (in steps, so that a window dragged a little larger does with the card there)
        let side = (dots as u32).clamp(1, 1920).next_multiple_of(256);
        let held = self.press.is_some_and(|p| matches!(p.hit, Hit::Slider(SliderId::FoilEdge(_))));
        self.foil.follow(e, (e.edits(), d.layer, side), held);
        let moves = !self.foil.still || self.foil_held();
        let most = if moves { self.foil.most.unwrap_or(MOVING_PIXELS) } else { STILL_PIXELS };
        let pixels = view.w * view.h * self.density * self.density;
        let density = self.density * (most / pixels.max(1.0)).sqrt().min(1.0);
        let Some((shot, version)) = self.foil.shot(d) else { return };
        let id = super::images::FOIL_PREVIEW;
        d.image = Some((id, self.images.want(id, view.w, view.h, density, version, 0.0)));
        self.images.set_foil(Some(shot));
    }

    /// The window's edges, over its other parts (a phone's fills the screen: none).
    pub(super) fn foil_edges(&self, out: &mut Out, r: R) {
        if !self.on_phone() {
            edges(out, r, if self.desktop { EDGE.0 } else { EDGE.1 });
        }
    }

    /// Its picture is held by a drag.
    fn foil_held(&self) -> bool {
        self.press.is_some_and(|p| p.hit == Hit::Slider(SliderId::FoilTurn))
    }

    /// The picture turned by a drag of `dx`, `dy` units.
    pub(super) fn foil_turn(&mut self, dx: f32, dy: f32, view: R) {
        let k = TURN / view.w.min(view.h).max(1.0);
        let within = |v: f32| v.clamp(-2.0 * MOST_TILT, 2.0 * MOST_TILT);
        let t = self.foil.turned;
        self.foil.turned = (within(t.0 + dx * k), within(t.1 + dy * k));
    }

    /// The window dragged by its sides `k` (see [`edges`]): it stays in the middle, so both sides move.
    pub(super) fn foil_resize(&mut self, k: u8, dx: f32, dy: f32) {
        let a = self.area;
        let Some(Dialog::Foil(d)) = self.dialog.as_mut() else { return };
        let way = |less: u8, more: u8| match k {
            _ if k & more != 0 => 2.0,
            _ if k & less != 0 => -2.0,
            _ => 0.0,
        };
        let within = |v: f32, least: f32, most: f32| v.min(most).max(least.min(most));
        // (one opened larger than its window is as large as that)
        let (w, h) = (d.size.0.min(a.w), d.size.1.min(a.h));
        d.size = (within(w + dx * way(1, 2), LEAST.0, a.w), within(h + dy * way(4, 8), LEAST.1, a.h));
        self.foil.size = Some(d.size);
    }

    /// A phone's window fills its screen, `a` all of it.
    pub(super) fn foil_fit(&mut self, a: R) {
        if let Some(Dialog::Foil(d)) = self.dialog.as_mut() {
            d.size = (a.w, a.h);
        }
    }

    /// The tilt as the clock says, and a card made meanwhile taken in; all let go once the window is
    /// closed.
    pub(super) fn foil_clock(&mut self, now: f64) {
        if window(&self.dialog).is_none() {
            if self.foil.card.is_some() || self.foil.working.is_some() {
                self.foil = self.foil.emptied();
                self.images.set_foil(None);
            }
            return;
        }
        if self.foil.collect() {
            self.bump();
        }
        if !matches!(self.dialog, Some(Dialog::Foil(_))) || self.foil.card.is_none() || self.foil.still {
            self.foil.last = None;
            return;
        }
        let Some(last) = self.foil.last else {
            (self.foil.last, self.foil.due) = (Some(now), now + EVERY);
            return;
        };
        if now < self.foil.due {
            return;
        }
        let took = self.images.foil_took();
        if took > SLOW_MS && !self.foil_held() {
            let (w, h) = self.images.wanted_size(super::images::FOIL_PREVIEW).unwrap_or((1, 1));
            self.foil.most = Some((w as f32 * h as f32 * (SLOW_MS / took) as f32).max(LEAST_PIXELS));
            self.images.forget_foil_took();
        }
        // on a machine that can't keep up (no graphics card, say) at most half its time goes into this
        self.foil.late = (self.foil.late * 0.7 + (now - self.foil.due) * 0.3).clamp(0.0, 0.5);
        let dt = (now - last).clamp(0.0, 0.25);
        if !self.foil_held() {
            self.foil.at += dt;
            let left = (-dt / EASE).exp() as f32;
            self.foil.turned = (self.foil.turned.0 * left, self.foil.turned.1 * left);
            self.bump();
        }
        let wait = EVERY.max(took.min(500.0) * 0.003).max(self.foil.late * 2.0);
        (self.foil.last, self.foil.due) = (Some(now), now + wait);
    }

    /// Seconds until the window's picture changes on its own.
    pub(super) fn foil_wake(&self, now: f64) -> Option<f64> {
        window(&self.dialog)?;
        if self.foil.working.is_some() {
            return Some(EVERY);
        }
        if self.foil.still || self.foil.card.is_none() || !matches!(self.dialog, Some(Dialog::Foil(_))) {
            return None;
        }
        Some(self.foil.last.map_or(0.005, |_| (self.foil.due - now).clamp(0.005, 1.0)))
    }

    /// Whether the system asks for less motion.
    pub fn set_reduce_motion(&mut self, on: bool) {
        if self.foil.still != on {
            self.foil.still = on;
            self.bump();
        }
    }

    #[cfg(test)]
    pub(super) fn foil_ready(&self) -> bool {
        self.foil.card.is_some() && self.foil.working.is_none()
    }

    #[cfg(test)]
    pub(super) fn foil_pose(&self) -> (f32, f32) {
        self.foil.pose()
    }

    /// The window as opened from a drawing, finish `k` of the list, tilted by `turn`: for the pictures
    /// drawn to be looked at. Waits for its picture.
    #[doc(hidden)]
    pub fn foil_scene(&mut self, e: &Editor, colour: u32, k: usize, turn: (f32, f32)) {
        self.open_foil(e);
        self.foil.still = true;
        self.foil.turned = (turn.0 - STILL.0, turn.1 - STILL.1);
        if let Some(Dialog::Foil(d)) = self.dialog.as_mut() {
            d.colour = colour;
            d.choose(k);
        }
        for _ in 0..2000 {
            self.refresh_dialog_scale();
            if let Some(Dialog::Foil(mut d)) = self.dialog.clone() {
                let r = Dialog::Foil(d.clone()).rect_in(self.area, self.dialog_lift());
                self.foil_picture(e, &mut d, places(body(r)).view);
            }
            if self.foil.card.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.foil.collect();
        }
        self.bump();
    }
}
