//! The drawing engine behind MoonNotes' Drawing (`.ora`) documents, free of any window:
//! a document is a tree of layers whose pixels are sparse tiles shared between
//! undo steps ([`doc`], [`tile`]); brushes lay dabs into a stroke ([`brush`],
//! [`stroke`]); [`compose`] puts the layers together with their blend modes
//! ([`blend`]) and live effects ([`effects`]); [`view`] draws what a viewport
//! shows, turned, mirrored and zoomed. [`studio`] is the open document: tools,
//! undo and what has to be drawn again.

pub mod abr;
pub mod bend;
pub mod blend;
pub mod brush;
pub mod compose;
pub mod doc;
pub mod effects;
pub mod film;
pub mod geom;
pub mod guide;
pub mod noise;
pub mod ora;
pub mod select;
pub mod shape;
pub mod stamp;
pub mod stroke;
pub mod studio;
pub mod three;
pub mod tile;
pub mod view;
pub mod zip;
