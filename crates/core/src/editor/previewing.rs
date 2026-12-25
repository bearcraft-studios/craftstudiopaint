//! A correction or filter worked out away from the interface's thread, so that neither its preview nor
//! its OK holds the interface up on a big canvas. Of the values asked for while one is worked out only
//! the newest is gone on with; what the screen shows comes first, the whole layer after it.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};

use craftstudiopaint_engine::blocks::{Watch, aside, enlarged_over, shrunk, shrunk_selection};
use craftstudiopaint_engine::filters::{Filter, with_alpha_of};
use craftstudiopaint_engine::geom::IRect;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::selection::Selection;

use super::Change;

/// The pixels of a layer a change is worked out for at once: no slower than going to another thread.
const AT_ONCE: u64 = 512 * 512;

/// What a change is worked on: a layer's picture, the selection it keeps to, and whether the layer's
/// transparent pixels are locked.
#[derive(Clone)]
pub(super) struct Base {
    pub pixels: Raster,
    pub selection: Option<Selection>,
    pub locked: bool,
}

impl Base {
    /// `change` worked on it, no more than what lies in `only`: none when `watch` was stopped. A layer
    /// whose transparent pixels are locked keeps its opacity everywhere.
    pub fn worked(&self, change: &Change, only: Option<IRect>, watch: &Watch) -> Option<Raster> {
        let (pixels, selection) = (&self.pixels, self.selection.as_ref());
        let mut out = match change {
            Change::Correction(c) => c.work(pixels, selection, only, watch)?,
            // the distortions keep the opacity their own way
            Change::Filter(Filter::Distort(d)) => d.work(pixels, selection, self.locked, only, watch)?,
            Change::Filter(f) => {
                let out = f.work(pixels, selection, only, watch)?;
                if self.locked { with_alpha_of(&out, pixels) } else { out }
            }
        };
        if matches!(change, Change::Correction(_)) && self.locked {
            out = with_alpha_of(&out, pixels);
        }
        // what lies off the canvas stays as it is
        out.keep_off_of(pixels);
        Some(out)
    }

    /// Whether changes to it are worked out at once.
    pub fn at_once(&self) -> bool {
        u64::from(self.pixels.width()) * u64::from(self.pixels.height()) <= AT_ONCE
    }

    /// It `k` times smaller.
    fn shrunk(&self, k: u32) -> Base {
        let selection = self.selection.as_ref().map(|s| shrunk_selection(s, k));
        Base { pixels: shrunk(&self.pixels, k), selection, locked: self.locked }
    }
}

/// What the screen shows of the canvas: the part of it, and how many of its pixels go across one of the
/// screen's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Seen {
    pub area: IRect,
    pub shrink: u32,
}

/// The base last made smaller, and how much: the same for every value of a slider.
type Small = Arc<Mutex<Option<(u32, Base)>>>;

/// What `change` looks like where `seen` shows it, when that is a good deal quicker than all of it.
fn draft(base: &Base, small: &Small, change: &Change, seen: Seen, watch: &Watch) -> Option<Raster> {
    let whole = base.pixels.bounds();
    if seen.shrink > 1
        && let Change::Filter(f) = change
        && let Some(f) = f.scaled(seen.shrink)
    {
        let k = seen.shrink;
        let smaller = {
            let mut kept = small.lock().ok()?;
            match &*kept {
                Some((was, b)) if *was == k => b.clone(),
                _ => kept.insert((k, base.shrunk(k))).1.clone(),
            }
        };
        let made = smaller.worked(&Change::Filter(f), None, watch)?;
        return Some(enlarged_over(&base.pixels, &made, k, seen.area));
    }
    let size = |r: IRect| i64::from(r.width()) * i64::from(r.height());
    let part = seen.area.intersect(whole);
    if part.is_empty() || size(part) * 3 > size(whole) {
        return None;
    }
    base.worked(change, Some(part), watch)
}

