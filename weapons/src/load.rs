//! The three load slots: `AllocWeaponArray`, `LoadWeaponTypes` and `InitExplosions` (spec section 4).
use crate::atof::{atof, atoi};
use crate::*;
use core::cell::Cell;

/// The load region (`load_data` of the manifest): what `LoadAlloc` returns lies in it.
/// The load data starts after the class word table (49 words, ABI 7.1), whose bytes a module never writes.
const LD_BASE: u32 = CLASS_WORDS + 200;
const LD_END: u32 = CLASS_WORDS + 67_108_864;
/// The host's second load data region (btm#181): above the manifest's memory of 6426 pages, 256 MiB.
const MORE_BASE: u32 = 421_134_336;
const MORE_SIZE: u32 = 268_435_456;

const G_VERTICES: u32 = 125071;
const G_FRAMES: u32 = 153871;
const G_SHADE: u32 = 232820;
const W_NAME: u32 = 0;
const W_DESC: u32 = 32;
const W_INDEX: u32 = 266;
const W_FIRE_STARTER: u32 = 267;
const W_SHOT_KIND: u32 = 268;
const W_COLOUR: u32 = 269;
const W_COLOUR2: u32 = 270;

#[link(wasm_import_module = "services")]
extern "C" {
    #[link_name = "GameRand"]
    fn game_rand(stream: i32) -> i32;
    #[link_name = "BuildDataPath"]
    fn build_data_path(a: u32, b: u32, c: u32, d: u32) -> u32;
    #[link_name = "SimAlloc"]
    fn sim_alloc(size: i32) -> u32;
    #[link_name = "SimAllocTagged"]
    fn sim_alloc_tagged(tag: u32, size: i32) -> u32;
    #[link_name = "SimFree"]
    fn sim_free(p: u32);
    #[link_name = "LoadAlloc"]
    fn load_alloc(size: i32) -> u32;
}
#[link(wasm_import_module = "files")]
extern "C" {
    #[link_name = "LengthByName"]
    fn files_length(path: u32) -> i32;
    #[link_name = "ReadAt"]
    fn files_read_at(path: u32, buf: u32, from: i32, size: i32) -> u32;
    #[link_name = "FindFirst"]
    fn files_find_first(path: u32, fd: u32, state: i32, recursive: i32) -> i32;
    #[link_name = "FindNext"]
    fn files_find_next(h: i32, fd: u32) -> i32;
    #[link_name = "FindClose"]
    fn files_find_close(h: i32) -> i32;
}

// ---------------------------------------------------------------------------------------------
// Memory of the load region
// ---------------------------------------------------------------------------------------------

#[inline(always)]
fn la(n: u32) -> u32 {
    unsafe { load_alloc(n as i32) }
}
/// `n` bytes at `a` lie in the load data: the manifest's region after the class word table, or the host's second region (btm#181).
/// The view and the presentation memory between the two are not load data.
#[inline(never)]
fn ldok(a: u32, n: u32) -> bool {
    (a >= LD_BASE && a <= LD_END && n <= LD_END - a) || (a >= MORE_BASE && n <= MORE_SIZE && a - MORE_BASE <= MORE_SIZE - n)
}
/// A write of `n` (1, 2 or 4) bytes of `v`, done when they lie in the load data.
#[inline(never)]
fn lw(a: u32, v: u32, n: u32) {
    if ldok(a, n) {
        unsafe {
            match n {
                1 => *(a as *mut u8) = v as u8,
                2 => write_unaligned(a as *mut u16, v as u16),
                _ => write_unaligned(a as *mut u32, v),
            }
        }
    }
}
#[inline(always)]
fn lw8(a: u32, v: u8) {
    lw(a, v as u32, 1)
}
#[inline(always)]
fn lw16(a: u32, v: u16) {
    lw(a, v as u32, 2)
}
#[inline(always)]
fn lw32(a: u32, v: u32) {
    lw(a, v, 4)
}
fn lcopy(dst: u32, src: u32, n: u32) {
    if n != 0 && ldok(dst, n) && src <= MEM_LIMIT && n <= MEM_LIMIT - src {
        unsafe { core::ptr::copy(src as *const u8, dst as *mut u8, n as usize) }
    }
}
fn sl(p: u32, n: u32) -> &'static [u8] {
    if p == 0 || p > MEM_LIMIT || n > MEM_LIMIT - p {
        return &[];
    }
    unsafe { core::slice::from_raw_parts(p as *const u8, n as usize) }
}
/// The bytes of a zero-terminated string at `p` (at most 4096).
fn cstr(p: u32) -> &'static [u8] {
    let mut n = 0;
    while n < 4096 && r8(p + n) != 0 {
        n += 1;
    }
    sl(p, n)
}
/// A copy of the bytes with a closing zero, in the load region.
fn keep_text(s: &[u8]) -> u32 {
    let p = la(s.len() as u32 + 1);
    lcopy(p, s.as_ptr() as u32, s.len() as u32);
    p
}

