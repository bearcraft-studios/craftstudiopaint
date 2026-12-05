//! A stroke's lag, told in one line as it ends: the sub tool and its size, how long each pen sample
//! waited to be shown (from the moment the core took it in to the frame that showed it being
//! presented), the frames drawn meanwhile, the samples that waited for a frame, and the time spent
//! stamping. Plain counters, kept by the session behind a lock of its own (taken after the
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
    /// When each sample not yet shown was taken in (the session's clock, seconds).
    waiting: Vec<f64>,
    /// The frame being made: when it was gathered and how many of `waiting` it shows.
    gathered: Option<(f64, usize)>,
    /// The stroke ended with a frame still on its way: its line waits for that frame.
    ending: Option<(f64, Duration)>,
    delays: Vec<f32>,
    delay_most: f32,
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
        let before = self.ending.take().map(|(at, stamps)| self.words(at, stamps));
        *self = StrokeLag {
            pointer: Some(pointer),
            about,
            began: now,
            stamps_before: stamps,
            waiting: std::mem::take(&mut self.waiting),
            delays: std::mem::take(&mut self.delays),
            frame_times: std::mem::take(&mut self.frame_times),
            ..StrokeLag::default()
        };
        self.waiting.clear();
        self.delays.clear();
        self.frame_times.clear();
        before
    }

    /// A sample of `pointer` was taken in at `arrived`.
    pub(crate) fn taken(&mut self, pointer: u64, arrived: f64) {
        if self.pointer != Some(pointer) || self.ending.is_some() {
            return;
        }
        self.samples += 1;
        if self.waiting.len() < KEPT_MOST {
            self.waiting.push(arrived);
        }
    }

    /// A frame is gathered at `now` (with the session held): it shows the samples taken in so far.
    pub(crate) fn gathered(&mut self, now: f64) {
        if self.pointer.is_none() || self.ending.is_some() {
            return;
        }
        let n = self.waiting.len();
        self.most_waiting = self.most_waiting.max(n);
        self.gathered = Some((now, n));
    }

    /// The frame gathered last is shown at `now`: its samples' delays and its time are kept. The
    /// line of a stroke that ended waiting on it comes back.
    pub(crate) fn shown(&mut self, now: f64) -> Option<String> {
        let (at, n) = self.gathered.take()?;
        let n = n.min(self.waiting.len());
        for arrived in self.waiting.drain(..n) {
            let ms = ((now - arrived) * 1000.0).max(0.0) as f32;
            self.delay_most = self.delay_most.max(ms);
            if self.delays.len() < KEPT_MOST {
                self.delays.push(ms);
            }
        }
        self.shown += n as u64;
        let ms = ((now - at) * 1000.0).max(0.0) as f32;
        self.frames += 1;
        self.frame_most = self.frame_most.max(ms);
        if self.frame_times.len() < KEPT_MOST {
            self.frame_times.push(ms);
        }
        let (at, stamps) = self.ending.take()?;
        Some(self.ended(at, stamps).unwrap_or_default())
    }

    /// The stroke ended at `now` (`stamps`: the stamp clock then): its words, or none yet while a
    /// frame it gathered is on its way (then [`StrokeLag::shown`] gives them).
    pub(crate) fn ended(&mut self, now: f64, stamps: Duration) -> Option<String> {
        self.pointer?;
        if self.gathered.is_some() {
            self.ending = Some((now, stamps));
            return None;
        }
        let words = self.words(now, stamps);
        self.pointer = None;
        Some(words)
    }

    /// The stroke's line, ended at `now` with the stamp clock at `stamps`.
    fn words(&mut self, now: f64, stamps: Duration) -> String {
        let stamped = stamps.saturating_sub(self.stamps_before).as_secs_f64() * 1000.0;
        let mut s = format!("{}: {} samples in {:.2} s; ", self.about, self.samples, (now - self.began).max(0.0));
        if self.delays.is_empty() {
            s.push_str("pen to paint: no sample shown while it was laid; ");
        } else {
            s.push_str(&format!(
                "pen to paint {} ms median, {} ms p95, {} ms at most; ",
                short(nearest_rank(&mut self.delays, 50)),
                short(nearest_rank(&mut self.delays, 95)),
                short(f64::from(self.delay_most))
            ));
        }
        if self.frames == 0 {
            s.push_str(&format!(
                "no frame drawn while it was laid; at most {} samples waiting at once; stamps {} ms in all",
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
