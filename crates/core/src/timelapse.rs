//! A canvas's time-lapse: small pictures of the canvas as it is drawn on, kept with its file and
//! played as a video (`TimelapseFilm`, which the app's own encoder makes an MP4 of).
//!
//! A frame is the canvas after a change, at most [`SIDE`] pixels on its longer side, in tiles: only
//! the tiles that changed since the frame before are kept, each a JPEG (or one colour). It is taken
//! between strokes: the canvas's picture shares its tiles with the copy handed over, so taking it
//! costs next to nothing; making the frame of it is another thread's work. That thread has at most
//! [`WAITING`] pictures waiting: when it can't keep up, the newest takes the last one's place and the
//! frame between is left out.
//!
//! Bounded: past [`LapseMode::most_bytes`] or [`MOST_FRAMES`] every two frames become one (the tiles
//! of both, the later's on top: nothing is made again), and from then on twice as many changes go
//! into a frame, so that the video's pace stays even.
//!
//! What is recorded isn't part of the drawing: undo takes nothing back (it is recorded as it happens).
//! Trouble with it stops the recording at most, never the canvas, a save or an open.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use craftstudiopaint_engine::document::{Beside, Document};
use craftstudiopaint_engine::geom::IRect;
use craftstudiopaint_engine::raster::{Raster, TILE};
use parking_lot::{Condvar, Mutex};

/// A frame's longer side at most, pixels: the largest the export offers.
pub const SIDE: u32 = 1280;
/// The side of a frame's tiles, pixels.
const PIECE: usize = 128;
/// The frames kept at most: ten minutes of video.
pub(crate) const MOST_FRAMES: usize = 18_000;
/// The video's frames a second.
pub const FPS: u32 = 30;
/// The pictures waiting for the thread at most (one alone of a canvas past [`LARGE`] pixels: each may
/// hold a copy of every tile painted since).
const WAITING: usize = 2;
const LARGE: u64 = 16_000_000;
/// How long a save waits for the frames still being made.
const SETTLE: Duration = Duration::from_secs(2);
/// What a tile counts beside its JPEG's bytes.
const PIECE_COST: usize = 48;
/// The recording's first bytes as kept in a file, and how it is laid out after them.
const MAGIC: [u8; 4] = *b"CLPS";
const LAID_OUT: u8 = 1;
/// A part of it in a file is about this large (it ends with the frame that takes it past it).
const PART: usize = 1 << 20;

/// What Record timelapse is set to, in its list's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LapseMode {
    #[default]
    Off,
    /// Prioritize quality.
    Quality,
    /// Prioritize file size.
    Size,
}

impl LapseMode {
    pub fn index(self) -> usize {
        match self {
            LapseMode::Off => 0,
            LapseMode::Quality => 1,
            LapseMode::Size => 2,
        }
    }

    pub fn from_index(i: usize) -> LapseMode {
        match i {
            1 => LapseMode::Quality,
            2 => LapseMode::Size,
            _ => LapseMode::Off,
        }
    }

    /// The JPEG quality of its tiles (ours).
    fn jpeg(self) -> u8 {
        if self == LapseMode::Quality { 88 } else { 60 }
    }

    /// The most its frames take, in memory and in the file (ours).
    pub(crate) fn most_bytes(self) -> usize {
        if self == LapseMode::Quality { 48 << 20 } else { 12 << 20 }
    }
}

// ---------------------------------------------------------------- the frames

/// A tile of a frame.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Flat([u8; 3]),
    Jpeg(Arc<[u8]>),
}

impl Piece {
    fn bytes(&self) -> usize {
        PIECE_COST + if let Piece::Jpeg(b) = self { b.len() } else { 0 }
    }
}

/// A frame: its size, whether it stands alone (else its tiles go on top of the frame before, of the
/// same size), and its tiles by their place, row by row.
#[derive(Clone, Debug, PartialEq)]
struct Frame {
    width: u16,
    height: u16,
    whole: bool,
    pieces: BTreeMap<u16, Piece>,
}

impl Frame {
    fn size(&self) -> (usize, usize) {
        (usize::from(self.width), usize::from(self.height))
    }

    fn bytes(&self) -> usize {
        PIECE_COST + self.pieces.values().map(Piece::bytes).sum::<usize>()
    }

    /// This frame and the one before it in one.
    fn over(&self, before: &Frame) -> Frame {
        if self.whole {
            return self.clone();
        }
        let mut pieces = before.pieces.clone();
        pieces.extend(self.pieces.iter().map(|(at, p)| (*at, p.clone())));
        Frame { pieces, whole: before.whole, ..*self }
    }
}