#[inline(always)]
fn lc(c: u8) -> u8 {
    if c.wrapping_sub(65) < 26 {
        c + 32
    } else {
        c
    }
}
fn cmp_ci(a: &[u8], b: &[u8]) -> i32 {
    let n = if a.len() < b.len() { a.len() } else { b.len() };
    let mut i = 0;
    while i < n {
        let (x, y) = (lc(a[i]), lc(b[i]));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        i += 1;
    }
    if a.len() == b.len() {
        0
    } else if a.len() < b.len() {
        -1
    } else {
        1
    }
}
#[inline(always)]
fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && cmp_ci(a, b) == 0
}
/// The name's text up to its last `.` (all of it without one), at most 255 bytes.
fn stem(name: &[u8]) -> &[u8] {
    let mut k = name.len();
    while k > 0 {
        if name[k - 1] == b'.' {
            return cut(&name[..k - 1], 255);
        }
        k -= 1;
    }
    cut(name, 255)
}
fn cut(s: &[u8], n: usize) -> &[u8] {
    if s.len() > n {
        &s[..n]
    } else {
        s
    }
}

// ---------------------------------------------------------------------------------------------
// The load's working state (statics of the module; the big tables are in the load region)
// ---------------------------------------------------------------------------------------------

const POOL_CAP: u32 = 2048;
const SOUND_STRIDE: u32 = 68;
const GAF_CAP: u32 = 512;

struct Ctx {
    pool: [Cell<u32>; 2],
    pn: [Cell<u32>; 2],
    dmg_seen: Cell<bool>,
    kind: Cell<u32>,
    sounds: Cell<u32>,
    nsounds: Cell<u32>,
    gafs: Cell<u32>,
    ngafs: Cell<u32>,
    path: Cell<u32>,
    mp: Cell<u32>,
}
struct Shared(Ctx);
// SAFETY: the module runs on one thread.
unsafe impl Sync for Shared {}
static C: Shared = Shared(Ctx {
    pool: [Cell::new(0), Cell::new(0)],
    pn: [Cell::new(0), Cell::new(0)],
    dmg_seen: Cell::new(false),
    kind: Cell::new(0),
    sounds: Cell::new(0),
    nsounds: Cell::new(0),
    gafs: Cell::new(0),
    ngafs: Cell::new(0),
    path: Cell::new(0),
    mp: Cell::new(0),
});
#[inline(always)]
fn cx() -> &'static Ctx {
    &C.0
}
/// Read through a volatile load, so that the import is kept and never called.
static KEEP_BUILD_DATA_PATH: u32 = 0;

// ---------------------------------------------------------------------------------------------
// The TDF reading
// ---------------------------------------------------------------------------------------------

#[inline(always)]
fn blank(c: i32) -> bool {
    c == 32 || c == 9 || c == 13 || c == 10
}

/// Comments become blanks, in place.
fn blank_comments(p: u32, n: u32) {
    let mut i = 0;
    while i < n {
        let c = r8(p + i);
        if c == 47 && i + 1 < n {
            let d = r8(p + i + 1);
            if d == 47 {
                while i < n && r8(p + i) != 10 {
                    lw8(p + i, 32);
                    i += 1;
                }
                continue;
            }
            if d == 42 {
                lw8(p + i, 32);
                lw8(p + i + 1, 32);
                i += 2;
                while i < n && !(r8(p + i) == 42 && i + 1 < n && r8(p + i + 1) == 47) {
                    lw8(p + i, 32);
                    i += 1;
                }
                if i < n {
                    lw8(p + i, 32);
                    lw8(p + i + 1, 32);
                    i += 2;
                }
                continue;
            }
        }
        i += 1;
    }
}

#[inline(always)]
fn pname(w: usize, i: u32) -> &'static [u8] {
    let e = cx().pool[w].get() + 16 * i;
    sl(ru32(e), ru32(e + 4))
}
#[inline(always)]
fn pvalue(w: usize, i: u32) -> &'static [u8] {
    let e = cx().pool[w].get() + 16 * i;
    sl(ru32(e + 8), ru32(e + 12))
}

