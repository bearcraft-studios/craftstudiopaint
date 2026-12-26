//! Open tiles packed beside the work on them: a picture hands out its tiles ([`Raster::tiles_held`]),
//! they are packed off the interface's thread ([`Rest::of`]), and every picture takes the packed ones in the
//! place of those it still has ([`Raster::settle`]), which costs next to nothing. The pixels, the tiles'
//! versions and the pictures' stamps stay: nothing after it takes a picture for a changed one.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::{Raster, Tile};

/// All tiles of a picture as they stand, held apart from it.
#[derive(Clone)]
pub struct Grid(pub(super) Arc<Vec<Option<Arc<Tile>>>>);

impl Grid {
    fn place(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }
}

fn place(t: &Arc<Tile>) -> usize {
    Arc::as_ptr(t) as usize
}

/// Pictures' tiles, the open ones packed.
pub struct Rest {
    /// By where the tiles were (held on to, so that nothing else comes to lie there).
    by: HashMap<usize, (Grid, Grid)>,
    /// The packed tiles, by where those they were made of are (all of which `by` holds on to).
    packed: HashMap<usize, Arc<Tile>>,
}

impl Rest {
    /// `grids` with their open tiles packed, but for those `kept` has too, on several threads at once when
    /// `quick`. Tiles they share stay shared.
    pub fn of(grids: &[Grid], kept: &[Grid], quick: bool) -> Rest {
        let mut seen = HashSet::new();
        let grids: Vec<&Grid> = grids.iter().filter(|g| seen.insert(g.place())).collect();
        let mut seen: HashSet<usize> = kept.iter().flat_map(|g| g.0.iter().flatten()).map(place).collect();
        let tiles = grids.iter().flat_map(|g| g.0.iter().flatten());
        let open: Vec<&Arc<Tile>> = tiles.filter(|t| t.px.may_rest() && seen.insert(place(t))).collect();
        let pack = |t: &&Arc<Tile>| t.px.rested().map(|px| Arc::new(Tile { px, version: t.version }));
        let packed = if quick { crate::par::map(&open, pack) } else { open.iter().map(pack).collect() };
        let packed: HashMap<usize, Arc<Tile>> =
            open.iter().zip(packed).filter_map(|(t, p)| Some((place(t), p?))).collect();
        let mut out = Rest { by: HashMap::new(), packed };
        for g in grids {
            out.replace(g);
        }
        out
    }

    /// Makes the grid that stands for `g` with the packed tiles in it, if it has any of those they were made of.
    fn replace(&mut self, g: &Grid) -> Option<&Grid> {
        g.0.iter().flatten().find(|t| self.packed.contains_key(&place(t)))?;
        let now = |t: &Arc<Tile>| Arc::clone(self.packed.get(&place(t)).unwrap_or(t));
        let now = Grid(Arc::new(g.0.iter().map(|t| t.as_ref().map(now)).collect()));
        Some(&self.by.entry(g.place()).or_insert_with(|| (g.clone(), now)).1)
    }

    /// How many tiles were packed.
    pub fn tiles(&self) -> usize {
        self.packed.len()
    }
}

impl Raster {
    /// The tiles of the picture, to be packed (see [`Rest`]).
    pub fn tiles_held(&self) -> Grid {
        Grid(Arc::clone(&self.tiles))
    }

    /// Takes the packed tiles in place of those of its own they were made of: all but the ones changed since.
    /// Whether it took any. (Pictures that share their tiles, as an undo step and its layer, go on sharing them.)
    pub fn settle(&mut self, rest: &mut Rest) -> bool {
        let own = self.tiles_held();
        let now = match rest.by.get(&own.place()) {
            Some((_, now)) => now.clone(),
            None => match rest.replace(&own) {
                Some(now) => now.clone(),
                None => return false,
            },
        };
        self.tiles = now.0;
        true
    }

    /// Packs its open tiles now, on several threads at once.
    pub fn pack(&mut self) {
        let mut rest = Rest::of(&[self.tiles_held()], &[], true);
        self.settle(&mut rest);
        if let Some(off) = self.off.as_mut().filter(|o| o.values().any(|t| t.px.may_rest())) {
            for t in Arc::make_mut(off).values_mut() {
                if let Some(px) = t.px.rested() {
                    *t = Arc::new(Tile { px, version: t.version });
                }
            }
        }
    }

    /// The same picture for someone who reads pixels here and there in many pictures: the tiles it opens are
    /// its own, and go with it.
    pub fn apart(&self) -> Raster {
        let own = |t: &Arc<Tile>| match t.px.apart() {
            Some(px) => Arc::new(Tile { px, version: t.version }),
            None => Arc::clone(t),
        };
        let mut out = self.clone();
        out.tiles = Arc::new(self.tiles.iter().map(|t| t.as_ref().map(own)).collect());
        out
    }
}
