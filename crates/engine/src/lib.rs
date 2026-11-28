//! Craft Studio Paint's painting engine: the document model, the sub tools' settings and the
//! strokes they lay. No GPU and no platform code: `craftstudiopaint-gpu` draws what this crate
//! describes, and `craftstudiopaint-core` drives it.

pub mod brush;
pub mod colour;
pub mod document;
pub mod geom;
pub mod history;
pub mod paint;
pub mod raster;
pub mod view;