/// The first index of pool `w` whose name is not below `key`.
fn lower(w: usize, key: &[u8]) -> u32 {
    let (mut lo, mut hi) = (0, cx().pn[w].get());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if cmp_ci(pname(w, mid), key) < 0 {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// A field enters the kept list of pool `w`: sorted by name without regard to case, before the first field not
/// below it; a field of the same name, case included, takes the new value.
fn pool_insert(w: usize, key: &[u8], val: &[u8]) {
    let n = cx().pn[w].get();
    if n >= POOL_CAP {
        return;
    }
    let lo = lower(w, key);
    let base = cx().pool[w].get();
    if lo < n && pname(w, lo) == key {
        let e = base + 16 * lo;
        lw32(e + 8, val.as_ptr() as u32);
        lw32(e + 12, val.len() as u32);
        return;
    }
    lcopy(base + 16 * (lo + 1), base + 16 * lo, 16 * (n - lo));
    let e = base + 16 * lo;
    lw32(e, key.as_ptr() as u32);
    lw32(e + 4, key.len() as u32);
    lw32(e + 8, val.as_ptr() as u32);
    lw32(e + 12, val.len() as u32);
    cx().pn[w].set(n + 1);
}

/// The value a lookup of `key` finds in pool 0 (the record) or 1 (its DAMAGE section).
fn find(w: usize, key: &[u8]) -> Option<&'static [u8]> {
    let n = cx().pn[w].get();
    let lo = lower(w, key);
    if lo < n && eq_ci(pname(w, lo), key) {
        Some(pvalue(w, lo))
    } else {
        None
    }
}
fn geti(key: &[u8], def: i32) -> i32 {
    match find(0, key) {
        Some(v) => atoi(v),
        None => def,
    }
}
fn getd(key: &[u8], def: f64) -> f64 {
    match find(0, key) {
        Some(v) => atof(v),
        None => def,
    }
}

fn trim(a: u32, b: u32) -> &'static [u8] {
    let (mut a, mut b) = (a, b);
    while a < b && blank(r8(a)) {
        a += 1;
    }
    while b > a && blank(r8(b - 1)) {
        b -= 1;
    }
    sl(a, b - a)
}

/// One field at `*pos`: key up to the first `=`, value up to the next `;`. None when the text ends first.
fn read_field(pos: &mut u32, end: u32) -> Option<(&'static [u8], &'static [u8])> {
    let s = *pos;
    let mut i = s;
    while i < end && r8(i) != 61 {
        i += 1;
    }
    if i >= end {
        *pos = end;
        return None;
    }
    let key = trim(s, i);
    let v0 = i + 1;
    let mut j = v0;
    while j < end && r8(j) != 59 {
        j += 1;
    }
    if j >= end {
        *pos = end;
        return None;
    }
    *pos = j + 1;
    Some((key, trim(v0, j)))
}

/// A section's name at `*pos` (on its `[`), then its `{`. False when the text is not a section head.
fn read_head(pos: &mut u32, end: u32) -> Option<&'static [u8]> {
    let s = *pos + 1;
    let mut i = s;
    while i < end && r8(i) != 93 {
        i += 1;
    }
    if i >= end {
        *pos = end;
        return None;
    }
    let name = trim(s, i);
    i += 1;
    while i < end && blank(r8(i)) {
        i += 1;
    }
    if i >= end || r8(i) != 123 {
        *pos = end;
        return None;
    }
    *pos = i + 1;
    Some(name)
}

/// The inside of a section. `pool` is the pool that takes its fields (-1: none); `level` 1 is a record, whose
/// first DAMAGE sub-section goes to pool 1.
fn parse_body(pos: &mut u32, end: u32, pool: i32, level: u32) {
    // Deeper than 12: the same grammar, without recursion; `d` counts the open sections.
    let mut d = 1;
    loop {
        while *pos < end && blank(r8(*pos)) {
            *pos += 1;
        }
        if *pos >= end {
            return;
        }
        let c = r8(*pos);
        if c == 125 {
            *pos += 1;
            if d <= 1 {
                return;
            }
            d -= 1;
        } else if c == 91 {
            let name = match read_head(pos, end) {
                Some(n) => n,
                None => return,
            };
            if level > 12 {
                d += 1;
            } else if level == 1 && !cx().dmg_seen.get() && eq_ci(name, b"damage") {
                cx().dmg_seen.set(true);
                parse_body(pos, end, 1, 2);
            } else {
                parse_body(pos, end, -1, level + 1);
            }
        } else {
            match read_field(pos, end) {
                Some((k, v)) => {
                    if pool >= 0 {
                        pool_insert(pool as usize, k, v);
                    }
                }
                None => return,
            }
        }
    }
}