/// The tiles across and down a picture of `size`.
fn grid((w, h): (usize, usize)) -> (usize, usize) {
    (w.div_ceil(PIECE), h.div_ceil(PIECE))
}

/// Tile `at`'s place in a picture of `size`: left, top, width, height.
fn piece_rect((w, h): (usize, usize), at: usize) -> (usize, usize, usize, usize) {
    let across = grid((w, h)).0.max(1);
    let (x, y) = (at % across * PIECE, at / across * PIECE);
    (x, y, PIECE.min(w.saturating_sub(x)), PIECE.min(h.saturating_sub(y)))
}

/// The recording: its frames, oldest first.
#[derive(Clone, Debug, PartialEq)]
struct Film {
    mode: LapseMode,
    frames: Vec<Arc<Frame>>,
    /// The changes that go into a frame, and how many are in the last one so far.
    every: u32,
    last: u32,
    bytes: usize,
}

impl Film {
    fn new(mode: LapseMode) -> Film {
        Film { mode, frames: Vec::new(), every: 1, last: 0, bytes: 0 }
    }

    /// A change's frame put at the end: in the last one while that takes more changes, so that the
    /// film always ends with the canvas as it is.
    fn push(&mut self, f: Frame) {
        let joins = self.last < self.every && self.frames.len() > 1;
        match self.frames.last_mut().filter(|_| joins) {
            Some(last) => {
                let both = f.over(last);
                self.bytes = (self.bytes + both.bytes()).saturating_sub(last.bytes());
                *last = Arc::new(both);
                self.last += 1;
            }
            None => {
                self.bytes += f.bytes();
                self.frames.push(Arc::new(f));
                self.last = 1;
            }
        }
        self.keep_within(MOST_FRAMES, self.mode.most_bytes());
    }

    fn keep_within(&mut self, frames: usize, bytes: usize) {
        while self.frames.len() > 3 && (self.frames.len() > frames || self.bytes > bytes) {
            self.halve();
        }
    }

    /// Every two frames made one (the first stays: the canvas as it began).
    fn halve(&mut self) {
        let Some((first, rest)) = self.frames.split_first() else { return };
        let mut frames = vec![Arc::clone(first)];
        for two in rest.chunks(2) {
            match two {
                [a, b] => {
                    frames.push(Arc::new(b.over(a)));
                }
                _ => frames.extend(two.iter().cloned()),
            }
        }
        if rest.len().is_multiple_of(2) {
            self.last = self.last.saturating_add(self.every);
        }
        self.every = self.every.saturating_mul(2);
        self.bytes = frames.iter().map(|f| f.bytes()).sum();
        self.frames = frames;
    }
}

// ---------------------------------------------------------------- scaling

/// What of a row (or a column) of a picture goes into one pixel of the scaled one: from where, and
/// how much of each.
struct Span {
    from: usize,
    weights: Vec<f32>,
}

/// The spans of a side of `from` pixels made `to`: what each covers of it when smaller, between the
/// two nearest when larger.
fn spans(from: usize, to: usize) -> Vec<Span> {
    let k = from as f64 / to.max(1) as f64;
    let last = from.saturating_sub(1);
    (0..to)
        .map(|i| {
            if k > 1.0 {
                let (a, b) = (i as f64 * k, ((i + 1) as f64 * k).min(from as f64));
                let first = (a.floor() as usize).min(last);
                let end = (b.ceil() as usize).clamp(first + 1, from.max(1));
                let cover = |j: usize| ((j + 1) as f64).min(b) - (j as f64).max(a);
                let weights = (first..end).map(|j| (cover(j).max(0.0) / (b - a)) as f32).collect();
                Span { from: first, weights }
            } else {
                let at = ((i as f64 + 0.5) * k - 0.5).clamp(0.0, last as f64);
                let first = (at.floor() as usize).min(last.saturating_sub(1));
                let part = (at - first as f64) as f32;
                Span { from: first, weights: if last == 0 { vec![1.0] } else { vec![1.0 - part, part] } }
            }
        })
        .collect()
}

/// Where the spans `list` begin and end in the side they take from.
fn reach(list: &[Span]) -> (usize, usize) {
    let first = list.first().map_or(0, |s| s.from);
    (first, list.last().map_or(first, |s| s.from + s.weights.len()))
}

