//! Compositing: the document's layers worked out into one picture over the paper, tile by tile.
//!
//! - The paper, when shown, is the bottom of everything (blending modes work against it).
//! - A layer goes onto what is under it by its blending mode, at its opacity times its pixels'
//!   times what its mask doesn't hide.
//! - A folder works out its layers on their own, then goes on as one layer; a folder passing
//!   through puts its layers straight onto what is under it, faded by its opacity and mask.
//! - Layers clipped to the one under them (the first not clipped) change its picture only where it
//!   has paint, keeping its opacity; the clipping layer and the ones clipped to it then go on
//!   together by its mode, opacity and mask (all measured). Hidden layers show nothing, nor do the
//!   ones clipped to them.
//! - A fill or gradient layer shows its colours everywhere; a vector or text layer its drawn
//!   pixels. A layer's tone turns its own pixels into dots, its border goes round them, its
//!   expression colour shows them in grey or black and white, then its layer colour recolours them.
//! - A layer its keyframes move is drawn from its own pixels through its map joined to its folders'
//!   ([`crate::motion`]), so whatever moves it, its pixels are read once; its tone stays on the canvas
//!   and its border goes round it where it stands (both GUESS).
//!
//! [`Composite`] keeps the result and works out again only the tiles whose layers changed (several
//! at once on the machine's kept threads), and what that took ([`timing`]). While one layer is painted,
//! what lies under it is kept for the tiles the stroke is on ([`Under`]).

mod coarse;
pub mod timing;

pub use coarse::Coarse;

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Instant;

use crate::blend::{self, Px};
use crate::document::{Document, Layer, LayerBlend, LayerId, LayerKind};
use crate::fills::Expression;
use crate::geom::{Affine, IRect, Vec2};
use crate::motion::{Past, joined, moved_tile, moved_versions};
use crate::raster::{Raster, TILE, TILE_BYTES, Tile, next_version};
use crate::rows::{self, Four, ROW, byte};
use crate::selection::distance_to;
use crate::subtool::BlendMode;

const TILE_PX: usize = (TILE * TILE) as usize;

/// One tile's pixels being worked out, premultiplied 0..1.
type Buf = Vec<Px>;

/// The document worked out into one picture, kept between frames.
#[derive(Clone, Debug)]
pub struct Composite {
    picture: Raster,
    /// The picture without the selection layers laid over it (the same tiles where none shows).
    plain: Raster,
    /// What the whole picture was last worked out from (none: never).
    seen: Option<Seen>,
    /// What each tile was worked out from (0: never).
    keys: Vec<u64>,
    /// The correction layers' settings as numbers, kept while they stay.
    corrections: CorrectionKeys,
    /// What lies under the layer being painted.
    under: Under,
    /// How often the tiles' layers were looked over, counted by the tile, and how often a layer's
    /// work went over a tile's pixels ([`timing::lay`]).
    #[cfg(test)]
    looked: usize,
    #[cfg(test)]
    laid: usize,
    /// The tests' "before": every tile looked over whether anything changed or not, and every layer
    /// of a changed one worked out again.
    #[cfg(test)]
    look_always: bool,
    #[cfg(test)]
    lay_always: bool,
    /// The tiles that show a change being dragged ([`Coarse`]), to be worked out from the document again.
    drafted: BTreeSet<(u32, u32)>,
    /// The paper's tile, shared by every tile nothing is painted on.
    paper: Option<(u32, Arc<Tile>)>,
    /// What working the tiles out took since last asked.
    times: timing::ComposeTimes,
}

impl Composite {
    pub fn new(width: u32, height: u32) -> Composite {
        let picture = Raster::new(width, height);
        let (cols, rows) = picture.grid();
        let plain = picture.clone();
        Composite {
            picture,
            plain,
            seen: None,
            keys: vec![0; (cols * rows) as usize],
            corrections: CorrectionKeys::default(),
            under: Under::default(),
            #[cfg(test)]
            looked: 0,
            #[cfg(test)]
            laid: 0,
            #[cfg(test)]
            look_always: false,
            #[cfg(test)]
            lay_always: false,
            drafted: BTreeSet::new(),
            paper: None,
            times: Default::default(),
        }
    }

    /// What working the tiles out took since this was last asked (for the log's slow frames).
    pub fn take_times(&mut self) -> timing::ComposeTimes {
        std::mem::take(&mut self.times)
    }

    /// The picture as last worked out.
    pub fn picture(&self) -> &Raster {
        &self.picture
    }

    /// The picture as last worked out without the selection layers laid over it (read: what the
    /// Navigator, the eyedropper and the tools that refer to other layers see).
    pub fn plain(&self) -> &Raster {
        &self.plain
    }

    /// Hands the pictures kept to `f`, to have their tiles packed.
    pub fn each_picture(&mut self, f: &mut impl FnMut(&mut Raster)) {
        f(&mut self.picture);
        f(&mut self.plain);
    }

    /// Works out again the tiles whose layers changed since the last time; returns how many. What
    /// it took is kept (see [`Composite::take_times`]).
    pub fn update(&mut self, doc: &Document) -> usize {
        self.update_all(doc, false)
    }

    /// [`Composite::update`] but for the tiles that show a change being dragged ([`Coarse::show`]).
    pub fn update_but_drafts(&mut self, doc: &Document) -> usize {
        self.update_all(doc, true)
    }

    /// Tiles that show a change being dragged, until the document's own are worked out again.
    fn draft(&mut self, tiles: impl Iterator<Item = ((u32, u32), Option<Arc<Tile>>)>) {
        let cols = self.picture.grid().0;
        for ((tx, ty), tile) in tiles {
            if let Some(k) = self.keys.get_mut((ty * cols + tx) as usize) {
                *k = 0;
            }
            self.drafted.insert((tx, ty));
            self.plain.set_tile(tx, ty, tile.clone());
            self.picture.set_tile(tx, ty, tile);
        }
    }

    fn update_all(&mut self, doc: &Document, but_drafts: bool) -> usize {
        if (self.picture.width(), self.picture.height()) != doc.size() {
            let times = self.take_times();
            *self = Composite::new(doc.width, doc.height);
            self.times = times;
        }
        let started = Instant::now();
        let (done, effects) = timing::timed(|| self.work_out(doc, but_drafts));
        self.times.add(started.elapsed(), done, effects);
        done
    }

    /// No stroke is under way (any more): what was kept for its next frames goes, but for a little.
    pub fn rest(&mut self) {
        self.under.rest();
    }

    /// The bytes kept for a stroke's next frames.
    pub fn kept(&self) -> usize {
        self.under.bytes
    }

    /// The tiles whose layers changed worked out again; how many.
    fn work_out(&mut self, doc: &Document, but_drafts: bool) -> usize {
        let seen = Seen::of(doc, properties_key(doc, &mut self.corrections));
        let props = seen.props;
        // only the tiles of the layers that changed are looked over, all of them when more than the
        // layers' pixels did; nothing changed (only the view moved): none at all
        let moved = self.seen.as_ref().and_then(|was| moved_since(doc, was, &seen));
        #[cfg(test)]
        let moved = moved.filter(|_| !self.look_always);
        self.seen = Some(seen);
        let (cols, rows) = self.picture.grid();
        let (mut at, painting) = match moved {
            Some(m) => (m.tiles, m.layer),
            None => ((0..rows).flat_map(|ty| (0..cols).map(move |tx| (tx, ty))).collect(), None),
        };
        if !self.drafted.is_empty() {
            if but_drafts {
                at.retain(|t| !self.drafted.contains(t));
            } else {
                at.extend(std::mem::take(&mut self.drafted));
                at.sort_unstable_by_key(|&(tx, ty)| (ty, tx));
                at.dedup();
            }
        }
        #[cfg(test)]
        {
            self.looked += at.len();
        }
        let mut done = 0;
        // the painted ones: the long part, worked out together below
        let mut changed = Vec::new();
        for (tx, ty) in at {
            let (key, painted) = tile_key(doc, props, tx, ty, None);
            let i = (ty * cols + tx) as usize;
            if self.keys.get(i) == Some(&key) {
                continue;
            }
            if let Some(k) = self.keys.get_mut(i) {
                *k = key;
            }
            done += 1;
            if painted {
                changed.push((tx, ty));
            } else {
                // nothing painted here: the paper (or nothing) shows
                let paper = self.paper_tile(doc);
                self.plain.set_tile(tx, ty, paper.clone());
                self.picture.set_tile(tx, ty, paper);
            }
        }
        if changed.is_empty() {
            return done;
        }
        #[cfg(test)]
        let painting = painting.filter(|_| !self.lay_always);
        #[cfg(test)]
        let laid = timing::laid();
        let tiles = match painting {
            Some((id, path)) => self.under.tiles_of(doc, props, id, path, &changed),
            None => tile_pairs_of(doc, &changed),
        };
        #[cfg(test)]
        {
            self.laid += timing::laid() - laid;
        }
        for (&(tx, ty), (tile, plain)) in changed.iter().zip(tiles) {
            // one that came out as it was (painted under something opaque) stays the tile it is, so
            // nothing after this takes it for a changed one
            let same = |r: &Raster, t: &Tile| r.tile(tx, ty).is_some_and(|had| had.px == t.px);
            let tile =
                if same(&self.picture, &tile) { self.picture.tile(tx, ty).cloned() } else { Some(Arc::new(tile)) };
            match plain {
                None => self.plain.set_tile(tx, ty, tile.clone()),
                Some(p) if same(&self.plain, &p) => {}
                Some(p) => self.plain.set_tile(tx, ty, Some(Arc::new(p))),
            }
            self.picture.set_tile(tx, ty, tile);
        }
        done
    }

    /// The paper's own tile (none when it is hidden), made once per colour.
    fn paper_tile(&mut self, doc: &Document) -> Option<Arc<Tile>> {
        if !doc.paper.shows() {
            return None;
        }
        let bytes = doc.paper.colour.with_alpha(1.0).premultiplied_bytes();
        let key = u32::from_le_bytes(bytes);
        if let Some((k, t)) = &self.paper
            && *k == key
        {
            return Some(t.clone());
        }
        let tile = Arc::new(Tile { px: crate::raster::Px::flat(bytes), version: next_version() });
        self.paper = Some((key, tile.clone()));
        Some(tile)
    }
}

/// A document's picture handed out by the tile, each worked out only when asked for: what a tool that
/// refers to other layers looks at.
pub struct ByTile {
    doc: Document,
    /// With the selection layers laid over it.
    overlay: bool,
    paper: Option<Arc<Tile>>,
}

impl ByTile {
    pub fn new(doc: Document, overlay: bool) -> ByTile {
        // (the tile nothing is painted on, kept by a picture of its own)
        let paper = Composite::new(1, 1).paper_tile(&doc);
        ByTile { doc, overlay, paper }
    }

    /// What it is worked out from: another with the same is the same picture.
    pub fn seen(&self) -> Seen {
        Seen::of(&self.doc, properties_key(&self.doc, &mut CorrectionKeys::default()))
    }
}

impl crate::area::Source for ByTile {
    fn size(&self) -> (u32, u32) {
        self.doc.size()
    }

    fn tiles(&self, at: &[(u32, u32)]) -> Vec<Option<Arc<Tile>>> {
        let props = properties_key(&self.doc, &mut CorrectionKeys::default());
        let painted: Vec<(u32, u32)> =
            at.iter().copied().filter(|(tx, ty)| tile_key(&self.doc, props, *tx, *ty, None).1).collect();
        let mut made = painted.iter().zip(tile_pairs_of(&self.doc, &painted)).peekable();
        at.iter()
            .map(|t| match made.next_if(|(m, _)| *m == t) {
                Some((_, (tile, plain))) => Some(Arc::new(plain.filter(|_| !self.overlay).unwrap_or(tile))),
                None => self.paper.clone(),
            })
            .collect()
    }
}

/// What a picture was worked out from: the properties and every layer's and mask's pixels, by their
/// stamps, in the layers' order.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    props: u64,
    stamps: Vec<(u64, u64)>,
}

impl Seen {
    fn of(doc: &Document, props: u64) -> Seen {
        fn go(list: &[Layer], out: &mut Vec<(u64, u64)>) {
            for l in list {
                out.push((l.pixels.stamp(), l.mask.as_ref().map_or(0, |m| m.hidden.stamp())));
                go(&l.children, out);
            }
        }
        let mut stamps = Vec::new();
        go(&doc.layers, &mut stamps);
        Seen { props, stamps }
    }
}

/// The tiles that may have changed between two looks at a document, row by row, and the one layer
/// whose pixels or mask did, with the way to it (its place among its folders' layers, the outermost
/// first); none when several did.
#[derive(Default)]
struct Moved {
    tiles: Vec<(u32, u32)>,
    layer: Option<(LayerId, Vec<usize>)>,
}

/// What changed from `was` to `now` when it is only some layers' pixels, each layer where it stands
/// and able to tell its tiles; none otherwise (the whole picture is looked over).
fn moved_since(doc: &Document, was: &Seen, now: &Seen) -> Option<Moved> {
    struct Walk<'a> {
        was: std::slice::Iter<'a, (u64, u64)>,
        now: std::slice::Iter<'a, (u64, u64)>,
        path: Vec<usize>,
        layers: usize,
        out: Moved,
    }
    fn go(list: &[Layer], outer: bool, w: &mut Walk) -> Option<()> {
        for (i, l) in list.iter().enumerate() {
            w.path.push(i);
            let (was, now) = (w.was.next()?, w.now.next()?);
            let moved = outer || l.moved.is_some() || l.skin.is_some();
            if was != now {
                if moved {
                    return None;
                }
                w.layers += 1;
                w.out.layer = Some((l.id, w.path.clone()));
                if was.0 != now.0 {
                    // a border's band reaches out of the tiles it goes round
                    let r = if l.border.on { l.border.reach().div_ceil(TILE) } else { 0 };
                    let (cols, rows) = l.pixels.grid();
                    for (tx, ty) in l.pixels.changed_since(was.0)? {
                        let across = tx.saturating_sub(r)..(tx + r + 1).min(cols);
                        w.out.tiles.extend(
                            (ty.saturating_sub(r)..(ty + r + 1).min(rows))
                                .flat_map(|y| across.clone().map(move |x| (x, y))),
                        );
                    }
                }
                if was.1 != now.1 {
                    w.out.tiles.extend(l.mask.as_ref()?.hidden.changed_since(was.1)?);
                }
            }
            go(&l.children, moved, w)?;
            w.path.pop();
        }
        Some(())
    }
    if was.props != now.props || was.stamps.len() != now.stamps.len() {
        return None;
    }
    let (was, now) = (was.stamps.iter(), now.stamps.iter());
    let mut w = Walk { was, now, path: Vec::new(), layers: 0, out: Moved::default() };
    go(&doc.layers, false, &mut w)?;
    if w.layers > 1 {
        w.out.layer = None;
    }
    w.out.tiles.sort_unstable_by_key(|&(tx, ty)| (ty, tx));
    w.out.tiles.dedup();
    Some(w.out)
}