/// What came of a piece of work: what the screen shows of it, then all of it.
enum Made {
    Seen(Raster),
    Whole(Raster),
}

/// A change being worked out on a thread of its own.
struct Job {
    change: Change,
    /// The part the screen shows, then the whole.
    watches: Arc<[Watch; 2]>,
    made: Receiver<Made>,
    /// Something of it showed.
    showed: bool,
}

impl Job {
    fn stop(&self) {
        self.watches.iter().for_each(Watch::stop);
    }
}

/// Works out the changes a dialog asks for, the newest alone.
pub(super) struct Worker {
    base: Arc<Base>,
    small: Small,
    job: Option<Job>,
    /// Asked for while another is worked out.
    next: Option<Change>,
    /// The last one wholly worked out.
    whole: Option<(Change, Raster)>,
}

impl Worker {
    pub fn new(base: Base) -> Worker {
        Worker { base: Arc::new(base), small: Small::default(), job: None, next: None, whole: None }
    }

    /// `change` is what is wanted now: its picture when it is there already, else it comes with
    /// [`Worker::follow`]. The one being worked out is let show something first, so that a slider's
    /// values keep showing however fast they come.
    pub fn ask(&mut self, change: &Change, seen: Seen) -> Option<Raster> {
        if let Some(r) = self.made(change) {
            let r = r.clone();
            self.rest();
            return Some(r);
        }
        if self.base.at_once() {
            return self.work_here(change);
        }
        match &self.job {
            Some(j) if j.change == *change => self.next = None,
            Some(j) if !j.showed => self.next = Some(change.clone()),
            _ => self.start(change.clone(), seen),
        }
        None
    }

    /// `change` worked out on this thread.
    fn work_here(&mut self, change: &Change) -> Option<Raster> {
        self.rest();
        let r = self.base.worked(change, None, &Watch::default())?;
        self.whole = Some((change.clone(), r.clone()));
        Some(r)
    }

    fn start(&mut self, change: Change, seen: Seen) {
        self.rest();
        let watches = Arc::new([Watch::default(), Watch::default()]);
        let (to, made) = channel();
        let (base, small, job, asked) = (self.base.clone(), self.small.clone(), watches.clone(), change.clone());
        let run = move || {
            aside(|| {
                let [first, all] = &*job;
                if let Some(r) = draft(&base, &small, &asked, seen, first) {
                    // (nobody listens any more once another value took its place)
                    let _ = to.send(Made::Seen(r));
                }
                if let Some(r) = base.worked(&asked, None, all) {
                    let _ = to.send(Made::Whole(r));
                }
            });
        };
        match std::thread::Builder::new().name("change".to_owned()).spawn(run) {
            Ok(_) => self.job = Some(Job { change, watches, made, showed: false }),
            // no thread to be had: worked out here
            Err(_) => drop(self.work_here(&change)),
        }
    }

    /// Nothing is wanted any more: what is worked out is stopped.
    pub fn rest(&mut self) {
        self.next = None;
        if let Some(j) = self.job.take() {
            j.stop();
        }
    }

    /// What came in since the last call: the picture to show, if any. The next value asked for is
    /// begun with.
    pub fn follow(&mut self, seen: Seen) -> Option<Raster> {
        let mut show = None;
        while let Some(j) = self.job.as_mut() {
            match j.made.try_recv() {
                Ok(m) => show = self.take_in(m),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => show = self.failed(),
            }
            if self.next.is_some() {
                break;
            }
        }
        if self.job.as_ref().is_none_or(|j| j.showed)
            && let Some(c) = self.next.take()
        {
            self.start(c, seen);
        }
        show
    }

    fn take_in(&mut self, m: Made) -> Option<Raster> {
        let j = self.job.as_mut()?;
        j.showed = true;
        match m {
            Made::Seen(r) => Some(r),
            Made::Whole(r) => {
                self.whole = Some((j.change.clone(), r.clone()));
                self.job = None;
                Some(r)
            }
        }
    }

