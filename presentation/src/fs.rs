//! The game's files, through the `files` group: whole files read into the arenas, a cache of the permanent ones, and
//! directory listings.

use crate::files;
use crate::mem::*;

/// A path as the files service takes it: the game's files are in archives, where only `\` separates names and a `/` is an
/// ordinary character (`docs/module-abi.md`, section 17; the `lookup` vectors of `reference/files`), so every `/` becomes `\`.
unsafe fn native(path: &[u8]) -> Sb {
    let mut b = Sb::new();
    for &c in path {
        b.c(if c == b'/' { b'\\' } else { c });
    }
    b
}

/// The size of a file, 0 when it is missing or empty.
#[inline(never)]
pub unsafe fn length(path: &[u8]) -> usize {
    let b = native(path);
    let n = files::LengthByName(b.ptr());
    if n < 0 {
        0
    } else {
        n as usize
    }
}

pub unsafe fn exists(path: &[u8]) -> bool {
    length(path) != 0
}

/// Reads the whole file into memory from `alloc`; None when it is missing or empty.
#[inline(never)]
unsafe fn read_with(path: &[u8], perm: bool) -> Option<(usize, usize)> {
    let b = native(path);
    let h = files::OpenRead(b.ptr());
    if h == 0 {
        return None;
    }
    let len = files::Length(h);
    if len <= 0 {
        files::Close(h);
        return None;
    }
    let len = len as usize;
    // a file that does not fit its arena is unreadable, not a trap
    if len + 16 > if perm { crate::mem::perm_left() } else { crate::mem::tmp_left() } {
        files::Close(h);
        return None;
    }
    // a NUL after the data, so that a parser can stop at the end
    let a = if perm { alloc(len + 8) } else { tmp_alloc(len + 8) };
    let mut got = 0usize;
    while got < len {
        let chunk = (len - got).min(1 << 20);
        let n = files::Read(h, (a + got) as i32, chunk as i32);
        if n <= 0 {
            break;
        }
        got += n as usize;
    }
    files::Close(h);
    if !perm {
        zero(a + got, 8);
    }
    Some((a, got))
}

/// The file in the permanent arena.
pub unsafe fn read_perm(path: &[u8]) -> Option<(usize, usize)> {
    read_with(path, true)
}

/// The file in the temporary arena (release with `tmp_release`).
pub unsafe fn read_tmp(path: &[u8]) -> Option<(usize, usize)> {
    read_with(path, false)
}

/// Reads `n` bytes of the file from `pos` into `dst` through a handle; the count read.
#[inline(never)]
pub unsafe fn read_range(path: &[u8], pos: usize, dst: usize, n: usize) -> usize {
    let b = native(path);
    let h = files::OpenRead(b.ptr());
    if h == 0 {
        return 0;
    }
    if pos != 0 {
        files::Seek(h, pos as i32);
    }
    let mut got = 0usize;
    while got < n {
        let chunk = (n - got).min(1 << 20);
        let k = files::Read(h, (dst + got) as i32, chunk as i32);
        if k <= 0 {
            break;
        }
        got += k as usize;
    }
    files::Close(h);
    got
}

// ---------------------------------------------------------------------------------------------------------------------
// The cache of whole files that stay for the match (the GAF files, the models, the scripts, the TDF files).

const CACHE_N: usize = 8192;
/// The table of the cache: `CACHE_N` entries of 32 bytes (hash, address, length, state (1 read, 2 missing), the path as kept, its
/// length), in the permanent arena, made at the first use after a match's arena reset.
static mut CACHE_TAB: usize = 0;

fn path_hash(p: &[u8]) -> u32 {
    let mut h: u32 = 2166136261;
    for &c in p {
        let c = if c == b'\\' { b'/' } else { lc(c) };
        h = (h ^ c as u32).wrapping_mul(16777619);
    }
    h | 1
}

/// Whether the kept path (lower case, `/`) is the path.
fn same_path(kept: &[u8], p: &[u8]) -> bool {
    kept.len() == p.len() && kept.iter().zip(p).all(|(&k, &c)| k == if c == b'\\' { b'/' } else { lc(c) })
}

