//! The game directory: loose files and HPI-format archives, looked up as the files gate states.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::collections::HashMap;
use std::fs::File;
#[cfg(unix)]
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use crate::util::zlib_inflate;

/// `read_exact_at` where the platform has none: Windows reads at an offset with `seek_read`.
#[cfg(windows)]
trait ReadExactAt {
    fn read_exact_at(&self, buf: &mut [u8], offset: u64) -> std::io::Result<()>;
}

#[cfg(windows)]
impl ReadExactAt for File {
    fn read_exact_at(&self, mut buf: &mut [u8], mut offset: u64) -> std::io::Result<()> {
        use std::os::windows::fs::FileExt;
        while !buf.is_empty() {
            match self.seek_read(buf, offset) {
                Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => {
                    buf = &mut buf[n..];
                    offset += n as u64;
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

/// The bytes of a host file name: the raw bytes on Unix. Elsewhere the name is Unicode, and its bytes are those of
/// `name_bytes`, so a name of Latin-1 characters has the bytes it has in an archive.
#[cfg(unix)]
fn os_name_bytes(name: &std::ffi::OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    name.as_bytes().to_vec()
}

#[cfg(not(unix))]
fn os_name_bytes(name: &std::ffi::OsStr) -> Vec<u8> {
    name_bytes(&name.to_string_lossy())
}

enum Node {
    Dir(HashMap<Vec<u8>, Node>),
    File { off: u32, size: u32, flag: u8, seq: usize },
}

/// A file of more chunks than `ALONE` is unpacked by up to `READERS` threads.
const ALONE: usize = 8;
const READERS: usize = 8;

struct Archive {
    file: File,
    key: u8,
    len: u64,
    root: HashMap<Vec<u8>, Node>,
}

fn derived_key(stored: u8) -> u8 {
    if stored == 0 {
        0
    } else {
        !((stored << 2) | (stored >> 6))
    }
}

fn decrypt(buf: &mut [u8], start: u64, key: u8) {
    if key == 0 {
        return;
    }
    for (i, b) in buf.iter_mut().enumerate() {
        *b = *b ^ 0xFF ^ ((start.wrapping_add(i as u64)) & 0xFF) as u8 ^ key;
    }
}

/// The bytes of a name: a char below 256 is a byte (see `name_str`), any other is its UTF-8.
fn name_bytes(name: &str) -> Vec<u8> {
    let mut v = Vec::new();
    for c in name.chars() {
        if (c as u32) < 256 {
            v.push(c as u32 as u8);
        } else {
            let mut b = [0u8; 4];
            v.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
        }
    }
    v
}

fn fold(name: &str) -> Vec<u8> {
    name_bytes(name).iter().map(|b| b.to_ascii_lowercase()).collect()
}

fn rd32(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn cstr(b: &[u8], at: usize) -> Option<Vec<u8>> {
    let s = b.get(at..)?;
    let n = s.iter().position(|&c| c == 0)?;
    Some(s[..n].to_vec())
}

fn parse_dir(blob: &[u8], at: usize, depth: u32, budget: &mut usize) -> Option<HashMap<Vec<u8>, Node>> {
    let mut m = HashMap::new();
    if depth > 32 {
        return Some(m);
    }
    let count = rd32(blob, at)? as usize;
    let table = rd32(blob, at + 4)? as usize;
    for i in 0..count.min(1 << 20) {
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        let e = table.checked_add(9usize.checked_mul(i)?)?;
        let name = rd32(blob, e)? as usize;
        let info = rd32(blob, e + 4)? as usize;
        let flag = *blob.get(e + 8)?;
        let name = cstr(blob, name)?;
        let name: Vec<u8> = name.iter().map(|b| b.to_ascii_lowercase()).collect();
        if flag & 1 != 0 {
            let d = parse_dir(blob, info, depth + 1, budget)?;
            m.insert(name, Node::Dir(d));
        } else {
            let off = rd32(blob, info)?;
            let size = rd32(blob, info + 4)?;
            let fl = *blob.get(info + 8)?;
            m.insert(name, Node::File { off, size, flag: fl, seq: i });
        }
    }
    Some(m)
}

impl Archive {
    fn open(path: &Path) -> Option<Archive> {
        let file = File::open(path).ok()?;
        let len = file.metadata().ok()?.len();
        if len < 20 + 36 {
            return None;
        }
        let mut head = [0u8; 20];
        file.read_exact_at(&mut head, 0).ok()?;
        if &head[0..4] != b"HAPI" || head[4..8] != [0, 0, 1, 0] {
            return None;
        }
        let mut foot = [0u8; 36];
        file.read_exact_at(&mut foot, len - 36).ok()?;
        let ok = foot.starts_with(b"Copyright ") && &foot[14..] == b" Cavedog Entertainment";
        if !ok {
            return None;
        }
        let dirsize = u32::from_le_bytes([head[8], head[9], head[10], head[11]]) as u64;
        let key = derived_key(head[12]);
        let root = u32::from_le_bytes([head[16], head[17], head[18], head[19]]) as usize;
        if dirsize < 20 || dirsize > len {
            return None;
        }
        let mut blob = vec![0u8; dirsize as usize];
        blob[..20].copy_from_slice(&head);
        file.read_exact_at(&mut blob[20..], 20).ok()?;
        decrypt(&mut blob[20..], 20, key);
        let mut budget = blob.len() / 9 + 16;
        let root = parse_dir(&blob, root, 0, &mut budget)?;
        Some(Archive { file, key, len, root })
    }

    fn lookup(&self, path: &[Vec<u8>]) -> Option<(u32, u32, u8)> {
        let mut cur = &self.root;
        for (i, comp) in path.iter().enumerate() {
            match cur.get(comp)? {
                Node::Dir(d) => {
                    if i + 1 == path.len() {
                        return None;
                    }
                    cur = d;
                }
                Node::File { off, size, flag, .. } => {
                    if i + 1 == path.len() {
                        return Some((*off, *size, *flag));
                    }
                    return None;
                }
            }
        }
        None
    }

    fn read_at(&self, pos: u64, n: usize) -> Option<Vec<u8>> {
        if n as u64 > self.len.saturating_sub(pos) {
            return None;
        }
        let mut v = vec![0u8; n];
        self.file.read_exact_at(&mut v, pos).ok()?;
        decrypt(&mut v, pos, self.key);
        Some(v)
    }

    fn read(&self, off: u32, size: u32, flag: u8) -> Option<Vec<u8>> {
        let off = off as u64;
        let size = size as usize;
        if flag == 0 {
            return self.read_at(off, size);
        }
        let nchunks = (size + 65535) / 65536;
        let table = self.read_at(off, 4usize.checked_mul(nchunks)?)?;
        let mut parts = Vec::with_capacity(nchunks);
        let mut pos = off + 4 * nchunks as u64;
        for b in table.chunks_exact(4) {
            let csize = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            parts.push((pos, csize as usize));
            pos += csize as u64;
        }
        let some = |parts: &[(u64, usize)]| -> Option<Vec<u8>> {
            let mut out = Vec::new();
            for &(pos, csize) in parts {
                out.extend_from_slice(&self.chunk(pos, csize)?);
            }
            Some(out)
        };
        // a large file, as a map, by several threads
        let each = nchunks.div_ceil(READERS).max(ALONE);
        let out = if nchunks <= ALONE {
            some(&parts)?
        } else {
            std::thread::scope(|s| {
                let run: Vec<_> = parts.chunks(each).map(|p| (p, std::thread::Builder::new().spawn_scoped(s, || some(p)))).collect();
                let mut out = Vec::with_capacity(size.min(1 << 24));
                for (p, run) in run {
                    // without a thread the part is read here
                    out.extend_from_slice(&run.map_or_else(|_| some(p), |r| r.join().unwrap_or(None))?);
                }
                Some(out)
            })?
        };
        (out.len() == size).then_some(out)
    }

    /// The contents of a chunk of a compressed file.
    fn chunk(&self, pos: u64, csize: usize) -> Option<Vec<u8>> {
        let chunk = self.read_at(pos, csize)?;
        if chunk.len() < 19 || &chunk[0..4] != b"SQSH" {
            return None;
        }
        let method = chunk[5];
        let enc = chunk[6];
        let clen = i32::from_le_bytes([chunk[7], chunk[8], chunk[9], chunk[10]]);
        let ulen = i32::from_le_bytes([chunk[11], chunk[12], chunk[13], chunk[14]]);
        if clen < 0 || !(0..=65536).contains(&ulen) || 19 + clen as usize > chunk.len() {
            return None;
        }
        let mut body = chunk[19..19 + clen as usize].to_vec();
        let sum = body.iter().fold(0u32, |a, &b| a.wrapping_add(b as u32));
        if sum != u32::from_le_bytes([chunk[15], chunk[16], chunk[17], chunk[18]]) {
            return None;
        }
        if enc != 0 {
            for (i, b) in body.iter_mut().enumerate() {
                *b = (b.wrapping_sub(i as u8)) ^ (i as u8);
            }
        }
        let data = match method {
            0 => body,
            1 => lz77(&body, (ulen as usize).min(1 << 20))?,
            2 => zlib_inflate(&body)?,
            _ => return None,
        };
        if data.len() != ulen as usize {
            return None;
        }
        Some(data)
    }
}

fn lz77(src: &[u8], want: usize) -> Option<Vec<u8>> {
    let mut win = [0u8; 4096];
    let mut wpos = 1usize;
    let mut out = Vec::with_capacity(want);
    let mut i = 0usize;
    'outer: loop {
        let flags = *src.get(i)?;
        i += 1;
        for bit in 0..8 {
            if flags & (1 << bit) == 0 {
                let b = *src.get(i)?;
                i += 1;
                out.push(b);
                win[wpos] = b;
                wpos = (wpos + 1) & 0xFFF;
            } else {
                let lo = *src.get(i)? as usize;
                let hi = *src.get(i + 1)? as usize;
                i += 2;
                let v = lo | (hi << 8);
                let off = v >> 4;
                if off == 0 {
                    break 'outer;
                }
                let count = (v & 15) + 2;
                let mut p = off;
                for _ in 0..count {
                    let b = win[p];
                    p = (p + 1) & 0xFFF;
                    out.push(b);
                    win[wpos] = b;
                    wpos = (wpos + 1) & 0xFFF;
                }
            }
        }
    }
    Some(out)
}

pub struct Vfs {
    root: PathBuf,
    archives: Vec<(String, Archive)>,
    dircache: HashMap<PathBuf, Vec<(String, PathBuf)>>,
    mods: Vec<(Vec<Vec<u8>>, ModFile)>,
    hidden: Vec<Vec<Vec<u8>>>,
}

type ModFile = std::sync::Arc<Vec<u8>>;

/// The mods' data files that every later mount layers over the game's (`specs/mods.md`, section 4.4), the first to win first.
static MOD_FILES: std::sync::Mutex<Vec<(Vec<Vec<u8>>, ModFile)>> = std::sync::Mutex::new(Vec::new());

pub fn set_mod_files(files: Vec<(Vec<u8>, ModFile)>) {
    let split = |p: &[u8]| p.split(|b| matches!(b, b'/' | b'\\')).map(<[u8]>::to_ascii_lowercase).collect();
    *MOD_FILES.lock().unwrap_or_else(|e| e.into_inner()) = files.into_iter().map(|(p, f)| (split(&p), f)).collect();
}

/// The paths of the game's own data that the mods hide from every later mount, split and in lower case.
static HIDDEN: std::sync::Mutex<Vec<Vec<Vec<u8>>>> = std::sync::Mutex::new(Vec::new());

pub fn set_hidden(paths: Vec<Vec<u8>>) {
    *HIDDEN.lock().unwrap_or_else(|e| e.into_inner()) = paths.iter().map(|p| p.split(|b| *b == b'/').map(<[u8]>::to_ascii_lowercase).collect()).collect();
}

fn sort_key(n: &str) -> Vec<u8> {
    name_bytes(n).iter().cloned().map(|b| b.to_ascii_uppercase()).collect()
}

/// The components of the file `name` of the directory `dir`.
fn join(dir: &[Vec<u8>], name: &str) -> Vec<Vec<u8>> {
    let mut v = dir.to_vec();
    v.push(name_bytes(name).to_ascii_lowercase());
    v
}

/// The `.hpi` archives a mount takes: ten, as one mount of the game does. A live host, which plays the campaigns too, lifts it.
pub static HPI_LIMIT: AtomicUsize = AtomicUsize::new(10);

impl Vfs {
    pub fn mount(root: &Path) -> Vfs {
        let hidden = HIDDEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Self::mount_with(root, MOD_FILES.lock().unwrap_or_else(|e| e.into_inner()).clone(), hidden)
    }

    /// Another mount of the same files.
    pub fn again(&self) -> Vfs {
        Self::mount_with(&self.root, self.mods.clone(), self.hidden.clone())
    }

    fn mount_with(root: &Path, mods: Vec<(Vec<Vec<u8>>, ModFile)>, hidden: Vec<Vec<Vec<u8>>>) -> Vfs {
        let mut v = Vfs { root: root.to_path_buf(), archives: Vec::new(), dircache: HashMap::new(), mods, hidden };
        // Each name with the host path it came from: on Windows the path cannot be made again from the name's bytes.
        let mut names: Vec<(String, PathBuf)> = match std::fs::read_dir(root) {
            Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| (os_name_bytes(&e.file_name()).iter().map(|&c| c as char).collect(), e.path())).collect(),
            Err(_) => Vec::new(),
        };
        names.sort_by_cached_key(|(n, _)| (sort_key(n), n.clone()));
        let mut groups: Vec<Vec<&(String, PathBuf)>> = vec![Vec::new(); 4];
        for entry in &names {
            let l = entry.0.to_ascii_lowercase();
            if l == "rev31.gp3" {
                groups[0].push(entry);
            } else if l.ends_with(".ccx") {
                groups[1].push(entry);
            } else if l.ends_with(".ufo") {
                groups[2].push(entry);
            } else if l.ends_with(".hpi") {
                groups[3].push(entry);
            }
        }
        let mut hpis = 0;
        for (gi, g) in groups.iter().enumerate() {
            for (n, path) in g.iter().copied() {
                if gi == 3 && hpis >= HPI_LIMIT.load(Ordering::Relaxed) {
                    break;
                }
                if v.archives.iter().any(|(m, _)| m == n) {
                    continue;
                }
                if let Some(a) = Archive::open(path) {
                    v.archives.push((n.clone(), a));
                    if gi == 3 {
                        hpis += 1;
                    }
                }
            }
        }
        v
    }

    fn disk_list(&mut self, dir: &Path) -> &Vec<(String, PathBuf)> {
        if !self.dircache.contains_key(dir) {
            let mut v = Vec::new();
            if let Ok(rd) = std::fs::read_dir(dir) {
                let mut raw: Vec<(Vec<u8>, PathBuf)> = rd.filter_map(|e| e.ok()).map(|e| (os_name_bytes(&e.file_name()), e.path())).collect();
                raw.sort_by_cached_key(|(b, _)| (b.iter().map(|c| c.to_ascii_uppercase()).collect::<Vec<u8>>(), b.clone()));
                for (b, p) in raw {
                    v.push((b.iter().map(|&c| c.to_ascii_lowercase() as char).collect(), p));
                }
            }
            self.dircache.insert(dir.to_path_buf(), v);
        }
        &self.dircache[dir]
    }

    fn disk_find(&mut self, comps: &[Vec<u8>]) -> Option<PathBuf> {
        let mut cur = self.root.clone();
        for c in comps {
            let want: String = c.iter().map(|&b| b as char).collect();
            let list = self.disk_list(&cur);
            let p = list.iter().find(|(n, _)| *n == want)?.1.clone();
            cur = p;
        }
        Some(cur)
    }

    /// Components of a game path: split at either separator, folded to lower case.
    fn comps(name: &str) -> Vec<Vec<u8>> {
        name.split(|c| c == '/' || c == '\\').filter(|s| !s.is_empty()).map(fold).collect()
    }

    pub fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        let comps = Self::comps(name);
        if comps.is_empty() {
            return None;
        }
        if let Some((_, f)) = self.mods.iter().find(|(p, _)| *p == comps) {
            return Some(f.to_vec()).filter(|d| !d.is_empty());
        }
        if self.is_hidden(&comps) {
            return None;
        }
        if let Some(p) = self.disk_find(&comps) {
            if p.is_file() {
                return std::fs::read(p).ok().filter(|d| !d.is_empty());
            }
        }
        for (_, a) in &self.archives {
            if let Some((off, size, flag)) = a.lookup(&comps) {
                return a.read(off, size, flag).filter(|d| !d.is_empty());
            }
        }
        None
    }

    /// Whether a mod hides the path, or a directory above it, of the game's own data.
    fn is_hidden(&self, comps: &[Vec<u8>]) -> bool {
        self.hidden.iter().any(|h| comps.starts_with(h))
    }

    /// The names of the files directly in a directory, on disk and in every archive.
    pub fn list_files(&mut self, dir: &str) -> Vec<String> {
        let comps = Self::comps(dir);
        let mut out: Vec<String> = Vec::new();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for (p, _) in &self.mods {
            if let Some((name, dir)) = p.split_last() {
                let name: String = name.iter().map(|&b| b as char).collect();
                if dir == comps && seen.insert(name.clone()) {
                    out.push(name);
                }
            }
        }
        if let Some(p) = self.disk_find(&comps) {
            if p.is_dir() {
                let mut l: Vec<String> = self.disk_list(&p).iter().filter(|(_, path)| path.is_file()).map(|(n, _)| n.clone()).collect();
                l.sort_by_cached_key(|n| sort_key(n));
                out.extend(l.into_iter().filter(|n| !self.is_hidden(&join(&comps, n)) && seen.insert(n.clone())));
            }
        }
        for (_, a) in &self.archives {
            let mut cur = &a.root;
            let mut ok = true;
            for c in &comps {
                match cur.get(c) {
                    Some(Node::Dir(d)) => cur = d,
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                let mut l: Vec<(usize, String)> = cur
                    .iter()
                    .filter_map(|(n, nd)| match nd {
                        Node::File { seq, .. } => Some((*seq, n.iter().map(|&b| b as char).collect())),
                        _ => None,
                    })
                    .collect();
                l.sort_by_key(|(q, _)| *q);
                for (_, n) in l {
                    if !self.is_hidden(&join(&comps, &n)) && seen.insert(n.clone()) {
                        out.push(n);
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_many_chunks_is_whole_or_nothing() {
        let path = std::env::temp_dir().join(format!("btm-raster-chunks-{}", std::process::id()));
        // a chunk's count that one thread reads, and counts that several share evenly and not
        for chunks in [1usize, ALONE, ALONE + 1, 64, 71] {
            let size = chunks * 65536 - 100;
            let data: Vec<u8> = (0..size).map(|i| (i / 65536 * 31 + i % 251) as u8).collect();
            let write = |bad: Option<usize>| {
                let mut table = Vec::new();
                let mut body = Vec::new();
                for (i, part) in data.chunks(65536).enumerate() {
                    let sum = part.iter().fold(0u32, |a, b| a.wrapping_add(*b as u32)) + (bad == Some(i)) as u32;
                    table.extend_from_slice(&(part.len() as u32 + 19).to_le_bytes());
                    body.extend_from_slice(b"SQSH\x02\0\0");
                    for v in [part.len() as u32, part.len() as u32, sum] {
                        body.extend_from_slice(&v.to_le_bytes());
                    }
                    body.extend_from_slice(part);
                }
                let mut all = vec![0; 20];
                all.extend(table);
                all.extend(body);
                decrypt(&mut all, 0, 77);
                std::fs::write(&path, &all).unwrap();
                Archive { file: File::open(&path).unwrap(), key: 77, len: all.len() as u64, root: HashMap::new() }
            };
            assert!(write(None).read(20, size as u32, 1).is_some_and(|d| d == data), "{chunks}");
            assert!(write(None).read(20, size as u32 - 1, 1).is_none(), "{chunks}: another size");
            for bad in [0, chunks - 1] {
                assert!(write(Some(bad)).read(20, size as u32, 1).is_none(), "{chunks}: {bad} is damaged");
            }
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_mods_file_comes_before_the_disk_and_is_listed_once() {
        let dir = std::env::temp_dir().join(format!("btm-raster-vfs-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Textures")).unwrap();
        std::fs::write(dir.join("Textures/a.gaf"), "game").unwrap();
        std::fs::write(dir.join("Textures/b.gaf"), "game b").unwrap();
        set_mod_files(vec![
            (b"textures/A.gaf".to_vec(), std::sync::Arc::new(b"mod".to_vec())),
            (b"music/1.mp3".to_vec(), std::sync::Arc::new(b"carol".to_vec())),
        ]);
        let mut v = Vfs::mount(&dir);
        set_mod_files(Vec::new());
        assert_eq!(v.read("TEXTURES\\a.GAF").unwrap(), b"mod");
        assert_eq!(v.read("textures/b.gaf").unwrap(), b"game b");
        assert_eq!(v.read("music/1.mp3").unwrap(), b"carol");
        assert_eq!(v.list_files("textures"), ["a.gaf", "b.gaf"]);
        assert_eq!(Vfs::mount(&dir).read("textures/a.gaf").unwrap(), b"game");
        set_mod_files(vec![(b"textures/c.gaf".to_vec(), std::sync::Arc::new(b"mod".to_vec()))]);
        set_hidden(vec![b"Textures".to_vec()]);
        let mut v = Vfs::mount(&dir);
        set_mod_files(Vec::new());
        set_hidden(Vec::new());
        assert_eq!(v.read("textures/a.gaf"), None);
        assert_eq!(v.read("textures/c.gaf").unwrap(), b"mod");
        assert_eq!(v.list_files("textures"), ["c.gaf"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
