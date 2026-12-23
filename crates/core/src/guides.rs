//! The Getting started built into the binaries (shared-mock/library, built by
//! shared-mock/guides/build.py; crates/core/build.rs embeds it): the app seeds
//! a new library with them (its `guides.rs`), and Import latest Getting started in the
//! app and `moonnotes guide import` put them into a folder of their own
//! (`Store::import_guides`).

include!(concat!(env!("OUT_DIR"), "/guides.rs"));
/// Where the guides keep their pictures and attachments, from the library's top.
pub const ASSETS: &str = ".assets/guides/";

/// The guides' files, English whatever the interface's language.
pub fn files() -> Vec<(&'static str, &'static [u8])> {
    LATE.get().map_or(FILES, Vec::as_slice).iter().chain(PICTURES.get().map_or(&[][..], Vec::as_slice)).copied().collect()
}

type Files = Vec<(&'static str, &'static [u8])>;
/// The web build's words, which come on their own (the app's guides.bin): empty until then.
static LATE: std::sync::OnceLock<Files> = std::sync::OnceLock::new();
pub fn set_late(words: Files) { let _ = LATE.set(words); }
/// …their pictures later still (the app's assets-late.bin; its guides.bin brings the words).
static PICTURES: std::sync::OnceLock<Files> = std::sync::OnceLock::new();
pub fn set_pictures(p: Files) { let _ = PICTURES.set(p); }
/// One of the guides' pictures by its path from the library's top, once here (`set_pictures`).
pub fn picture(rel: &str) -> Option<&'static [u8]> { PICTURES.get()?.iter().find(|(n, _)| *n == rel).map(|(_, b)| *b) }

/// The folder an import makes (the app names it in its own language).
pub const FOLDER: &str = "MoonNotes Guide";