/// RGB rows `width` pixels wide, scaled across and down; the spans count from `origin`.
fn scaled(rgb: &[u8], width: usize, origin: (usize, usize), across: &[Span], down: &[Span]) -> Vec<u8> {
    let wide = across.len() * 3;
    if width == 0 || wide == 0 {
        return Vec::new();
    }
    let mut mid: Vec<f32> = Vec::with_capacity(rgb.len() / width.max(1) * across.len());
    for row in rgb.chunks_exact(width * 3) {
        for s in across {
            let from = s.from.saturating_sub(origin.0) * 3;
            let mut sum = [0f32; 3];
            for (px, w) in row.get(from..).unwrap_or_default().as_chunks::<3>().0.iter().zip(&s.weights) {
                for (a, v) in sum.iter_mut().zip(px) {
                    *a += f32::from(*v) * w;
                }
            }
            mid.extend(sum);
        }
    }
    let mut out = Vec::with_capacity(wide * down.len());
    let mut sum = vec![0f32; wide];
    for s in down {
        sum.fill(0.0);
        for (row, w) in mid.chunks_exact(wide).skip(s.from.saturating_sub(origin.1)).zip(&s.weights) {
            for (a, v) in sum.iter_mut().zip(row) {
                *a += v * w;
            }
        }
        out.extend(sum.iter().map(|v| (v + 0.5) as u8));
    }
    out
}

/// A frame's size for a canvas of `w` × `h`: its longer side at most [`SIDE`], never larger.
fn frame_size(w: u32, h: u32) -> (usize, usize) {
    let long = w.max(h).max(1);
    if long <= SIDE {
        return (w.max(1) as usize, h.max(1) as usize);
    }
    let side = |v: u32| (f64::from(v) * f64::from(SIDE) / f64::from(long)).round().clamp(1.0, f64::from(SIDE)) as usize;
    (side(w), side(h))
}

// ---------------------------------------------------------------- the thread making frames

/// The picture the last frame was made of, as far as the next one needs it.
#[derive(Default)]
struct Working {
    /// The canvas's size, its tiles' versions and the frame's tiles (RGB).
    canvas: (u32, u32),
    versions: Vec<u64>,
    pieces: Vec<Vec<u8>>,
}

impl Working {
    /// The frame of `picture`: what changed since the last one; none when nothing shows.
    fn frame(&mut self, picture: &Raster, quality: u8) -> Option<Frame> {
        let canvas = (picture.width(), picture.height());
        let size = frame_size(canvas.0, canvas.1);
        let (across, down) = grid(size);
        let whole = self.canvas != canvas || self.pieces.len() != across * down;
        let (cols, rows) = picture.grid();
        let versions: Vec<u64> =
            (0..rows).flat_map(|y| (0..cols).map(move |x| (x, y))).map(|(x, y)| picture.tile_version(x, y)).collect();
        // the frame's tiles the changed ones of the canvas reach
        let mut due = vec![whole; across * down];
        if !whole {
            let place = |t: u32, side: u32, to: usize| {
                let at = |v: u64| (v * to as u64 / u64::from(side.max(1))) as usize / PIECE;
                let (from, end) = (u64::from(t * TILE), u64::from(((t + 1) * TILE).min(side)));
                // (a pixel's reach further, for a picture scaled)
                (at(from.saturating_sub(1)), at(end))
            };
            let moved = versions.iter().zip(&self.versions).enumerate().filter(|(_, (a, b))| a != b);
            for (i, _) in moved {
                let (tx, ty) = (i as u32 % cols.max(1), i as u32 / cols.max(1));
                let ((x0, x1), (y0, y1)) = (place(tx, canvas.0, size.0), place(ty, canvas.1, size.1));
                for y in y0..=y1.min(down.saturating_sub(1)) {
                    for x in x0..=x1.min(across.saturating_sub(1)) {
                        if let Some(d) = due.get_mut(y * across + x) {
                            *d = true;
                        }
                    }
                }
            }
        }
        self.canvas = canvas;
        self.versions = versions;
        self.pieces.resize(across * down, Vec::new());
        let (wide, high) = (spans(canvas.0 as usize, size.0), spans(canvas.1 as usize, size.1));
        let mut pieces = BTreeMap::new();
        for (at, _) in due.iter().enumerate().filter(|(_, due)| **due) {
            let (x, y, w, h) = piece_rect(size, at);
            let (Some(xs), Some(ys)) = (wide.get(x..x + w), high.get(y..y + h)) else { continue };
            // (drawn as large as the canvas its pixels are the canvas's own; else each covers several)
            let same = size == (canvas.0 as usize, canvas.1 as usize);
            let ((x0, x1), (y0, y1)) = if same { ((x, x + w), (y, y + h)) } else { (reach(xs), reach(ys)) };
            let rect = IRect { x0: x0 as i32, y0: y0 as i32, x1: x1 as i32, y1: y1 as i32 };
            // (what the canvas leaves clear lies on white)
            let rgb: Vec<u8> = picture
                .read_rect(rect)
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|[r, g, b, a]| [r, g, b].map(|v| v.saturating_add(255 - a)))
                .collect();
            let made = if same { rgb } else { scaled(&rgb, x1 - x0, (x0, y0), xs, ys) };
            let Some(old) = self.pieces.get_mut(at) else { continue };
            if !whole && *old == made {
                continue;
            }
            if let (Ok(at), Some(piece)) = (u16::try_from(at), piece_of(&made, w, h, quality)) {
                pieces.insert(at, piece);
                *old = made;
            }
        }
        let (width, height) = (u16::try_from(size.0).ok()?, u16::try_from(size.1).ok()?);
        (whole || !pieces.is_empty()).then_some(Frame { width, height, whole, pieces })
    }
}