/// The most bytes [`Under`] keeps while a stroke goes on: a page seen whole under a brush wider than the
/// window is a couple of thousand tiles at 64 KB each (a tablet has less to spare).
const UNDER_MOST: usize = if cfg!(any(target_os = "android", target_os = "ios")) { 64 << 20 } else { 256 << 20 };
/// The most it keeps between strokes.
const UNDER_RESTS: usize = 16 << 20;

/// What lies under the layer being painted, worked out once for each tile the stroke is on and kept
/// while nothing else of it changes: a stroke's next frame there works out the layer and what is over it
/// alone. Let go of when another layer is painted or a property changes, the tiles longest left first
/// past [`UNDER_MOST`]; a frame's own tiles past that aren't kept at all (letting go of each before it is
/// next wanted would only cost the copying).
#[derive(Clone, Debug, Default)]
struct Under {
    /// The properties and the layer it was kept for.
    of: Option<(u64, LayerId)>,
    tiles: HashMap<(u32, u32), Piles>,
    frame: u64,
    bytes: usize,
}

/// One tile's piles under the layer being painted, one for each list of layers on the way to it (none
/// where nothing lies under it in that list).
#[derive(Clone, Debug)]
struct Piles {
    /// Every other layer's pixels there, as a number.
    key: u64,
    used: u64,
    levels: Arc<Vec<Option<Buf>>>,
}

impl Piles {
    fn bytes(&self) -> usize {
        self.levels.iter().flatten().map(|b| b.len() * size_of::<Px>()).sum()
    }
}

impl Under {
    /// The tiles `at` worked out as [`tile_pairs_of`] does, layer `id` (at `path`) alone having changed.
    fn tiles_of(
        &mut self,
        doc: &Document,
        props: u64,
        id: LayerId,
        path: Vec<usize>,
        at: &[(u32, u32)],
    ) -> Vec<(Tile, Option<Tile>)> {
        if self.of != Some((props, id)) {
            *self = Under { of: Some((props, id)), ..Under::default() };
        }
        self.frame += 1;
        let frame = self.frame;
        let mut todo: Vec<_> = at
            .iter()
            .map(|&(tx, ty)| {
                let key = tile_key(doc, props, tx, ty, Some(id)).0;
                let kept = self.tiles.get_mut(&(tx, ty)).filter(|p| p.key == key).map(|p| {
                    p.used = frame;
                    p.levels.clone()
                });
                if kept.is_none() {
                    self.forget((tx, ty));
                }
                ((tx, ty), key, kept, false)
            })
            .collect();
        // room for the new ones, as many of them as there is
        let each = path.len().max(1) * TILE_PX * size_of::<Px>();
        self.make_room(todo.iter().filter(|t| t.2.is_none()).count() * each, UNDER_MOST);
        let room = UNDER_MOST.saturating_sub(self.bytes) / each;
        for (_, _, _, keeps) in todo.iter_mut().filter(|t| t.2.is_none()).take(room) {
            *keeps = true;
        }
        let done = crate::par::map(&todo, |((tx, ty), _, kept, keeps)| {
            counted(|| {
                let mut way = Way {
                    path: &path,
                    depth: 0,
                    kept: kept.as_deref(),
                    keeps: *keeps,
                    next: 0,
                    piles: Vec::new(),
                    from: timing::laid(),
                };
                (tile_pair_of(doc, *tx, *ty, Some(&mut way)), way.piles)
            })
        });
        let mut out = Vec::with_capacity(at.len());
        for ((place, key, ..), done) in todo.into_iter().zip(done) {
            let (tile, piles) = take_in(done);
            out.push(tile);
            let piles = Piles { key, used: frame, levels: Arc::new(piles) };
            let more = piles.bytes();
            if more > 0 && self.bytes + more <= UNDER_MOST {
                self.bytes += more;
                self.tiles.insert(place, piles);
            }
        }
        out
    }

    /// Lets go of the tiles longest left, but for this frame's, until `need` more bytes stay within `most`.
    fn make_room(&mut self, need: usize, most: usize) {
        if self.bytes + need <= most {
            return;
        }
        let mut old: Vec<_> =
            self.tiles.iter().filter(|(_, p)| p.used < self.frame).map(|(at, p)| (p.used, *at)).collect();
        old.sort_unstable();
        for (_, at) in old {
            if self.bytes + need <= most {
                break;
            }
            self.forget(at);
        }
    }

    /// The stroke is over: keeps no more than [`UNDER_RESTS`].
    fn rest(&mut self) {
        self.frame += 1;
        self.make_room(0, UNDER_RESTS);
    }

    fn forget(&mut self, place: (u32, u32)) {
        if let Some(p) = self.tiles.remove(&place) {
            self.bytes = self.bytes.saturating_sub(p.bytes());
        }
    }
}

/// The way down to the layer being painted, while a tile is worked out: the pile under it in each
/// list on the way is kept, or taken from what was kept.
struct Way<'a> {
    path: &'a [usize],
    /// How many folders down.
    depth: usize,
    /// The piles kept the last time.
    kept: Option<&'a Vec<Option<Buf>>>,
    /// Whether they are to be kept this time.
    keeps: bool,
    next: usize,
    piles: Vec<Option<Buf>>,
    /// The thread's count of what was laid as the tile began: nothing since, nothing to keep.
    from: usize,
}

impl Way<'_> {
    /// The place in the list at hand of the layer painted, or of the folder it is in.
    fn goal(&self) -> Option<usize> {
        self.path.get(self.depth).copied()
    }

    /// The way on into the folder at `at`, when the layer painted is in it.
    fn inside(&mut self, at: usize) -> Option<&mut Self> {
        (self.goal() == Some(at)).then(|| {
            self.depth += 1;
            self
        })
    }

    /// Whether the pile the picture starts from is at hand: nothing under it needs working out.
    fn has_first(&self) -> bool {
        self.goal().is_some() && self.kept.is_some_and(|k| k.get(self.next).is_some_and(Option::is_some))
    }

    /// The next pile as it was kept.
    fn take(&mut self) -> Option<&Buf> {
        let pile = self.kept?.get(self.next).and_then(Option::as_ref);
        self.next += 1;
        pile
    }

    fn keep(&mut self, pile: &Buf) {
        if self.keeps {
            self.piles.push((timing::laid() != self.from).then(|| pile.clone()));
        }
    }
}

/// One tile of the document worked out, as the picture keeps it.
#[cfg(test)]
fn tile_of(doc: &Document, tx: u32, ty: u32) -> Tile {
    tile_pair_of(doc, tx, ty, None).0
}

/// One tile of the document worked out, as the picture keeps it, and without the selection layers
/// laid over it when one shows (none: the same tile). `way` leads to the layer being painted, if one is.
fn tile_pair_of(doc: &Document, tx: u32, ty: u32, way: Option<&mut Way>) -> (Tile, Option<Tile>) {
    let mut buf = AT_HAND.take();
    compose_tile_by(doc, tx, ty, true, false, way, &mut buf);
    let shown = shown_selection_layers(&doc.layers);
    let mut out = (tile_from(&buf), None);
    if !shown.is_empty() {
        lay_selection_layers(&shown, &mut buf, tx, ty, doc.dpi, true);
        out = (tile_from(&buf), Some(out.0));
    }
    AT_HAND.set(buf);
    out
}

thread_local! {
    /// The pixels a thread works a tile out in, their memory kept from one tile to the next: asking the system
    /// for it each time takes longer than a layer does.
    // (it is const: clippy takes Android's way of writing these for one that isn't)
    #[allow(clippy::missing_const_for_thread_local)]
    static AT_HAND: std::cell::Cell<Buf> = const { std::cell::Cell::new(Vec::new()) };
}

/// A tile's worked-out pixels as bytes.
fn tile_from(buf: &[Px]) -> Tile {
    let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
    // (`to_bytes` of each, several numbers at once)
    px.iter_mut().zip(buf.as_flattened()).for_each(|(o, v)| *o = byte(*v) as u8);
    // (open however much is: it is shown next)
    Tile { px: crate::raster::Px::open(px), version: next_version() }
}

/// The document's tiles at `at` worked out, in that order.
#[cfg(test)]
fn tiles_of(doc: &Document, at: &[(u32, u32)]) -> Vec<Tile> {
    tile_pairs_of(doc, at).into_iter().map(|p| p.0).collect()
}

/// The document's tiles at `at` worked out, in that order, each with its plain twin
/// ([`tile_pair_of`]): several at once on the kept threads ([`crate::par`]). Each tile comes from
/// the document alone, so the picture is the same however many threads work on it; what each
/// tile's effects took is handed to this thread's count ([`timing`]).
fn tile_pairs_of(doc: &Document, at: &[(u32, u32)]) -> Vec<(Tile, Option<Tile>)> {
    let done = crate::par::map(at, |&(tx, ty)| counted(|| tile_pair_of(doc, tx, ty, None)));
    done.into_iter().map(take_in).collect()
}

/// What work gave, the filters and effects it worked out, and in the tests how often it went over a
/// tile's pixels on which thread.
type Counted<T> = (T, Vec<timing::EffectTime>, (usize, std::thread::ThreadId));

/// `f`'s work counted on the thread it runs on ([`take_in`] hands the count over).
fn counted<T>(f: impl FnOnce() -> T) -> Counted<T> {
    let from = timing::laid();
    let (out, effects) = timing::timed(f);
    (out, effects, (timing::laid() - from, std::thread::current().id()))
}

/// Work done on another thread for this one, its counts taken in.
fn take_in<T>((out, effects, (laid, by)): Counted<T>) -> T {
    timing::take_in(effects);
    if by != std::thread::current().id() {
        timing::lay_more(laid);
    }
    out
}

/// The old way, which starts new threads for each frame: what [`tiles_of`] is checked and timed
/// against.
#[cfg(test)]
fn tiles_of_spawned(doc: &Document, at: &[(u32, u32)]) -> Vec<Tile> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let mut tiles: Vec<Option<Tile>> = at.iter().map(|_| None).collect();
    let most = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    let threads = most.min(at.len() / 2);
    if threads >= 2 {
        let next = AtomicUsize::new(0);
        // each thread takes the next tile nobody has yet, until none are left
        let work = || {
            timing::timed(|| {
                let mut mine = Vec::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(tx, ty)) = at.get(i) else { break };
                    mine.push((i, tile_of(doc, tx, ty)));
                }
                mine
            })
        };
        let finished = std::thread::scope(|s| {
            let others: Vec<_> =
                (1..threads).filter_map(|_| std::thread::Builder::new().spawn_scoped(s, work).ok()).collect();
            let mut finished = vec![work()];
            // (a thread that fell over leaves its tiles to be worked out below)
            finished.extend(others.into_iter().filter_map(|t| t.join().ok()));
            finished
        });
        for (mine, effects) in finished {
            timing::take_in(effects);
            for (i, tile) in mine {
                if let Some(slot) = tiles.get_mut(i) {
                    *slot = Some(tile);
                }
            }
        }
    }
    at.iter().zip(tiles).map(|(&(tx, ty), tile)| tile.unwrap_or_else(|| tile_of(doc, tx, ty))).collect()
}

/// A premultiplied pixel as bytes, rounded (halves away from 0).
fn to_bytes(p: Px) -> [u8; 4] {
    p.map(|v| {
        // the whole part, and one more from half up: what `round` gives, to the bit (the part left
        // over is exact), without its call into the system's maths for every number
        let x = v.clamp(0.0, 1.0) * 255.0;
        let whole = x as u8;
        whole.saturating_add(u8::from(x - f32::from(whole) >= 0.5))
    })
}

/// A tile's pixels as worked out from the document: the paper, then the layers.
pub fn compose_tile(doc: &Document, tx: u32, ty: u32) -> Buf {
    let mut buf = Vec::new();
    compose_tile_by(doc, tx, ty, true, true, None, &mut buf);
    buf
}

/// [`compose_tile`] the long way: every layer's pixels copied out and put on by the general sums,
/// with none of the short cuts. What the short cuts are checked against.
pub fn compose_tile_long(doc: &Document, tx: u32, ty: u32) -> Buf {
    let mut buf = Vec::new();
    compose_tile_by(doc, tx, ty, false, true, None, &mut buf);
    buf
}

/// Whether a selection layer shows (it and its folders shown): the picture then has them laid
/// over it.
pub fn shows_selection_layers(doc: &Document) -> bool {
    !shown_selection_layers(&doc.layers).is_empty()
}

/// The pixel at (`x`, `y`) as the picture's readers see it (read: the eyedropper's render has no
/// pass laying the selection layers over the picture), as premultiplied bytes.
pub fn pixel_without_selection_layers(doc: &Document, x: u32, y: u32) -> [u8; 4] {
    let mut buf = Vec::new();
    compose_tile_by(doc, x / TILE, y / TILE, true, false, None, &mut buf);
    to_bytes(buf.get(((y % TILE) * TILE + x % TILE) as usize).copied().unwrap_or([0.0; 4]))
}

/// A tile's pixels worked out into `buf`, whatever it held.
fn compose_tile_by(doc: &Document, tx: u32, ty: u32, quick: bool, overlay: bool, way: Option<&mut Way>, buf: &mut Buf) {
    let paper = if doc.paper.shows() {
        let c = doc.paper.colour;
        [c.r, c.g, c.b, 1.0].map(|v| v.clamp(0.0, 1.0))
    } else {
        [0.0; 4]
    };
    buf.clear();
    if !way.as_deref().is_some_and(Way::has_first) {
        buf.resize(TILE_PX, paper);
    }
    compose_list(&doc.layers, buf, tx, ty, doc.dpi, quick, None, way);
    if overlay {
        lay_selection_layers(&shown_selection_layers(&doc.layers), buf, tx, ty, doc.dpi, quick);
    }
}

