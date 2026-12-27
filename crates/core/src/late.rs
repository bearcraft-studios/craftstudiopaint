//! What the interface's thread leaves to the render thread, so that the pen never waits for the canvas
//! (Android, the iPad).
//!
//! A frame of the canvas is painted with the session held: with a large brush that takes a tenth of a
//! second and more. The pen's samples come on the interface's thread; told to the session at once they
//! would wait for that frame, and the thread with them: nothing on the screen answers meanwhile, and the
//! samples behind them come late. So while a frame is painted they are left here, with the time they came,
//! and the render thread takes them in, in their order, as soon as it is done. A stroke's lift is always
//! left to it: the stroke's last paint is laid then. While its brush is behind the pen (a frame left some of
//! its dabs to the next) the lift waits, and what came after it: the frames go on laying the paint, a part each.
//!
//! The interface asked for meanwhile is made there too ([`Session::show_interface`]).
//!
//! Whoever else asks for the session waits, and what was left is taken in before it answers.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::MutexGuard;

use crate::applog::stall::At;
use crate::{Phase, PointerEvent, PointerReport, Session, Shared, State};

/// How long the render thread has to take up what was left, seconds: past it whoever comes next does.
const LONGEST: f64 = 1.0;
/// How long the session is asked for before it is looked again whether a frame is being painted by now.
const LOOK_AGAIN: Duration = Duration::from_millis(1);

#[derive(Default)]
pub(crate) struct Late {
    /// The render thread runs, and looks here between two frames.
    taken_up: bool,
    /// It is at work with the session held.
    busy: bool,
    /// The pointers' events left, each with when it came (the session's clock).
    events: Vec<(PointerEvent, f64)>,
    /// When the first of them did, or the render thread last looked at them.
    since: f64,
    /// What the interface showed as the render thread's work began (see [`Session::ui_revision`]).
    revision: u64,
    /// The interface was asked for; and as it was made then.
    #[cfg(feature = "paint")]
    wanted: bool,
    #[cfg(feature = "paint")]
    made: Option<crate::paint::over::ShownInterface>,
}

impl Late {
    /// Whether what comes at `now` is to be left.
    fn leaves(&self, now: f64) -> bool {
        self.taken_up && (self.busy || (!self.events.is_empty() && now - self.since < LONGEST))
    }

    /// How many of the events are to be taken in next, all at once: those up to a lift, then that by itself; none
    /// when a lift is next while the stroke is `behind`.
    fn due(&self, behind: bool) -> usize {
        let lift = self.events.iter().position(|(e, _)| matches!(e.phase, Phase::Up | Phase::Cancel));
        match lift {
            Some(0) => usize::from(!behind),
            Some(n) => n,
            None => self.events.len(),
        }
    }

    /// Leaves `events`, which came at `now`. True: one came down or lifted, so that the interface is to be
    /// read again.
    fn leave(&mut self, events: &[PointerEvent], now: f64) -> bool {
        if self.events.is_empty() {
            self.since = now;
        }
        self.events.extend(events.iter().map(|e| (*e, now)));
        let turns = events.iter().any(|e| e.phase != Phase::Move);
        #[cfg(feature = "paint")]
        if turns {
            // (made before them)
            self.made = None;
        }
        turns
    }
}