/// The file kept for the match: read once, found again by its path (case and the kind of slash do not matter). A path that
/// finds the table full is read and kept apart (a read for each call), never taken for missing.
#[inline(never)]
pub unsafe fn cached(path: &[u8]) -> Option<&'static [u8]> {
    if CACHE_TAB == 0 {
        CACHE_TAB = alloc(CACHE_N * 32);
    }
    let h = path_hash(path);
    let mut i = (h as usize) % CACHE_N;
    for _ in 0..CACHE_N {
        let e = CACHE_TAB + i * 32;
        let eh = r32(e);
        if eh == 0 {
            // a free slot: read the file
            let kept = alloc(path.len());
            for (k, &c) in path.iter().enumerate() {
                w8(kept + k, (if c == b'\\' { b'/' } else { lc(c) }) as u32);
            }
            w32(e, h);
            w32(e + 16, kept as u32);
            w32(e + 20, path.len() as u32);
            return match read_perm(path) {
                Some((a, n)) => {
                    w32(e + 4, a as u32);
                    w32(e + 8, n as u32);
                    w32(e + 12, 1);
                    Some(bytes(a, n))
                }
                None => {
                    w32(e + 12, 2);
                    None
                }
            };
        }
        if eh == h && same_path(bytes(r32(e + 16) as usize, r32(e + 20) as usize), path) {
            return if r32(e + 12) == 1 { Some(bytes(r32(e + 4) as usize, r32(e + 8) as usize)) } else { None };
        }
        i = (i + 1) % CACHE_N;
    }
    match read_perm(path) {
        Some((a, n)) => Some(bytes(a, n)),
        None => None,
    }
}

/// Forgets every cached file (a new match; the arena is reset with it).
pub unsafe fn cache_clear() {
    CACHE_TAB = 0;
}

// ---------------------------------------------------------------------------------------------------------------------
// Directory listings.

/// The names a search of `pattern` (a path with a pattern in its last part) gives, the disk first and then every archive,
/// each name once without regard to case, in the order the search gives them. The list is in the temporary arena: an array of
/// (address, length) pairs of u32; the result is its address and the count.
pub unsafe fn list(pattern: &[u8]) -> (usize, usize) {
    list_sel(pattern, false)
}

/// Like `list`, but the directories (attribute bit 0x10) of the search, without `.` and `..`.
pub unsafe fn list_dirs(pattern: &[u8]) -> (usize, usize) {
    list_sel(pattern, true)
}

#[inline(never)]
unsafe fn list_sel(pattern: &[u8], dirs: bool) -> (usize, usize) {
    let b = native(pattern);
    let fd = tmp_alloc(288);
    zero(fd, 288);
    let h = files::FindFirst(b.ptr(), fd as i32, -1, 1);
    let cap = 4096usize;
    let arr = tmp_alloc(cap * 8);
    let mut n = 0usize;
    if h < 0 {
        return (arr, 0);
    }
    loop {
        let attr = r32(fd);
        let name = cstr_at(fd + 20);
        if ((attr & 0x10 != 0) == dirs) && !(dirs && name.first() == Some(&b'.')) && n < cap {
            let mut dup = false;
            for j in 0..n {
                let o = bytes(r32(arr + j * 8) as usize, r32(arr + j * 8 + 4) as usize);
                if eq_ci(o, name) {
                    dup = true;
                    break;
                }
            }
            if !dup {
                let a = tmp_alloc(name.len() + 1);
                copy(a, name.as_ptr() as usize, name.len());
                w8(a + name.len(), 0);
                w32(arr + n * 8, a as u32);
                w32(arr + n * 8 + 4, name.len() as u32);
                n += 1;
            }
        }
        if files::FindNext(h, fd as i32) != 0 {
            break;
        }
    }
    files::FindClose(h);
    (arr, n)
}

pub unsafe fn list_name(arr: usize, i: usize) -> &'static [u8] {
    bytes(r32(arr + i * 8) as usize, r32(arr + i * 8 + 4) as usize)
}

/// True when a read of the path reads a loose file, not an archived one: only a loose file's `Seek` gives the position. A search of
/// the disk alone doesn't tell, as it gives the mods' files too, which read as archived ones (`specs/mods.md`, section 4.4).
#[inline(never)]
pub unsafe fn on_disk(path: &[u8]) -> bool {
    let b = native(path);
    let h = files::OpenRead(b.ptr());
    if h == 0 {
        return false;
    }
    let r = files::Seek(h, 1) == 1;
    files::Close(h);
    r
}
