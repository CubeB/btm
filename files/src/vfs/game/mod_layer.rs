//! The mods' data files layered over the game's namespace (`specs/mods.md`, section 4.4).
//!
//! Names are compared after folding: `\\` becomes `/` and ASCII `a` to `z` become `A` to `Z`. A mod's file comes before
//! the disk and every archive, reads as an archived file, and is listed first in a search of its directory.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use super::{FindEntry, FindSource, GameFiles, ATTR_DIRECTORY, ATTR_READ_ONLY};
use crate::vfs::match_wildcard;

struct Entry {
    /// The path as the mod gives it, components separated by `/`.
    path: Vec<u8>,
    folded: Vec<u8>,
    bytes: Arc<Vec<u8>>,
}

/// The mods' files, in the order a search lists them: the latest mod first, each mod's files in the order of its parts.
#[derive(Default)]
pub(super) struct Layer {
    entries: Vec<Entry>,
    /// The folded directories `tree` has listed the mods' files of, so that each is listed once per walk.
    visited: Mutex<HashSet<Vec<u8>>>,
}

/// A name folded for comparison.
pub(super) fn fold(name: &[u8]) -> Vec<u8> {
    name.iter()
        .map(|&b| {
            if b == b'\\' {
                b'/'
            } else {
                b.to_ascii_uppercase()
            }
        })
        .collect()
}

/// Up to `want` bytes of a mod's file from `from`.
pub(super) fn range(bytes: &[u8], from: u64, want: usize) -> Vec<u8> {
    let start = usize::try_from(from).unwrap_or(usize::MAX).min(bytes.len());
    let end = start.saturating_add(want).min(bytes.len());
    bytes
        .get(start..end)
        .map(<[u8]>::to_vec)
        .unwrap_or_default()
}

