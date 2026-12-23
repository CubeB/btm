//! A small game directory with content that is all btm's own: one map, two sides with a commander, a factory and a few units each,
//! their weapons and features. Tests play it where the game's own data can't be, so it shows that btm does what `specs/` says and
//! nothing about 3.1c.
//!
//! The names are made up, and every value is computed in whole numbers, so the same bytes come out on every machine. What each module
//! needs of the data is in `core/FAKEGAME-NOTES.md`.

mod art;
mod map;
mod screens;
mod script;
mod tdf;
mod units;
mod weapons;

use files::write::{write_archive, ArchiveFile, ArchiveWriteOptions};
use std::path::Path;

pub use map::{MAP, STARTS};
pub use units::SIDES;

/// The file of the game directory, one archive: the game reads the weapons from archives only.
pub const ARCHIVE: &str = "made.hpi";

/// Every file of the data, as its path in the game's namespace and its bytes.
pub fn files() -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    map::add(&mut out);
    units::add(&mut out);
    weapons::add(&mut out);
    art::add(&mut out);
    screens::add(&mut out);
    out
}

/// Writes the game directory `dir`, which is made when it isn't there.
pub fn write(dir: &Path) -> std::io::Result<()> {
    let files: Vec<ArchiveFile> = files().iter().map(|(p, d)| ArchiveFile::new(p, d)).collect();
    let archive = write_archive(&files, ArchiveWriteOptions::default()).map_err(std::io::Error::other)?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(ARCHIVE), archive)
}
