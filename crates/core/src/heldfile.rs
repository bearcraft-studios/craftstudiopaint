//! The reference layers' lines a project file's vector lines are held by (see
//! [`craftstudiopaint_engine::area::Held`]): the tiles of all of them in one picture, each once however many
//! lines name it, and with each line which stand where round it.

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use craftstudiopaint_engine::area::Held;
use craftstudiopaint_engine::geom::Affine;
use craftstudiopaint_engine::raster::{Raster, TILE, Tile};
use serde_json::{Value, json};

/// How many tiles stand side by side in the picture.
const ACROSS: usize = 64;
/// The most tiles read of a file (a canvas of 65536 × 65536 pixels').
const MOST: usize = 1 << 20;

/// The tiles of a file being written.
#[derive(Default)]
pub(crate) struct HeldTiles {
    /// By the place of the tiles the lines share (they stay where they are while the file is made).
    by_place: HashMap<*const Tile, usize>,
    by_look: HashMap<u64, Vec<usize>>,
    tiles: Vec<Arc<Tile>>,
}

impl HeldTiles {
    fn number(&mut self, t: &Arc<Tile>) -> usize {
        if let Some(n) = self.by_place.get(&Arc::as_ptr(t)) {
            return *n;
        }
        let mut hash = DefaultHasher::new();
        t.px.read().hash(&mut hash);
        let alike = self.by_look.entry(hash.finish()).or_default();
        let n = match alike.iter().find(|n| self.tiles.get(**n).is_some_and(|o| o.px == t.px)) {
            Some(n) => *n,
            None => {
                self.tiles.push(t.clone());
                alike.push(self.tiles.len() - 1);
                self.tiles.len() - 1
            }
        };
        self.by_place.insert(Arc::as_ptr(t), n);
        n
    }

    /// What a line held by `held` keeps: the canvas they were on, where they lie now, and each tile's column,
    /// row and number here.
    pub fn line(&mut self, held: &Held) -> Value {
        let tiles: Vec<usize> =
            held.tiles().flat_map(|((tx, ty), t)| [tx as usize, ty as usize, self.number(t)]).collect();
        let p = held.place();
        json!({
            "size": [held.size().0, held.size().1],
            "place": [p.a, p.b, p.c, p.d, p.e, p.f],
            "tiles": tiles,
        })
    }

    /// How many there are, and the picture of them all (none when no line is held).
    pub fn picture(&self) -> Option<(usize, Raster)> {
        if self.tiles.is_empty() {
            return None;
        }
        let mut r = blank(self.tiles.len());
        for (i, t) in self.tiles.iter().enumerate() {
            r.set_tile((i % ACROSS) as u32, (i / ACROSS) as u32, Some(t.clone()));
        }
        Some((self.tiles.len(), r))
    }
}

fn blank(count: usize) -> Raster {
    Raster::new(ACROSS as u32 * TILE, count.div_ceil(ACROSS) as u32 * TILE)
}

/// How large the picture of `count` tiles is, pixels.
pub(crate) fn size(count: u64) -> (u32, u32) {
    let r = blank(usize::try_from(count).unwrap_or(MOST).min(MOST));
    (r.width(), r.height())
}

/// The lines a line's `v` names among the file's `tiles`; none when it names none. (A tile that isn't there is
/// left out: the line isn't held by it.)
pub(crate) fn read(v: Option<&Value>, tiles: &Raster) -> Option<Arc<Held>> {
    let v = v.filter(|v| v.is_object())?;
    let list = |k: &str| v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let whole = |v: Option<&Value>| v.and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
    let size = (whole(list("size").first())?.max(1), whole(list("size").get(1))?.max(1));
    let place: Vec<f32> = list("place").iter().filter_map(Value::as_f64).map(|n| n as f32).collect();
    let place = match place.as_slice() {
        &[a, b, c, d, e, f] => Affine { a, b, c, d, e, f },
        _ => Affine::IDENTITY,
    };
    let mut held = BTreeMap::new();
    for t in list("tiles").as_chunks::<3>().0.iter().take(MOST) {
        let [tx, ty, n] = t;
        let (Some(tx), Some(ty), Some(n)) = (whole(Some(tx)), whole(Some(ty)), whole(Some(n))) else { continue };
        if tx < size.0.div_ceil(TILE)
            && ty < size.1.div_ceil(TILE)
            && let Some(tile) = tiles.tile(n % ACROSS as u32, n / ACROSS as u32)
        {
            held.insert((tx, ty), tile.clone());
        }
    }
    Some(Arc::new(Held::new(size, held, place)))
}