/// RGB rows of `w` × `h` as a tile.
fn piece_of(rgb: &[u8], w: usize, h: usize, quality: u8) -> Option<Piece> {
    let (px, _) = rgb.as_chunks::<3>();
    let first = *px.first()?;
    if px.iter().all(|p| *p == first) {
        return Some(Piece::Flat(first));
    }
    let mut out = Vec::new();
    let (w, h) = (u16::try_from(w).ok()?, u16::try_from(h).ok()?);
    jpeg_encoder::Encoder::new(&mut out, quality).encode(rgb, w, h, jpeg_encoder::ColorType::Rgb).ok()?;
    Some(Piece::Jpeg(out.into()))
}

/// What the thread and the canvas share.
struct Shared {
    film: Mutex<Film>,
    line: Mutex<Line>,
    changed: Condvar,
    /// The frames kept (looked at without waiting for the thread).
    count: AtomicUsize,
}

#[derive(Default)]
struct Line {
    waiting: VecDeque<(Raster, LapseMode)>,
    /// A frame is being made.
    busy: bool,
    /// The canvas was closed: the thread ends with what waits.
    closed: bool,
    /// Counts the recordings let go: a frame begun for one doesn't go into the next.
    round: u64,
}

impl Shared {
    fn holding(film: Film) -> Arc<Shared> {
        let count = AtomicUsize::new(film.frames.len());
        Arc::new(Shared { film: Mutex::new(film), line: Mutex::default(), changed: Condvar::new(), count })
    }

    /// Makes the frames of what waits until the canvas is closed.
    fn work(&self) {
        let mut working = Working::default();
        let mut of = 0;
        loop {
            let ((picture, mode), round) = {
                let mut line = self.line.lock();
                loop {
                    if let Some(next) = line.waiting.pop_front() {
                        line.busy = true;
                        break (next, line.round);
                    }
                    if line.closed {
                        return;
                    }
                    self.changed.wait(&mut line);
                }
            };
            if round != of {
                (working, of) = (Working::default(), round);
            }
            let frame = working.frame(&picture, mode.jpeg());
            drop(picture);
            let mut line = self.line.lock();
            if let Some(f) = frame.filter(|_| line.round == round) {
                let mut film = self.film.lock();
                film.push(f);
                self.count.store(film.frames.len(), Ordering::Relaxed);
            }
            line.busy = false;
            drop(line);
            self.changed.notify_all();
        }
    }

    /// The film with the frames still on their way, waited for `most` long.
    fn settled(&self, most: Duration) -> Film {
        let until = Instant::now() + most;
        let mut line = self.line.lock();
        while (line.busy || !line.waiting.is_empty()) && !self.changed.wait_until(&mut line, until).timed_out() {}
        drop(line);
        self.film.lock().clone()
    }
}

/// An open canvas's recording.
pub struct Lapse {
    shared: Arc<Shared>,
    mode: LapseMode,
    /// The canvas's change the last frame was taken at (none: the next look takes one).
    seen: Option<u64>,
    /// The thread runs (it starts with the first frame).
    running: bool,
}

impl Default for Lapse {
    fn default() -> Lapse {
        Lapse::with(Film::new(LapseMode::Off))
    }
}

impl std::fmt::Debug for Lapse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lapse({:?}, {} frames)", self.mode, self.frames())
    }
}

impl Lapse {
    fn with(film: Film) -> Lapse {
        // (going on with one read back: the canvas as opened is its last frame)
        let seen = (!film.frames.is_empty()).then_some(0);
        Lapse { mode: film.mode, shared: Shared::holding(film), seen, running: false }
    }

    /// The recording a document read from its file brought, taken out of it.
    pub(crate) fn taken(doc: &mut Document) -> Lapse {
        let film = doc.lapse.take().and_then(|b| b.0.downcast::<Shared>().ok()).map(|s| s.film.lock().clone());
        film.map_or_else(Lapse::default, Lapse::with)
    }

