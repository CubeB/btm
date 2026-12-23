//! The game's file namespace as 3.1c has it: the game directory first, then the
//! archives in the order the mount sequence adds them, and the calls of the files
//! service on it (`interfaces/files.h`, as `specs/files.md` backs them).
//!
//! This file is not ported from Nanolathe; it is written for this crate from
//! `specs/files.md` and the files gate's page. It reads archives with [`Archive`] and
//! the stored directories that the archive reader keeps, because the namespace of the
//! game splits an archive path at `\` only, takes the last stored entry of a name and
//! lists in stored order, which the overlay of [`super::Fs`] does not.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use super::hpi::{HpiRecord, TreeKind};
use super::wildcard::match_wildcard;
use super::{host, Archive, ArchiveOptions};

/// The most `.hpi` archives one mount adds.
const HPI_BUDGET: usize = 10;
/// How deep a `tree` search goes (a loop of links on the disk must end).
const TREE_DEPTH: usize = 64;
/// The attribute bits a search reports: read-only and directory.
const ATTR_READ_ONLY: u32 = 0x01;
const ATTR_DIRECTORY: u32 = 0x10;

/// What a mount added and skipped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MountOutcome {
    /// The file names of every mounted archive in search order.
    pub mounted: Vec<String>,
}

/// Where a search result came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindSource {
    /// The game directory on the disk.
    Disk,
    /// The mounted archive at this position of the search order.
    Archive(usize),
    /// A data file of a mod, layered over the game's (`specs/mods.md`, section 4.4).
    #[cfg(feature = "mods")]
    Mod,
}

/// One entry of a search: the find record the gate compares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindEntry {
    pub name: Vec<u8>,
    /// Only the read-only (0x01) and directory (0x10) bits.
    pub attributes: u32,
    pub size: u64,
    pub source: FindSource,
}

impl FindEntry {
    pub fn is_dir(&self) -> bool {
        self.attributes & ATTR_DIRECTORY != 0
    }
}

/// What a read of an open file gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadOutcome {
    /// The bytes read: fewer than asked at the end of the file.
    Bytes(Vec<u8>),
    /// The read failed and the position stayed (-1).
    Failed,
    /// An archived chunk could not be unpacked: the game stops with an error.
    Fatal,
}

/// What a `load` gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadOutcome {
    /// The whole file.
    Data(Vec<u8>),
    /// A missing or empty file, or one whose chunks run past the end of the archive.
    Nothing,
    /// An archived chunk could not be unpacked.
    Fatal,
}

/// What `read_at` gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadAtOutcome {
    /// The buffer of the size asked for, zero where the file gave nothing.
    Buffer(Vec<u8>),
    /// No buffer.
    Nothing,
    /// An archived chunk could not be unpacked.
    Fatal,
}

struct Mounted {
    /// The file name as the disk holds it.
    name: String,
    /// The full path, ASCII-folded to lower case, which tells an archive is mounted.
    key: Vec<u8>,
    archive: Archive,
    /// The file entries a listing leaves out: `(directory, entry)` of the tree.
    hidden: HashSet<(usize, usize)>,
}

enum Handle {
    Loose {
        file: std::fs::File,
        size: u64,
        position: u64,
    },
    Archived {
        archive: usize,
        record: HpiRecord,
        position: u64,
    },
    #[cfg(feature = "mods")]
    Mod {
        bytes: std::sync::Arc<Vec<u8>>,
        position: u64,
    },
}

/// What a lookup of a file name reached.
enum Found {
    Loose(PathBuf),
    Archived(usize, HpiRecord),
    #[cfg(feature = "mods")]
    Mod(usize),
}

/// The namespace of one game directory with its mounted archives and open files.
pub struct GameFiles {
    root: PathBuf,
    archives: Vec<Mounted>,
    handles: HashMap<i64, Handle>,
    next_handle: i64,
    /// The disk listings kept by `listing`, with each directory's modification time.
    listings: std::sync::Mutex<HashMap<PathBuf, (std::time::SystemTime, Listing)>>,
    /// The mods' files as the simulation reads them.
    #[cfg(feature = "mods")]
    mods: mod_layer::Layer,
    /// The mods' files as the presentation reads them, used while `viewing`.
    #[cfg(feature = "mods")]
    view: mod_layer::Layer,
    #[cfg(feature = "mods")]
    viewing: bool,
    /// The folded paths of the game's own data that the mods hide.
    #[cfg(feature = "mods")]
    hidden: Vec<Vec<u8>>,
}