impl Shared {
    /// The session's state; while it isn't free, a stall's line says that the thread waits, and for what.
    pub(crate) fn lock(&self) -> MutexGuard<'_, State> {
        if let Some(st) = self.state.try_lock() {
            return st;
        }
        let _at = self.place.at(self.waits_for());
        self.state.lock()
    }

    fn waits_for(&self) -> At {
        if self.late.lock().busy { At::Frame } else { At::Held }
    }

    /// The state, or none while the render thread is at work with it: then what is asked for is left.
    fn lock_unless(&self, left: impl Fn() -> bool) -> Option<MutexGuard<'_, State>> {
        let mut waits = None;
        loop {
            if left() {
                return None;
            }
            // (it may have been free a moment ago and be painted with by now)
            if let Some(st) = self.state.try_lock_for(LOOK_AGAIN) {
                return Some(st);
            }
            waits.get_or_insert_with(|| self.place.at(At::Held));
        }
    }

    /// Takes in all that was left, before anything else is done with `st`.
    pub(crate) fn take_late(self: &Arc<Self>, st: &mut State) {
        let events = std::mem::take(&mut self.late.lock().events);
        self.take(st, events);
    }

    /// Takes in what was left but for a lift that waits, and what is behind it: enough for who only looks
    /// something up.
    pub(crate) fn take_due(self: &Arc<Self>, st: &mut State) {
        loop {
            let events: Vec<_> = {
                let mut late = self.late.lock();
                let due = late.due(st.editor.stroke_is_behind());
                late.events.drain(..due).collect()
            };
            if events.is_empty() {
                return;
            }
            self.take(st, events);
        }
    }

    fn take(self: &Arc<Self>, st: &mut State, events: Vec<(PointerEvent, f64)>) {
        if events.is_empty() {
            return;
        }
        self.looked_after(st, |st| {
            for (ev, came) in events {
                self.take_pointer(st, ev, came);
            }
            let now = self.now();
            st.reported(now);
        });
    }

    /// The render thread, between two frames: takes in what was left, and makes the interface when that was
    /// asked for meanwhile (not while a lift waits: it would show the stroke still under way). What comes until
    /// it is done is left as well.
    #[cfg_attr(not(any(test, target_os = "android", target_os = "ios")), allow(dead_code))]
    pub(crate) fn take_up(self: &Arc<Self>, st: &mut State) {
        loop {
            {
                let mut late = self.late.lock();
                (late.taken_up, late.since) = (true, self.now());
                #[cfg(feature = "paint")]
                let wanted = late.wanted && late.events.is_empty();
                #[cfg(not(feature = "paint"))]
                let wanted = false;
                late.busy = wanted || late.due(st.editor.stroke_is_behind()) > 0;
                if !late.busy {
                    return;
                }
                late.revision = st.ui.shown_revision(&st.editor, &st.touches);
            }
            self.take_due(st);
            #[cfg(feature = "paint")]
            if self.takes_wanted() {
                let made = self.interface_read(st, self.now());
                self.late.lock().made = Some(made);
            }
        }
    }

    /// Whether the interface was asked for and nothing is left that it should show; asked for no more then.
    #[cfg(feature = "paint")]
    fn takes_wanted(&self) -> bool {
        let mut late = self.late.lock();
        late.events.is_empty() && std::mem::take(&mut late.wanted)
    }

    /// The render thread paints a frame with `st` from here on, until [`Shared::painted`].
    #[cfg_attr(not(any(test, target_os = "android", target_os = "ios")), allow(dead_code))]
    pub(crate) fn paints(&self, st: &State) {
        let mut late = self.late.lock();
        late.busy = true;
        late.revision = st.ui.shown_revision(&st.editor, &st.touches);
    }

    /// The frame is painted (call with the state still held).
    #[cfg_attr(not(any(test, target_os = "android", target_os = "ios")), allow(dead_code))]
    pub(crate) fn painted(&self) {
        self.late.lock().busy = false;
    }

    /// The render thread ends, or has no device to draw with for now: nothing is left to it from here on.
    #[cfg_attr(not(any(test, target_os = "android", target_os = "ios")), allow(dead_code))]
    pub(crate) fn takes_no_more(self: &Arc<Self>) {
        let mut st = self.state.lock();
        {
            let mut late = self.late.lock();
            (late.taken_up, late.busy) = (false, false);
            #[cfg(feature = "paint")]
            {
                late.wanted = false;
            }
        }
        self.take_late(&mut st);
    }

    /// Whether the render thread runs: its frames flush the editor.
    fn drawn_elsewhere(&self) -> bool {
        self.late.lock().taken_up
    }

    /// The canvas's picture worked out for the interface that shows it small. While paint is being laid the
    /// frames see to that, and the interface shows it once it is over.
    pub(crate) fn flush_for_interface(&self, st: &mut State) {
        if !(st.editor.paint_waits() && self.drawn_elsewhere()) {
            st.editor.flush();
        }
    }

    /// The state changed otherwise than by what was left: the interface as made before no longer stands.
    pub(crate) fn made_no_more(&self) {
        #[cfg(feature = "paint")]
        {
            self.late.lock().made = None;
        }
    }
}