    pub fn mode(&self) -> LapseMode {
        self.mode
    }

    pub fn recording(&self) -> bool {
        self.mode != LapseMode::Off
    }

    /// The frames kept so far.
    pub fn frames(&self) -> usize {
        self.shared.count.load(Ordering::Relaxed)
    }

    /// Records as `mode` from now on, going on with what there is; Off lets all of it go.
    pub fn set_mode(&mut self, mode: LapseMode) {
        if mode == self.mode {
            return;
        }
        let was = std::mem::replace(&mut self.mode, mode);
        if mode == LapseMode::Off {
            let mut line = self.shared.line.lock();
            line.waiting.clear();
            line.round += 1;
            *self.shared.film.lock() = Film::new(mode);
            self.shared.count.store(0, Ordering::Relaxed);
            return;
        }
        self.shared.film.lock().mode = mode;
        if was == LapseMode::Off {
            self.seen = None;
        }
    }

    /// Whether a frame is to be taken of the canvas at change `edits`.
    pub(crate) fn due(&self, edits: u64) -> bool {
        self.recording() && self.seen != Some(edits)
    }

    /// Takes the canvas's `picture` at change `edits` for a frame, if one is due.
    pub(crate) fn take(&mut self, edits: u64, picture: &Raster) {
        if !self.due(edits) {
            return;
        }
        self.seen = Some(edits);
        if !self.running {
            let shared = Arc::clone(&self.shared);
            match std::thread::Builder::new().name("timelapse".into()).spawn(move || shared.work()) {
                Ok(_) => self.running = true,
                // (tried again at the next change)
                Err(e) => return log::warn!("no thread for the time-lapse: {e}"),
            }
        }
        let large = u64::from(picture.width()) * u64::from(picture.height()) > LARGE;
        let mut line = self.shared.line.lock();
        if line.waiting.len() >= if large { 1 } else { WAITING } {
            line.waiting.pop_back();
        }
        line.waiting.push_back((picture.clone(), self.mode));
        drop(line);
        self.shared.changed.notify_all();
    }

    /// The recording for a document on its way to its file (none while there is none).
    pub(crate) fn beside(&self) -> Option<Beside> {
        (self.recording() || self.frames() > 0).then(|| {
            let shared: Arc<dyn std::any::Any + Send + Sync> = self.shared.clone();
            Beside(shared)
        })
    }

    /// What was recorded, to make a video of without holding the canvas.
    pub(crate) fn reel(&self) -> Reel {
        Reel(Arc::clone(&self.shared))
    }

    /// How large its last frame is: the shape the canvas had then.
    pub(crate) fn shape(&self) -> Option<(u32, u32)> {
        self.shared.film.lock().frames.last().map(|f| (u32::from(f.width), u32::from(f.height)))
    }

    /// Waits for the frames on their way, however long a busy computer takes.
    #[cfg(test)]
    pub(crate) fn settle(&self) {
        drop(self.shared.settled(Duration::from_secs(120)));
    }

    /// What the frames take.
    #[cfg(test)]
    pub(crate) fn bytes(&self) -> usize {
        self.shared.film.lock().bytes
    }
}

/// A canvas's recording, apart from it.
pub(crate) struct Reel(Arc<Shared>);

impl Reel {
    /// Its video, `secs` seconds long (none: all of it), its longer side `side` pixels, in the shape
    /// `aspect` (none: the canvas's); none without frames.
    pub(crate) fn film(&self, secs: Option<u32>, side: u32, aspect: Option<(u32, u32)>) -> Option<TimelapseFilm> {
        TimelapseFilm::of(self.0.settled(SETTLE), secs, side, aspect)
    }
}

impl Drop for Lapse {
    fn drop(&mut self) {
        self.shared.line.lock().closed = true;
        self.shared.changed.notify_all();
    }
}

// ---------------------------------------------------------------- in a file

/// The recording that goes with `doc` to its file, in parts; none when it has none.
pub(crate) fn file_parts(doc: &Document) -> Option<Vec<Vec<u8>>> {
    let shared = doc.lapse.as_ref()?.0.clone().downcast::<Shared>().ok()?;
    let film = shared.settled(SETTLE);
    if film.mode == LapseMode::Off && film.frames.is_empty() {
        return None;
    }
    let mut part = MAGIC.to_vec();
    part.extend([LAID_OUT, film.mode.index() as u8]);
    part.extend(film.every.to_le_bytes());
    part.extend(film.last.to_le_bytes());
    let mut parts = Vec::new();
    for f in &film.frames {
        put_frame(&mut part, f);
        if part.len() >= PART {
            parts.push(std::mem::take(&mut part));
        }
    }
    if !part.is_empty() {
        parts.push(part);
    }
    Some(parts)
}

