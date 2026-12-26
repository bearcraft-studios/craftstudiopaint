//! A tile's pixels: open while they are worked on, packed while nobody does.
//!
//! Most tiles of a drawing hold one flat colour or a few of them: packed, a page takes a tenth of the
//! memory and less. A tile's pixels open by themselves when they are borrowed (`&*tile.px`) and stay so;
//! what only passes over many tiles [`Px::read`]s them, which leaves a packed one packed. Whatever is
//! packed is unpacked again and compared before the pixels themselves are let go.

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, OnceLock};

use super::{TILE, TILE_BYTES, Tile};

/// Pixels in a tile.
const PIXELS: usize = TILE_BYTES / 4;
/// Pixels in a row of a tile.
const SIDE: usize = TILE as usize;
/// Packed tiles larger than this aren't worth it: they stay open.
const WORTH: usize = TILE_BYTES / 8 * 7;
/// What a tile takes beside its pixels: its two counts, its version and where its pixels are.
const KEEPING: u64 = 96;

/// The bytes of all open tiles.
static OPEN: AtomicU64 = AtomicU64::new(0);
/// The bytes of open tiles past which a new one is packed as it is made.
static MOST_OPEN: AtomicU64 = AtomicU64::new(1 << 30);
/// Tiles that couldn't be unpacked.
static LOST: AtomicU64 = AtomicU64::new(0);

/// The bytes all open tiles take now.
pub fn open_bytes() -> u64 {
    OPEN.load(Relaxed)
}

/// From how many bytes of open tiles on new ones are packed as they are made.
pub fn most_open() -> u64 {
    MOST_OPEN.load(Relaxed)
}

/// Sets [`most_open`].
pub fn set_most_open(bytes: u64) {
    MOST_OPEN.store(bytes, Relaxed);
}

/// How many tiles couldn't be unpacked since the app started. Each was packed, unpacked and compared
/// before it was kept, so it is 0 unless the memory itself failed; when it isn't, the pictures miss a
/// part and no file may be written over a good one.
pub fn lost_tiles() -> u64 {
    LOST.load(Relaxed)
}

/// A tile's `TILE` x `TILE` premultiplied RGBA pixels, row by row.
pub struct Px {
    /// At least one of the two is there.
    open: OnceLock<Open>,
    /// The same pixels packed, once they were since the last change.
    packed: OnceLock<Packed>,
    /// Whether they were laid on the canvas since they were packed (see [`Px::look`]).
    looked: AtomicBool,
}

/// Pixels as they are, counted.
struct Open(Box<[u8]>);

impl Open {
    fn new(px: Box<[u8]>) -> Open {
        OPEN.fetch_add(px.len() as u64, Relaxed);
        Open(px)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        OPEN.fetch_sub(self.0.len() as u64, Relaxed);
    }
}

#[derive(Clone)]
enum Packed {
    /// Every pixel is this one.
    Flat([u8; 4]),
    /// See [`encode`].
    Held(Arc<[u8]>),
    /// Packed they take no less: they stay open.
    Whole,
}

impl Px {
    fn of(open: OnceLock<Open>, packed: OnceLock<Packed>) -> Px {
        Px { open, packed, looked: AtomicBool::new(false) }
    }

    /// Pixels all alike; they take nothing until they are opened.
    pub fn flat(colour: [u8; 4]) -> Px {
        Px::of(OnceLock::new(), OnceLock::from(Packed::Flat(colour)))
    }

    /// `px` packed at once (left open where that saves nothing).
    pub fn packed(px: Box<[u8]>) -> Px {
        match packed_of(&px) {
            Packed::Whole => Px::of(OnceLock::from(Open::new(px)), OnceLock::from(Packed::Whole)),
            small => Px::of(OnceLock::new(), OnceLock::from(small)),
        }
    }

    /// `px` as they are.
    pub fn open(px: Box<[u8]>) -> Px {
        Px::of(OnceLock::from(Open::new(px)), OnceLock::new())
    }

    /// `px` packed at once when `full`, else open.
    fn new(px: Box<[u8]>, full: bool) -> Px {
        if full { Px::packed(px) } else { Px::open(px) }
    }