#[cfg(feature = "mods")]
mod mod_layer;

/// A disk directory's entries as `read_disk_dir` gives them, shared.
type Listing = std::sync::Arc<Vec<(Vec<u8>, OsString)>>;

/// The sort key of a disk listing: ASCII `a` to `z` folded to upper case.
fn listing_key(name: &[u8]) -> Vec<u8> {
    name.to_ascii_uppercase()
}

fn fold_eq(a: &[u8], b: &[u8]) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// A disk directory's entries, sorted as the gate gives them (`.` and `..` apart).
fn read_disk_dir(dir: &Path) -> Vec<(Vec<u8>, OsString)> {
    let mut names: Vec<(Vec<u8>, OsString)> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .map(|entry| {
                let os = entry.file_name();
                (host::name_bytes(&os), os)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort_by(|a, b| {
        listing_key(&a.0)
            .cmp(&listing_key(&b.0))
            .then_with(|| a.0.cmp(&b.0))
    });
    names
}

/// The last component of `path` split at a `\` (and at a `/` when `slash` is set), and
/// what comes before it: `None` before when there is no separator.
fn split_last(path: &[u8], slash: bool) -> (Option<&[u8]>, &[u8]) {
    match path
        .iter()
        .rposition(|&b| b == b'\\' || (slash && b == b'/'))
    {
        Some(at) => (path.get(..at), path.get(at + 1..).unwrap_or(&[])),
        None => (None, path),
    }
}

impl GameFiles {
    /// A namespace over the game directory `root`, with nothing mounted and no file open.
    pub fn new(root: impl Into<PathBuf>) -> GameFiles {
        GameFiles {
            root: root.into(),
            archives: Vec::new(),
            handles: HashMap::new(),
            next_handle: 1,
            listings: std::sync::Mutex::new(HashMap::new()),
            #[cfg(feature = "mods")]
            mods: mod_layer::Layer::default(),
            #[cfg(feature = "mods")]
            view: mod_layer::Layer::default(),
            #[cfg(feature = "mods")]
            viewing: false,
            #[cfg(feature = "mods")]
            hidden: Vec::new(),
        }
    }

    /// The listing of the disk directory `dir`, whose metadata is `meta`, as `read_disk_dir` gives it. A name lookup lists
    /// every directory on its path, and a match's load looks thousands of names up, so a listing is kept with the directory's
    /// modification time and read again only once that changes (an entry added, removed or renamed changes it). A file system
    /// that gives no time is listed every time.
    fn listing(&self, dir: &Path, meta: &std::fs::Metadata) -> Listing {
        let Ok(time) = meta.modified() else {
            return std::sync::Arc::new(read_disk_dir(dir));
        };
        let mut kept = self.listings.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((t, l)) = kept.get(dir) {
            if *t == time {
                return l.clone();
            }
        }
        let l = std::sync::Arc::new(read_disk_dir(dir));
        kept.insert(dir.to_path_buf(), (time, l.clone()));
        l
    }

    /// The game's mount sequence: `rev31.gp3`, every `*.ccx`, every `*.ufo` and the
    /// `*.hpi` archives (at most ten new ones), each group in the order of a listing
    /// of the game directory; then the file entries that the disk or an earlier archive
    /// hides are marked. An archive that cannot be opened or whose header or footer is
    /// refused is skipped, and so is one already mounted. A second call goes on with
    /// what is left.
    pub fn mount(&mut self) -> MountOutcome {
        let listing = read_disk_dir(&self.root);
        let groups: [fn(&[u8]) -> bool; 4] = [
            |name| fold_eq(name, b"rev31.gp3"),
            |name| ends_with_folded(name, b".ccx"),
            |name| ends_with_folded(name, b".ufo"),
            |name| ends_with_folded(name, b".hpi"),
        ];
        for (index, group) in groups.iter().enumerate() {
            let mut added = 0;
            for (name, os) in &listing {
                if !group(name) {
                    continue;
                }
                if index == 3 && added >= HPI_BUDGET {
                    break;
                }
                let full = self.root.join(os);
                let key = host::lossy(&full).to_ascii_lowercase().into_bytes();
                if self.archives.iter().any(|mounted| mounted.key == key) {
                    continue;
                }
                let Ok(archive) = Archive::open(&full, ArchiveOptions::default()) else {
                    continue;
                };
                self.archives.push(Mounted {
                    name: String::from_utf8_lossy(name).into_owned(),
                    key,
                    archive,
                    hidden: HashSet::new(),
                });
                added += 1;
            }
        }
        self.mark_hidden();
        MountOutcome {
            mounted: self.archives.iter().map(|m| m.name.clone()).collect(),
        }
    }

    /// The number of mounted archives.
    pub fn archive_count(&self) -> usize {
        self.archives.len()
    }

    /// Marks the file entries of each archive that a file of the disk or of an earlier
    /// archive hides: only the entry a lookup of the path reaches, never a directory.
    fn mark_hidden(&mut self) {
        let mut all: Vec<HashSet<(usize, usize)>> = Vec::with_capacity(self.archives.len());
        for at in 0..self.archives.len() {
            let mut hidden = HashSet::new();
            let mut stack: Vec<(usize, Vec<u8>)> = vec![(0, Vec::new())];
            while let Some((dir, path)) = stack.pop() {
                let Some(stored) = self
                    .archives
                    .get(at)
                    .and_then(|m| m.archive.tree().get(dir))
                else {
                    continue;
                };
                let on_disk = self.disk_names(if dir == 0 { None } else { Some(&path) });
                for (n, entry) in stored.entries.iter().enumerate() {
                    let folded = entry.name.to_ascii_lowercase();
                    // Only the last stored entry of a name is reached.
                    if stored.find(&folded).map(|(last, _)| last) != Some(n) {
                        continue;
                    }
                    let mut full = path.clone();
                    if dir != 0 {
                        full.push(b'\\');
                    }
                    full.extend_from_slice(&entry.name);
                    match entry.kind {
                        TreeKind::Dir(child) => stack.push((child, full)),
                        TreeKind::File(_) => {
                            // A name that is one plain component is on the disk only when
                            // the disk's directory lists it, which spares a look at the disk
                            // for each of an archive's thousands of files.
                            let plain = !matches!(folded.as_slice(), b"" | b"." | b"..")
                                && !folded.contains(&b'/')
                                && !folded.contains(&b'\\');
                            let maybe_on_disk = !plain || on_disk.contains(&folded);
                            if (maybe_on_disk && self.disk_file(&full).is_some())
                                || self.archived_before(at, &full)
                            {
                                hidden.insert((dir, n));
                            }
                        }
                    }
                }
            }
            all.push(hidden);
        }
        for (mounted, hidden) in self.archives.iter_mut().zip(all) {
            mounted.hidden = hidden;
        }
    }

    /// Whether an archive before `at` holds a file at `path`.
    fn archived_before(&self, at: usize, path: &[u8]) -> bool {
        let folded = path.to_ascii_lowercase();
        (0..at).any(|earlier| self.archive_file(earlier, &folded).is_some())
    }

    /// The names, in ASCII lower case, of the disk directory `path` reaches (`None` is the
    /// game directory); none when there is no such directory.
    fn disk_names(&self, path: Option<&[u8]>) -> HashSet<Vec<u8>> {
        let dir = match path {
            None => Some(self.root.clone()),
            Some(path) => self.disk_path(path),
        };
        let Some(dir) = dir else {
            return HashSet::new();
        };
        match std::fs::metadata(&dir) {
            Ok(meta) if meta.is_dir() => self
                .listing(&dir, &meta)
                .iter()
                .map(|(bytes, _)| bytes.to_ascii_lowercase())
                .collect(),
            _ => HashSet::new(),
        }
    }

    /// The loose file a name reaches: components split at `\` and `/`, each matched
    /// without regard to case.
    fn disk_file(&self, name: &[u8]) -> Option<PathBuf> {
        let path = self.disk_path(name)?;
        std::fs::metadata(&path).ok().filter(|m| m.is_file())?;
        Some(path)
    }

    /// The path on the disk a name reaches, of a file or a directory.
    fn disk_path(&self, name: &[u8]) -> Option<PathBuf> {
        let mut current = self.root.clone();
        for component in name.split(|&b| b == b'\\' || b == b'/') {
            match component {
                b"" => return None,
                b"." => {}
                b".." => {
                    current = current.parent()?.to_path_buf();
                }
                _ => {
                    let meta = std::fs::metadata(&current).ok()?;
                    if !meta.is_dir() {
                        return None;
                    }
                    let listing = self.listing(&current, &meta);
                    let hit = listing
                        .iter()
                        .find(|(bytes, _)| bytes == component)
                        .or_else(|| listing.iter().find(|(bytes, _)| fold_eq(bytes, component)))?;
                    current = current.join(&hit.1);
                }
            }
        }
        Some(current)
    }

    /// What a path reaches in the archive at `at`: the directories before the last `\`
    /// are looked up in turn, and the last stored entry of each name is taken. `folded` is
    /// the path in ASCII lower case.
    fn archive_file(&self, at: usize, folded: &[u8]) -> Option<HpiRecord> {
        let mounted = self.archives.get(at)?;
        let tree = mounted.archive.tree();
        let mut dir = 0usize;
        let mut components = folded.split(|&b| b == b'\\').peekable();
        while let Some(component) = components.next() {
            let (_, entry) = tree.get(dir)?.find(component)?;
            match (entry.kind, components.peek().is_some()) {
                (TreeKind::Dir(child), true) => dir = child,
                (TreeKind::File(record), false) => return Some(record),
                (TreeKind::Dir(_), false) | (TreeKind::File(_), true) => return None,
            }
        }
        None
    }

    /// The directory of the archive at `at` that `path` names (`None` is the root).
    fn archive_dir(&self, at: usize, path: Option<&[u8]>) -> Option<usize> {
        let tree = self.archives.get(at)?.archive.tree();
        let Some(path) = path else {
            return Some(0);
        };
        let mut dir = 0usize;
        for component in path.to_ascii_lowercase().split(|&b| b == b'\\') {
            let (_, entry) = tree.get(dir)?.find(component)?;
            match entry.kind {
                TreeKind::Dir(child) => dir = child,
                TreeKind::File(_) => return None,
            }
        }
        Some(dir)
    }

    /// The file a name reaches: the disk first, then the archives in search order.
    fn lookup(&self, name: &[u8]) -> Option<Found> {
        #[cfg(feature = "mods")]
        if let Some(index) = self.layer().lookup(name) {
            return Some(Found::Mod(index));
        }
        #[cfg(feature = "mods")]
        if self.is_hidden(name) {
            return None;
        }
        if let Some(path) = self.disk_file(name) {
            return Some(Found::Loose(path));
        }
        let folded = name.to_ascii_lowercase();
        (0..self.archives.len()).find_map(|at| {
            self.archive_file(at, &folded)
                .map(|record| Found::Archived(at, record))
        })
    }

    /// `OpenRead`: the next handle number, or `None`.
    pub fn open(&mut self, name: &[u8]) -> Option<i64> {
        let handle = match self.lookup(name)? {
            Found::Loose(path) => {
                let file = std::fs::File::open(&path).ok()?;
                let size = file.metadata().ok()?.len();
                Handle::Loose {
                    file,
                    size,
                    position: 0,
                }
            }
            Found::Archived(archive, record) => Handle::Archived {
                archive,
                record,
                position: 0,
            },
            #[cfg(feature = "mods")]
            Found::Mod(index) => Handle::Mod {
                bytes: self.layer().bytes(index),
                position: 0,
            },
        };
        let number = self.next_handle;
        self.next_handle += 1;
        self.handles.insert(number, handle);
        Some(number)
    }

    /// `Close`: always 0.
    pub fn close(&mut self, handle: i64) -> i64 {
        self.handles.remove(&handle);
        0
    }

    /// `IsInArchive`.
    pub fn in_archive(&self, handle: i64) -> i64 {
        i64::from(match self.handles.get(&handle) {
            Some(Handle::Archived { .. }) => true,
            #[cfg(feature = "mods")]
            Some(Handle::Mod { .. }) => true,
            _ => false,
        })
    }

    /// `Seek`: the new position of a loose file, 0 for an archived one, -1 on failure;
    /// a position of -1 is the end.
    pub fn seek(&mut self, handle: i64, position: i64) -> i64 {
        match self.handles.get_mut(&handle) {
            Some(Handle::Loose {
                file,
                size,
                position: current,
            }) => {
                let target = if position == -1 {
                    *size
                } else if let Ok(p) = u64::try_from(position) {
                    p
                } else {
                    return -1;
                };
                if file.seek(SeekFrom::Start(target)).is_err() {
                    return -1;
                }
                *current = target;
                i64::try_from(target).unwrap_or(-1)
            }
            Some(Handle::Archived {
                record,
                position: current,
                ..
            }) => {
                let target = if position == -1 {
                    record.size
                } else if let Ok(p) = u64::try_from(position) {
                    p
                } else {
                    return -1;
                };
                *current = target;
                0
            }
            #[cfg(feature = "mods")]
            Some(Handle::Mod {
                bytes,
                position: current,
            }) => {
                let target = if position == -1 {
                    bytes.len() as u64
                } else if let Ok(p) = u64::try_from(position) {
                    p
                } else {
                    return -1;
                };
                *current = target;
                0
            }
            None => -1,
        }
    }

    /// `Tell`.
    pub fn tell(&self, handle: i64) -> i64 {
        match self.handles.get(&handle) {
            Some(Handle::Loose { position, .. } | Handle::Archived { position, .. }) => {
                i64::try_from(*position).unwrap_or(-1)
            }
            #[cfg(feature = "mods")]
            Some(Handle::Mod { position, .. }) => i64::try_from(*position).unwrap_or(-1),
            None => -1,
        }
    }

    /// `Length`.
    pub fn length(&self, handle: i64) -> i64 {
        match self.handles.get(&handle) {
            Some(Handle::Loose { size, .. }) => i64::try_from(*size).unwrap_or(-1),
            Some(Handle::Archived { record, .. }) => i64::try_from(record.size).unwrap_or(-1),
            #[cfg(feature = "mods")]
            Some(Handle::Mod { bytes, .. }) => i64::try_from(bytes.len()).unwrap_or(-1),
            None => 0,
        }
    }

    /// `Read`: up to `size` bytes at the position, which moves by what was read.
    pub fn read(&mut self, handle: i64, size: i64) -> ReadOutcome {
        let want = usize::try_from(size).unwrap_or(0);
        let archives = &self.archives;
        match self.handles.get_mut(&handle) {
            #[cfg(feature = "mods")]
            Some(Handle::Mod { bytes, position }) => {
                let data = mod_layer::range(bytes, *position, want);
                *position += data.len() as u64;
                ReadOutcome::Bytes(data)
            }
            Some(Handle::Loose {
                file,
                size: total,
                position,
            }) => {
                let left = total.saturating_sub(*position);
                let take = usize::try_from(left).map_or(want, |left| left.min(want));
                let mut data = vec![0u8; take];
                if file.read_exact(&mut data).is_err() {
                    return ReadOutcome::Failed;
                }
                *position += take as u64;
                ReadOutcome::Bytes(data)
            }
            Some(Handle::Archived {
                archive,
                record,
                position,
            }) => {
                let Some(mounted) = archives.get(*archive) else {
                    return ReadOutcome::Failed;
                };
                if *position >= record.size || want == 0 {
                    return ReadOutcome::Bytes(Vec::new());
                }
                match mounted
                    .archive
                    .read_record_range(*record, *position, Some(want))
                {
                    Ok(data) => {
                        *position += data.len() as u64;
                        ReadOutcome::Bytes(data)
                    }
                    Err(error) if error.is_outside_archive() => ReadOutcome::Failed,
                    Err(_) => ReadOutcome::Fatal,
                }
            }
            None => ReadOutcome::Failed,
        }
    }

    /// `LengthByName`: the size of the named file, or 0.
    pub fn length_by_name(&self, name: &[u8]) -> i64 {
        match self.lookup(name) {
            Some(Found::Loose(path)) => std::fs::metadata(path)
                .ok()
                .and_then(|m| i64::try_from(m.len()).ok())
                .unwrap_or(0),
            Some(Found::Archived(_, record)) => i64::try_from(record.size).unwrap_or(0),
            #[cfg(feature = "mods")]
            Some(Found::Mod(index)) => i64::try_from(self.layer().len_of(index)).unwrap_or(0),
            None => 0,
        }
    }

    /// `ReadAt`: `size` bytes from `position` of the named file in a zeroed buffer.
    pub fn read_at(&self, name: &[u8], position: i64, size: i64) -> ReadAtOutcome {
        let want = usize::try_from(size).unwrap_or(0);
        let from = u64::try_from(position).unwrap_or(0);
        match self.lookup(name) {
            None => ReadAtOutcome::Nothing,
            #[cfg(feature = "mods")]
            Some(Found::Mod(index)) => {
                if self.layer().len_of(index) == 0 {
                    return ReadAtOutcome::Nothing;
                }
                let mut buffer = vec![0u8; want];
                let data = self.layer().range(index, from, want);
                if let Some(part) = buffer.get_mut(..data.len()) {
                    part.copy_from_slice(&data);
                }
                ReadAtOutcome::Buffer(buffer)
            }
            Some(Found::Loose(path)) => {
                let Ok(mut file) = std::fs::File::open(path) else {
                    return ReadAtOutcome::Nothing;
                };
                let total = file.metadata().map(|m| m.len()).unwrap_or(0);
                if total == 0 {
                    return ReadAtOutcome::Nothing;
                }
                let mut buffer = vec![0u8; want];
                let left = total.saturating_sub(from);
                let take = usize::try_from(left).map_or(want, |n| n.min(want));
                if take > 0 {
                    if file.seek(SeekFrom::Start(from)).is_err() {
                        return ReadAtOutcome::Nothing;
                    }
                    if let Some(part) = buffer.get_mut(..take) {
                        if file.read_exact(part).is_err() {
                            return ReadAtOutcome::Nothing;
                        }
                    }
                }
                ReadAtOutcome::Buffer(buffer)
            }
            Some(Found::Archived(at, record)) => {
                if record.size == 0 {
                    return ReadAtOutcome::Nothing;
                }
                let mut buffer = vec![0u8; want];
                if from < record.size && want > 0 {
                    let Some(mounted) = self.archives.get(at) else {
                        return ReadAtOutcome::Nothing;
                    };
                    match mounted.archive.read_record_range(record, from, Some(want)) {
                        Ok(data) => {
                            if let Some(part) = buffer.get_mut(..data.len()) {
                                part.copy_from_slice(&data);
                            }
                        }
                        Err(error) if error.is_outside_archive() => {
                            return ReadAtOutcome::Nothing;
                        }
                        Err(_) => return ReadAtOutcome::Fatal,
                    }
                }
                ReadAtOutcome::Buffer(buffer)
            }
        }
    }

    /// `Load`: the whole named file.
    pub fn load(&self, name: &[u8]) -> LoadOutcome {
        match self.lookup(name) {
            None => LoadOutcome::Nothing,
            #[cfg(feature = "mods")]
            Some(Found::Mod(index)) => {
                let data = self.layer().range(index, 0, usize::MAX);
                if data.is_empty() {
                    LoadOutcome::Nothing
                } else {
                    LoadOutcome::Data(data)
                }
            }
            Some(Found::Loose(path)) => match std::fs::read(path) {
                Ok(data) if !data.is_empty() => LoadOutcome::Data(data),
                _ => LoadOutcome::Nothing,
            },
            Some(Found::Archived(at, record)) => {
                if record.size == 0 {
                    return LoadOutcome::Nothing;
                }
                let Some(mounted) = self.archives.get(at) else {
                    return LoadOutcome::Nothing;
                };
                match mounted.archive.read_record_range(record, 0, None) {
                    Ok(data) if !data.is_empty() => LoadOutcome::Data(data),
                    Ok(_) => LoadOutcome::Nothing,
                    Err(error) if error.is_outside_archive() => LoadOutcome::Nothing,
                    Err(_) => LoadOutcome::Fatal,
                }
            }
        }
    }

    /// `FindFirst` and `FindNext` to the end: the entries of the search `path` (a
    /// directory and a pattern) in the sources that `state` and `recursive` select.
    pub fn find(&self, path: &[u8], state: i64, recursive: i64) -> Vec<FindEntry> {
        #[cfg(feature = "mods")]
        if !self.layer().is_empty() || !self.hidden.is_empty() {
            return self.layer().layer_search(
                path,
                state < 0,
                self.shown(path, self.game_find(path, state, recursive)),
            );
        }
        self.game_find(path, state, recursive)
    }

    /// `find` over the game's data alone.
    fn game_find(&self, path: &[u8], state: i64, recursive: i64) -> Vec<FindEntry> {
        let recursive = recursive & 0xff != 0;
        let mut found = Vec::new();
        if state < 0 {
            self.find_on_disk(path, &mut found);
            if !recursive {
                return found;
            }
        }
        let first = usize::try_from(state).unwrap_or(0);
        let count = self.archives.len();
        if recursive {
            for at in first..count {
                self.find_in_archive(at, path, &mut found);
            }
        } else if let Some(at) = (first..count).find(|&at| self.holds_dir(at, path)) {
            self.find_in_archive(at, path, &mut found);
        }
        found
    }

    /// The directory and the pattern of an archive search path: split at the last `\`,
    /// and `*.*` read as `*`.
    fn archive_search(path: &[u8]) -> (Option<&[u8]>, &[u8]) {
        let (dir, pattern) = split_last(path, false);
        (dir, if pattern == b"*.*" { b"*" } else { pattern })
    }

    fn holds_dir(&self, at: usize, path: &[u8]) -> bool {
        let (dir, _) = Self::archive_search(path);
        self.archive_dir(at, dir).is_some()
    }

    fn find_in_archive(&self, at: usize, path: &[u8], out: &mut Vec<FindEntry>) {
        let (dir_path, pattern) = Self::archive_search(path);
        let Some(dir) = self.archive_dir(at, dir_path) else {
            return;
        };
        let Some(mounted) = self.archives.get(at) else {
            return;
        };
        let tree = mounted.archive.tree();
        let Some(entries) = tree.get(dir).map(|d| &d.entries) else {
            return;
        };
        for (n, entry) in entries.iter().enumerate() {
            if !match_wildcard(&entry.name, pattern) {
                continue;
            }
            match entry.kind {
                TreeKind::Dir(_) => out.push(FindEntry {
                    name: entry.name.clone(),
                    attributes: ATTR_DIRECTORY | ATTR_READ_ONLY,
                    size: 0,
                    source: FindSource::Archive(at),
                }),
                TreeKind::File(record) => {
                    if mounted.hidden.contains(&(dir, n)) {
                        continue;
                    }
                    out.push(FindEntry {
                        name: entry.name.clone(),
                        attributes: ATTR_READ_ONLY,
                        size: record.size,
                        source: FindSource::Archive(at),
                    });
                }
            }
        }
    }

    fn find_on_disk(&self, path: &[u8], out: &mut Vec<FindEntry>) {
        let (dir_path, pattern) = split_last(path, true);
        let pattern = if pattern == b"*.*" {
            b"*".as_slice()
        } else {
            pattern
        };
        let dir = match dir_path {
            None => Some(self.root.clone()),
            Some(dir_path) => self.disk_path(dir_path),
        };
        let Some(dir) = dir else {
            return;
        };
        if !std::fs::metadata(&dir).is_ok_and(|m| m.is_dir()) {
            return;
        }
        let mut names: Vec<(Vec<u8>, Option<OsString>)> =
            vec![(b".".to_vec(), None), (b"..".to_vec(), None)];
        names.extend(
            read_disk_dir(&dir)
                .into_iter()
                .map(|(bytes, os)| (bytes, Some(os))),
        );
        names.sort_by(|a, b| {
            listing_key(&a.0)
                .cmp(&listing_key(&b.0))
                .then_with(|| a.0.cmp(&b.0))
        });
        for (name, os) in names {
            if !match_wildcard(&name, pattern) {
                continue;
            }
            let metadata = match &os {
                Some(os) => std::fs::metadata(dir.join(os)).ok(),
                None => std::fs::metadata(&dir).ok(),
            };
            let Some(metadata) = metadata else {
                continue;
            };
            let mut attributes = 0;
            if metadata.permissions().readonly() {
                attributes |= ATTR_READ_ONLY;
            }
            let size = if metadata.is_dir() {
                attributes |= ATTR_DIRECTORY;
                0
            } else {
                metadata.len()
            };
            out.push(FindEntry {
                name,
                attributes,
                size,
                source: FindSource::Disk,
            });
        }
    }

    /// `CountDirectoryEntries`: what `list` would list.
    pub fn count(&self, path: &[u8], directories_only: bool) -> i64 {
        i64::try_from(self.list(path, directories_only).len()).unwrap_or(i64::MAX)
    }

    /// `ListDirectory`: the names of the search, the disk first and then the archives,
    /// without `.` and `..`; only the directories when the flag is set.
    pub fn list(&self, path: &[u8], directories_only: bool) -> Vec<Vec<u8>> {
        self.find(path, -1, 1)
            .into_iter()
            .filter(|e| e.name != b"." && e.name != b"..")
            .filter(|e| !directories_only || e.is_dir())
            .map(|e| e.name)
            .collect()
    }

    /// `FindFilesRecursive`: the paths of the files under `path` whose names match
    /// `pattern`, depth first in the order of the search.
    pub fn tree(&self, path: &[u8], pattern: &[u8], state: i64, recursive: i64) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        #[cfg(feature = "mods")]
        self.layer().forget_visits();
        self.tree_into(path, pattern, state, recursive, &mut out, 0);
        out
    }

    fn tree_into(
        &self,
        path: &[u8],
        pattern: &[u8],
        state: i64,
        recursive: i64,
        out: &mut Vec<Vec<u8>>,
        depth: usize,
    ) {
        if depth >= TREE_DEPTH {
            return;
        }
        let mut search = path.to_vec();
        search.extend_from_slice(b"\\*");
        #[cfg(feature = "mods")]
        let entries = if self.layer().is_empty() {
            self.find(&search, state, recursive)
        } else {
            let first_visit = self.layer().visit(path);
            self.layer().layer_search(
                &search,
                first_visit,
                self.shown(&search, self.game_find(&search, state, recursive)),
            )
        };
        #[cfg(not(feature = "mods"))]
        let entries = self.find(&search, state, recursive);
        for entry in entries {
            if entry.name == b"." || entry.name == b".." {
                continue;
            }
            let mut full = path.to_vec();
            full.push(b'\\');
            full.extend_from_slice(&entry.name);
            if entry.is_dir() {
                let (state, recursive) = match entry.source {
                    FindSource::Disk => (-1, 0),
                    #[cfg(feature = "mods")]
                    FindSource::Mod => (-1, 0),
                    FindSource::Archive(at) => (i64::try_from(at).unwrap_or(0), 0),
                };
                self.tree_into(&full, pattern, state, recursive, out, depth + 1);
            } else if match_wildcard(&entry.name, pattern) {
                out.push(full);
            }
        }
    }
}

fn ends_with_folded(name: &[u8], suffix: &[u8]) -> bool {
    name.len() >= suffix.len()
        && name
            .get(name.len() - suffix.len()..)
            .is_some_and(|tail| fold_eq(tail, suffix))
}
