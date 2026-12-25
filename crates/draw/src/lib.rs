//! The drawing engine behind MoonNotes' Drawing (`.ora`) documents, free of any window:
//! a document is a tree of layers whose pixels are sparse tiles shared between
//! undo steps ([`doc`], [`tile`]); brushes lay dabs into a stroke ([`brush`],
//! [`stroke`]); [`compose`] puts the layers together with their blend modes
//! ([`blend`]) and live effects ([`effects`]); [`view`] draws what a viewport
//! shows, turned, mirrored and zoomed. [`studio`] is the open document: tools,
//! undo and what has to be drawn again.

/// Reads something from outside: a file so broken that its reader gives up in the middle is an error like any other, not the end of the app.
pub fn safely<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err("the file is broken".into()))
}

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
