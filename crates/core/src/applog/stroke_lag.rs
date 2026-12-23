//! A stroke's lag, told in one line as it ends: the sub tool and its size, how long each pen sample
//! waited to be shown (from the moment the core took it in to the frame that showed it being
//! presented) and the whole way from the pen's own time of it, the frames drawn meanwhile, the samples
//! that waited for a frame, the time spent stamping, and how long after the lift its last samples
//! showed: the line comes once they did (or as the next stroke begins, the app goes away or the log is
//! shared). Plain counters, kept by the session behind a lock of its own (taken after the
//! session's, never before).

use std::time::Duration;

use super::short;

/// The most delays and frame times a stroke keeps for its percentiles (a 240 Hz pen's four and a
/// half minutes); counts and maxima go on past it.
pub(crate) const KEPT_MOST: usize = 65_536;

/// One stroke's lag, being watched.
#[derive(Default)]
pub(crate) struct StrokeLag {
    /// The stroke's pointer, while one is watched.
    pointer: Option<u64>,
    /// What the stroke is: its pointer's kind, the sub tool and its size.
    about: String,
    /// When it began (the session's clock, seconds).
    began: f64,
    samples: u64,
    /// When each sample not yet shown was made (as the system timed it) and taken in (the session's
    /// clock, seconds).
    waiting: Vec<(f64, f64)>,
    /// The frame being made: when it was gathered and how many of `waiting` it shows.
    gathered: Option<(f64, usize)>,
    /// The stroke ended with samples not shown yet: its line waits for them.
    ending: Option<(f64, Duration)>,
    delays: Vec<f32>,
    delay_most: f32,
    /// From the pen to the app, and the whole way from the pen to a frame shown.
    lates: Vec<f32>,
    late_most: f32,
    ways: Vec<f32>,
    way_most: f32,
    frame_times: Vec<f32>,
    frames: u64,
    frame_most: f32,
    shown: u64,
    most_waiting: usize,
    stamps_before: Duration,
}

impl StrokeLag {
    /// A stroke with `pointer` began at `now`, as `about` says (`stamps`: the stamp clock then).
    /// A stroke whose line waited on a frame is told first, without it.
    pub(crate) fn began(&mut self, pointer: u64, about: String, now: f64, stamps: Duration) -> Option<String> {
        let before = self.told_now();
        *self = StrokeLag {
            pointer: Some(pointer),
            about,
            began: now,
            stamps_before: stamps,
            waiting: std::mem::take(&mut self.waiting),
            delays: std::mem::take(&mut self.delays),
            lates: std::mem::take(&mut self.lates),
            ways: std::mem::take(&mut self.ways),
            frame_times: std::mem::take(&mut self.frame_times),
            ..StrokeLag::default()
        };
        self.waiting.clear();
        self.delays.clear();
        self.lates.clear();
        self.ways.clear();
        self.frame_times.clear();
        before
    }

    /// The line of a stroke that ended and still waits for its last samples to show, as it stands.
    pub(crate) fn told_now(&mut self) -> Option<String> {
        self.ending.take().map(|(at, stamps)| self.words(at, stamps, None))
    }

    /// A sample of `pointer`, made at `made`, was taken in at `arrived`.
    pub(crate) fn taken(&mut self, pointer: u64, made: f64, arrived: f64) {
        if self.pointer != Some(pointer) || self.ending.is_some() {
            return;
        }
        self.samples += 1;
        if self.waiting.len() < KEPT_MOST {
            let made = if made.is_finite() { made.min(arrived) } else { arrived };
            self.waiting.push((made, arrived));
        }
    }

    /// A frame is gathered at `now` (with the session held): it shows the samples taken in so far.
    pub(crate) fn gathered(&mut self, now: f64) {
        if self.pointer.is_none() {
            return;
        }
        let n = self.waiting.len();
        self.most_waiting = self.most_waiting.max(n);
        self.gathered = Some((now, n));
    }

