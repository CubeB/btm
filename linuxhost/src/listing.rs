//! Directory listings of the game directory for the files service: the loose files, then each archive of the mount
//! sequence in its stored order, with the names as the files spell them. (`host/src/vfs.rs` reads the file bytes; it
//! folds names to lower case, and a listing shows a name to the player, so the directories are read again here.)

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    pub size: u32,
}

/// lower-case directory path with `/` ('' is the root) -> entries
pub type Listing = HashMap<String, Vec<Entry>>;

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

fn rd32(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at.checked_add(4)?).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn add(l: &mut Listing, seen: &mut HashSet<String>, dir: &str, e: Entry) {
    let key = format!("{}/{}", dir, e.name.to_ascii_lowercase());
    if seen.insert(key) {
        l.entry(dir.to_string()).or_default().push(e);
    } else if e.dir {
        // a directory seen twice is one directory
    }
}

fn walk_archive(blob: &[u8], at: usize, dir: &str, depth: u32, budget: &mut usize, l: &mut Listing, seen: &mut HashSet<String>) -> Option<()> {
    if depth > 32 {
        return Some(());
    }
    let count = rd32(blob, at)? as usize;
    let table = rd32(blob, at + 4)? as usize;
    for i in 0..count.min(1 << 20) {
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        let e = table.checked_add(9usize.checked_mul(i)?)?;
        let name_at = rd32(blob, e)? as usize;
        let info = rd32(blob, e + 4)? as usize;
        let flag = *blob.get(e + 8)?;
        let s = blob.get(name_at..)?;
        let n = s.iter().position(|&c| c == 0)?;
        let name = latin1(&s[..n]);
        let sub = if dir.is_empty() { name.to_ascii_lowercase() } else { format!("{}/{}", dir, name.to_ascii_lowercase()) };
        if flag & 1 != 0 {
            add(l, seen, dir, Entry { name, dir: true, size: 0 });
            l.entry(sub.clone()).or_default();
            walk_archive(blob, info, &sub, depth + 1, budget, l, seen)?;
        } else {
            let size = rd32(blob, info + 4)?;
            add(l, seen, dir, Entry { name, dir: false, size });
        }
    }
    Some(())
}

fn archive(path: &Path, l: &mut Listing, seen: &mut HashSet<String>) -> Option<()> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 20];
    f.read_exact(&mut head).ok()?;
    if &head[0..4] != b"HAPI" || head[4..8] != [0, 0, 1, 0] {
        return None;
    }
    let dirsize = u32::from_le_bytes([head[8], head[9], head[10], head[11]]) as usize;
    let stored = head[12];
    let key = if stored == 0 { 0 } else { !((stored << 2) | (stored >> 6)) };
    let root = u32::from_le_bytes([head[16], head[17], head[18], head[19]]) as usize;
    let len = f.metadata().ok()?.len() as usize;
    if dirsize < 20 || dirsize > len {
        return None;
    }
    let mut blob = vec![0u8; dirsize];
    blob[..20].copy_from_slice(&head);
    f.seek(SeekFrom::Start(20)).ok()?;
    f.read_exact(&mut blob[20..]).ok()?;
    if key != 0 {
        for (i, b) in blob[20..].iter_mut().enumerate() {
            *b = *b ^ 0xFF ^ ((20 + i) & 0xFF) as u8 ^ key;
        }
    }
    let mut budget = blob.len() / 9 + 16;
    walk_archive(&blob, root, "", 0, &mut budget, l, seen)
}

fn walk_disk(path: &Path, dir: &str, depth: u32, l: &mut Listing, seen: &mut HashSet<String>) {
    if depth > 8 {
        return;
    }
    let mut ents: Vec<(String, bool, u64)> = match std::fs::read_dir(path) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let md = e.metadata().ok()?;
                Some((e.file_name().to_string_lossy().into_owned(), md.is_dir(), md.len()))
            })
            .collect(),
        Err(_) => return,
    };
    ents.sort_by_key(|(n, _, _)| n.to_ascii_uppercase());
    l.entry(dir.to_string()).or_default();
    for (name, is_dir, size) in ents {
        let sub = if dir.is_empty() { name.to_ascii_lowercase() } else { format!("{}/{}", dir, name.to_ascii_lowercase()) };
        add(l, seen, dir, Entry { name: name.clone(), dir: is_dir, size: size.min(u32::MAX as u64) as u32 });
        if is_dir {
            walk_disk(&path.join(&name), &sub, depth + 1, l, seen);
        }
    }
}

/// The archives of the mount sequence, in order: `rev31.gp3`, `*.ccx`, `*.ufo`, `*.hpi` (at most 10).
pub fn archives(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = match std::fs::read_dir(root) {
        Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect(),
        Err(_) => Vec::new(),
    };
    names.sort_by_key(|n| (n.to_ascii_uppercase(), n.clone()));
    let mut groups: Vec<Vec<String>> = vec![Vec::new(); 4];
    for n in &names {
        let low = n.to_ascii_lowercase();
        if low == "rev31.gp3" {
            groups[0].push(n.clone());
        } else if low.ends_with(".ccx") {
            groups[1].push(n.clone());
        } else if low.ends_with(".ufo") {
            groups[2].push(n.clone());
        } else if low.ends_with(".hpi") {
            groups[3].push(n.clone());
        }
    }
    groups[3].truncate(10);
    groups.into_iter().flatten().collect()
}

pub fn build(root: &Path) -> Listing {
    let mut l = Listing::new();
    let mut seen = HashSet::new();
    walk_disk(root, "", 0, &mut l, &mut seen);
    for a in archives(root) {
        archive(&root.join(&a), &mut l, &mut seen);
    }
    l
}