    /// The colour of every pixel, when they are known to be all alike.
    pub fn colour(&self) -> Option<[u8; 4]> {
        match self.packed.get() {
            Some(Packed::Flat(c)) => Some(*c),
            _ => None,
        }
    }

    /// The pixels to look at in passing: packed ones are unpacked for the caller alone and stay packed.
    pub fn read(&self) -> Reading<'_> {
        match self.open.get() {
            Some(o) => Reading::Open(&o.0),
            None => Reading::Unpacked(self.unpacked()),
        }
    }

    /// The pixels to lay on the canvas: as [`Px::read`], but packed ones laid before stay open from now on while
    /// there is room, since a stroke has the same few tiles of all layers laid frame after frame. (They pack
    /// again at no cost: what they are packed is kept.)
    pub fn look(&self) -> Reading<'_> {
        self.look_with(open_bytes() < most_open() / 4)
    }

    fn look_with(&self, room: bool) -> Reading<'_> {
        // (a flat one is filled as quickly as it is read)
        let packed = !self.is_open() && matches!(self.packed.get(), Some(Packed::Held(_)));
        if packed && self.looked.swap(true, Relaxed) && room { Reading::Open(self) } else { self.read() }
    }

    fn unpacked(&self) -> Box<[u8]> {
        let px = match self.packed.get() {
            Some(Packed::Flat(c)) => Some(flat(*c)),
            Some(Packed::Held(p)) => decode(p),
            Some(Packed::Whole) | None => None,
        };
        px.unwrap_or_else(|| {
            LOST.fetch_add(1, Relaxed);
            flat([0; 4])
        })
    }

    /// Whether they are open.
    pub fn is_open(&self) -> bool {
        self.open.get().is_some()
    }

    /// Whether they are open and may take less packed.
    pub(super) fn may_rest(&self) -> bool {
        self.is_open() && !matches!(self.packed.get(), Some(Packed::Whole))
    }

    /// The same pixels packed (none: they take no less). These stay open, and remember it.
    pub(super) fn rested(&self) -> Option<Px> {
        let open = self.open.get()?;
        match self.packed.get_or_init(|| packed_of(&open.0)) {
            Packed::Whole => None,
            small => Some(Px::of(OnceLock::new(), OnceLock::from(small.clone()))),
        }
    }

    /// The same pixels held apart: packed ones open for these alone, and are let go with them.
    pub(super) fn apart(&self) -> Option<Px> {
        let small = self.packed.get().filter(|_| !self.is_open())?;
        Some(Px::of(OnceLock::new(), OnceLock::from(small.clone())))
    }

    /// The bytes they take in memory.
    pub fn held(&self) -> u64 {
        let packed = match self.packed.get() {
            Some(Packed::Held(p)) => p.len() as u64,
            _ => 0,
        };
        // (a tile open counts as its pixels, which its keeping is nothing beside)
        self.open.get().map_or(KEEPING, |o| o.0.len() as u64) + packed
    }
}

impl From<Box<[u8]>> for Px {
    /// Open, or packed at once when as much is open as may be.
    fn from(px: Box<[u8]>) -> Px {
        Px::new(px, open_bytes() >= most_open())
    }
}

impl From<Vec<u8>> for Px {
    fn from(px: Vec<u8>) -> Px {
        Px::from(px.into_boxed_slice())
    }
}

impl Deref for Px {
    type Target = [u8];

    /// The pixels, open from now on.
    fn deref(&self) -> &[u8] {
        &self.open.get_or_init(|| Open::new(self.unpacked())).0
    }
}

impl DerefMut for Px {
    fn deref_mut(&mut self) -> &mut [u8] {
        self.open.get_or_init(|| Open::new(self.unpacked()));
        self.packed.take();
        match self.open.get_mut() {
            Some(o) => &mut o.0,
            None => &mut [],
        }
    }
}

impl Clone for Px {
    fn clone(&self) -> Px {
        let open = self.open.get().map_or_else(OnceLock::new, |o| OnceLock::from(Open::new(o.0.clone())));
        Px::of(open, self.packed.clone())
    }
}