/// A frame: its size, whether it is whole, its tiles' count, then each one's place and length (none:
/// one colour) and bytes.
fn put_frame(out: &mut Vec<u8>, f: &Frame) {
    out.extend(f.width.to_le_bytes());
    out.extend(f.height.to_le_bytes());
    out.push(u8::from(f.whole));
    out.extend((f.pieces.len() as u16).to_le_bytes());
    for (at, p) in &f.pieces {
        out.extend(at.to_le_bytes());
        match p {
            Piece::Flat(c) => {
                out.extend(0u32.to_le_bytes());
                out.extend(c);
            }
            Piece::Jpeg(b) => {
                out.extend((b.len() as u32).to_le_bytes());
                out.extend(&**b);
            }
        }
    }
}

/// The recording kept in a file, its `parts` in order: what of it is sound (its frames up to the
/// first that isn't); none when it isn't one at all.
pub(crate) fn from_parts<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> Option<Beside> {
    let mut parts = parts.into_iter();
    let mut read = Bytes(parts.next()?);
    if read.take(4)? != MAGIC || read.number::<1>()? != u64::from(LAID_OUT) {
        return None;
    }
    let mut film = Film::new(LapseMode::from_index(read.number::<1>()? as usize));
    film.every = (read.number::<4>()? as u32).max(1);
    film.last = read.number::<4>()? as u32;
    let mut sound = true;
    while sound {
        while !read.0.is_empty() {
            let Some(f) = read.frame(film.frames.last()) else {
                sound = false;
                break;
            };
            film.bytes += f.bytes();
            film.frames.push(Arc::new(f));
        }
        match parts.next() {
            Some(p) => read = Bytes(p),
            None => break,
        }
    }
    if !sound {
        log::warn!("a time-lapse read back is damaged after {} frames", film.frames.len());
    }
    let most = if film.mode == LapseMode::Off { LapseMode::Quality } else { film.mode }.most_bytes();
    film.keep_within(MOST_FRAMES, most);
    let shared: Arc<dyn std::any::Any + Send + Sync> = Shared::holding(film);
    Some(Beside(shared))
}

/// Bytes read from the front.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    /// The next `N` bytes as a number.
    fn number<const N: usize>(&mut self) -> Option<u64> {
        Some(self.take(N)?.iter().rev().fold(0, |n, b| (n << 8) | u64::from(*b)))
    }

    /// The next frame, which goes on `before`; none when it can't be one.
    fn frame(&mut self, before: Option<&Arc<Frame>>) -> Option<Frame> {
        let (width, height) = (self.number::<2>()? as u16, self.number::<2>()? as u16);
        let whole = self.number::<1>()? == 1;
        let side = 1..=SIDE as u16;
        let fits = whole || before.is_some_and(|b| (b.width, b.height) == (width, height));
        if !side.contains(&width) || !side.contains(&height) || !fits {
            return None;
        }
        let (across, down) = grid((usize::from(width), usize::from(height)));
        let mut pieces = BTreeMap::new();
        for _ in 0..self.number::<2>()? {
            let at = self.number::<2>()? as u16;
            let len = self.number::<4>()? as usize;
            if usize::from(at) >= across * down {
                return None;
            }
            let piece = match len {
                0 => Piece::Flat(self.take(3)?.try_into().ok()?),
                _ => Piece::Jpeg(self.take(len)?.into()),
            };
            pieces.insert(at, piece);
        }
        Some(Frame { width, height, whole, pieces })
    }
}

// ---------------------------------------------------------------- played

/// The film played forwards, its picture as RGB rows.
struct Player {
    frames: Vec<Arc<Frame>>,
    next: usize,
    size: (usize, usize),
    rgb: Vec<u8>,
}

impl Player {
    /// Goes on to frame `k` (of what lies between only what still shows is unpacked).
    fn show(&mut self, k: usize) {
        let mut pieces: BTreeMap<u16, &Piece> = BTreeMap::new();
        for f in self.frames.get(self.next..=k).unwrap_or_default() {
            if f.whole {
                pieces.clear();
                self.size = f.size();
                self.rgb = vec![255; self.size.0 * self.size.1 * 3];
            }
            pieces.extend(f.pieces.iter().map(|(at, p)| (*at, p)));
        }
        self.next = self.next.max(k + 1);
        let wide = self.size.0 * 3;
        for (at, piece) in pieces {
            let (x, y, w, h) = piece_rect(self.size, usize::from(at));
            let Some(rgb) = piece_pixels(piece, w, h).filter(|_| w > 0 && h > 0) else { continue };
            let rows = self.rgb.chunks_exact_mut(wide.max(1)).skip(y);
            for (row, new) in rows.zip(rgb.chunks_exact(w * 3)) {
                if let Some(r) = row.get_mut(x * 3..(x + w) * 3) {
                    r.copy_from_slice(new);
                }
            }
        }
    }
}