/// Selection layers are never worked into the picture: each shown one is laid over it, by its own
/// opacity and mode, bottom to top (read).
fn lay_selection_layers(shown: &[&Layer], buf: &mut Buf, tx: u32, ty: u32, dpi: u32, quick: bool) {
    for l in shown {
        let own = content(l, tx, ty, dpi, quick, l.moved, None);
        place(l, &own, buf, tx, ty, l.moved);
    }
}

/// The selection layers that show (they and their folders shown), bottom to top.
fn shown_selection_layers(layers: &[Layer]) -> Vec<&Layer> {
    let mut out = Vec::new();
    for l in layers.iter().filter(|l| l.shows()) {
        if l.selection {
            out.push(l);
        } else if l.is_folder() {
            out.extend(shown_selection_layers(&l.children));
        }
    }
    out
}

/// `layers` (bottom to top) worked out on their own over nothing, as one `width` × `height`
/// picture (what merging layers leaves): each by its mode, opacity, mask, clipping and effects,
/// hidden ones left out. Tiles left clear stay unstored.
pub fn compose_layers(layers: &[Layer], width: u32, height: u32, dpi: u32) -> Raster {
    Raster::by_tile(width, height, |tx, ty| {
        let mut buf = vec![[0.0; 4]; TILE_PX];
        compose_list(layers, &mut buf, tx, ty, dpi, true, None, None);
        if buf.iter().all(|p| p[3] <= 0.0) {
            return None;
        }
        let mut px = vec![0u8; crate::raster::TILE_BYTES].into_boxed_slice();
        for (o, p) in px.as_chunks_mut::<4>().0.iter_mut().zip(&buf) {
            *o = to_bytes(*p);
        }
        // (too faint for a whole step: as good as nothing)
        px.iter().any(|v| *v != 0).then_some(px)
    })
}

/// One layer's own picture as it shows by itself (`content`: a folder's layers worked out, a
/// fill's or gradient's colours, its effects worked in), before its opacity and mask and before its
/// keyframes move it.
pub fn layer_picture(layer: &Layer, width: u32, height: u32, dpi: u32) -> Raster {
    let mut out = Raster::new(width, height);
    let (cols, rows) = out.grid();
    let everywhere = layer.covers_all() || layer.is_folder() || layer.border.on || layer.tone.is_some();
    for ty in 0..rows {
        for tx in 0..cols {
            if !everywhere && layer.pixels.tile(tx, ty).is_none() {
                continue;
            }
            let buf = content(layer, tx, ty, dpi, true, None, None);
            if buf.iter().all(|p| p[3] <= 0.0) {
                continue;
            }
            if let Some(tile) = out.tile_mut(tx, ty) {
                for (o, p) in tile.px.as_chunks_mut::<4>().0.iter_mut().zip(&buf) {
                    *o = to_bytes(*p);
                }
            }
        }
    }
    out.drop_clear_tiles();
    out
}

/// `layer` with its picture and its mask drawn through `m` for good (its own pixels read once): what
/// a file or a selection taking the layer as it shows gets. A gradient layer becomes a raster one.
pub fn layer_through(layer: &Layer, m: Affine) -> Layer {
    let mut out = layer.clone();
    let (cols, rows) = layer.pixels.grid();
    let each = |tile: &dyn Fn(u32, u32) -> Option<Buf>| {
        let mut r = Raster::new(layer.pixels.width(), layer.pixels.height());
        for ty in 0..rows {
            for tx in 0..cols {
                if let Some(t) = tile(tx, ty) {
                    r.set_tile(tx, ty, Some(Arc::new(tile_from(&t))));
                }
            }
        }
        r.drop_clear_tiles();
        r
    };
    if layer.kind == LayerKind::Gradient {
        let bare = Layer {
            tone: None,
            colour: crate::fills::LayerColour::default(),
            expression: Expression::Colour,
            ..layer.clone()
        };
        out.pixels = each(&|tx, ty| Some(content(&bare, tx, ty, 72, true, Some(m), None)));
        out.kind = LayerKind::Raster;
        out.gradient = None;
    } else {
        out.pixels = each(&|tx, ty| moved_tile(&layer.pixels, m, tx, ty, Past::Clear));
    }
    if let (Some(to), Some(from)) = (out.mask.as_mut(), layer.mask.as_ref()) {
        to.hidden = each(&|tx, ty| moved_tile(&from.hidden, m, tx, ty, Past::Edge));
    }
    out.moved = None;
    out
}

/// The pixel at (`x`, `y`) of the document worked out, premultiplied 0..1.
pub fn pixel(doc: &Document, x: u32, y: u32) -> Px {
    let buf = compose_tile(doc, x / TILE, y / TILE);
    buf.get(((y % TILE) * TILE + x % TILE) as usize).copied().unwrap_or([0.0; 4])
}

/// `layers` (bottom to top) worked onto `back` (at the document's `dpi`, for tones); `quick` takes
/// the short cut for the layers showing just their own pixels ([`place_pixels`]); `outer` is the map
/// the folder holding them is drawn through (none: it stands where it is); `way` leads to the layer
/// being painted when it is in here: what lies under it is kept, or taken from what was.
#[allow(clippy::too_many_arguments)]
fn compose_list(
    layers: &[Layer],
    back: &mut Buf,
    tx: u32,
    ty: u32,
    dpi: u32,
    quick: bool,
    outer: Option<Affine>,
    mut way: Option<&mut Way>,
) {
    // the layer painted (or its folder), and the first of the layers it is clipped with
    let goal = way.as_ref().and_then(|w| w.goal());
    let group = goal.map(|g| (1..=g).rev().find(|&k| !layers.get(k).is_some_and(|l| l.clip)).unwrap_or(0));
    let mut i = 0;
    if let (Some(w), Some(first)) = (way.as_deref_mut(), group)
        && let Some(pile) = w.take()
    {
        back.clone_from(pile);
        i = first;
    }
    while let Some(base) = layers.get(i) {
        let first = i;
        // (once for the list: the groups after it are over it)
        let mut inner = if group == Some(first) { way.take() } else { None };
        if let Some(w) = inner.as_deref_mut() {
            w.keep(back);
        }
        // the layers clipped to this one: those right above it with the flag
        let mut j = i + 1;
        while layers.get(j).is_some_and(|l| l.clip) {
            j += 1;
        }
        let clipped = layers.get(i + 1..j).unwrap_or(&[]);
        i = j;
        if base.selection {
            // never in the picture (laid over it after: `compose_tile_by`), and no clipping base (read):
            // the layers clipped to it draw as their own
            for c in clipped {
                compose_list(std::slice::from_ref(c), back, tx, ty, dpi, quick, outer, None);
            }
            continue;
        }
        if base.kind == LayerKind::Correction {
            if base.shows() {
                correct(base, back, tx, ty, joined(base.moved, outer));
            }
            // a correction layer is no clipping base: the layers clipped to it draw as their own
            for c in clipped {
                compose_list(std::slice::from_ref(c), back, tx, ty, dpi, quick, outer, None);
            }
            continue;
        }
        let map = joined(base.moved, outer);
        // (with nothing of its own there, what is clipped to it shows nothing either)
        if !base.shows() || quick && nothing(base, tx, ty, map) {
            continue;
        }
        if base.is_folder() && base.blend == LayerBlend::Through && plain(base) && !clipped.iter().any(Layer::shows) {
            through(base, back, tx, ty, dpi, quick, map, inner.and_then(|w| w.inside(first)));
            continue;
        }
        if quick && map.is_none() && pixels_alone(base) && !clipped.iter().any(Layer::shows) {
            place_pixels(base, back, tx, ty);
            continue;
        }
        // a layer clipped to this one is painted: this one and those between are kept too
        let clip = goal.filter(|g| *g > first && inner.is_some());
        let pile = clip.and(inner.as_deref_mut()).and_then(Way::take).cloned();
        let from = clip.filter(|_| pile.is_some()).unwrap_or(first + 1);
        let mut own = match pile {
            Some(own) => own,
            None => {
                let inside = inner.as_deref_mut().filter(|_| clip.is_none()).and_then(|w| w.inside(first));
                content(base, tx, ty, dpi, quick, map, inside)
            }
        };
        for (k, c) in clipped.iter().enumerate().map(|(k, c)| (first + 1 + k, c)).filter(|(k, _)| *k >= from) {
            if clip == Some(k)
                && let Some(w) = inner.as_deref_mut()
            {
                w.keep(&own);
            }
            if !c.shows() || quick && nothing(c, tx, ty, joined(c.moved, outer)) {
                continue;
            }
            let theirs_map = joined(c.moved, outer);
            if c.kind == LayerKind::Correction {
                // a clipped correction works on the base's own pixels alone
                correct(c, &mut own, tx, ty, theirs_map);
                continue;
            }
            let theirs = content(c, tx, ty, dpi, quick, theirs_map, None);
            timing::lay();
            let fade = own_fade(c);
            let mode = mode_of(c);
            for ((o, s), k) in own.iter_mut().zip(&theirs).zip(mask_factors(c, tx, ty, theirs_map)) {
                if s[3] > 0.0 && o[3] > 0.0 {
                    *o = blend::layer_over(mode, *o, blend::straight(*s), s[3] * fade * k, true);
                }
            }
        }
        place(base, &own, back, tx, ty, map);
        if base.frame.as_ref().is_some_and(|f| f.draw) {
            frame_lines(base, back, tx, ty, map);
        }
    }
}

/// Whether a layer shows nothing at all in a tile (none of its own pixels there, nor its layers'),
/// told without working anything out; false when that can't be told.
fn nothing(layer: &Layer, tx: u32, ty: u32, map: Option<Affine>) -> bool {
    if map.is_some() || layer.border.on || layer.pixels.tile(tx, ty).is_some() {
        return false;
    }
    match layer.kind {
        LayerKind::Fill | LayerKind::Gradient | LayerKind::Correction => false,
        LayerKind::Folder => {
            !layer.anim_folder && layer.children.iter().all(|l| !l.shows() || nothing(l, tx, ty, l.moved))
        }
        _ => true,
    }
}

/// A frame folder's border lines (its own pixels) over what it shows, by its opacity, outside
/// its mask too (measured: the line centred on the frame's edge shows whole).
fn frame_lines(folder: &Layer, back: &mut Buf, tx: u32, ty: u32, map: Option<Affine>) {
    let fade = folder.shown_opacity();
    timing::lay();
    for (b, s) in back.iter_mut().zip(own_pixels(folder, tx, ty, map)) {
        let a = s[3] * fade;
        if a > 0.0 {
            *b = blend::layer_over(BlendMode::Normal, *b, blend::straight(s), a, false);
        }
    }
}

/// A correction layer worked on what is under it (`back`), as far as its opacity and mask let it.
fn correct(layer: &Layer, back: &mut Buf, tx: u32, ty: u32, map: Option<Affine>) {
    let Some(c) = &layer.correction else { return };
    let started = timing::start();
    timing::lay();
    let fade = layer.shown_opacity();
    // a correction going by brightness alone: its colours worked out once
    let by_brightness = c.by_brightness();
    for (p, k) in back.iter_mut().zip(mask_factors(layer, tx, ty, map)) {
        let a = p[3];
        let t = fade * k;
        if a <= 0.0 || t <= 0.0 {
            continue;
        }
        let straight = [p[0], p[1], p[2]].map(|v| ((v / a).clamp(0.0, 1.0) * 255.0).round() as u8);
        let done = match &by_brightness {
            Some(b) => b.get(crate::gradmap::GradientMap::level_of(straight)).copied().unwrap_or(straight),
            None => c.colour(straight),
        };
        for (i, v) in done.iter().enumerate() {
            if let Some(o) = p.get_mut(i) {
                let to = f32::from(*v) / 255.0 * a;
                *o += (to - *o) * t;
            }
        }
    }
    timing::record(c.name(), layer, started);
}

/// Whether a layer has no effect of its own (a tone or a layer colour).
pub(crate) fn plain(layer: &Layer) -> bool {
    layer.tone.is_none()
        && !layer.colour.on
        && !layer.border.on
        && layer.expression == Expression::Colour
        && layer.frame.is_none()
}

/// A layer's stored pixels in a tile, drawn through `map` when something moves it.
fn own_pixels(layer: &Layer, tx: u32, ty: u32, map: Option<Affine>) -> Buf {
    let clear = || vec![[0.0; 4]; TILE_PX];
    match map {
        None => layer.pixels.tile(tx, ty).map_or_else(clear, |t| {
            t.px.look().as_chunks::<4>().0.iter().map(|p| p.map(|v| f32::from(v) / 255.0)).collect()
        }),
        Some(m) => moved_tile(&layer.pixels, m, tx, ty, Past::Clear).unwrap_or_else(clear),
    }
}