impl PartialEq for Px {
    fn eq(&self, other: &Px) -> bool {
        match (self.packed.get(), other.packed.get()) {
            (Some(Packed::Flat(a)), Some(Packed::Flat(b))) => a == b,
            // (the same pixels always pack the same way)
            (Some(Packed::Held(a)), Some(Packed::Held(b))) => Arc::ptr_eq(a, b) || a == b,
            (Some(Packed::Flat(_)), Some(Packed::Held(_))) | (Some(Packed::Held(_)), Some(Packed::Flat(_))) => false,
            _ => *self.read() == *other.read(),
        }
    }
}

impl std::fmt::Debug for Px {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let how = match (self.is_open(), self.packed.get()) {
            (true, _) => "open",
            (_, Some(Packed::Flat(_))) => "flat",
            _ => "packed",
        };
        f.debug_struct("Px").field("held", &how).finish_non_exhaustive()
    }
}

/// A tile's pixels looked at in passing (see [`Px::read`]).
pub enum Reading<'a> {
    Open(&'a [u8]),
    Unpacked(Box<[u8]>),
}

impl Deref for Reading<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Reading::Open(px) => px,
            Reading::Unpacked(px) => px,
        }
    }
}

/// Tiles made anew that share one tile for each flat colour.
#[derive(Default)]
pub struct Flats(HashMap<[u8; 4], Arc<Tile>>);

impl Flats {
    /// `px` as a tile (none: nothing is on it).
    pub fn tile(&mut self, px: Px) -> Option<Arc<Tile>> {
        let made = |px: Px| Arc::new(Tile { px, version: super::next_version() });
        match px.colour() {
            Some([0, 0, 0, 0]) => None,
            Some(c) => Some(Arc::clone(self.0.entry(c).or_insert_with(|| made(px)))),
            None => Some(made(px)),
        }
    }
}

fn flat(colour: [u8; 4]) -> Box<[u8]> {
    let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
    if colour != [0; 4] {
        px.as_chunks_mut::<4>().0.fill(colour);
    }
    px
}

/// `px` packed, if it takes less and comes out again as it went in.
fn packed_of(px: &[u8]) -> Packed {
    let (all, _) = px.as_chunks::<4>();
    let Some(first) = all.first().filter(|_| px.len() == TILE_BYTES) else { return Packed::Whole };
    if all.iter().all(|p| p == first) {
        return Packed::Flat(*first);
    }
    match encode(all) {
        Some(p) if p.len() <= WORTH && decode(&p).is_some_and(|out| *out == *px) => Packed::Held(p.into()),
        _ => Packed::Whole,
    }
}

/// The ways a tile is packed, its first byte: up to 16 colours (half a byte a pixel), up to 256 (a byte
/// a pixel), or more, each of its four planes less the row above.
const FEW: u8 = 1;
const SOME: u8 = 2;
const MANY: u8 = 3;

/// A tile's pixels packed: what way, the colours if they are counted (one less than there are, then each),
/// and what stands for the pixels, packed again as a block.
fn encode(all: &[[u8; 4]]) -> Option<Vec<u8>> {
    let mut index = [0u8; PIXELS];
    match colours(all, &mut index) {
        Some(c) if c.len() <= 16 => {
            let mut halves = [0u8; PIXELS / 2];
            for (h, [a, b]) in halves.iter_mut().zip(index.as_chunks::<2>().0) {
                *h = a | b << 4;
            }
            block(FEW, &c, &halves)
        }
        Some(c) => block(SOME, &c, &index),
        None => {
            let mut planes = [[[0u8; SIDE]; SIDE]; 4];
            for (c, plane) in planes.iter_mut().enumerate() {
                let mut above = [0u8; SIDE];
                for (row, from) in plane.iter_mut().zip(all.as_chunks::<SIDE>().0) {
                    let mut now = [0u8; SIDE];
                    for (n, p) in now.iter_mut().zip(from) {
                        *n = p.get(c).copied().unwrap_or(0);
                    }
                    for ((r, n), a) in row.iter_mut().zip(&now).zip(&above) {
                        *r = n.wrapping_sub(*a);
                    }
                    above = now;
                }
            }
            block(MANY, &[], planes.as_flattened().as_flattened())
        }
    }
}