impl Session {
    /// See [`Session::pointer_report`], the samples as events made at `now` at the latest.
    pub(crate) fn report(&self, events: impl Iterator<Item = PointerEvent>, now: f64) -> PointerReport {
        let shared = &self.shared;
        let _at = shared.place.at(At::Pointers);
        let events: Vec<PointerEvent> = events.collect();
        let left = |events: &[PointerEvent]| {
            let mut late = shared.late.lock();
            late.leaves(now).then(|| PointerReport {
                read: late.leave(events, now),
                revision: late.revision,
                wake_after: -1.0,
            })
        };
        let told = std::cell::Cell::new(None);
        let st = shared.lock_unless(|| {
            told.set(left(&events));
            told.get().is_some()
        });
        let Some(mut st) = st else {
            return told.get().unwrap_or(PointerReport { revision: 0, read: true, wake_after: -1.0 });
        };
        #[cfg(test)]
        st.counted();
        shared.take_late(&mut st);
        if events.iter().any(|e| e.phase != Phase::Move) {
            shared.made_no_more();
        }
        shared.looked_after(&mut st, |st| {
            let mut rest = events.as_slice();
            while let [ev, after @ ..] = rest {
                // the end of what paints: its last paint is laid then
                if matches!(ev.phase, Phase::Up | Phase::Cancel) && st.editor.paint_waits() {
                    let mut late = shared.late.lock();
                    if late.taken_up {
                        late.leave(rest, now);
                        late.revision = st.ui.shown_revision(&st.editor, &st.touches);
                        break;
                    }
                }
                shared.take_pointer(st, *ev, now);
                rest = after;
            }
            let told = st.reported(now);
            PointerReport { read: told.read || !rest.is_empty(), ..told }
        })
    }
}

#[cfg(feature = "paint")]
impl Shared {
    /// The interface as it is now, handed to the render thread to paint, and what of it is the app's own to
    /// show.
    fn interface_read(&self, st: &mut State, began: f64) -> crate::paint::over::ShownInterface {
        let frame = self.frame_read(st, began);
        let shown = crate::paint::over::ShownInterface {
            field: frame.field.clone(),
            navigation_bar: frame.navigation_bar,
            light: st.ui.theme() == crate::ui::ThemeKind::Light,
            later: false,
            revision: st.ui.shown_revision(&st.editor, &st.touches),
            asks: st.ui.asks(),
            wake_after: st.wakes_after(self.now()),
        };
        st.shown.show(Arc::new(frame));
        shown
    }
}