/// The root: each section is a record, handled as it closes.
fn parse_root(p: u32, n: u32) {
    blank_comments(p, n);
    let end = p + n;
    let mut pos = p;
    loop {
        while pos < end && blank(r8(pos)) {
            pos += 1;
        }
        if pos >= end {
            return;
        }
        let c = r8(pos);
        if c == 125 {
            return;
        }
        if c == 91 {
            let name = match read_head(&mut pos, end) {
                Some(n) => n,
                None => return,
            };
            cx().pn[0].set(0);
            cx().pn[1].set(0);
            cx().dmg_seen.set(false);
            parse_body(&mut pos, end, 0, 1);
            if cx().kind.get() == 0 {
                sound_record(name);
            } else {
                weapon_record(name);
            }
        } else if read_field(&mut pos, end).is_none() {
            return;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------------------------

/// Builds `dir` + the text of `name` up to its last `.` + `ext` at `Ctx.path`.
fn build_path(dir: &[u8], name: &[u8], ext: &[u8]) -> u32 {
    let p = cx().path.get();
    let mut n = 0u32;
    let mut i = 0;
    while i < dir.len() {
        lw8(p + n, dir[i]);
        n += 1;
        i += 1;
    }
    let stem = stem(name).len();
    i = 0;
    while i < stem {
        lw8(p + n, name[i]);
        n += 1;
        i += 1;
    }
    i = 0;
    while i < ext.len() {
        lw8(p + n, ext[i]);
        n += 1;
        i += 1;
    }
    lw8(p + n, 0);
    p
}

/// A file whole, in a new buffer of the load region: (address, size), None when it is missing or empty.
fn read_file(path: u32) -> Option<(u32, u32)> {
    let size = unsafe { files_length(path) };
    if size <= 0 {
        return None;
    }
    let buf = la(size as u32 + 8);
    let got = unsafe { files_read_at(path, buf, 0, size) };
    if got == 0 {
        return None;
    }
    Some((buf, size as u32))
}

// ---------------------------------------------------------------------------------------------
// The sounds
// ---------------------------------------------------------------------------------------------

fn sound_entry(i: u32) -> u32 {
    cx().sounds.get() + SOUND_STRIDE * i
}

fn sound_add(name: &[u8], text: &[u8]) {
    let name = cut(name, 32);
    let text = cut(text, 32);
    let n = cx().nsounds.get();
    let mut i = 0;
    while i < n {
        let e = sound_entry(i);
        let nl = r8(e) as u32;
        if nl != 0 && eq_ci(sl(e + 2, nl), name) {
            return;
        }
        i += 1;
    }
    if n >= 255 {
        return;
    }
    let e = sound_entry(n);
    lw8(e, name.len() as u8);
    lw8(e + 1, text.len() as u8);
    lcopy(e + 2, name.as_ptr() as u32, name.len() as u32);
    lcopy(e + 34, text.as_ptr() as u32, text.len() as u32);
    cx().nsounds.set(n + 1);
}

fn sound_find(text: &[u8]) -> i32 {
    let text = cut(text, 32);
    let n = cx().nsounds.get();
    let mut i = 0;
    while i < n {
        let e = sound_entry(i);
        if eq_ci(sl(e + 34, r8(e + 1) as u32), text) {
            return i as i32;
        }
        i += 1;
    }
    if n >= 255 {
        return 0;
    }
    let e = sound_entry(n);
    lw8(e + 1, text.len() as u8);
    lcopy(e + 34, text.as_ptr() as u32, text.len() as u32);
    cx().nsounds.set(n + 1);
    n as i32
}

fn sound_record(name: &[u8]) {
    if let Some(t) = find(0, b"sound") {
        sound_add(name, cut(t, 255));
    }
}

/// A sound number: 65535 without the key, else the number of its file.
fn sound_number(key: &[u8]) -> i32 {
    match find(0, key) {
        Some(t) => sound_find(cut(t, 255)),
        None => 65535,
    }
}

// ---------------------------------------------------------------------------------------------
// GAFs
// ---------------------------------------------------------------------------------------------

#[inline(always)]
fn fix(base: u32, size: u32, at: u32) -> u32 {
    if at < base || at > base.wrapping_add(size).wrapping_sub(4) {
        return base;
    }
    let a = base.wrapping_add(ru32(at));
    lw32(at, a);
    a
}

/// The frame table of the sequence named `art` in the GAF `name`, 0 when there is none.
fn load_gaf(name: &[u8], art: &[u8]) -> u32 {
    let full = cut(name, 255);
    let name = stem(full);
    let art = cut(art, 255);
    let n = cx().ngafs.get();
    let mut copy = 0;
    let mut i = 0;
    while i < n {
        let e = cx().gafs.get() + 12 * i;
        if eq_ci(sl(ru32(e), ru32(e + 4)), name) {
            copy = ru32(e + 8);
        }
        i += 1;
    }
    if copy == 0 {
        let path = build_path(b"anims\\", full, b".GAF\0");
        let (buf, size) = match read_file(path) {
            Some(x) => x,
            None => return 0,
        };
        copy = buf;
        let nseq = r16(copy + 4);
        let mut k = 0;
        while k < nseq {
            let seq = fix(copy, size, copy + 12 + 4 * k as u32);
            let frames = r16u(seq);
            let mut j = 0;
            while j < frames {
                let fr = fix(copy, size, seq + 40 + 8 * j as u32);
                let data = fix(copy, size, fr + 16);
                let subs = r8(fr + 10);
                let mut s = 0;
                while s < subs {
                    let sub = fix(copy, size, data + 4 * s as u32);
                    fix(copy, size, sub + 16);
                    s += 1;
                }
                j += 1;
            }
            k += 1;
        }
        if n < GAF_CAP {
            let e = cx().gafs.get() + 12 * n;
            lw32(e, name.as_ptr() as u32);
            lw32(e + 4, name.len() as u32);
            lw32(e + 8, copy);
            cx().ngafs.set(n + 1);
        }
    }
    let nseq = r16(copy + 4);
    let mut k = 0;
    while k < nseq {
        let seq = ru32(copy + 12 + 4 * k as u32);
        if eq_ci(cstr(seq + 8), art) {
            lw8(seq + 2, 0);
            return seq;
        }
        k += 1;
    }
    0
}

/// A frame table from the record's keys `gaf` and `art`, 0 unless it has both.
fn frame_table(gaf: &[u8], art: &[u8]) -> u32 {
    match (find(0, gaf), find(0, art)) {
        (Some(g), Some(a)) => load_gaf(g, a),
        _ => 0,
    }
}

// ---------------------------------------------------------------------------------------------
// A weapon record
// ---------------------------------------------------------------------------------------------

const FLAG_KEYS: [&[u8]; 31] = [
    b"lineofsight",
    b"ballistic",
    b"shellweapon",
    b"beamweapon",
    b"vlaunch",
    b"meteor",
    b"noradar",
    b"paralyzer",
    b"dropped",
    b"startsmoke",
    b"endsmoke",
    b"soundtrigger",
    b"guidance",
    b"tracks",
    b"unitsonly",
    b"groundbounce",
    b"waterweapon",
    b"toairweapon",
    b"smoketrail",
    b"turret",
    b"selfprop",
    b"propeller",
    b"noexplode",
    b"burnblow",
    b"twophase",
    b"cruise",
    b"commandfire",
    b"noautorange",
    b"stockpile",
    b"targetable",
    b"interceptor",
];

fn text_into(dst: u32, s: &[u8], max: usize) {
    let s = cut(s, max);
    let mut i = 0;
    while i < s.len() {
        w8(dst + i as u32, s[i] as i32);
        i += 1;
    }
    w8(dst + s.len() as u32, 0);
}

/// A double times a scale, truncated.
#[inline(always)]
fn scaled_d(key: &[u8], k: f64) -> i32 {
    truncate(getd(key, 0.0) * k)
}

fn damage_entry(wd: u32, key: &[u8], value: i32) {
    let mut t = lin(r32(wd + W_TABLE));
    if t == 0 {
        t = unsafe { sim_alloc(17) };
        w32(wd + W_TABLE, boff(t));
    }
    let first = r32(t + 5);
    let last = r32(t + 9);
    let end = r32(t + 13);
    let n = ((last - first) / 8) as u32;
    let base = lin(first);
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if cmp_ci(cstr(ru32(base + 8 * mid)), key) < 0 {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo < n && cstr(ru32(base + 8 * lo)) == key {
        w32(base + 8 * lo + 4, value);
        return;
    }
    let name = keep_text(key) as i32;
    let cap = if first == 0 { 0 } else { ((end - first) / 8) as u32 };
    if n >= cap {
        let newcap = if first == 0 { 1 } else { cap * 2 };
        let buf = unsafe { sim_alloc(8 * newcap as i32) };
        copy(buf, base, 8 * lo);
        w32(buf + 8 * lo, name);
        w32(buf + 8 * lo + 4, value);
        copy(buf + 8 * (lo + 1), base + 8 * lo, 8 * (n - lo));
        if first != 0 {
            unsafe { sim_free(base) };
        }
        let b = boff(buf);
        w32(t + 5, b);
        w32(t + 9, b + 8 * (n as i32 + 1));
        w32(t + 13, b + 8 * newcap as i32);
    } else {
        copy(base + 8 * (lo + 1), base + 8 * lo, 8 * (n - lo));
        w32(base + 8 * lo, name);
        w32(base + 8 * lo + 4, value);
        w32(t + 9, last + 8);
    }
}

fn weapon_record(name: &[u8]) {
    let id = geti(b"id", -1);
    if !(0..=255).contains(&id) {
        return;
    }
    let wd = weapons_base() + W_SIZE * id as u32;
    #[cfg(feature = "mods")]
    if let Some((a, t)) = CK.0.get() {
        unsafe { a.set(t, id as u32, custom_keys(a)) };
    }
    text_into(wd + W_NAME, name, 31);
    text_into(wd + W_DESC, find(0, b"name").unwrap_or(b""), 63);
    w32(wd + W_SPEED, scaled_d(b"weaponvelocity", 2184.5333333333333));
    w32(wd + W_START_SPEED, scaled_d(b"startvelocity", 2184.5333333333333));
    w32(wd + W_ACCEL, scaled_d(b"weaponacceleration", 72.81777777777778));
    w32(wd + W_RANGE, geti(b"range", 32767));
    w32(wd + W_COVERAGE, geti(b"coverage", 0));
    w16(wd + W_RELOAD, scaled_d(b"reloadtime", 30.0));
    w32(wd + W_ENERGY, (getd(b"energypershot", 0.0) as f32).to_bits() as i32);
    w32(wd + W_METAL, (getd(b"metalpershot", 0.0) as f32).to_bits() as i32);
    w16(wd + W_AOE, geti(b"areaofeffect", 0));
    w32(wd + W_EDGE, (getd(b"edgeeffectiveness", 0.0) as f32).to_bits() as i32);
    w16(wd + W_LIFETIME, scaled_d(b"weapontimer", 30.0));
    w16(wd + W_TURN, scaled_d(b"turnrate", 0.03333333333333333));
    w16(wd + W_BURST, geti(b"burst", 0));
    w16(wd + W_BURST_RATE, scaled_d(b"burstrate", 30.0));
    w16(wd + W_SPREAD, geti(b"sprayangle", 0));
    w16(wd + W_DURATION, scaled_d(b"duration", 30.0));
    w16(wd + W_LIFE_RAND, scaled_d(b"randomdecay", 30.0));
    w16(wd + W_SMOKE_RATE, scaled_d(b"smokedelay", 30.0));
    w16(wd + W_FLIGHT, scaled_d(b"flighttime", 30.0));
    w16(wd + W_HOLD, scaled_d(b"holdtime", 30.0));
    #[allow(clippy::approx_constant)] const DEG: f64 = 3.14159265358979 / 180.0;
    w32(wd + W_PITCH, ((getd(b"minbarrelangle", -11.25) * DEG) as f32).to_bits() as i32);
    w8(wd + W_FIRE_STARTER, geti(b"firestarter", 0));
    w8(wd + W_SHOT_KIND, geti(b"rendertype", 0));
    w8(wd + W_COLOUR, geti(b"color", 0));
    w8(wd + W_COLOUR2, geti(b"color2", 0));
    w16(wd + W_ACCURACY, geti(b"accuracy", 0));
    w16(wd + W_TOL, geti(b"tolerance", 0));
    w16(wd + W_PITCH_TOL, geti(b"pitchtolerance", 0));
    w32(wd + W_SHAKE_MAG, geti(b"shakemagnitude", 0));
    w32(wd + W_SHAKE_DUR, scaled_d(b"shakeduration", 30.0));

    let mut flags = 0u32;
    let mut b = 0;
    while b < 31 {
        flags |= ((geti(FLAG_KEYS[b], 0) & 1) as u32) << b;
        b += 1;
    }
    w32(wd + W_FLAGS, ((ru32(wd + W_FLAGS) & 0x8000_0000) | flags) as i32);

    // the explosions
    w32(wd + W_EXPLOSION, 0);
    w32(wd + W_SPLASH, 0);
    let seq = frame_table(b"explosiongaf", b"explosionart");
    w32(wd + W_EXPLOSION, seq as i32);
    let mp = cx().mp.get();
    unsafe { mission_params(mp) };
    let splash = if r32(mp + 20) != 0 {
        frame_table(b"lavaexplosiongaf", b"lavaexplosionart")
    } else {
        frame_table(b"waterexplosiongaf", b"waterexplosionart")
    };
    w32(wd + W_SPLASH, splash as i32);

    // the sounds
    w16(wd + W_SOUND, sound_number(b"soundstart"));
    w16(wd + W_SOUND_HIT, sound_number(b"soundhit"));
    w16(wd + W_SOUND_WATER, sound_number(b"soundwater"));

    // the damage
    if cx().dmg_seen.get() {
        let default = match find(1, b"default") {
            Some(v) => atoi(v),
            None => 0,
        };
        w16(wd + W_DAMAGE, default);
        let n = cx().pn[1].get();
        let mut i = 0;
        while i < n {
            let key = pname(1, i);
            if !eq_ci(key, b"default") {
                let v = atoi(find(1, key).unwrap_or(b""));
                damage_entry(wd, key, v);
            }
            i += 1;
        }
    } else {
        w16(wd + W_DAMAGE, 0);
    }

    // the fire handler
    let fl = wflags(wd);
    let k = if fl & WF_TURRET != 0 {
        1
    } else if fl & WF_VLAUNCH != 0 {
        2
    } else if fl & (WF_LOS | WF_SELFPROP) != 0 {
        3
    } else if fl & WF_DROPPED != 0 {
        4
    } else {
        0
    };
    if k != 0 {
        w32(wd + W_FIRE, k);
    }
}

// ---------------------------------------------------------------------------------------------
// The custom keys
// ---------------------------------------------------------------------------------------------

/// The mod region's header word `weaponCustomKeys`.
#[cfg(feature = "mods")]
const WEAPON_CUSTOM_KEYS: u32 = 52;

/// The custom-key area and the weapon custom-key table, when the set keeps custom keys.
#[cfg(feature = "mods")]
struct CkCell(Cell<Option<(crate::ckeys::Area, u32)>>);
// SAFETY: the module runs on one thread.
#[cfg(feature = "mods")]
unsafe impl Sync for CkCell {}
#[cfg(feature = "mods")]
static CK: CkCell = CkCell(Cell::new(None));

/// The keys a record reads besides the flags' (specs/weapons.md, "The custom keys").
#[cfg(feature = "mods")]
const KNOWN: [&[u8]; 41] = [
    b"id",
    b"name",
    b"weaponvelocity",
    b"startvelocity",
    b"weaponacceleration",
    b"range",
    b"coverage",
    b"reloadtime",
    b"energypershot",
    b"metalpershot",
    b"areaofeffect",
    b"edgeeffectiveness",
    b"weapontimer",
    b"turnrate",
    b"burst",
    b"burstrate",
    b"sprayangle",
    b"duration",
    b"randomdecay",
    b"smokedelay",
    b"flighttime",
    b"holdtime",
    b"minbarrelangle",
    b"firestarter",
    b"rendertype",
    b"color",
    b"color2",
    b"accuracy",
    b"tolerance",
    b"pitchtolerance",
    b"shakemagnitude",
    b"shakeduration",
    b"explosiongaf",
    b"explosionart",
    b"lavaexplosiongaf",
    b"lavaexplosionart",
    b"waterexplosiongaf",
    b"waterexplosionart",
    b"soundstart",
    b"soundhit",
    b"soundwater",
];

#[cfg(feature = "mods")]
fn known(key: &[u8]) -> bool {
    KNOWN.iter().chain(FLAG_KEYS.iter()).any(|k| eq_ci(k, key))
}

/// Calls `f` once for each custom key of the record in pool 0, with the value a lookup of its name finds. The pool
/// keeps names that differ only in case next to each other.
#[cfg(feature = "mods")]
fn each_custom_key(mut f: impl FnMut(&[u8], &[u8])) {
    let n = cx().pn[0].get();
    let mut i = 0;
    while i < n {
        let k = pname(0, i);
        if (i == 0 || !eq_ci(pname(0, i - 1), k)) && !known(k) {
            if let Some(v) = find(0, k) {
                f(k, v);
            }
        }
        i += 1;
    }
}

/// The custom-key list of the record in pool 0: its address in the area, 0 when it has no custom key.
#[cfg(feature = "mods")]
unsafe fn custom_keys(a: crate::ckeys::Area) -> u32 {
    let mut n = 0;
    each_custom_key(|_, _| n += 1);
    if n == 0 {
        return 0;
    }
    let l = a.list(n);
    each_custom_key(|k, v| a.add(l, k, v));
    l
}

// ---------------------------------------------------------------------------------------------
// The slots
// ---------------------------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn AllocWeaponArray() {
    let p = unsafe { sim_alloc_tagged(b"WEAPON ARRAY\0".as_ptr() as u32, 32100) };
    w32(game(G_PROJS), boff(p));
    w32(game(G_PROJ_COUNT), 0);
}

#[no_mangle]
pub extern "C" fn LoadWeaponTypes() {
    if unsafe { read_volatile(&KEEP_BUILD_DATA_PATH) } == 0x5eed {
        unsafe { build_data_path(0, 0, 0, 0) };
    }
    let mut i = 0;
    while i < 256 {
        let wd = weapons_base() + W_SIZE * i;
        w8(wd + W_INDEX, i as i32);
        w8(wd + W_NAME, 0);
        i += 1;
    }
    cx().pool[0].set(la(16 * POOL_CAP));
    cx().pool[1].set(la(16 * POOL_CAP));
    cx().sounds.set(la(SOUND_STRIDE * 255));
    cx().gafs.set(la(12 * GAF_CAP));
    cx().path.set(la(512));
    cx().mp.set(la(124));
    cx().nsounds.set(0);
    cx().ngafs.set(0);
    #[cfg(feature = "mods")]
    CK.0.set(unsafe { crate::ckeys::area().map(|a| (a, a.table(WEAPON_CUSTOM_KEYS, 256))) });

    // the sounds' list
    cx().kind.set(0);
    let path = build_path(b"gamedata\\", b"allsound", b".TDF\0");
    if let Some((buf, size)) = read_file(path) {
        parse_root(buf, size);
    }

    // the weapon files
    cx().kind.set(1);
    let mut fdbuf = [0u32; 70];
    let fd = fdbuf.as_mut_ptr() as u32;
    let h = unsafe { files_find_first(b"Weapons\\*.tdf\0".as_ptr() as u32, fd, -1, 1) };
    if h != -1 {
        loop {
            let name = cstr(fd + 20);
            let skip = name == b"." || name == b".." || ru32(fd + 12) != 0;
            if !skip {
                let path = build_path(b"Weapons\\", name, b".TDF\0");
                if let Some((buf, size)) = read_file(path) {
                    parse_root(buf, size);
                }
            }
            if unsafe { files_find_next(h, fd) } == -1 {
                break;
            }
        }
        unsafe { files_find_close(h) };
    }
}

#[no_mangle]
pub extern "C" fn InitExplosions() {
    w32(game(G_DEBRIS_COUNT), 0);
    w8(game(G_SHADE), 100);

    // the three explosion lists
    const LISTS: [(i32, i32, i32); 3] = [(12, 64, 8), (15, 128, 16), (15, 200, 32)];
    let mut k = 0;
    while k < 3 {
        let (cnt, a, b) = LISTS[k];
        let t = (b - a) / cnt;
        let table = la(40 + 8 * cnt as u32);
        lw16(table, cnt as u16);
        let mut f = 0;
        while f < cnt {
            let s = a + f * t;
            let su = s as u32;
            let frame = la(24 + su * su);
            let h = s / 2;
            lw16(frame, s as u16);
            lw16(frame + 2, s as u16);
            lw16(frame + 4, h as u16);
            lw16(frame + 6, h as u16);
            lw8(frame + 8, 0xff);
            lw32(frame + 16, frame + 24);
            let e = table + 40 + 8 * f as u32;
            lw32(e, frame);
            lw16(e + 4, 2);
            fill_frame(frame + 24, su, h as f64);
            f += 1;
        }
        w32(game(G_LISTS) + 4 * k as u32, table as i32);
        k += 1;
    }

    // the debris pool
    let shapes = la(48);
    const SHAPES: [u16; 24] = [0, 1, 2, 3, 2, 1, 6, 5, 0, 3, 4, 7, 1, 0, 7, 6, 3, 2, 5, 4, 4, 5, 6, 7];
    let mut i = 0;
    while i < 24 {
        lw16(shapes + 2 * i as u32, SHAPES[i]);
        i += 1;
    }
    let text = keep_text(b"explodepiece");
    let mut i = 0;
    while i < 300 {
        let pc = game(G_SLOTS) + 52 * i;
        w8(pc, -1);
        w32(pc + 4, 8);
        w32(pc + 8, 6);
        w32(pc + 12, -1);
        w32(pc + 28, text as i32);
        w32(pc + 32, 0);
        w32(pc + 36, boff(game(G_VERTICES) + 96 * i));
        let faces = game(G_FRAMES) + 192 * i;
        w32(pc + 40, boff(faces));
        let mut j = 0;
        while j < 6 {
            let fc = faces + 32 * j;
            w32(fc + 28, r32(fc + 28) | 1);
            w32(fc, 200);
            w32(fc + 4, 4);
            w32(fc + 12, (shapes + 8 * j) as i32);
            j += 1;
        }
        i += 1;
    }

    // the debris cache
    let arena = unsafe { sim_alloc_tagged(b"CMemoryCache CCH\0".as_ptr() as u32, 100000) };
    let c = gs() + S_CACHE;
    w32(c, 100000);
    w32(c + 4, boff(arena));
    w32(c + 8, boff(arena));
    w32(arena, 0);
    w32(arena + 4, 100000);
}

/// The picture of one explosion frame: one draw of the load stream for each pixel, row by row.
fn fill_frame(pic: u32, s: u32, h: f64) {
    if !ldok(pic, s * s) {
        return;
    }
    let mut y = 0;
    while y < s {
        let dy = h - y as f64;
        let e = dy * dy * 1.33;
        let row = pic + y * s;
        let mut x = 0;
        while x < s {
            let v = unsafe { game_rand(1) } as i64;
            let r = ((v * 10) / 32768) as f64;
            let dx = h - x as f64;
            let d = r + unsafe { sqrt(dx * dx + e) };
            let q = truncate(d / h * 32.0);
            let c = (32i32.wrapping_sub(q)) & 0xff;
            let px = if c >= 0x22 {
                0xff
            } else if c >= 0x20 {
                0x6e
            } else {
                c + 0x4f
            };
            unsafe { *((row + x) as *mut u8) = px as u8 };
            x += 1;
        }
        y += 1;
    }
}

#[cfg(all(test, feature = "mods"))]
#[path = "load_tests.rs"]
mod tests;