fn block(way: u8, colours: &[[u8; 4]], data: &[u8]) -> Option<Vec<u8>> {
    let head = if way == MANY { 1 } else { 2 + colours.len() * 4 };
    let mut out = vec![0u8; head + lz4_flex::block::get_maximum_output_size(data.len())];
    let (top, body) = out.split_at_mut_checked(head)?;
    let (kind, rest) = top.split_first_mut()?;
    *kind = way;
    if let Some((count, list)) = rest.split_first_mut() {
        *count = colours.len().checked_sub(1)? as u8;
        list.copy_from_slice(colours.as_flattened());
    }
    let n = lz4_flex::block::compress_into(data, body).ok()?;
    out.truncate(head + n);
    Some(out)
}

/// The colours of `all` in the order they come, and which of them each pixel is; none when there are more
/// than 256.
fn colours(all: &[[u8; 4]], index: &mut [u8; PIXELS]) -> Option<Vec<[u8; 4]>> {
    // (places by the colour, half of them empty at the most: 0 empty, else one more than its number)
    const PLACES: usize = 1024;
    let mut places = [(0u16, [0u8; 4]); PLACES];
    let mut out: Vec<[u8; 4]> = Vec::with_capacity(16);
    let mut last = (*all.first()?, 0u8);
    let mut number = |p: [u8; 4]| -> Option<u8> {
        let mut at = (u32::from_le_bytes(p).wrapping_mul(0x9E37_79B1) >> 22) as usize;
        loop {
            let place = places.get_mut(at % PLACES)?;
            if place.0 == 0 {
                let n = u8::try_from(out.len()).ok()?;
                out.push(p);
                *place = (u16::from(n) + 1, p);
                return Some(n);
            }
            if place.1 == p {
                return Some((place.0 - 1) as u8);
            }
            at += 1;
        }
    };
    last.1 = number(last.0)?;
    for (i, p) in index.iter_mut().zip(all) {
        // (most pixels are the one before them)
        if *p != last.0 {
            last = (*p, number(*p)?);
        }
        *i = last.1;
    }
    Some(out)
}

/// The pixels [`encode`] packed; none when `p` isn't what it made.
fn decode(p: &[u8]) -> Option<Box<[u8]>> {
    let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
    let (&way, rest) = p.split_first()?;
    let unpack = |body: &[u8], to: &mut [u8]| {
        let n = lz4_flex::block::decompress_into(body, to).ok()?;
        (n == to.len()).then_some(())
    };
    if way == MANY {
        let mut planes = [[[0u8; SIDE]; SIDE]; 4];
        unpack(rest, planes.as_flattened_mut().as_flattened_mut())?;
        for plane in &mut planes {
            let mut above = [0u8; SIDE];
            for row in plane {
                for (r, a) in row.iter_mut().zip(&above) {
                    *r = r.wrapping_add(*a);
                }
                above = *row;
            }
        }
        let [r, g, b, a] = planes.each_ref().map(|p| p.as_flattened());
        for ((((o, r), g), b), a) in px.as_chunks_mut::<4>().0.iter_mut().zip(r).zip(g).zip(b).zip(a) {
            *o = [*r, *g, *b, *a];
        }
        return Some(px);
    }
    let (&count, rest) = rest.split_first()?;
    let (list, body) = rest.split_at_checked((usize::from(count) + 1) * 4)?;
    let mut colours = [[0u8; 4]; 256];
    for (c, l) in colours.iter_mut().zip(list.as_chunks::<4>().0) {
        *c = *l;
    }
    let of = |i: u8| colours.get(usize::from(i)).copied().unwrap_or_default();
    match way {
        FEW => {
            let mut halves = [0u8; PIXELS / 2];
            unpack(body, &mut halves)?;
            for (o, h) in px.as_chunks_mut::<4>().0.as_chunks_mut::<2>().0.iter_mut().zip(halves) {
                *o = [of(h & 15), of(h >> 4)];
            }
        }
        SOME => {
            let mut index = [0u8; PIXELS];
            unpack(body, &mut index)?;
            for (o, i) in px.as_chunks_mut::<4>().0.iter_mut().zip(index) {
                *o = of(i);
            }
        }
        _ => return None,
    }
    Some(px)
}

#[cfg(test)]
#[path = "px_tests.rs"]
mod tests;