/// A layer's own pixels in a tile (a folder's layers worked out on their own), drawn through `map`
/// (its own joined to its folders'; none: where they are), its tone and layer colour applied, before
/// its opacity and mask; `way` as in [`compose_list`], for the folder's layers.
fn content(layer: &Layer, tx: u32, ty: u32, dpi: u32, quick: bool, map: Option<Affine>, way: Option<&mut Way>) -> Buf {
    timing::lay();
    let mut buf = match layer.kind {
        LayerKind::Raster
        | LayerKind::Vector
        | LayerKind::Text
        | LayerKind::Balloon
        | LayerKind::Streams
        | LayerKind::Image
        | LayerKind::Model3D => own_pixels(layer, tx, ty, map),
        LayerKind::Folder => {
            let mut buf = vec![[0.0; 4]; TILE_PX];
            lay_skins(layer, &mut buf, tx, ty, dpi, quick, map);
            compose_list(&layer.children, &mut buf, tx, ty, dpi, quick, map, way);
            buf
        }
        LayerKind::Fill => {
            let c = layer.fill.clamped();
            vec![[c.r * c.a, c.g * c.a, c.b * c.a, c.a]; TILE_PX]
        }
        LayerKind::Gradient => match &layer.gradient {
            Some(g) => {
                let ramp = g.layer_ramp();
                let at = |i: u32| (tx * TILE + i % TILE, ty * TILE + i / TILE);
                match map.map(Affine::inverse) {
                    None => (0..TILE_PX as u32).map(|i| g.at_on(&ramp, at(i).0, at(i).1)).collect(),
                    Some(Some(back)) => (0..TILE_PX as u32)
                        .map(|i| {
                            let p = back.apply(Vec2::new(at(i).0 as f32 + 0.5, at(i).1 as f32 + 0.5));
                            g.at_point(&ramp, p.x, p.y)
                        })
                        .collect(),
                    // scaled to nothing
                    Some(None) => vec![[0.0; 4]; TILE_PX],
                }
            }
            // (being dragged out: a draft of it, see `optools::draft_gradient`)
            None => own_pixels(layer, tx, ty, map),
        },
        // worked on what is under it instead (see `correct`)
        LayerKind::Correction => vec![[0.0; 4]; TILE_PX],
    };
    if let Some(tone) = &layer.tone {
        let started = timing::start();
        // with Reflect layer opacity the opacity works inside the tone (see `own_fade`)
        let k = if tone.reflect_opacity { layer.shown_opacity() } else { 1.0 };
        for (i, p) in buf.iter_mut().enumerate() {
            let i = i as u32;
            *p = tone.apply_at(*p, tx * TILE + i % TILE, ty * TILE + i / TILE, dpi, k);
        }
        timing::record(timing::TONE, layer, started);
    }
    if layer.border.on && (layer.kind == LayerKind::Raster || layer.kind.drawn()) {
        let started = timing::start();
        border(layer, &mut buf, tx, ty, map);
        timing::record(timing::BORDER, layer, started);
    }
    if layer.expression != Expression::Colour {
        let started = timing::start();
        for p in buf.iter_mut() {
            *p = layer.expression.apply(*p);
        }
        timing::record(timing::EXPRESSION, layer, started);
    }
    if layer.colour.on {
        let started = timing::start();
        for p in buf.iter_mut() {
            *p = layer.colour.apply(*p);
        }
        timing::record(timing::LAYER_COLOUR, layer, started);
    }
    buf
}

/// A layer's border band put under its pixels in tile (`tx`, `ty`): each pixel covered by how far
/// it is from the nearest drawn pixel (within the band's reach, across the tiles round it).
fn border(layer: &Layer, buf: &mut Buf, tx: u32, ty: u32, map: Option<Affine>) {
    let b = &layer.border;
    let reach = b.reach() as i32;
    let size = TILE as i32 + 2 * reach;
    let (x0, y0) = ((tx * TILE) as i32 - reach, (ty * TILE) as i32 - reach);
    let area = IRect::new(x0, y0, x0 + size, y0 + size);
    let n = size as usize;
    let mut on = vec![false; n * n];
    let mut any = false;
    for (cx, cy) in layer.pixels.tiles_in(area) {
        let mut mark = |i: usize| {
            let (x, y) = (
                (cx * TILE) as i32 + (i as u32 % TILE) as i32 - x0,
                (cy * TILE) as i32 + (i as u32 / TILE) as i32 - y0,
            );
            if x >= 0
                && y >= 0
                && x < size
                && y < size
                && let Some(o) = on.get_mut(y as usize * n + x as usize)
            {
                *o = true;
                any = true;
            }
        };
        match map {
            None => {
                let Some(tile) = layer.pixels.tile(cx, cy) else { continue };
                for (i, _) in tile.px.look().as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] > 0) {
                    mark(i);
                }
            }
            // drawn where it has been moved to (a share too small for a byte is clear)
            Some(m) => {
                let Some(tile) = moved_tile(&layer.pixels, m, cx, cy, Past::Clear) else { continue };
                for (i, _) in tile.iter().enumerate().filter(|(_, p)| p[3] * 255.0 >= 0.5) {
                    mark(i);
                }
            }
        }
    }
    if !any {
        return;
    }
    let d = distance_to(&on, size as u32, size as u32, true, false);
    let c = b.colour.clamped();
    for (i, p) in buf.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % TILE) as usize + reach as usize, (i as u32 / TILE) as usize + reach as usize);
        let k = d.get(y * n + x).map_or(0.0, |d| b.cover(*d));
        if k <= 0.0 {
            continue;
        }
        let under = [c.r * k, c.g * k, c.b * k, k];
        let rest = 1.0 - p[3];
        *p = [p[0] + under[0] * rest, p[1] + under[1] * rest, p[2] + under[2] * rest, p[3] + under[3] * rest];
    }
}

/// How much of each pixel a layer's mask lets through (all of it without a mask, or with it off),
/// the mask drawn through `map` with its layer: what it hides at the canvas's edge, it hides past it.
fn mask_factors(layer: &Layer, tx: u32, ty: u32, map: Option<Affine>) -> Vec<f32> {
    let whole = || vec![1.0; TILE_PX];
    let Some(mask) = layer.mask.as_ref().filter(|m| m.enabled) else { return whole() };
    match map {
        None => mask.hidden.tile(tx, ty).map_or_else(whole, |t| {
            t.px.look().as_chunks::<4>().0.iter().map(|p| 1.0 - f32::from(p[3]) / 255.0).collect()
        }),
        Some(m) => moved_tile(&mask.hidden, m, tx, ty, Past::Edge)
            .map_or_else(whole, |t| t.iter().map(|p| 1.0 - p[3]).collect()),
    }
}

fn mode_of(layer: &Layer) -> BlendMode {
    match layer.blend {
        LayerBlend::Mode(m) => m,
        LayerBlend::Through => BlendMode::Normal,
    }
}

/// `own` (a layer's or a clipping group's pixels) onto `back` by the layer's mode, opacity and
/// mask.
fn place(layer: &Layer, own: &Buf, back: &mut Buf, tx: u32, ty: u32, map: Option<Affine>) {
    let fade = own_fade(layer);
    let mode = mode_of(layer);
    timing::lay();
    for ((b, s), k) in back.iter_mut().zip(own).zip(mask_factors(layer, tx, ty, map)) {
        let a = s[3] * fade * k;
        if a > 0.0 {
            *b = blend::layer_over(mode, *b, blend::straight(*s), a, false);
        }
    }
}

/// How far a layer's own pixels are faded as they go on: by its opacity, unless its tone took the
/// opacity in already (Reflect layer opacity), then not at all.
fn own_fade(layer: &Layer) -> f32 {
    if layer.tone.is_some_and(|t| t.reflect_opacity) { 1.0 } else { layer.shown_opacity() }
}

/// Whether a layer shows just its own pixels: nothing to work out between them and [`place`].
fn pixels_alone(layer: &Layer) -> bool {
    plain(layer)
        && (layer.kind == LayerKind::Gradient && layer.gradient.is_none()
            || matches!(
                layer.kind,
                LayerKind::Raster
                    | LayerKind::Vector
                    | LayerKind::Text
                    | LayerKind::Balloon
                    | LayerKind::Streams
                    | LayerKind::Image
                    | LayerKind::Model3D
            ))
}

/// Each byte as a share of 1 (`v / 255`), worked out once.
// (in a constant an index out of range doesn't build, and `get_mut` isn't to be had there)
#[allow(clippy::indexing_slicing)]
const UNIT: [f32; 256] = {
    let mut shares = [0.0; 256];
    let mut i = 0;
    while i < 256 {
        shares[i] = i as f32 / 255.0;
        i += 1;
    }
    shares
};

#[inline]
fn unit(v: u8) -> f32 {
    UNIT.get(usize::from(v)).copied().unwrap_or(0.0)
}

/// A layer showing just its own pixels put onto `back` by its mode, opacity and mask: what
/// [`content`] then [`place`] leave, to the bit, without the copies between (nothing at all where
/// the layer has no tile), and by the normal mode's own sums when that is its mode.
fn place_pixels(layer: &Layer, back: &mut Buf, tx: u32, ty: u32) {
    let Some(tile) = layer.pixels.tile(tx, ty) else { return };
    timing::lay();
    let fade = layer.shown_opacity();
    let mode = mode_of(layer);
    let pixels = tile.px.look();
    let pixels = pixels.as_chunks::<4>().0;
    let hidden = layer.mask.as_ref().filter(|m| m.enabled).and_then(|m| m.hidden.tile(tx, ty));
    let hidden = hidden.map(|h| h.px.look());
    let hidden = hidden.as_ref().map(|h| h.as_chunks::<4>().0);
    if matches!(mode, BlendMode::Normal | BlendMode::Multiply) {
        let (mut own, mut under): (Four, Four) = ([[0.0; ROW]; 4], [[0.0; ROW]; 4]);
        for (j, (back, px)) in back.chunks_mut(ROW).zip(pixels.chunks(ROW)).enumerate() {
            if px.iter().fold(0, |any, p| any | u32::from_le_bytes(*p)) >> 24 == 0 {
                continue;
            }
            rows::apart(px, &mut own);
            let mut a = own[3].map(|a| a * fade);
            if let Some(hidden) = hidden {
                let row = hidden.iter().skip(j * ROW);
                a.iter_mut().zip(row).for_each(|(a, h)| *a *= 1.0 - unit(h[3]));
            }
            rows::split(back, &mut under);
            rows::lay(mode, &mut under, &rows::straight(&own), &a, 1.0, ROW);
            rows::join(&under, back);
        }
        return;
    }
    let put = |b: &mut Px, p: &[u8; 4], k: f32| {
        if p[3] == 0 {
            return;
        }
        let s = p.map(unit);
        let a = s[3] * fade * k;
        if a > 0.0 {
            *b = blend::layer_over(mode, *b, blend::straight(s), a, false);
        }
    };
    match hidden {
        Some(hidden) => {
            for ((b, p), h) in back.iter_mut().zip(pixels).zip(hidden) {
                put(b, p, 1.0 - unit(h[3]));
            }
        }
        None => {
            for (b, p) in back.iter_mut().zip(pixels) {
                put(b, p, 1.0);
            }
        }
    }
}

/// A folder passing through: its layers straight onto `back`, the change faded by the folder's
/// opacity and mask.
#[allow(clippy::too_many_arguments)]
fn through(
    folder: &Layer,
    back: &mut Buf,
    tx: u32,
    ty: u32,
    dpi: u32,
    quick: bool,
    map: Option<Affine>,
    way: Option<&mut Way>,
) {
    let before = back.clone();
    lay_skins(folder, back, tx, ty, dpi, quick, map);
    compose_list(&folder.children, back, tx, ty, dpi, quick, map, way);
    let fade = folder.shown_opacity();
    let factors = mask_factors(folder, tx, ty, map);
    if fade >= 1.0 && factors.iter().all(|k| *k >= 1.0) {
        return;
    }
    timing::lay();
    for ((b, was), k) in back.iter_mut().zip(&before).zip(factors) {
        *b = blend::lerp4(*was, *b, fade * k);
    }
}

/// An animation folder's onion skins onto `back`, under its cels: the farther first, each cel's
/// picture in its skin's colour (or its own) at its skin's opacity.
fn lay_skins(folder: &Layer, back: &mut Buf, tx: u32, ty: u32, dpi: u32, quick: bool, map: Option<Affine>) {
    if !folder.anim_folder {
        return;
    }
    let mut skins: Vec<&Layer> = folder.children.iter().filter(|l| l.skin.is_some() && l.visible).collect();
    if skins.is_empty() {
        return;
    }
    skins.sort_by_key(|l| std::cmp::Reverse(l.skin.map_or(0, |s| s.order)));
    for l in skins {
        let Some(skin) = l.skin else { continue };
        let mut shown = l.clone();
        shown.cel_hidden = false;
        shown.skin = None;
        let own = content(&shown, tx, ty, dpi, quick, joined(joined(l.moved, skin.moved), map), None);
        for (b, s) in back.iter_mut().zip(&own) {
            let a = s[3] * skin.opacity * l.opacity.clamp(0.0, 1.0);
            if a > 0.0 {
                let rgb = skin.tint.unwrap_or_else(|| blend::straight(*s));
                *b = blend::normal_over(*b, rgb, a);
            }
        }
    }
}

/// The correction layers' settings as numbers, in the layers' order: worked out again only for the
/// ones that changed (it goes by way of text).
#[derive(Clone, Debug, Default)]
struct CorrectionKeys {
    known: Vec<(crate::adjust::Correction, u64)>,
    /// The next one asked for, counted from the first layer.
    next: usize,
    #[cfg(test)]
    spelled: usize,
}

impl CorrectionKeys {
    fn key(&mut self, c: &crate::adjust::Correction) -> u64 {
        let i = self.next;
        self.next += 1;
        if let Some((known, k)) = self.known.get(i)
            && known == c
        {
            return *k;
        }
        #[cfg(test)]
        {
            self.spelled += 1;
        }
        let k = correction_key(c);
        self.known.truncate(i);
        self.known.push((c.clone(), k));
        k
    }
}