impl Layer {
    fn of(files: Vec<(Vec<u8>, Arc<Vec<u8>>)>) -> Layer {
        let mut entries: Vec<Entry> = Vec::with_capacity(files.len());
        let mut seen = HashSet::new();
        for (path, bytes) in files {
            let folded = fold(&path);
            if seen.insert(folded.clone()) {
                entries.push(Entry {
                    path,
                    folded,
                    bytes,
                });
            }
        }
        Layer {
            entries,
            visited: Mutex::new(HashSet::new()),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn lookup(&self, name: &[u8]) -> Option<usize> {
        let folded = fold(name);
        self.entries.iter().position(|e| e.folded == folded)
    }

    pub(super) fn len_of(&self, index: usize) -> u64 {
        self.entries.get(index).map_or(0, |e| e.bytes.len() as u64)
    }

    /// Up to `want` bytes of a file from `from`.
    pub(super) fn range(&self, index: usize, from: u64, want: usize) -> Vec<u8> {
        self.entries
            .get(index)
            .map_or_else(Vec::new, |e| range(&e.bytes, from, want))
    }

    pub(super) fn bytes(&self, index: usize) -> Arc<Vec<u8>> {
        self.entries
            .get(index)
            .map_or_else(Default::default, |e| e.bytes.clone())
    }

    pub(super) fn forget_visits(&self) {
        self.visited
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Whether this walk lists the mods' files of `dir` now: true the first time.
    pub(super) fn visit(&self, dir: &[u8]) -> bool {
        self.visited
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(fold(dir))
    }

    /// A search of `path` (a directory and a pattern): with `with_mods`, the mods' files of the directory that match, then the
    /// directories only the mods' paths imply, then `game`; and from `game`, every file a mod's file hides.
    pub(super) fn layer_search(
        &self,
        path: &[u8],
        with_mods: bool,
        game: Vec<FindEntry>,
    ) -> Vec<FindEntry> {
        let (dir, pattern) = match path.iter().rposition(|&b| b == b'\\' || b == b'/') {
            Some(at) => (
                fold(path.get(..at).unwrap_or(&[])),
                path.get(at + 1..).unwrap_or(&[]),
            ),
            None => (Vec::new(), path),
        };
        let pattern: &[u8] = if pattern == b"*.*" { b"*" } else { pattern };
        let mut prefix = dir.clone();
        if !prefix.is_empty() {
            prefix.push(b'/');
        }
        let mut out = Vec::new();
        if with_mods {
            let mut seen_dirs: Vec<Vec<u8>> = Vec::new();
            let mut implied: Vec<FindEntry> = Vec::new();
            for e in &self.entries {
                let Some(rest) = e.folded.strip_prefix(prefix.as_slice()) else {
                    continue;
                };
                let own = e.path.get(prefix.len()..).unwrap_or(&[]);
                match rest.iter().position(|&b| b == b'/') {
                    None => {
                        if match_wildcard(own, pattern) {
                            out.push(FindEntry {
                                name: own.to_vec(),
                                attributes: ATTR_READ_ONLY,
                                size: e.bytes.len() as u64,
                                source: FindSource::Mod,
                            });
                        }
                    }
                    Some(at) => {
                        let folded = rest.get(..at).unwrap_or(&[]).to_vec();
                        let name = own.get(..at).unwrap_or(&[]);
                        if seen_dirs.contains(&folded) || !match_wildcard(name, pattern) {
                            continue;
                        }
                        let in_game = game.iter().any(|g| g.is_dir() && fold(&g.name) == folded);
                        seen_dirs.push(folded);
                        if !in_game {
                            implied.push(FindEntry {
                                name: name.to_vec(),
                                attributes: ATTR_DIRECTORY | ATTR_READ_ONLY,
                                size: 0,
                                source: FindSource::Mod,
                            });
                        }
                    }
                }
            }
            out.extend(implied);
        }
        out.extend(game.into_iter().filter(|g| {
            if g.is_dir() {
                return true;
            }
            let mut full = prefix.clone();
            full.extend_from_slice(&fold(&g.name));
            !self.entries.iter().any(|e| e.folded == full)
        }));
        out
    }
}

impl GameFiles {
    /// Layers the mods' data files over the namespace, for the simulation and the presentation alike. `files` are `(path, bytes)`
    /// in the order a search lists them: the latest mod first, each mod's files in the order of its parts. Of two files with the
    /// same folded path, the first is kept.
    pub fn set_mod_files(&mut self, files: Vec<(Vec<u8>, Arc<Vec<u8>>)>) {
        self.view = Layer::of(files.clone());
        self.mods = Layer::of(files);
    }

    /// The files the presentation reads in place of `set_mod_files`'s, in the same order: the simulation never sees them.
    pub fn set_view_files(&mut self, files: Vec<(Vec<u8>, Arc<Vec<u8>>)>) {
        self.view = Layer::of(files);
    }

    /// Hides files and directories of the game's own data, from the simulation and the presentation alike. The mods' files at
    /// those paths stay.
    pub fn set_hidden(&mut self, paths: Vec<Vec<u8>>) {
        self.hidden = paths.iter().map(|p| fold(p)).collect();
    }

    /// Whether a mod hides `name`, or a directory above it, of the game's own data.
    pub(super) fn is_hidden(&self, name: &[u8]) -> bool {
        if self.hidden.is_empty() {
            return false;
        }
        let folded = fold(name);
        self.hidden.iter().any(|h| {
            folded
                .strip_prefix(h.as_slice())
                .is_some_and(|rest| rest.first().is_none_or(|&b| b == b'/'))
        })
    }

    /// What is left of `found`, a search of `path` in the game's own data, without the hidden entries.
    pub(super) fn shown(&self, path: &[u8], mut found: Vec<FindEntry>) -> Vec<FindEntry> {
        if !self.hidden.is_empty() {
            let dir = path
                .iter()
                .rposition(|&b| b == b'\\' || b == b'/')
                .and_then(|at| path.get(..=at))
                .unwrap_or(&[]);
            found.retain(|e| !self.is_hidden(&[dir, &e.name].concat()));
        }
        found
    }

    /// Whether the presentation is the one reading, until the next call.
    pub fn set_viewing(&mut self, on: bool) {
        self.viewing = on;
    }

    pub(super) fn layer(&self) -> &Layer {
        if self.viewing {
            &self.view
        } else {
            &self.mods
        }
    }

    /// The mounted archives in mount order: each one's file name and path on the disk.
    pub fn mounted_archives(&self) -> Vec<(String, std::path::PathBuf)> {
        self.archives
            .iter()
            .map(|m| (m.name.clone(), m.archive.name().to_path_buf()))
            .collect()
    }
}