/// A tile's RGB rows; none for one that can't be read (the picture then keeps what was there).
fn piece_pixels(piece: &Piece, w: usize, h: usize) -> Option<Vec<u8>> {
    let bytes = match piece {
        Piece::Flat(c) => return Some(c.repeat(w * h)),
        Piece::Jpeg(b) => b,
    };
    let mut d = jpeg_decoder::Decoder::new(std::io::Cursor::new(&**bytes));
    d.read_info().ok()?;
    let info = d.info()?;
    if (usize::from(info.width), usize::from(info.height)) != (w, h) {
        return None;
    }
    let px = d.decode().ok()?;
    match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => (px.len() == w * h * 3).then_some(px),
        jpeg_decoder::PixelFormat::L8 => Some(px.iter().flat_map(|v| [*v; 3]).collect()),
        _ => None,
    }
}

/// The size of a video whose longer side is `side` pixels in the shape `aspect`: even, as encoders
/// want them.
pub(crate) fn video_size(side: u32, aspect: (u32, u32)) -> (u32, u32) {
    let (w, h) = (aspect.0.max(1), aspect.1.max(1));
    let k = f64::from(side) / f64::from(w.max(h));
    let even = |v: u32| (((f64::from(v) * k / 2.0).round() as u32) * 2).max(2);
    (even(w), even(h))
}

/// How many frames the video of `recorded` ones has: `secs` seconds of them, evenly picked; all of
/// them when it was asked for or there are no more (GUESS: a short recording isn't slowed down).
pub(crate) fn video_frames(recorded: usize, secs: Option<u32>) -> usize {
    secs.map_or(recorded, |s| recorded.min((s * FPS) as usize))
}

/// The bars beside a canvas of another shape than the video's (GUESS: black, as players show them).
const BARS: [u8; 3] = [0, 0, 0];

/// A time-lapse on its way into a video: its frames one after another, made as they are asked for on
/// the encoder's thread. The interface shows how far it is and may stop it.
#[derive(uniffi::Object)]
pub struct TimelapseFilm {
    width: u32,
    height: u32,
    /// The recorded frames the video shows.
    picks: Vec<usize>,
    play: Mutex<Player>,
    done: AtomicU32,
    stopped: AtomicBool,
}

impl TimelapseFilm {
    fn of(film: Film, secs: Option<u32>, side: u32, aspect: Option<(u32, u32)>) -> Option<TimelapseFilm> {
        let last = film.frames.last()?;
        let (width, height) = video_size(side, aspect.unwrap_or((last.width.into(), last.height.into())));
        let (all, n) = (film.frames.len(), video_frames(film.frames.len(), secs));
        // (the first and the last among them, whatever the length)
        let picks = (0..n).map(|i| if n > 1 { i * (all - 1) / (n - 1) } else { all - 1 }).collect();
        let play = Player { frames: film.frames, next: 0, size: (0, 0), rgb: Vec::new() };
        Some(TimelapseFilm {
            width,
            height,
            picks,
            play: Mutex::new(play),
            done: AtomicU32::new(0),
            stopped: AtomicBool::new(false),
        })
    }

    /// The next frame's RGB rows, the canvas in the middle of it; none after the last, or once stopped.
    fn next_rgb(&self) -> Option<Vec<u8>> {
        if self.stopped() {
            return None;
        }
        let mut play = self.play.lock();
        let i = self.done.load(Ordering::Relaxed);
        play.show(*self.picks.get(i as usize)?);
        let (w, h) = (self.width as usize, self.height as usize);
        let (pw, ph) = play.size;
        let k = (w as f64 / pw.max(1) as f64).min(h as f64 / ph.max(1) as f64);
        // (a side within a pixel or two of the video's fills it: an even size isn't quite the shape)
        let fit = |side: usize, room: usize| {
            let v = ((side as f64 * k).round() as usize).clamp(1, room);
            if room - v <= 2 { room } else { v }
        };
        let (fw, fh) = (fit(pw, w), fit(ph, h));
        let made = if (fw, fh) == (pw, ph) {
            play.rgb.clone()
        } else {
            scaled(&play.rgb, pw, (0, 0), &spans(pw, fw), &spans(ph, fh))
        };
        drop(play);
        self.done.store(i + 1, Ordering::Relaxed);
        if (fw, fh) == (w, h) {
            return Some(made);
        }
        let (left, top) = ((w - fw) / 2, (h - fh) / 2);
        let mut out = BARS.repeat(w * h);
        for (row, new) in out.chunks_exact_mut(w * 3).skip(top).zip(made.chunks_exact(fw * 3)) {
            if let Some(r) = row.get_mut(left * 3..(left + fw) * 3) {
                r.copy_from_slice(new);
            }
        }
        Some(out)
    }
}