    /// Its thread ended with nothing made: the layer stays as it is.
    fn failed(&mut self) -> Option<Raster> {
        let j = self.job.take()?;
        log::warn!(target: "problem", "{} couldn't be worked out", j.change.name());
        let r = self.base.pixels.clone();
        self.whole = Some((j.change, r.clone()));
        Some(r)
    }

    /// Waits until all of `change` is worked out.
    pub fn wait(&mut self, change: &Change, seen: Seen) -> Option<Raster> {
        if let Some(r) = self.ask(change, seen) {
            return Some(r);
        }
        loop {
            if let Some(r) = self.made(change) {
                return Some(r.clone());
            }
            let Some(j) = self.job.as_ref() else { return self.work_here(change) };
            match j.made.recv() {
                Ok(m) => drop(self.take_in(m)),
                Err(_) => drop(self.failed()),
            }
            if self.job.as_ref().is_none_or(|j| j.showed)
                && let Some(c) = self.next.take()
            {
                self.start(c, seen);
            }
        }
    }

    /// All of `change`, once it is worked out.
    pub fn made(&self, change: &Change) -> Option<&Raster> {
        self.whole.as_ref().filter(|(c, _)| c == change).map(|(_, r)| r)
    }

    pub fn working(&self) -> bool {
        self.job.is_some()
    }

