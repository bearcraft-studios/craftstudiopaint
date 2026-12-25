//! A texture's paper under a stroke, laid over the canvas: the same at a pixel whichever dab lies there, so
//! each tile's tones are worked out once and kept while the stroke is about there.

use std::sync::Arc;

use super::Look;
use super::planes::{Held, Place, SIDE, Slot, TILE_PX};
use crate::blend;
use crate::materials::{PaperImage, paper_image};
use crate::subtool::{Texture, TextureMode};

/// The most tiles whose papers are kept from one frame to the next (16 KB each).
pub(super) const PAPERS_KEPT: usize = 3072;

/// A texture's paper laid over the canvas: scaled and turned, its brightness and contrast set.
#[derive(Clone, Copy, Debug)]
pub(super) struct PaperMap {
    paper: &'static PaperImage,
    levels: blend::PaperLevels,
    pub mode: TextureMode,
    pub mean: f32,
    pub emphasized: bool,
    /// Height isn't emphasised but over a whole stroke, as fitted.
    steepened: bool,
    sin: f32,
    cos: f32,
    inv_scale: f32,
}

impl PaperMap {
    /// The paper `tex` works with, if it has one.
    pub fn of(tex: &Texture) -> Option<PaperMap> {
        let paper = tex.paper.and_then(paper_image)?;
        let scale = if tex.scale.is_finite() && tex.scale > 0.1 { tex.scale / 100.0 } else { 1.0 };
        let (sin, cos) = tex.rotation.to_radians().sin_cos();
        let levels = blend::PaperLevels::new(tex.brightness, tex.contrast, tex.invert);
        Some(PaperMap {
            paper,
            levels,
            mode: tex.mode,
            mean: levels.mean(paper.mean()),
            emphasized: tex.emphasize,
            steepened: tex.emphasize && tex.mode == TextureMode::Height && !tex.per_dab,
            sin,
            cos,
            inv_scale: 1.0 / scale,
        })
    }

    /// The paper's tone under canvas pixel (`x`, `y`).
    pub fn tone(&self, x: i32, y: i32) -> f32 {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let (u, v) =
            ((px * self.cos + py * self.sin) * self.inv_scale, (-px * self.sin + py * self.cos) * self.inv_scale);
        let t = self.levels.of(self.paper.sample(u, v));
        if self.steepened { blend::steepened(t) } else { t }
    }

    /// The tones under tile `at`'s pixels.
    fn tile(&self, at: Place) -> Arc<Vec<f32>> {
        let on = at.rect();
        let mut out = Vec::with_capacity(TILE_PX);
        for y in on.y0..on.y1 {
            let y = at.grid.at(y);
            out.extend((on.x0..on.x1).map(|x| self.tone(at.grid.at(x), y)));
        }
        debug_assert!(out.len() == SIDE * SIDE);
        Arc::new(out)
    }
}

impl Look {
    /// The paper of the brush, or of its second one (`dual`).
    pub fn paper_of(&self, dual: bool) -> Option<PaperMap> {
        if dual { self.dual_paper } else { self.paper }
    }

    /// That paper's tones under tile `at`, kept in `held`.
    pub fn tones(&self, dual: bool, at: Place, held: &mut Held) -> Option<Arc<Vec<f32>>> {
        let map = self.paper_of(dual)?;
        let kept: &mut Slot = if dual { &mut held.dual_paper } else { &mut held.paper };
        Some(Arc::clone(kept.get_or_insert_with(|| map.tile(at))))
    }
}