/// A correction's settings as a number (they change the tiles under a correction layer).
fn correction_key(c: &crate::adjust::Correction) -> u64 {
    format!("{c:?}").bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// A number standing for every layer property that changes the picture (not the pixels).
fn properties_key(doc: &Document, corrections: &mut CorrectionKeys) -> u64 {
    corrections.next = 0;
    let mut h = Hasher::new();
    h.add(u64::from(doc.paper.shows()));
    h.add(u64::from(u32::from_le_bytes(doc.paper.colour.premultiplied_bytes())));
    fn go(list: &[Layer], h: &mut Hasher, corrections: &mut CorrectionKeys) {
        h.add(list.len() as u64);
        for l in list {
            h.add(l.id);
            h.add(u64::from(l.shows()) | u64::from(l.clip) << 1 | (l.kind as u64) << 2);
            h.add(l.skin.map_or(0, |s| {
                let t = s.tint.map_or(0, |c| c.iter().fold(0u64, |h, v| (h << 16) ^ u64::from(v.to_bits() >> 16)));
                (1 + (u64::from(s.opacity.to_bits()) << 8)) ^ t ^ u64::from(s.order)
            }));
            for m in [l.moved, l.skin.and_then(|s| s.moved)] {
                h.add(m.map_or(0, |m| 1 + map_key(m)));
            }
            h.add(u64::from(l.shown_opacity().to_bits()));
            h.add(l.blend.code() as u64);
            h.add(l.mask.as_ref().map_or(0, |m| 1 + u64::from(m.enabled)));
            h.add(u64::from(u32::from_le_bytes(l.fill.premultiplied_bytes())));
            h.add(l.gradient.as_ref().map_or(0, |g| g.key()));
            h.add(l.tone.as_ref().map_or(0, |t| t.key()));
            h.add(l.border.key());
            h.add(l.expression.key());
            h.add(l.correction.as_ref().map_or(0, |c| corrections.key(c)));
            let c = &l.colour;
            h.add(u64::from(c.on) << 63 | u64::from(c.main.rgb_hex()) << 24 | u64::from(c.sub.rgb_hex()));
            go(&l.children, h, corrections);
        }
    }
    go(&doc.layers, &mut h, corrections);
    h.0
}

/// A map as a number.
fn map_key(m: Affine) -> u64 {
    let mut h = Hasher::new();
    for v in [m.a, m.b, m.c, m.d, m.e, m.f] {
        h.add(u64::from(v.to_bits()));
    }
    h.0 >> 1
}

/// What tile (`tx`, `ty`) is worked out from: the properties and every picture's version there;
/// and whether anything is painted there at all. `but`'s own pixels and mask left out (a layer that
/// stands where it is, in folders that do).
fn tile_key(doc: &Document, props: u64, tx: u32, ty: u32, but: Option<LayerId>) -> (u64, bool) {
    let mut h = Hasher::new();
    h.add(props);
    let mut painted = false;
    type At = (u32, u32, Option<LayerId>);
    fn go(list: &[Layer], h: &mut Hasher, painted: &mut bool, at: At, outer: Option<Affine>) {
        let (tx, ty, but) = at;
        for l in list {
            if but == Some(l.id) {
                go(&l.children, h, painted, at, outer);
                continue;
            }
            // moved, as itself or as an onion skin: the tiles it is drawn from, wherever they are
            let map = joined(l.moved, outer);
            let skin = l.skin.map(|s| joined(joined(l.moved, s.moved), outer)).filter(|m| *m != map);
            for m in [map, skin.flatten()].into_iter().flatten() {
                let reach = if l.border.on { l.border.reach() as f32 } else { 0.0 };
                *painted |= moved_versions(&l.pixels, m, (tx, ty), reach, Past::Clear, &mut |v| h.add(v));
                if let Some(mask) = &l.mask {
                    moved_versions(&mask.hidden, m, (tx, ty), 0.0, Past::Edge, &mut |v| h.add(v));
                }
            }
            if let Some(Some(m)) = skin {
                go(&l.children, h, painted, at, Some(m));
            }
            if map.is_some() {
                *painted |= l.covers_all() || l.kind == LayerKind::Correction;
                go(&l.children, h, painted, at, map);
                continue;
            }
            let v = l.pixels.tile_version(tx, ty);
            let m = l.mask.as_ref().map_or(0, |m| m.hidden.tile_version(tx, ty));
            *painted |= v != 0 || l.covers_all() || l.kind == LayerKind::Correction;
            h.add(v);
            h.add(m);
            if l.border.on {
                // the band reaches in from the tiles round this one
                let r = i64::from(l.border.reach().div_ceil(TILE));
                for dy in -r..=r {
                    for dx in -r..=r {
                        let (nx, ny) = (i64::from(tx) + dx, i64::from(ty) + dy);
                        if (dx, dy) == (0, 0) || nx < 0 || ny < 0 {
                            continue;
                        }
                        let v = l.pixels.tile_version(nx as u32, ny as u32);
                        *painted |= v != 0;
                        h.add(v);
                    }
                }
            }
            go(&l.children, h, painted, at, None);
        }
    }
    go(&doc.layers, &mut h, &mut painted, (tx, ty, but), None);
    (h.0.max(1), painted)
}

/// FNV-1a over 64-bit words.
struct Hasher(u64);

impl Hasher {
    fn new() -> Hasher {
        Hasher(0xcbf2_9ce4_8422_2325)
    }

    fn add(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colour::Rgba;
    use crate::document::{LayerId, LayerKind, Mask};
    use crate::geom::IRect;

    fn fill_rect(raster: &mut Raster, rect: IRect, rgba: [u8; 4]) {
        fill(raster, rect, rgba);
    }

    /// A document of `w` × `h` on white paper with its first layer filled with `rgba` (straight
    /// bytes) over `rect`.
    fn fill(raster: &mut Raster, rect: IRect, rgba: [u8; 4]) {
        let a = f32::from(rgba[3]) / 255.0;
        let px = [0, 1, 2].map(|i| (f32::from(rgba[i]) * a).round() as u8);
        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                raster.set_pixel(x as u32, y as u32, [px[0], px[1], px[2], rgba[3]]);
            }
        }
    }

    fn bytes(doc: &Document, x: u32, y: u32) -> [u8; 4] {
        to_bytes(pixel(doc, x, y))
    }

    #[test]
    fn layers_go_over_the_paper_by_their_modes_and_opacities() {
        let mut d = Document::new(100, 100, 72);
        let one = d.layers[0].id;
        fill(&mut d.layer_mut(one).unwrap().pixels, IRect::new(0, 0, 50, 100), [160, 160, 160, 255]);
        let two = d.add_layer();
        fill(&mut d.layer_mut(two).unwrap().pixels, IRect::new(0, 0, 100, 50), [100, 100, 100, 255]);
        d.layer_mut(two).unwrap().blend = LayerBlend::Mode(BlendMode::Multiply);
        // multiply: 160 × 100 / 255 = 63; over the paper alone: 100
        assert_eq!(bytes(&d, 10, 10), [63, 63, 63, 255]);
        assert_eq!(bytes(&d, 80, 10), [100, 100, 100, 255]);
        assert_eq!(bytes(&d, 10, 80), [160, 160, 160, 255]);
        assert_eq!(bytes(&d, 80, 80), [255, 255, 255, 255]);
        // half opacity
        d.layer_mut(two).unwrap().opacity = 0.5;
        assert_eq!(bytes(&d, 10, 10), [111, 111, 111, 255]);
        // hidden: nothing
        d.layer_mut(two).unwrap().visible = false;
        assert_eq!(bytes(&d, 10, 10), [160, 160, 160, 255]);
        // no paper: the layers alone
        d.paper.visible = false;
        assert_eq!(bytes(&d, 80, 80), [0, 0, 0, 0]);
    }

    #[test]
    fn clipped_layers_show_only_over_the_layer_under_them() {
        let mut d = Document::new(64, 64, 72);
        let base = d.layers[0].id;
        fill(&mut d.layer_mut(base).unwrap().pixels, IRect::new(0, 0, 32, 64), [0, 0, 255, 128]);
        let top = d.add_layer();
        fill(&mut d.layer_mut(top).unwrap().pixels, IRect::new(0, 0, 64, 64), [255, 0, 0, 255]);
        d.layer_mut(top).unwrap().clip = true;
        d.paper.visible = false;
        // red only where the base is, keeping the base's opacity
        assert_eq!(bytes(&d, 10, 10), [128, 0, 0, 128]);
        assert_eq!(bytes(&d, 40, 10), [0, 0, 0, 0]);
        // the base's opacity fades the group
        d.layer_mut(base).unwrap().opacity = 0.5;
        assert_eq!(bytes(&d, 10, 10), [64, 0, 0, 64]);
        // a hidden base hides what is clipped to it
        d.layer_mut(base).unwrap().visible = false;
        assert_eq!(bytes(&d, 10, 10), [0, 0, 0, 0]);
    }

    #[test]
    fn selection_layers_are_laid_over_the_picture_and_never_worked_into_it() {
        // read: the renderer leaves selection layers out of the picture; each shown one is drawn over
        // it by its own opacity and mode; a layer clipped to one draws as its own
        let mut d = Document::new(64, 64, 72);
        let low = d.layers[0].id;
        fill(&mut d.layer_mut(low).unwrap().pixels, IRect::new(0, 0, 32, 64), [0, 0, 0, 255]);
        d.layer_mut(low).unwrap().selection = true;
        let top = d.add_layer();
        fill(&mut d.layer_mut(top).unwrap().pixels, IRect::new(0, 0, 64, 64), [255, 0, 0, 255]);
        d.paper.visible = false;
        // under the red layer in the list, yet over it on the canvas
        assert_eq!(bytes(&d, 10, 10), [0, 0, 0, 255]);
        assert_eq!(bytes(&d, 40, 10), [255, 0, 0, 255]);
        // by its own opacity
        d.layer_mut(low).unwrap().opacity = 0.5;
        assert_eq!(bytes(&d, 10, 10), [128, 0, 0, 255]);
        // the red layer clipped to it draws as its own
        d.layer_mut(top).unwrap().clip = true;
        assert_eq!(bytes(&d, 40, 10), [255, 0, 0, 255]);
        // hidden, or in a hidden folder, it shows nowhere; merged pictures leave it out
        d.layer_mut(low).unwrap().visible = false;
        assert_eq!(bytes(&d, 10, 10), [255, 0, 0, 255]);
        d.layer_mut(low).unwrap().visible = true;
        let merged = compose_layers(&d.layers, 64, 64, 72);
        assert_eq!(merged.pixel(10, 10), [255, 0, 0, 255]);
    }

    #[test]
    fn the_kept_plain_picture_has_no_selection_layer_laid_over_it() {
        // read: the Navigator's, the eyedropper's and the referring tools' renders lay no selection
        // layer over the picture; the kept picture without them follows every change
        let mut d = Document::new(130, 70, 72);
        let low = d.layers[0].id;
        fill(&mut d.layer_mut(low).unwrap().pixels, IRect::new(0, 0, 130, 70), [0, 0, 255, 255]);
        let sel = d.add_layer();
        fill(&mut d.layer_mut(sel).unwrap().pixels, IRect::new(0, 0, 100, 70), [0, 0, 0, 255]);
        d.layer_mut(sel).unwrap().selection = true;
        let mut c = Composite::new(130, 70);
        c.update(&d);
        assert_eq!((c.picture().pixel(10, 10), c.plain().pixel(10, 10)), ([0, 0, 0, 255], [0, 0, 255, 255]));
        assert_eq!(c.plain().pixel(120, 60), [0, 0, 255, 255]);
        assert_eq!(pixel_without_selection_layers(&d, 10, 10), c.plain().pixel(10, 10));
        // painted under it: the plain picture follows
        fill(&mut d.layer_mut(low).unwrap().pixels, IRect::new(0, 0, 20, 20), [255, 0, 0, 255]);
        c.update(&d);
        assert_eq!((c.picture().pixel(10, 10), c.plain().pixel(10, 10)), ([0, 0, 0, 255], [255, 0, 0, 255]));
        // hidden: the two the same, tile for tile
        d.layer_mut(sel).unwrap().visible = false;
        c.update(&d);
        assert_eq!(c.picture().pixel(10, 10), [255, 0, 0, 255]);
        for (tx, ty) in [(0, 0), (1, 0), (2, 1)] {
            assert!(Arc::ptr_eq(c.picture().tile(tx, ty).unwrap(), c.plain().tile(tx, ty).unwrap()), "{tx} {ty}");
        }
    }

    #[test]
    fn masks_hide_and_folders_go_on_whole_or_through() {
        let mut d = Document::new(64, 64, 72);
        let one = d.layers[0].id;
        fill(&mut d.layer_mut(one).unwrap().pixels, IRect::new(0, 0, 64, 64), [200, 200, 200, 255]);
        // a mask hiding the left half (fully) and half of the next quarter
        let mut hidden = Raster::new(64, 64);
        fill(&mut hidden, IRect::new(0, 0, 32, 64), [0, 0, 0, 255]);
        fill(&mut hidden, IRect::new(32, 0, 48, 64), [0, 0, 0, 128]);
        d.layer_mut(one).unwrap().mask = Some(Mask { hidden, enabled: true, linked: true });
        assert_eq!(bytes(&d, 10, 10), [255, 255, 255, 255]);
        assert_eq!(bytes(&d, 40, 10), [228, 228, 228, 255]);
        assert_eq!(bytes(&d, 60, 10), [200, 200, 200, 255]);
        // a mask turned off hides nothing
        d.layer_mut(one).unwrap().mask.as_mut().unwrap().enabled = false;
        assert_eq!(bytes(&d, 10, 10), [200, 200, 200, 255]);
        // a folder holding a multiply layer: through, it multiplies with the layer under the
        // folder; on its own (normal), with nothing, so it just goes over
        let folder = d.add_above(Some(one), LayerKind::Folder);
        d.layer_mut(folder).unwrap().blend = LayerBlend::Through;
        let inner = d.add_above(Some(folder), LayerKind::Raster);
        assert!(d.shift(inner, false));
        fill(&mut d.layer_mut(inner).unwrap().pixels, IRect::new(0, 0, 64, 64), [100, 100, 100, 255]);
        d.layer_mut(inner).unwrap().blend = LayerBlend::Mode(BlendMode::Multiply);
        assert_eq!(bytes(&d, 10, 10), [78, 78, 78, 255]);
        d.layer_mut(folder).unwrap().blend = LayerBlend::Mode(BlendMode::Normal);
        assert_eq!(bytes(&d, 10, 10), [100, 100, 100, 255]);
        // through at half the folder's opacity: half way to the multiplied colour
        d.layer_mut(folder).unwrap().blend = LayerBlend::Through;
        d.layer_mut(folder).unwrap().opacity = 0.5;
        assert_eq!(bytes(&d, 10, 10), [139, 139, 139, 255]);
    }

    #[test]
    fn fill_gradient_tone_text_and_vector_layers_show_with_their_effects() {
        let mut d = Document::new(128, 128, 72);
        let one = d.layers[0].id;
        // a fill layer of blue, its mask hiding the right half
        let fill = d.add_fill(Some(one), Rgba::from_rgb_hex(0x2864D2));
        assert_eq!(bytes(&d, 10, 10), [40, 100, 210, 255]);
        if let Some(m) = d.layer_mut(fill).and_then(|l| l.mask.as_mut()) {
            fill_rect(&mut m.hidden, IRect::new(64, 0, 128, 128), [0, 0, 0, 255]);
        }
        assert_eq!(bytes(&d, 100, 10), [255, 255, 255, 255]);
        // the layer colour shows it by its brightness (measured: blue (40, 100, 210) as
        // (133, 182, 243))
        d.layer_mut(fill).unwrap().colour.on = true;
        let c = bytes(&d, 10, 10);
        assert!((i16::from(c[0]) - 133).abs() <= 1 && (i16::from(c[2]) - 243).abs() <= 1, "{c:?}");
        d.layer_mut(fill).unwrap().visible = false;
        // a gradient from black at the top to white at the bottom
        let grad = d.add_gradient(Some(fill), Rgba::BLACK, Rgba::WHITE);
        assert_eq!(d.layer(grad).unwrap().name, "Gradient 1");
        let (top, bottom) = (bytes(&d, 64, 0), bytes(&d, 64, 127));
        assert!(top[0] < 5 && bottom[0] > 250, "{top:?} {bottom:?}");
        d.layer_mut(grad).unwrap().visible = false;
        // a tone layer: black dots and clear, nothing grey (at 600 dpi to see the cells)
        d.dpi = 600;
        let tone = d.add_tone(Some(grad));
        assert_eq!(d.layer(tone).unwrap().name, "Fill 2");
        let mut inked = 0;
        for y in 0..64 {
            for x in 0..64 {
                let p = bytes(&d, x, y);
                assert!(p == [0, 0, 0, 255] || p == [255, 255, 255, 255], "{p:?}");
                inked += usize::from(p[0] == 0);
            }
        }
        assert!((inked as f32 / 4096.0 - 0.4).abs() < 0.05, "{inked}");
        d.layer_mut(tone).unwrap().visible = false;
        // a text layer's drawn pixels
        let text = crate::text::TextBox::new("W", 0.0, 0.0, 9.0, Rgba::BLACK);
        let t = d.add_text(Some(tone), text);
        assert_eq!(d.layer(t).unwrap().name, "W");
        assert!((0..120).any(|y| (0..120).any(|x| bytes(&d, x, y)[0] < 50)));
    }

    #[test]
    fn a_gradient_layer_being_dragged_out_shows_its_own_pixels() {
        let mut d = Document::new(130, 70, 72);
        let one = d.layers[0].id;
        let id = d.add_gradient(Some(one), Rgba::BLACK, Rgba::WHITE);
        let l = d.layer_mut(id).expect("the layer");
        l.gradient = None;
        l.pixels.set_pixel(100, 20, [200, 10, 20, 255]);
        let r = compose_layers(&d.layers, 130, 70, 72);
        assert_eq!((r.pixel(100, 20), r.pixel(3, 3)), ([200, 10, 20, 255], [0; 4]));
    }

    #[test]
    fn a_short_gradient_layer_shows_its_few_places() {
        // read: a gradient layer's colours worked out at its length in places (two at least) and
        // read between them: one 4 px long goes straight between its four places
        let mut d = Document::new(64, 64, 72);
        let one = d.layers[0].id;
        let grad = d.add_gradient(Some(one), Rgba::BLACK, Rgba::WHITE);
        let g = d.layer_mut(grad).and_then(|l| l.gradient.as_mut()).expect("a gradient");
        (g.start, g.end, g.mix) = ((0.0, 0.0), (4.0, 0.0), 0);
        let g = g.clone();
        for x in 0..6 {
            let want = to_bytes(g.at_on(&g.ramp_of(4), x, 0));
            assert_eq!(bytes(&d, x, 0), want, "{x}");
        }
        // an eighth of the way along: 0.375 of the way to the first place's grey, not the curve's
        let first = g.colour_at(1.0 / 3.0).r;
        let p = bytes(&d, 0, 7);
        assert!((f32::from(p[0]) / 255.0 - first * 0.375).abs() < 0.01, "{p:?} {first}");
    }

    /// A 128 × 128 document's picture worked out a tile at a time.
    fn picture128(d: &Document) -> Vec<[u8; 4]> {
        let mut out = vec![[0u8; 4]; 128 * 128];
        for (tx, ty) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            for (i, p) in compose_tile(d, tx, ty).iter().enumerate() {
                let (x, y) = (tx * TILE + i as u32 % TILE, ty * TILE + i as u32 / TILE);
                out[(y * 128 + x) as usize] = to_bytes(*p);
            }
        }
        out
    }

    #[test]
    fn a_tone_layer_takes_its_opacity_in_while_the_tick_is_on() {
        // a 40 % tone layer at half opacity over red, at 600 dpi to see the cells
        let mut d = Document::new(128, 128, 600);
        let red = d.add_fill(None, Rgba::new(1.0, 0.0, 0.0, 1.0));
        let tone = d.add_tone(Some(red));
        d.layer_mut(tone).unwrap().opacity = 0.5;
        let count = |d: &Document, what: [u8; 4]| picture128(d).iter().filter(|p| **p == what).count() as f32 / 16384.0;
        let (black, white, under) =
            (count(&d, [0, 0, 0, 255]), count(&d, [255, 255, 255, 255]), count(&d, [255, 0, 0, 255]));
        // ticked (as a tone starts): smaller solid dots in white patches, the red between
        assert!((black + white + under - 1.0).abs() < 1e-6, "only black, white or the red");
        assert!((black - 0.2).abs() < 0.03, "ink {black}");
        assert!((black + white - 0.5).abs() < 0.03, "opaque {}", black + white);
        // unticked: the 40 % dots and the white faded half way over the red
        d.layer_mut(tone).unwrap().tone.as_mut().unwrap().reflect_opacity = false;
        assert_eq!(count(&d, [0, 0, 0, 255]), 0.0);
        let half = count(&d, [128, 0, 0, 255]);
        assert!((half - 0.4).abs() < 0.03, "half-black {half}");
        assert!((half + count(&d, [255, 128, 128, 255]) - 1.0).abs() < 1e-6);
        // made a raster layer, it looks the same (the opacity taken in, the layer put on whole)
        d.layer_mut(tone).unwrap().tone.as_mut().unwrap().reflect_opacity = true;
        let before = picture128(&d);
        assert!(d.rasterize(tone));
        assert_eq!(d.layer(tone).unwrap().opacity, 1.0);
        assert!(picture128(&d) == before);
    }

    #[test]
    fn only_tiles_whose_layers_changed_are_worked_out_again() {
        let mut d = Document::new(200, 130, 72);
        let mut c = Composite::new(200, 130);
        // 4 × 3 tiles the first time, every one the paper's shared tile
        assert_eq!(c.update(&d), 12);
        assert_eq!(c.update(&d), 0);
        assert_eq!(c.picture().pixel(150, 100), [255, 255, 255, 255]);
        let one = d.layers[0].id;
        d.layer_mut(one).unwrap().pixels.set_pixel(70, 70, [0, 0, 0, 255]);
        assert_eq!(c.update(&d), 1);
        assert_eq!(c.picture().pixel(70, 70), [0, 0, 0, 255]);
        // a property change works everything out again
        d.layer_mut(one).unwrap().opacity = 0.5;
        assert_eq!(c.update(&d), 12);
        assert_eq!(c.picture().pixel(70, 70), [128, 128, 128, 255]);
        // the paper's colour shows where nothing is painted
        d.paper.colour = Rgba::BLACK;
        c.update(&d);
        assert_eq!(c.picture().pixel(10, 10), [0, 0, 0, 255]);
    }

    #[test]
    fn the_border_goes_round_drawn_pixels_across_tiles_and_expressions_show() {
        let mut d = Document::new(200, 130, 72);
        let one = d.layers[0].id;
        // a red box ending at x 64, the next tile's edge (the band reaches across)
        fill_rect(&mut d.layer_mut(one).unwrap().pixels, IRect::new(40, 40, 64, 64), [220, 30, 30, 255]);
        let mut c = Composite::new(200, 130);
        c.update(&d);
        let l = d.layer_mut(one).unwrap();
        l.border = crate::fills::Border { on: true, thickness: 3.0, colour: Rgba::BLACK };
        assert!(c.update(&d) > 0);
        // 3 px black right of the box, the fourth half (over the white paper), then nothing
        let px = |c: &Composite, x: u32, y: u32| c.picture().pixel(x, y)[0];
        assert_eq!([64, 65, 66, 67, 68].map(|x| px(&c, x, 50)), [0, 0, 0, 128, 255]);
        assert_eq!([39, 36, 35].map(|x| px(&c, x, 50)), [0, 128, 255]);
        // the box itself unchanged; grey shows its luma
        assert_eq!(c.picture().pixel(50, 50), [220, 30, 30, 255]);
        d.layer_mut(one).unwrap().expression = crate::fills::Expression::Grey;
        c.update(&d);
        assert_eq!(c.picture().pixel(50, 50), [86, 86, 86, 255]);
        // a pixel drawn in the next tile moves the band in this one
        d.layer_mut(one).unwrap().pixels.set_pixel(70, 20, [0, 0, 0, 255]);
        assert!(c.update(&d) >= 2);
    }

    #[test]
    fn a_correction_layer_works_on_everything_under_it() {
        let mut doc = Document::new(64, 64, 72);
        let id = doc.layers[0].id;
        if let Some(l) = doc.layer_mut(id) {
            for y in 0..64 {
                for x in 0..32 {
                    l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        let c = doc.add_correction(Some(id), crate::adjust::Correction::Reverse);
        assert!(doc.layer(c).unwrap().name.ends_with(" 1"));
        assert!(doc.layer(c).unwrap().mask.is_some());
        // the black reversed to white, the paper's white to black
        assert!(pixel(&doc, 10, 10)[0] > 0.99);
        assert!(pixel(&doc, 40, 10)[0] < 0.01);
        // at half its opacity: half way
        doc.layer_mut(c).unwrap().opacity = 0.5;
        assert!((pixel(&doc, 10, 10)[0] - 0.5).abs() < 0.01);
        // hidden, nothing changes
        doc.layer_mut(c).unwrap().visible = false;
        assert!(pixel(&doc, 10, 10)[0] < 0.01);
        // inside a folder it works on the folder's layers only
        doc.layer_mut(c).unwrap().visible = true;
        doc.layer_mut(c).unwrap().opacity = 1.0;
        let mut comp = Composite::new(64, 64);
        comp.update(&doc);
        assert!(comp.picture().pixel(10, 10)[0] > 250);
    }

    #[test]
    fn a_clipped_correction_works_on_its_base_and_layers_clipped_to_a_correction_still_draw() {
        // a red square on a clear layer, a Reverse correction clipped to it: only the square
        // turns cyan, the paper round it stays white
        let mut doc = Document::new(64, 64, 72);
        let base = doc.layers[0].id;
        fill_rect(&mut doc.layer_mut(base).unwrap().pixels, IRect::new(8, 8, 24, 24), [255, 0, 0, 255]);
        let c = doc.add_correction(Some(base), crate::adjust::Correction::Reverse);
        doc.layer_mut(c).unwrap().clip = true;
        let cyan = pixel(&doc, 12, 12);
        assert!(cyan[0] < 0.01 && cyan[1] > 0.99 && cyan[2] > 0.99, "{cyan:?}");
        assert!(pixel(&doc, 40, 40).iter().all(|v| *v > 0.99));
        // at half its opacity, half way, still only inside the square
        doc.layer_mut(c).unwrap().opacity = 0.5;
        assert!((pixel(&doc, 12, 12)[1] - 0.5).abs() < 0.01);
        assert!(pixel(&doc, 40, 40).iter().all(|v| *v > 0.99));
        // unclipped, a Reverse correction turns the paper black and the red layer under it cyan;
        // a black stripe clipped above it draws whole, everywhere it is painted
        doc.layer_mut(c).unwrap().opacity = 1.0;
        doc.layer_mut(c).unwrap().clip = false;
        assert!(pixel(&doc, 40, 40)[0] < 0.01);
        let stripe = doc.add_layer();
        fill_rect(&mut doc.layer_mut(stripe).unwrap().pixels, IRect::new(0, 30, 64, 34), [0, 0, 255, 255]);
        doc.layer_mut(stripe).unwrap().clip = true;
        assert_eq!(doc.clip_base(stripe).map(|l| l.id), Some(c));
        assert_eq!(doc.clip_base(c).map(|l| l.id), Some(base));
        for x in [2, 12, 40, 60] {
            let p = pixel(&doc, x, 31);
            assert!(p[0] < 0.01 && p[1] < 0.01 && p[2] > 0.99, "{x}: {p:?}");
        }
        // hidden correction: the clipped stripe still shows, the rest as drawn
        doc.layer_mut(c).unwrap().visible = false;
        assert!(pixel(&doc, 40, 31)[2] > 0.99 && pixel(&doc, 40, 40)[0] > 0.99);
    }

    #[test]
    fn each_filter_and_effect_worked_out_is_timed_with_its_layer() {
        let mut doc = Document::new(200, 130, 72);
        let one = doc.layers[0].id;
        fill_rect(&mut doc.layer_mut(one).unwrap().pixels, IRect::new(40, 40, 64, 64), [220, 30, 30, 255]);
        doc.layer_mut(one).unwrap().border = crate::fills::Border { on: true, thickness: 3.0, colour: Rgba::BLACK };
        let c = doc.add_correction(Some(one), crate::adjust::Correction::Reverse);
        let mut comp = Composite::new(200, 130);
        let done = comp.update(&doc);
        let times = comp.take_times();
        assert_eq!(times.tiles, done);
        assert!(times.took > std::time::Duration::ZERO);
        let mut seen: Vec<(&str, LayerId, u32)> = times.effects.iter().map(|e| (e.what, e.layer, e.tiles)).collect();
        seen.sort();
        // the correction over every tile, so every tile of the layer under it, its border with it
        assert_eq!(seen, [(timing::BORDER, one, 12), ("Reverse Gradient", c, 12)]);
        let name = &doc.layer(c).unwrap().name;
        assert!(times.effects.iter().any(|e| &e.name == name), "{times:?}");
        // asked: gone; nothing changed: nothing worked out, only the look over the tiles
        assert_eq!(comp.update(&doc), 0);
        let again = comp.take_times();
        assert_eq!((again.tiles, again.effects.len()), (0, 0));
        // an export's compositing, unwatched, keeps nothing
        let _ = compose_tile(&doc, 0, 0);
        assert_eq!(comp.take_times().effects.len(), 0);
    }

    #[test]
    fn a_picture_nothing_changed_in_is_not_looked_over_and_corrections_are_spelled_once() {
        // A4 at 600 dpi, eight layers with three corrections among them, one in a folder: sixty
        // frames with only the view moved, then twenty with a stroke's tile painted in each
        let run = |look_always: bool| {
            let mut doc = Document::new(4961, 7016, 600);
            let first = doc.layers[0].id;
            for x in 0..4 {
                doc.add_layer();
                let at = IRect::new(x * 200, 100, x * 200 + 40, 140);
                fill_rect(&mut doc.layers.last_mut().unwrap().pixels, at, [90, 20, 20, 255]);
            }
            for c in [crate::adjust::Correction::Reverse, crate::adjust::Correction::Reverse] {
                doc.add_correction(Some(first), c);
            }
            let mut comp = Composite::new(4961, 7016);
            comp.look_always = look_always;
            // (worked out whole once, and not counted)
            comp.update(&doc);
            (comp.looked, comp.corrections.spelled) = (0, 0);
            for _ in 0..60 {
                if look_always {
                    // as it was: every correction spelled out every frame
                    comp.corrections.known.clear();
                }
                assert_eq!(comp.update(&doc), 0);
            }
            let view = (comp.looked, comp.corrections.spelled);
            for i in 0..20 {
                let layer = doc.layer_mut(first).unwrap();
                layer.pixels.set_pixel(1000 + i * TILE, 3000, [9, 9, 9, 255]);
                assert_eq!(comp.update(&doc), 1, "the stroke's tile shows");
            }
            (view, comp.looked - view.0, comp.corrections.spelled - view.1)
        };
        let (before, now) = (run(true), run(false));
        let tiles = 4961_usize.div_ceil(TILE as usize) * 7016_usize.div_ceil(TILE as usize);
        eprintln!(
            "LAG compose, view frames: tiles looked over a frame {} -> {}, corrections spelled a frame {} -> {}",
            before.0.0 / 60,
            now.0.0 / 60,
            before.0.1 / 60,
            now.0.1 / 60
        );
        assert_eq!(before.0, (60 * tiles, 60 * 2));
        assert_eq!(now.0, (0, 0));
        eprintln!("LAG compose, a stroke's frames: tiles looked over a frame {} -> {}", before.1 / 20, now.1 / 20);
        assert_eq!(before.1, 20 * tiles);
        assert_eq!((now.1, now.2), (20, 0), "a stroke's frames look its own tile over, no correction spelled");
    }

    #[test]
    fn whatever_changes_the_picture_is_seen_by_the_layers_stamps() {
        let mut doc = Document::new(200, 130, 72);
        let one = doc.layers[0].id;
        let c = doc.add_correction(
            Some(one),
            crate::adjust::Correction::BrightnessContrast { brightness: 0.0, contrast: 0.0 },
        );
        let mut comp = Composite::new(200, 130);
        comp.update(&doc);
        let mut step = |what: &str, doc: &Document| {
            assert!(comp.update(doc) > 0, "{what}");
            let mut fresh = Composite::new(200, 130);
            fresh.update(doc);
            assert_eq!(comp.picture(), fresh.picture(), "{what}");
            assert_eq!(comp.update(doc), 0, "{what}: seen once");
        };
        let before = doc.layer(one).unwrap().pixels.clone();
        doc.layer_mut(one).unwrap().pixels.set_pixel(5, 5, [200, 0, 0, 255]);
        step("a pixel", &doc);
        let painted = std::mem::replace(&mut doc.layer_mut(one).unwrap().pixels, before);
        step("an undo", &doc);
        doc.layer_mut(one).unwrap().pixels = painted;
        step("a redo", &doc);
        let tile = doc.layer(one).unwrap().pixels.tile(0, 0).cloned();
        doc.layer_mut(one).unwrap().pixels.set_tile(1, 1, tile);
        step("a tile set", &doc);
        doc.layer_mut(c).unwrap().correction =
            Some(crate::adjust::Correction::BrightnessContrast { brightness: 30.0, contrast: 0.0 });
        step("a correction's settings", &doc);
        doc.layer_mut(one).unwrap().mask = Some(Mask::clear(200, 130));
        doc.layer_mut(one).unwrap().mask.as_mut().unwrap().hidden.set_pixel(5, 5, [255; 4]);
        step("a mask", &doc);
        doc.layer_mut(c).unwrap().visible = false;
        step("a layer hidden", &doc);
        doc.layer_mut(one).unwrap().pixels.clear();
        step("a layer cleared", &doc);
        doc.layer_mut(one).unwrap().pixels.set_pixel(100, 100, [9, 9, 9, 255]);
        let border = &mut doc.layer_mut(one).unwrap().border;
        (border.on, border.colour) = (true, Rgba::from_rgb_hex(0x204060));
        step("a border", &doc);
        // painted at a tile's edge: the band reaches into the next one
        doc.layer_mut(one).unwrap().pixels.set_pixel(63, 30, [9, 9, 9, 255]);
        step("a pixel with a border round it", &doc);
    }

    /// Noise over `rect` of `r`: clear, solid and every share between (premultiplied).
    fn noise(r: &mut Raster, rect: IRect, seed: &mut u64) {
        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                *seed ^= *seed << 13;
                *seed ^= *seed >> 7;
                *seed ^= *seed << 17;
                let a = match *seed % 5 {
                    0 => 0,
                    1 => 255,
                    _ => (*seed >> 8) % 256,
                };
                let c = |shift: u32| ((*seed >> shift) % 256 * a / 255) as u8;
                r.set_pixel(x as u32, y as u32, [c(16), c(24), c(32), a as u8]);
            }
        }
    }

    /// A page with every kind of pile on it: plain layers by several modes and opacities (some
    /// painted in part only), a mask, a clipped layer, a hidden layer, a bordered one and folders
    /// (through and not).
    fn busy(w: u32, h: u32) -> Document {
        let mut d = Document::new(w, h, 72);
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let all = IRect::new(0, 0, w as i32, h as i32);
        let part = IRect::new(w as i32 / 3, h as i32 / 4, w as i32, h as i32 / 2);
        let mut ids = vec![d.layers[0].id];
        noise(&mut d.layer_mut(ids[0]).unwrap().pixels, all, &mut seed);
        let modes = [
            BlendMode::Multiply,
            BlendMode::Normal,
            BlendMode::GlowDodge,
            BlendMode::Screen,
            BlendMode::Normal,
            BlendMode::Normal,
            BlendMode::Normal,
        ];
        for (k, mode) in modes.into_iter().enumerate() {
            let id = d.add_layer();
            let l = d.layer_mut(id).unwrap();
            noise(&mut l.pixels, if k % 2 == 0 { all } else { part }, &mut seed);
            l.blend = LayerBlend::Mode(mode);
            l.opacity = 1.0 - k as f32 * 0.1;
            ids.push(id);
        }
        let mut hidden = Raster::new(w, h);
        noise(&mut hidden, all, &mut seed);
        d.layer_mut(ids[2]).unwrap().mask = Some(Mask { hidden, enabled: true, linked: true });
        d.layer_mut(ids[5]).unwrap().clip = true;
        d.layer_mut(ids[6]).unwrap().visible = false;
        d.layer_mut(ids[7]).unwrap().border.on = true;
        for (blend, mode) in
            [(LayerBlend::Through, BlendMode::Multiply), (LayerBlend::Mode(BlendMode::Normal), BlendMode::Normal)]
        {
            let folder = d.add_above(Some(ids[3]), LayerKind::Folder);
            d.layer_mut(folder).unwrap().blend = blend;
            d.layer_mut(folder).unwrap().opacity = 0.6;
            let inner = d.add_above(Some(folder), LayerKind::Raster);
            assert!(d.shift(inner, false));
            noise(&mut d.layer_mut(inner).unwrap().pixels, part, &mut seed);
            d.layer_mut(inner).unwrap().blend = LayerBlend::Mode(mode);
        }
        d
    }

    #[test]
    fn a_thread_works_its_tiles_out_in_the_same_memory() {
        let d = busy(256, 256);
        let at_hand = || {
            let buf = AT_HAND.take();
            let at = (buf.as_ptr(), buf.capacity());
            AT_HAND.set(buf);
            at
        };
        tile_of(&d, 0, 0);
        let first = at_hand();
        assert!(first.1 >= TILE_PX, "{first:?}");
        tile_of(&d, 1, 2);
        assert_eq!(at_hand(), first);
    }

    #[test]
    fn the_short_cuts_and_the_threads_leave_what_the_long_way_does_to_the_bit() {
        let mut d = busy(256, 256);
        let (cols, rows) = Raster::new(256, 256).grid();
        let check = |d: &Document, c: &Composite| {
            for ty in 0..rows {
                for tx in 0..cols {
                    let long = compose_tile_long(d, tx, ty);
                    let quick = compose_tile(d, tx, ty);
                    let same = long.iter().zip(&quick).all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits));
                    assert!(same && long.len() == quick.len(), "tile {tx}, {ty}");
                    let kept = c.picture().tile(tx, ty).unwrap();
                    let bytes: Vec<u8> = long.iter().flat_map(|p| to_bytes(*p)).collect();
                    assert!(kept.px[..] == bytes[..], "the kept tile {tx}, {ty}");
                }
            }
        };
        // the whole picture (enough tiles for several threads), then one tile of one layer changed
        let mut c = Composite::new(256, 256);
        assert_eq!(c.update(&d), (cols * rows) as usize);
        check(&d, &c);
        let one = d.layers[0].id;
        noise(&mut d.layer_mut(one).unwrap().pixels, IRect::new(70, 70, 120, 120), &mut 99);
        assert_eq!(c.update(&d), 1);
        check(&d, &c);
    }

    /// A pen's frame: some dabs of noise on `r` round (`x`, `y`), nothing past its edges.
    fn dab(r: &mut Raster, x: i32, y: i32, side: i32, seed: &mut u64) {
        noise(r, IRect::new(x, y, x + side, y + side).intersect(r.bounds()), seed);
    }

    fn random(seed: &mut u64, below: u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 5) % below
    }

    #[test]
    fn any_run_of_changes_leaves_the_picture_worked_out_afresh() {
        // strokes on any layer or mask of a page with every kind of pile, with undos, properties,
        // layers moved and whole runs unseen between them: after each frame the kept picture is the
        // one worked out anew, by the long way too
        let (w, h) = (300, 200);
        let mut d = busy(w, h);
        let first = d.layers[0].id;
        d.add_correction(Some(first), crate::adjust::Correction::Reverse);
        let quick = d.add_layer();
        d.layer_mut(quick).unwrap().selection = true;
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut c = Composite::new(w, h);
        c.update(&d);
        let mut kept = 0;
        for run in 0..60 {
            let ids: Vec<LayerId> = d.all().iter().map(|l| l.id).collect();
            let id = ids[random(&mut seed, ids.len() as u64) as usize];
            let before = d.clone();
            let on_mask = random(&mut seed, 4) == 0;
            let (mut x, mut y) = (random(&mut seed, 260) as i32, random(&mut seed, 160) as i32);
            for frame in 0..6 {
                let l = d.layer_mut(id).unwrap();
                match (on_mask, l.mask.as_mut()) {
                    (true, Some(m)) => dab(&mut m.hidden, x, y, 30, &mut seed),
                    _ => dab(&mut l.pixels, x, y, 30, &mut seed),
                }
                (x, y) = (x + 9, y + 5);
                // (now and then another layer changes with it)
                if random(&mut seed, 6) == 0 {
                    let other = ids[random(&mut seed, ids.len() as u64) as usize];
                    dab(&mut d.layer_mut(other).unwrap().pixels, x, y, 30, &mut seed);
                }
                // (now and then two frames' paint is seen at once)
                if random(&mut seed, 5) > 0 {
                    c.update(&d);
                    let mut fresh = Composite::new(w, h);
                    fresh.update(&d);
                    assert!(c.picture() == fresh.picture() && c.plain() == fresh.plain(), "run {run}, frame {frame}");
                }
                kept = kept.max(c.under.bytes);
            }
            match random(&mut seed, 7) {
                0 => d = before,
                1 => d.layer_mut(id).unwrap().opacity = 0.1 + random(&mut seed, 9) as f32 / 10.0,
                2 => d.layer_mut(id).unwrap().visible ^= true,
                3 => d.layer_mut(id).unwrap().border.on ^= true,
                4 => {
                    let l = d.layer_mut(id).unwrap();
                    l.moved = if l.moved.is_some() { None } else { Some(Affine { e: 13.0, ..Affine::IDENTITY }) };
                }
                5 => {
                    let l = d.layer_mut(id).unwrap();
                    l.clip ^= l.kind == LayerKind::Raster;
                }
                _ => {}
            }
            c.update(&d);
            for (tx, ty) in c.picture().tiles_in(c.picture().bounds()) {
                let bytes: Vec<u8> = compose_tile_long(&d, tx, ty).iter().flat_map(|p| to_bytes(*p)).collect();
                assert!(c.picture().tile(tx, ty).unwrap().px[..] == bytes[..], "run {run}, tile {tx}, {ty}");
            }
        }
        assert!(kept > 0, "something was kept");
    }

    /// How often a frame of a stroke's thirty on the layer `d` gives goes over a tile's pixels, a
    /// frame, before and now; the pictures the same after each.
    fn a_stroke_s_work(mut d: Document, id: LayerId, on_mask: bool) -> (usize, usize) {
        let (w, h) = d.size();
        let mut both = [Composite::new(w, h), Composite::new(w, h)];
        both[0].lay_always = true;
        for c in &mut both {
            c.update(&d);
            c.laid = 0;
        }
        let mut seed = 77;
        for i in 0..30 {
            let l = d.layer_mut(id).unwrap();
            let r = if on_mask { &mut l.mask.as_mut().unwrap().hidden } else { &mut l.pixels };
            dab(r, 20 + i * 12, 60 + i * 4, 24, &mut seed);
            let done = both.each_mut().map(|c| c.update(&d));
            assert!(done[0] > 0 && done[0] == done[1], "{done:?}");
            assert!(both[0].picture() == both[1].picture(), "frame {i}");
            assert!(both[1].under.bytes <= UNDER_MOST);
        }
        (both[0].laid / 30, both[1].laid / 30)
    }

    #[test]
    fn a_stroke_works_out_its_layer_and_what_is_over_it_alone() {
        // twelve painted layers, the stroke on the one before the top; with a correction over them, in
        // a folder (on its own, and through), clipped, on a layer with a mask, and on the mask
        let (w, h) = (512, 384);
        let page = || {
            let mut d = Document::new(w, h, 72);
            let mut seed = 5;
            let mut ids = vec![d.layers[0].id];
            ids.extend((0..11).map(|_| d.add_layer()));
            for id in &ids {
                noise(&mut d.layer_mut(*id).unwrap().pixels, IRect::new(0, 0, w as i32, h as i32), &mut seed);
            }
            (d, ids)
        };
        let folder = |blend: LayerBlend| {
            let (mut d, ids) = page();
            let f = d.add_above(Some(ids[9]), LayerKind::Folder);
            d.layer_mut(f).unwrap().blend = blend;
            // (into the folder: a layer of three, the middle one painted)
            let mut inner = Vec::new();
            for _ in 0..3 {
                let at = inner.last().copied().unwrap_or(f);
                let id = d.add_above(Some(at), LayerKind::Raster);
                if inner.is_empty() {
                    assert!(d.shift(id, false));
                }
                let mut seed = 40 + id;
                noise(&mut d.layer_mut(id).unwrap().pixels, IRect::new(0, 0, w as i32, h as i32), &mut seed);
                inner.push(id);
            }
            assert_eq!(d.layer(f).unwrap().children.len(), 3);
            (d, inner[1])
        };
        let mut said = Vec::new();
        let mut say = |what: &str, (before, now): (usize, usize)| {
            eprintln!("LAG compose, {what}: a frame goes over tiles' pixels {before} -> {now} times");
            said.push((what.to_owned(), before, now));
        };
        let (d, ids) = page();
        say("the top layer but one of twelve", a_stroke_s_work(d, ids[10], false));
        let (d, ids) = page();
        say("the lowest layer of twelve", a_stroke_s_work(d, ids[0], false));
        let (mut d, ids) = page();
        d.add_correction(Some(ids[11]), crate::adjust::Correction::Reverse);
        say("with a correction over them", a_stroke_s_work(d, ids[10], false));
        let (d, id) = folder(LayerBlend::Mode(BlendMode::Normal));
        say("in a folder", a_stroke_s_work(d, id, false));
        let (d, id) = folder(LayerBlend::Through);
        say("in a folder passing through", a_stroke_s_work(d, id, false));
        let (mut d, ids) = page();
        for id in &ids[5..=10] {
            d.layer_mut(*id).unwrap().clip = true;
        }
        say("the sixth layer clipped to one", a_stroke_s_work(d, ids[10], false));
        for on_mask in [false, true] {
            let (mut d, ids) = page();
            d.layer_mut(ids[10]).unwrap().mask = Some(Mask::clear(w, h));
            say(
                if on_mask { "on a layer's mask" } else { "a layer with a mask" },
                a_stroke_s_work(d, ids[10], on_mask),
            );
        }
        for (what, before, now) in said {
            if what.starts_with("the lowest") {
                assert!(now <= before, "{what}: {before} -> {now}");
            } else {
                assert!(now * 2 <= before, "{what}: {before} -> {now}");
            }
        }
    }

    #[test]
    fn a_brush_as_wide_as_the_page_works_out_the_painted_layer_alone_too() {
        // 768 tiles under the brush, each frame all of them: their piles stay from one to the next
        let (w, h) = (2048, 1536);
        let mut d = Document::new(w, h, 72);
        let mut seed = 5;
        let all = IRect::new(0, 0, w as i32, h as i32);
        noise(&mut d.layers[0].pixels, all, &mut seed);
        let mut top = 0;
        for _ in 0..3 {
            top = d.add_layer();
            noise(&mut d.layer_mut(top).unwrap().pixels, all, &mut seed);
        }
        let mut c = Composite::new(w, h);
        c.update(&d);
        for frame in 0..4u8 {
            // (each tile put in at one go, as a stroke does)
            let pixels = &mut d.layer_mut(top).unwrap().pixels;
            let px = [frame, 9, 9, 200].repeat(TILE_PX).into_boxed_slice();
            for (tx, ty) in (0..24).flat_map(|ty| (0..32).map(move |tx| (tx, ty))) {
                pixels.set_tile(tx, ty, Some(Arc::new(Tile { px: px.clone().into(), version: next_version() })));
            }
            c.laid = 0;
            assert_eq!(c.update(&d), 768);
            eprintln!("LAG compose, a brush as wide as the page, frame {frame}: gone over {} times", c.laid);
            assert!(c.laid <= if frame == 0 { 4 * 768 } else { 768 }, "{frame}: {}", c.laid);
        }
        assert!(c.under.bytes <= UNDER_MOST && c.under.bytes > UNDER_RESTS);
        // the stroke over, most of that goes
        c.rest();
        assert!(c.under.bytes <= UNDER_RESTS, "{}", c.under.bytes);
    }

    #[test]
    fn layers_with_nothing_in_a_tile_cost_nothing_there_and_paint_nobody_sees_changes_no_tile() {
        let mut d = Document::new(256, 256, 72);
        let one = d.layers[0].id;
        // folders and clipped layers painted only at the far corner
        let far = IRect::new(200, 200, 240, 240);
        for _ in 0..5 {
            let f = d.add_above(Some(one), LayerKind::Folder);
            let inner = d.add_above(Some(f), LayerKind::Raster);
            assert!(d.shift(inner, false));
            fill_rect(&mut d.layer_mut(inner).unwrap().pixels, far, [9, 9, 9, 255]);
            let clipped = d.add_above(Some(f), LayerKind::Raster);
            d.layer_mut(clipped).unwrap().clip = true;
            fill_rect(&mut d.layer_mut(clipped).unwrap().pixels, far, [90, 9, 9, 255]);
        }
        fill_rect(&mut d.layer_mut(one).unwrap().pixels, IRect::new(10, 10, 30, 30), [50, 0, 0, 255]);
        let count = |f: &dyn Fn() -> Buf| {
            let from = timing::laid();
            let buf = f();
            (timing::laid() - from, buf)
        };
        let (long, was) = count(&|| compose_tile_long(&d, 0, 0));
        let (quick, now) = count(&|| compose_tile(&d, 0, 0));
        eprintln!("LAG compose, five empty folders over a tile: gone over {long} -> {quick} times");
        assert!(was == now && quick == 1 && long > 10, "{long} {quick}");
        // under an opaque layer: worked out, and the picture's tile stays the one it is
        let over = d.add_layer();
        fill_rect(&mut d.layer_mut(over).unwrap().pixels, IRect::new(0, 0, 256, 256), [7, 7, 7, 255]);
        let mut c = Composite::new(256, 256);
        c.update(&d);
        let (stamp, version) = (c.picture().stamp(), c.picture().tile_version(0, 0));
        fill_rect(&mut d.layer_mut(one).unwrap().pixels, IRect::new(12, 12, 20, 20), [0, 90, 0, 255]);
        assert_eq!(c.update(&d), 1);
        assert_eq!((c.picture().stamp(), c.picture().tile_version(0, 0)), (stamp, version));
    }

    /// The effects timed: which, on which layer, over how many tiles.
    type Times = Vec<(&'static str, LayerId, u32)>;

    /// A way of working out the tiles of a document at some places.
    type TilesOf = fn(&Document, &[(u32, u32)]) -> Vec<Tile>;

    /// What `f` gives of the tiles of `d` at `at`, and the effects it timed.
    fn tiles_and_times(d: &Document, at: &[(u32, u32)], f: TilesOf) -> (Vec<crate::raster::Px>, Times) {
        let (tiles, effects) = timing::timed(|| f(d, at));
        let mut seen: Times = effects.iter().map(|e| (e.what, e.layer, e.tiles)).collect();
        seen.sort_unstable();
        (tiles.into_iter().map(|t| t.px).collect(), seen)
    }

    #[test]
    fn the_kept_threads_work_the_tiles_out_as_new_ones_did() {
        // every kind of pile, with a correction over it and a bordered layer: effects on each tile
        let mut d = busy(320, 256);
        let one = d.layers[0].id;
        d.add_correction(Some(one), crate::adjust::Correction::Reverse);
        let (cols, rows) = Raster::new(320, 256).grid();
        let all: Vec<(u32, u32)> = (0..rows).flat_map(|ty| (0..cols).map(move |tx| (tx, ty))).collect();
        let backwards: Vec<(u32, u32)> = all.iter().rev().copied().collect();
        let twice: Vec<(u32, u32)> = all.iter().chain(&all).copied().collect();
        // none, one, a few (one thread the old way), all, all backwards, each tile twice
        for at in [&all[..0], &all[..1], &all[3..6], &all[..], &backwards[..], &twice[..]] {
            let new = tiles_and_times(&d, at, tiles_of_spawned);
            let kept = tiles_and_times(&d, at, tiles_of);
            assert_eq!(kept.0.len(), at.len());
            assert!(kept.0 == new.0, "the tiles, {} of them", at.len());
            assert_eq!(kept.1, new.1, "the effects' times, {} tiles", at.len());
        }
        let want = tiles_and_times(&d, &all, tiles_of_spawned);
        assert!(want.1.iter().any(|t| t.0 == timing::BORDER && t.2 > 0), "{:?}", want.1);
        // from several threads at once and from inside work on the kept threads, each caller
        // keeping its own count
        std::thread::scope(|s| {
            let others: Vec<_> = (0..3).map(|_| s.spawn(|| tiles_and_times(&d, &all, tiles_of))).collect();
            let inside = crate::par::map(&[0u8; 4], |_| tiles_and_times(&d, &all, tiles_of));
            for got in inside.into_iter().chain(others.into_iter().map(|t| t.join().unwrap())) {
                assert!(got == want, "the tiles or the effects' times");
            }
        });
    }

    /// How many times as fast as new threads for each frame the kept threads work a pen frame's
    /// tiles out, at least (measured 1.40-1.53: 1.02-1.09 ms against 1.50-1.64 ms).
    const KEPT_TILES_FASTER: f64 = 1.3;

    /// The kept threads against new ones for each frame, turn about in one run, over the 75 tiles
    /// a 500 px pen's frame works out on a page of four painted layers.
    #[test]
    #[ignore = "timed: run in release"]
    fn kept_threads_compose_tiles_timed() {
        let mut d = Document::new(1024, 1024, 72);
        while d.layers.len() < 4 {
            d.add_layer();
        }
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let ids: Vec<LayerId> = d.layers.iter().map(|l| l.id).collect();
        for id in ids {
            noise(&mut d.layer_mut(id).unwrap().pixels, IRect::new(0, 0, 1024, 1024), &mut seed);
        }
        let at: Vec<(u32, u32)> = (2..11).flat_map(|ty| (3..12).map(move |tx| (tx, ty))).take(75).collect();
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let (mut kept, mut new) = (Vec::new(), Vec::new());
        for _ in 0..15 {
            let t = Instant::now();
            std::hint::black_box(tiles_of(&d, &at));
            kept.push(ms(t));
            let t = Instant::now();
            std::hint::black_box(tiles_of_spawned(&d, &at));
            new.push(ms(t));
        }
        let median = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        let (kept, new) = (median(&mut kept), median(&mut new));
        eprintln!(
            "{} tiles of four layers: kept threads {kept:.3} ms, new threads {new:.3} ms, {:.2} times as fast",
            at.len(),
            new / kept
        );
        assert!(new / kept >= KEPT_TILES_FASTER, "too slow: {kept:.3} ms against {new:.3} ms");
    }

    #[test]
    fn bytes_round_as_the_general_rounding_does() {
        let general = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let check = |v: f32| assert_eq!(to_bytes([v; 4]), [general(v); 4], "{v:e}");
        // every 4099th number from 0 to past 1, the numbers round every half, and the odd ones
        let mut bits = 0u32;
        while bits <= 1.5f32.to_bits() {
            check(f32::from_bits(bits));
            bits += 4099;
        }
        for k in 0..=255u8 {
            let half = (f32::from(k) + 0.5) / 255.0;
            for step in 0..=8 {
                check(f32::from_bits(half.to_bits() - 4 + step));
            }
        }
        for v in [-1.0, -0.0, 2.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            check(v);
        }
    }

    #[test]
    fn a_byte_s_share_and_the_normal_mode_s_own_sums_are_the_general_ones_to_the_bit() {
        for v in 0..=255u8 {
            assert_eq!(unit(v).to_bits(), (f32::from(v) / 255.0).to_bits());
        }
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % 1001) as f32 / 1000.0
        };
        for _ in 0..20_000 {
            let da = next();
            let dst = [next() * da, next() * da, next() * da, da];
            let rgb = [next(), next(), next()];
            let a = next();
            let general = blend::layer_over(BlendMode::Normal, dst, rgb, a, false);
            assert_eq!(blend::normal_over(dst, rgb, a).map(f32::to_bits), general.map(f32::to_bits));
        }
    }

    #[test]
    fn a_ten_layer_picture_is_worked_out_at_least_twice_as_fast_as_the_long_way() {
        // ten plain layers painted all over 512 × 512 (64 tiles); the long way is what every tile
        // took before the short cuts and the threads
        let mut d = Document::new(512, 512, 72);
        while d.layers.len() < 10 {
            d.add_layer();
        }
        let ids: Vec<LayerId> = d.layers.iter().map(|l| l.id).collect();
        for (k, id) in ids.into_iter().enumerate() {
            let pixels = &mut d.layer_mut(id).unwrap().pixels;
            for ty in 0..8 {
                for tx in 0..8 {
                    let tile = pixels.tile_mut(tx, ty).unwrap();
                    for (i, p) in tile.px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let a = 40 + ((i * 3 + k * 37) & 127);
                        *p = [(a / 2) as u8, (a / 3) as u8, (a / 4) as u8, a as u8];
                    }
                }
            }
        }
        // the best of three each, as other work on the machine only ever slows a run down
        let best = |f: &dyn Fn()| {
            let run = |_| {
                let t = Instant::now();
                f();
                t.elapsed().as_secs_f64()
            };
            (0..3).map(run).fold(f64::MAX, f64::min)
        };
        let long = best(&|| {
            for ty in 0..8 {
                for tx in 0..8 {
                    std::hint::black_box(compose_tile_long(&d, tx, ty));
                }
            }
        });
        let kept = best(&|| {
            let mut c = Composite::new(512, 512);
            assert_eq!(c.update(&d), 64);
        });
        println!("64 tiles of ten layers: the long way {:.1} ms, kept {:.1} ms", long * 1e3, kept * 1e3);
        assert!(long >= 2.0 * kept, "the long way {:.1} ms, the kept picture {:.1} ms", long * 1e3, kept * 1e3);
    }
}