#[uniffi::export]
impl TimelapseFilm {
    /// The video's size, both sides even.
    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Its frames a second.
    pub fn fps(&self) -> u32 {
        FPS
    }

    /// How many frames it has.
    pub fn frames(&self) -> u32 {
        self.picks.len() as u32
    }

    /// The bits a second to encode it with: four a pixel, two megabits at least.
    pub fn bit_rate(&self) -> u32 {
        (self.width * self.height * 4).max(2_000_000)
    }

    /// The next frame, 32-bit BGRX rows top first; none after the last, or once stopped.
    pub fn next_bgrx(&self) -> Option<Vec<u8>> {
        let rgb = self.next_rgb()?;
        Some(rgb.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*b, *g, *r, 255]).collect())
    }

    /// The next frame as planar YUV with halved colour planes (BT.709, video range): the lightness
    /// rows, then the two colour planes' (I420).
    pub fn next_yuv(&self) -> Option<Vec<u8>> {
        Some(yuv(&self.next_rgb()?, self.width as usize))
    }

    /// Whether it was stopped: the video isn't wanted any more.
    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    /// How many of its frames were asked for so far.
    pub fn done(&self) -> u32 {
        self.done.load(Ordering::Relaxed)
    }
}

impl TimelapseFilm {
    /// The user doesn't want it: the next frame asked for is none.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    /// A film of `frames` made-up frames, a square going across a page: for the tests of the apps'
    /// video writers.
    #[doc(hidden)]
    pub fn sample(width: u32, height: u32, frames: u32) -> Option<TimelapseFilm> {
        let mut film = Film::new(LapseMode::Quality);
        let mut working = Working::default();
        let mut page = Raster::new(width, height);
        for i in 0..frames {
            let (left, green) = (i * 8 % width.max(1), (i * 5 % 200) as u8);
            for (x, y) in (left..(left + 24).min(width)).flat_map(|x| (0..24.min(height)).map(move |y| (x, y))) {
                page.set_pixel(x, y, [200, green, 40, 255]);
            }
            film.push(working.frame(&page, LapseMode::Quality.jpeg())?);
        }
        TimelapseFilm::of(film, None, width.max(height), None)
    }
}

/// RGB rows of an even size as I420, BT.709 in the video range.
fn yuv(rgb: &[u8], width: usize) -> Vec<u8> {
    const Y: [f32; 3] = [0.2126 * 219.0 / 255.0, 0.7152 * 219.0 / 255.0, 0.0722 * 219.0 / 255.0];
    const U: [f32; 3] = [-0.114_572 * 224.0 / 255.0, -0.385_428 * 224.0 / 255.0, 0.5 * 224.0 / 255.0];
    const V: [f32; 3] = [0.5 * 224.0 / 255.0, -0.454_153 * 224.0 / 255.0, -0.045_847 * 224.0 / 255.0];
    let of =
        |k: [f32; 3], px: [f32; 3], zero: f32| (k.iter().zip(px).map(|(k, v)| k * v).sum::<f32>() + zero + 0.5) as u8;
    let (px, _) = rgb.as_chunks::<3>();
    let mut out: Vec<u8> = Vec::with_capacity(px.len() * 3 / 2);
    out.extend(px.iter().map(|p| of(Y, p.map(f32::from), 16.0)));
    let mut second = Vec::with_capacity(px.len() / 4);
    for two in px.chunks_exact(width.max(1) * 2) {
        let (above, below) = two.split_at(width);
        for (a, b) in above.as_chunks::<2>().0.iter().zip(below.as_chunks::<2>().0) {
            let mut sum = [0f32; 3];
            for p in a.iter().chain(b) {
                for (s, v) in sum.iter_mut().zip(p) {
                    *s += f32::from(*v) / 4.0;
                }
            }
            out.push(of(U, sum, 128.0));
            second.push(of(V, sum, 128.0));
        }
    }
    out.extend(second);
    out
}

#[cfg(test)]
#[path = "timelapse_tests.rs"]
mod tests;