    /// The frame gathered last is shown at `now`: its samples' delays and its time are kept. The
    /// line of a stroke that ended comes back once none of its samples waits.
    pub(crate) fn shown(&mut self, now: f64) -> Option<String> {
        let (at, n) = self.gathered.take()?;
        let n = n.min(self.waiting.len());
        for (made, arrived) in self.waiting.drain(..n) {
            let ms = |from: f64, to: f64| ((to - from) * 1000.0).max(0.0) as f32;
            for (one, most, all) in [
                (ms(arrived, now), &mut self.delay_most, &mut self.delays),
                (ms(made, arrived), &mut self.late_most, &mut self.lates),
                (ms(made, now), &mut self.way_most, &mut self.ways),
            ] {
                *most = most.max(one);
                if all.len() < KEPT_MOST {
                    all.push(one);
                }
            }
        }
        self.shown += n as u64;
        let ms = ((now - at) * 1000.0).max(0.0) as f32;
        self.frames += 1;
        self.frame_most = self.frame_most.max(ms);
        if self.frame_times.len() < KEPT_MOST {
            self.frame_times.push(ms);
        }
        if !self.waiting.is_empty() {
            return None;
        }
        let (at, stamps) = self.ending.take()?;
        Some(self.words(at, stamps, Some(now)))
    }

    /// The stroke ended at `now` (`stamps`: the stamp clock then): its words, or none yet while a
    /// sample of it isn't shown (then [`StrokeLag::shown`] or [`StrokeLag::told_now`] gives them).
    pub(crate) fn ended(&mut self, now: f64, stamps: Duration) -> Option<String> {
        self.pointer?;
        if self.ending.is_some() {
            return None;
        }
        if self.gathered.is_some() || !self.waiting.is_empty() {
            self.ending = Some((now, stamps));
            return None;
        }
        Some(self.words(now, stamps, None))
    }

    /// The stroke's line, ended at `now` with the stamp clock at `stamps`, the last of it shown at
    /// `last` (if that was after the lift).
    fn words(&mut self, now: f64, stamps: Duration, last: Option<f64>) -> String {
        let stamped = stamps.saturating_sub(self.stamps_before).as_secs_f64() * 1000.0;
        let mut s = format!("{}: {} samples in {:.2} s; ", self.about, self.samples, (now - self.began).max(0.0));
        if self.delays.is_empty() {
            s.push_str("pen to paint: no sample shown; ");
        } else {
            s.push_str(&format!(
                "pen to paint {} ms median, {} ms p95, {} ms at most; ",
                short(nearest_rank(&mut self.delays, 50)),
                short(nearest_rank(&mut self.delays, 95)),
                short(f64::from(self.delay_most))
            ));
            // (a platform that doesn't time its input tells no way before the app)
            if self.late_most >= 0.05 {
                s.push_str(&format!(
                    "{} ms median and {} ms at most before that from the pen to the app, {} ms median and {} ms at most \
                     the whole way to the frame handed to the screen; ",
                    short(nearest_rank(&mut self.lates, 50)),
                    short(f64::from(self.late_most)),
                    short(nearest_rank(&mut self.ways, 50)),
                    short(f64::from(self.way_most))
                ));
            }
        }
        if let Some(last) = last {
            s.push_str(&format!("all of it shown {} ms after the lift; ", short(((last - now) * 1000.0).max(0.0))));
        } else if !self.waiting.is_empty() {
            s.push_str(&format!("its last {} samples not seen shown; ", self.waiting.len()));
        }
        if self.frames == 0 {
            s.push_str(&format!(
                "no frame drawn; at most {} samples waiting at once; stamps {} ms in all",
                self.most_waiting,
                short(stamped)
            ));
        } else {
            let frames = self.frames as f64;
            s.push_str(&format!(
                "{} frames, {} ms median, {} ms slowest; at most {} samples waiting at once, {:.1} a frame; stamps {} ms a frame",
                self.frames,
                short(nearest_rank(&mut self.frame_times, 50)),
                short(f64::from(self.frame_most)),
                self.most_waiting,
                self.shown as f64 / frames,
                short(stamped / frames)
            ));
        }
        self.pointer = None;
        self.gathered = None;
        s
    }
}

/// The `p`th percentile of `values` by nearest rank (sorts them).
pub(crate) fn nearest_rank(values: &mut [f32], p: usize) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f32::total_cmp);
    let rank = (p * values.len()).div_ceil(100).clamp(1, values.len());
    values.get(rank - 1).map_or(0.0, |v| f64::from(*v))
}

#[cfg(test)]
mod tests;