#[cfg(feature = "paint")]
#[uniffi::export]
impl Session {
    /// Has the interface as it is now painted over the canvas in the window drawn into (the iPad's
    /// app, which leaves its painting to the core), and says what of it is the app's own to show. While a
    /// frame of the canvas is being painted it isn't waited for: the answer is `later` then, the interface is
    /// made as soon as that is done, and the app asks again with the screen's next frame.
    pub fn show_interface(&self) -> crate::paint::over::ShownInterface {
        let shared = &self.shared;
        let _at = shared.place.at(At::Interface);
        let began = shared.now();
        let made = std::cell::RefCell::new(None);
        let st = shared.lock_unless(|| {
            let mut late = shared.late.lock();
            if let Some(m) = late.made.take() {
                late.wanted = false;
                *made.borrow_mut() = Some(m);
                return true;
            }
            let leaves = late.leaves(shared.now());
            late.wanted = leaves;
            leaves
        });
        let Some(mut st) = st else {
            return made.take().unwrap_or(crate::paint::over::ShownInterface::LATER);
        };
        #[cfg(test)]
        st.counted();
        shared.take_late(&mut st);
        let shown = shared.looked_after(&mut st, |st| {
            st.ui.mark_unread();
            shared.interface_read(st, began)
        });
        drop(st);
        shared.wake.notify_all();
        shown
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;
    use crate::PointerKind;

    /// A session with a pen of `size` px in hand, a canvas of 600 x 400 one to one in the window.
    fn app(size: f32) -> Arc<Session> {
        let s = Session::with_canvas(600, 400, 72);
        s.set_viewport(1600.0, 1000.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        s.with_editor(|e| {
            e.select_tool_named("Pen");
            e.set_brush_size(size);
        });
        s.ui_frame();
        s
    }

    /// A stroke's events across the canvas, a sample each 1/240 s.
    fn stroke(s: &Session, id: u64) -> Vec<PointerEvent> {
        let m = s.view_map();
        let at = |x: f32, y: f32| (x * m[0] + m[4], y * m[3] + m[5]);
        let phase = |i: i32| match i {
            0 => Phase::Down,
            20 => Phase::Up,
            _ => Phase::Move,
        };
        let event = |i: i32| {
            let (x, y) = at(150.0 + 15.0 * i as f32, 200.0 + 40.0 * (i as f32 / 4.0).sin());
            PointerEvent::new(id, phase(i), PointerKind::Pen, x, y, 0.7, 0.0, 100.0 + f64::from(i) / 240.0)
        };
        (0..=20).map(event).collect()
    }

    /// A frame as the render thread makes it, `meanwhile` done on the interface's thread while it is painted:
    /// what that gives, which must not wait for the frame.
    fn frame<T: Send + 'static>(s: &Arc<Session>, meanwhile: impl FnOnce(&Session) -> T + Send + 'static) -> T {
        let mut st = s.shared.state.lock();
        s.shared.take_up(&mut st);
        s.shared.paints(&st);
        st.editor.flush();
        let (told, tells) = channel();
        let interface = Arc::clone(s);
        std::thread::spawn(move || told.send(meanwhile(&interface)));
        let got = tells.recv_timeout(Duration::from_secs(20)).expect("the interface waited for the frame");
        s.shared.painted();
        got
    }

    fn report(s: &Session, events: &[PointerEvent]) -> PointerReport {
        s.report(events.iter().copied(), s.now())
    }

    fn pixels(s: &Session) -> craftstudiopaint_engine::raster::Raster {
        s.with_editor(|e| {
            e.flush();
            e.document().layer(e.layer()).unwrap().pixels.clone()
        })
    }

    /// Whether a stroke is under way, nothing else done to the session.
    fn stroking(s: &Session) -> bool {
        s.shared.state.lock().editor.stroking()
    }

    #[test]
    fn what_comes_while_a_frame_is_painted_waits_for_nothing_and_loses_nothing() {
        let (a, b) = (app(12.0), app(12.0));
        let events = stroke(&a, 1);
        let part = |r: std::ops::Range<usize>| events[r].to_vec();
        let given = |r: std::ops::Range<usize>| {
            let some = part(r);
            move |s: &Session| report(s, &some)
        };
        // the press and a few moves: left, the interface to be read again for the press alone
        assert!(frame(&a, given(0..4)).read);
        assert!(!stroking(&a));
        // taken in by the next frame, which more come during
        assert!(!frame(&a, given(4..9)).read);
        assert!(stroking(&a));
        // between two frames: behind those still left, not before them
        report(&a, &events[9..12]);
        assert_eq!(a.shared.late.lock().events.len(), 8);
        frame(&a, |_| ());
        // nothing left, no frame painted: taken in at once
        report(&a, &events[12..15]);
        assert_eq!(a.shared.late.lock().events.len(), 0);
        assert!(frame(&a, given(15..21)).read);
        frame(&a, |_| ());
        assert!(!stroking(&a));
        // the very stroke of a session told each at once
        for ev in stroke(&b, 1) {
            b.pointer(ev);
        }
        assert!(pixels(&a) == pixels(&b) && !pixels(&a).painted_bounds().is_empty());
        assert_eq!(a.with_editor(|e| e.history_done()), b.with_editor(|e| e.history_done()));
    }

    #[test]
    fn a_strokes_end_is_the_render_threads_and_whoever_else_asks_finds_it_done() {
        let s = app(12.0);
        let (events, next) = (stroke(&s, 1), stroke(&s, 2));
        // no render thread (the window is away): done at once
        report(&s, &events);
        assert!(!stroking(&s));
        s.undo();
        frame(&s, |_| ());
        report(&s, &events[..20]);
        assert!(stroking(&s));
        // the lift, no frame being painted: left all the same, and the next stroke's press behind it
        assert!(report(&s, &events[20..]).read);
        assert!(stroking(&s));
        report(&s, &next[..3]);
        assert_eq!(s.shared.late.lock().events.len(), 4);
        // an undo asked for then takes them in first
        assert!(s.with_editor(|e| e.stroking() && e.can_undo()));
        // and as the render thread ends, what is left is done too
        report(&s, &next[3..]);
        assert!(stroking(&s));
        s.shared.takes_no_more();
        assert!(!stroking(&s));
        assert_eq!(s.with_editor(|e| e.history_done()), 2);
    }

    #[test]
    fn a_lift_waits_while_the_brush_is_behind_and_the_frames_go_on() {
        let s = app(12.0);
        let (events, next) = (stroke(&s, 1), stroke(&s, 2));
        frame(&s, |_| ());
        // (its brush so slow that a frame lays one dab)
        let slow = || s.shared.state.lock().editor.flush_within(Duration::ZERO);
        let left = || s.shared.late.lock().events.len();
        let take_up = || s.shared.take_up(&mut s.shared.state.lock());
        report(&s, &events[..12]);
        slow();
        report(&s, &events[12..]);
        report(&s, &next[..4]);
        assert_eq!(left(), 5);
        // the lift waits, and all behind it, also when somebody only looks something up
        take_up();
        s.ui_wake_after();
        assert_eq!((left(), stroking(&s), s.shared.late.lock().busy), (5, true, false));
        assert!(s.shared.late.lock().leaves(s.now()));
        #[cfg(feature = "paint")]
        {
            // the interface as it was before the lift isn't handed over
            assert!(s.show_interface().later);
            take_up();
            assert!(s.shared.late.lock().made.is_none() && left() == 5);
        }
        // the frames have caught up: in it goes, and the next stroke's beginning after it
        while s.shared.state.lock().editor.flush_frame() {}
        take_up();
        assert_eq!((left(), stroking(&s)), (0, true));
        #[cfg(feature = "paint")]
        assert!(s.shared.late.lock().made.is_some());
        assert_eq!(s.shared.state.lock().editor.history_done(), 1);
        // whoever changes something has the lift in first, however far behind the brush is
        report(&s, &next[4..12]);
        slow();
        report(&s, &next[12..]);
        take_up();
        assert_eq!(left(), 1);
        assert_eq!(s.with_editor(|e| (e.stroking(), e.history_done())), (false, 2));
    }

    #[test]
    fn what_was_left_too_long_is_taken_in_by_who_comes_next() {
        let ev = PointerEvent::new(1, Phase::Move, PointerKind::Pen, 1.0, 1.0, 1.0, 0.0, 0.0);
        let mut late = Late { taken_up: true, ..Late::default() };
        assert!(!late.leaves(5.0));
        assert!(!late.leave(&[ev], 5.0) && late.leave(&[PointerEvent { phase: Phase::Up, ..ev }], 5.9));
        assert!(late.leaves(5.95) && !late.leaves(5.0 + LONGEST));
        // while it is at work it will get to them
        late.busy = true;
        assert!(late.leaves(60.0));
        late.taken_up = false;
        assert!(!late.leaves(5.0));
        // a lift goes in by itself, after what came before it, and not while the stroke is behind
        assert_eq!((late.due(false), late.due(true)), (1, 1));
        late.events.remove(0);
        assert_eq!((late.due(false), late.due(true)), (1, 0));
        late.events.clear();
        late.leave(&[ev, ev], 5.0);
        assert_eq!((late.due(false), late.due(true)), (2, 2));
    }

    #[test]
    fn the_pens_moves_lay_no_paint_themselves() {
        // a large blending brush: its dabs are the frames' to lay
        let s = app(12.0);
        s.with_editor(|e| {
            e.select_tool_named("Blend");
            e.set_brush_size(300.0);
        });
        frame(&s, |_| ());
        let events = stroke(&s, 1);
        report(&s, &events[..1]);
        let waiting = || s.shared.state.lock().editor.dabs_waiting();
        let mut before = waiting();
        for some in events[1..20].chunks(4) {
            report(&s, some);
            assert!(waiting() >= before);
            before = waiting();
        }
        assert!(before > 1, "{before}");
        // nor does the interface read meanwhile
        s.ui_frame();
        assert_eq!(waiting(), before);
        frame(&s, |_| ());
        assert_eq!(waiting(), 0);
    }

    #[test]
    fn a_gradient_dragged_is_the_frames_to_draw_and_its_lift_the_render_threads() {
        use craftstudiopaint_engine::optools::OpSettings;
        for new_layer in [false, true] {
            let s = app(12.0);
            s.with_ui(|_, e, t| {
                t.mode = crate::touch::ToolMode::Draw;
                assert!(e.select_tool_named("Gradient"));
                if let Some(OpSettings::Gradient(g)) = e.tools_mut().op_mut() {
                    g.new_layer = new_layer;
                }
            });
            frame(&s, |_| ());
            let (steps, layers) = s.with_editor(|e| (e.history_done(), e.document().all().len()));
            let m = s.view_map();
            let event = |phase, k: usize| {
                let (x, y) = ((60.0 + 40.0 * k as f32) * m[0] + m[4], (50.0 + 30.0 * k as f32) * m[3] + m[5]);
                PointerEvent::new(7, phase, PointerKind::Pen, x, y, 0.7, 0.0, 100.0 + k as f64 / 240.0)
            };
            // what the canvas's layers hold
            let stamps = |s: &Session| -> Vec<u64> {
                let st = s.shared.state.lock();
                st.editor.document().all().iter().map(|l| l.pixels.stamp()).collect()
            };
            report(&s, &[event(Phase::Down, 0), event(Phase::Move, 1)]);
            let was = stamps(&s);
            assert_eq!(was.len(), layers + usize::from(new_layer), "its layer is in the list at once");
            for k in 2..=6 {
                report(&s, &[event(Phase::Move, k)]);
            }
            // neither the moves nor the interface read meanwhile draw it
            s.ui_frame();
            assert!(s.shared.state.lock().editor.paint_waits());
            assert_eq!(stamps(&s), was);
            frame(&s, |_| ());
            assert_ne!(stamps(&s), was);
            // the lift, the whole of it laid then, is the render thread's
            let shown = stamps(&s);
            assert!(report(&s, &[event(Phase::Move, 7), event(Phase::Up, 8)]).read);
            assert_eq!((stamps(&s), s.shared.late.lock().events.len()), (shown, 1));
            assert_eq!(s.shared.state.lock().editor.history_done(), steps);
            s.shared.take_up(&mut s.shared.state.lock());
            assert!(!s.shared.state.lock().editor.paint_waits());
            assert_eq!(s.with_editor(|e| e.history_done()), steps + 1);
            let laid = s.with_editor(|e| e.document().layer(e.layer()).unwrap().gradient.is_some());
            assert_eq!(laid, new_layer);
        }
    }

    #[test]
    fn a_picture_dragged_is_the_frames_to_draw_and_its_lift_the_render_threads() {
        let s = app(12.0);
        let mut picture = craftstudiopaint_engine::raster::Raster::new(120, 90);
        for (x, y) in (0..120 * 90).map(|i| (i % 120, i / 120)).filter(|(x, y)| (x / 3 + y / 5) % 2 == 0) {
            picture.set_pixel(x, y, [200, x as u8, y as u8, 255]);
        }
        s.with_ui(|_, e, t| {
            assert!(e.import_picture("Picture", picture, false));
            t.mode = crate::touch::ToolMode::Operation(0);
        });
        let steps = s.with_editor(|e| e.history_done());
        frame(&s, |_| ());
        let m = s.view_map();
        let event = |phase, k: usize| {
            let (x, y) = ((300.0 + 9.0 * k as f32) * m[0] + m[4], (200.0 + 4.0 * k as f32) * m[3] + m[5]);
            PointerEvent::new(7, phase, PointerKind::Pen, x, y, 0.7, 0.0, 100.0 + k as f64 / 240.0)
        };
        let stamp = |s: &Session| {
            let st = s.shared.state.lock();
            st.editor.document().layer(st.editor.layer()).unwrap().pixels.stamp()
        };
        let was = stamp(&s);
        report(&s, &[event(Phase::Down, 0)]);
        for k in 1..=6 {
            report(&s, &[event(Phase::Move, k)]);
        }
        // neither the moves nor the interface read meanwhile draw it
        s.ui_frame();
        assert!(s.shared.state.lock().editor.object_dragging());
        assert_eq!(stamp(&s), was);
        frame(&s, |_| ());
        assert_ne!(stamp(&s), was);
        // the lift, its picture drawn in full then, is the render thread's
        let shown = stamp(&s);
        assert!(report(&s, &[event(Phase::Move, 7), event(Phase::Up, 8)]).read);
        assert_eq!((stamp(&s), s.shared.late.lock().events.len()), (shown, 1));
        s.shared.take_up(&mut s.shared.state.lock());
        assert!(!s.shared.state.lock().editor.object_dragging());
        assert_eq!(s.with_editor(|e| e.history_done()), steps + 1);
        s.with_editor(|e| {
            let l = e.document().layer(e.layer()).unwrap();
            let placed = l.material.as_ref().unwrap();
            assert!(
                (placed.centre.x - 372.0).abs() < 0.5 && l.pixels == placed.render(600, 400),
                "{:?}",
                placed.centre
            );
        });
    }

    #[test]
    fn a_wait_for_a_frame_has_its_name() {
        let s = app(12.0);
        let events = stroke(&s, 1);
        let mut st = s.shared.state.lock();
        s.shared.take_up(&mut st);
        s.shared.paints(&st);
        let interface = Arc::clone(&s);
        let asks = std::thread::spawn(move || {
            report(&interface, &events[..2]);
            // (this one can't be left: it is waited for)
            interface.ui_revision()
        });
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while s.shared.place.words() != "waiting for a frame of the canvas being painted" {
            assert!(std::time::Instant::now() < until, "{}", s.shared.place.words());
            std::thread::sleep(Duration::from_millis(1));
        }
        s.shared.painted();
        drop(st);
        asks.join().unwrap();
        assert_eq!(s.shared.place.words(), "the app's own part, outside the core");
        assert!(stroking(&s));
    }

    #[cfg(feature = "paint")]
    #[test]
    fn the_interface_asked_for_while_a_frame_is_painted_is_made_after_it() {
        let s = app(12.0);
        let first = s.show_interface();
        assert!(!first.later);
        let shown = |s: &Session| s.shared.state.lock().shown.version;
        let was = shown(&s);
        assert!(frame(&s, Session::show_interface).later);
        assert_eq!(shown(&s), was);
        // made between the frames, handed over in the next without a wait
        let made = frame(&s, Session::show_interface);
        assert_eq!((made.later, made.revision, shown(&s)), (false, s.ui_revision(), was + 1));
        // made, and something else changed before it was asked for again: not handed over any more
        assert!(frame(&s, Session::show_interface).later);
        s.shared.take_up(&mut s.shared.state.lock());
        assert!(s.shared.late.lock().made.is_some());
        s.with_editor(|e| e.select_tool_named("Pencil"));
        assert!(s.shared.late.lock().made.is_none());
        assert!(!s.show_interface().later);
        // so with a press or a lift left behind it
        assert!(frame(&s, Session::show_interface).later);
        s.shared.take_up(&mut s.shared.state.lock());
        let press = stroke(&s, 1)[..1].to_vec();
        assert!(frame(&s, move |s| report(s, &press)).read);
        assert!(s.shared.late.lock().made.is_none());
    }
}