    /// How much of the whole layer is worked out, 0..1.
    pub fn done(&self) -> f32 {
        self.job.as_ref().map_or(1.0, |j| j.watches.last().map_or(0.0, Watch::done))
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.rest();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::adjust::Correction;
    use craftstudiopaint_engine::filters::Direction;

    /// A picture `side` px square with a dark box in the middle.
    fn base(side: u32) -> Base {
        let mut pixels = Raster::new(side, side);
        for y in side / 4..side / 2 {
            for x in side / 4..side / 2 {
                pixels.set_pixel(x, y, [20, 40, 60, 255]);
            }
        }
        Base { pixels, selection: None, locked: false }
    }

    fn slow(strength: f32) -> Change {
        Change::Filter(Filter::Motion { strength, angle: 30.0, direction: Direction::Both, smooth: true })
    }

    fn seen(side: i32, shrink: u32) -> Seen {
        Seen { area: IRect::new(0, 0, side, side), shrink }
    }

    #[test]
    fn of_many_values_only_the_first_and_the_newest_are_worked_out() {
        let mut w = Worker::new(base(1200));
        for i in 0..30 {
            assert!(w.ask(&slow(20.0 + i as f32), seen(1200, 1)).is_none());
        }
        // the first is let come, so that something shows; of the others only the last waits
        assert!(w.job.as_ref().is_some_and(|j| j.change == slow(20.0)));
        assert_eq!(w.next, Some(slow(49.0)));
        let got = w.wait(&slow(49.0), seen(1200, 1)).unwrap();
        assert!(got == base(1200).worked(&slow(49.0), None, &Watch::default()).unwrap());
        assert!(!w.working() && w.next.is_none());
        // asked for again: there
        assert!(w.ask(&slow(49.0), seen(1200, 1)).is_some_and(|r| r == got));
    }

    #[test]
    fn a_big_canvas_zoomed_out_shows_a_smaller_copy_s_change_first() {
        let b = base(2048);
        let all = b.worked(&slow(40.0), None, &Watch::default()).unwrap();
        let mut w = Worker::new(b);
        assert!(w.ask(&slow(40.0), seen(2048, 4)).is_none());
        let first = loop {
            if let Some(r) = w.follow(seen(2048, 4)) {
                break r;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        // close to what it will be, in blocks of the screen's pixels
        assert!(first != all && first.pixel(600, 600) == first.pixel(603, 603));
        for (x, y) in [(600, 600), (500, 700), (1040, 800), (1500, 1500)] {
            let (a, b) = (first.pixel(x, y), all.pixel(x, y));
            assert!((0..4).all(|c| a[c].abs_diff(b[c]) <= 6), "{x}, {y}: {a:?} {b:?}");
        }
        assert!(w.wait(&slow(40.0), seen(2048, 4)).unwrap() == all);
    }

    /// How long the interface's thread is held by a filter's dialog on a big canvas, and how soon it shows
    /// something. Run by hand: `-- --ignored --nocapture how_long_the_interface`.
    #[test]
    #[ignore = "timed"]
    fn how_long_the_interface_is_held_by_a_dialog() {
        use crate::editor::{Editor, Viewport};
        use craftstudiopaint_engine::document::Document;
        use std::time::{Duration, Instant};
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        for (w, h) in [(1600, 1200), (4000, 6000)] {
            let mut d = Document::new(w, h, 72);
            for y in 0..h {
                for x in (0..w).filter(|x| (x / 7 + y / 9) % 3 > 0) {
                    d.layers[0].pixels.set_pixel(x, y, [(x % 200) as u8, (y % 200) as u8, 90, 255]);
                }
            }
            let mut e = Editor::new(d);
            e.set_viewport(Viewport { width: 2560.0, height: 1600.0, density: 2.0, insets: [0.0; 4] });
            e.fit();
            for change in [
                Change::Filter(Filter::Gaussian { strength: 40.0 }),
                Change::Filter(Filter::Mosaic { size: 24.0 }),
                Change::Filter(Filter::Radial {
                    strength: 10.0,
                    direction: Direction::Both,
                    smooth: false,
                    centre: None,
                }),
                Change::Correction(Correction::HueSaturation { hue: 40.0, saturation: 10.0, luminosity: 0.0 }),
            ] {
                e.flush();
                let start = Instant::now();
                assert!(e.adjust_begin());
                let (mut held, mut first) = (start.elapsed(), None);
                e.adjust_show(Some(&change));
                while e.adjust_working() {
                    std::thread::sleep(Duration::from_millis(2));
                    let t = Instant::now();
                    if e.adjust_follow() {
                        e.flush();
                        first.get_or_insert(start.elapsed());
                    }
                    held = held.max(t.elapsed());
                }
                let all = start.elapsed();
                println!(
                    "{w}x{h} {:<16} held {:6.1} ms at most, something shows after {:6.0}, all after {:6.0}",
                    change.name(),
                    ms(held),
                    ms(first.unwrap_or(all)),
                    ms(all)
                );
                e.adjust_cancel();
            }
        }
    }

    #[test]
    fn what_is_no_longer_wanted_is_stopped() {
        let mut w = Worker::new(base(1200));
        assert!(w.ask(&slow(60.0), seen(1200, 1)).is_none());
        let watches = w.job.as_ref().unwrap().watches.clone();
        w.rest();
        assert!(watches.iter().all(Watch::stopped) && !w.working());
        assert!(w.follow(seen(1200, 1)).is_none() && w.made(&slow(60.0)).is_none());
        // dropped with the dialog: stopped too
        assert!(w.ask(&slow(61.0), seen(1200, 1)).is_none());
        let watches = w.job.as_ref().unwrap().watches.clone();
        drop(w);
        assert!(watches.iter().all(Watch::stopped));
    }

    #[test]
    fn a_small_canvas_is_changed_at_once_and_a_lost_thread_changes_nothing() {
        let mut w = Worker::new(base(256));
        let reverse = Change::Correction(Correction::Reverse);
        assert_eq!(w.ask(&reverse, seen(256, 1)).unwrap().pixel(100, 100), [235, 215, 195, 255]);
        let mut w = Worker::new(base(1200));
        let (_, made) = channel();
        w.job = Some(Job { change: slow(5.0), watches: Default::default(), made, showed: false });
        assert!(w.wait(&slow(5.0), seen(1200, 1)).unwrap() == base(1200).pixels);
    }
}
