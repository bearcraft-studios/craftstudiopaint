//! Craft Studio Paint's painting engine: the document model, the sub tools' settings and the
//! strokes they lay. No GPU and no platform code: `craftstudiopaint-gpu` draws what this crate
//! describes, and `craftstudiopaint-core` drives it.

pub mod abr;
pub mod adjust;
pub mod blend;
pub mod canvas;
pub mod colormatch;
pub mod colour;
pub mod comic;
pub mod compose;
pub mod curve;
pub mod defaults;
pub mod distort;
pub mod document;
pub mod dynamics;
pub mod fills;
pub mod filters;
pub mod flood;
pub mod fonts;
pub mod frames;
pub mod geom;
pub mod gradmap;
pub mod history;
pub mod image_layer;
pub mod linetone;
pub mod liquify;
pub mod materials;
pub mod optools;
pub mod paint;
pub mod par;
pub mod pixel_width;
pub mod puppet;
pub mod random;
pub mod raster;
pub mod rulers;
pub mod selection;
pub mod stroke;
pub mod subtool;
pub mod text;
pub mod tip;
pub mod tone_pictures;
pub mod tools;
pub mod trace;
pub mod transform;
pub mod vector;
pub mod view;
