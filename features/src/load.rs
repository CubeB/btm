// The load slots (spec section 4, "The load slots"): the feature files, the table of types, the pool, the mission's
// features and the metal stamp. All that the load keeps lives in the load region (`LoadAlloc`); the only statics are
// the five words below, cleared by `FreeFeatureFileList`.
use super::*;

const G_DEFS: u32 = 82843;

static mut FL_FILES: u32 = 0; // array of (buffer, size) pairs
static mut FL_N: u32 = 0;
static mut FL_IDX: u32 = 0; // array of 16-byte entries: hash, file, body, name
static mut FL_NIDX: u32 = 0;
static mut FL_CAP: u32 = 0; // the pairs the array holds

const FILE_CAP: u32 = 4096; // the first size of the array; it doubles when full

fn la(n: u32) -> u32 {
    unsafe { load_alloc(n as i32) }
}

fn cstr<'a>(p: u32) -> &'a [u8] {
    let mut n = 0u32;
    while r8(p + n) != 0 {
        n += 1;
    }
    unsafe { core::slice::from_raw_parts(p as *const u8, n as usize) }
}

fn lower(c: u8) -> u8 {
    if c.is_ascii_uppercase() {
        c + 32
    } else {
        c
    }
}

fn eq_ic(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if lower(a[i]) != lower(b[i]) {
            return false;
        }
        i += 1;
    }
    true
}

fn put(dst: u32, s: &[u8]) -> u32 {
    let mut i = 0;
    while i < s.len() {
        w8(dst + i as u32, s[i] as u32);
        i += 1;
    }
    w8(dst + s.len() as u32, 0);
    dst + s.len() as u32
}

fn fatal(prefix: &[u8], name: &[u8]) {
    let m = la(320);
    let e = put(m, prefix);
    let mut n = name.len();
    if n > 200 {
        n = 200;
    }
    put(e, &name[..n]);
    unsafe { fatal_error(m) }
}

// ---- the text of a TDF file ----

#[derive(Clone, Copy)]
struct Tdf {
    b: u32,
    n: u32,
}

#[inline(always)]
fn byte(t: &Tdf, p: u32) -> u8 {
    if p < t.n {
        r8(t.b + p) as u8
    } else {
        0
    }
}

// The character at p with comments read as one blank, and the position after it.
#[inline(always)]
fn ch(t: &Tdf, p: u32) -> (u8, u32) {
    let c = byte(t, p);
    if c == b'/' {
        let d = byte(t, p + 1);
        if d == b'/' {
            let mut q = p + 2;
            while q < t.n && byte(t, q) != b'\n' {
                q += 1;
            }
            return (b' ', q);
        }
        if d == b'*' {
            let mut q = p + 2;
            while q < t.n {
                if byte(t, q) == b'*' && byte(t, q + 1) == b'/' {
                    return (b' ', q + 2);
                }
                q += 1;
            }
            return (b' ', t.n);
        }
    }
    (c, p + 1)
}

#[inline(always)]
fn blank(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\r' || c == b'\n'
}

#[inline(always)]
fn skip_blanks(t: &Tdf, mut p: u32) -> u32 {
    while p < t.n {
        let (c, q) = ch(t, p);
        if !blank(c) {
            break;
        }
        p = q;
    }
    p
}

// Reads a section name from just after `[` to the `]`, trimmed, first 64 bytes. Returns (length, position after `]`).
fn read_name(t: &Tdf, mut p: u32, out: &mut [u8; 64]) -> (usize, u32) {
    let mut len = 0usize;
    let mut last = 0usize;
    let mut started = false;
    while p < t.n {
        let (c, q) = ch(t, p);
        p = q;
        if c == b']' {
            break;
        }
        if !started && blank(c) {
            continue;
        }
        started = true;
        if len < 64 {
            out[len] = c;
            len += 1;
            if !blank(c) {
                last = len;
            }
        }
    }
    (last, p)
}

fn hash(s: &[u8]) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    let mut i = 0;
    while i < s.len() && i < 64 {
        h = (h ^ lower(s[i]) as u32).wrapping_mul(16777619);
        i += 1;
    }
    h
}

// The keys the loader reads from a record, and the number of them.
const KEYS: [&[u8]; 34] = [
    b"burnweapon", b"description", b"footprintx", b"footprintz", b"height", b"spreadchance", b"reproduce",
    b"reproducearea", b"metal", b"energy", b"damage", b"sparktime", b"animating", b"animtrans", b"shadtrans",
    b"flamable", b"geothermal", b"blocking", b"reclaimable", b"autoreclaimable", b"indestructible",
    b"nodisplayinfo", b"nodrawundergray", b"object", b"filename", b"seqname", b"seqnameshad", b"seqnameburn",
    b"seqnameburnshad", b"seqnamedie", b"seqnamedieshad", b"seqnamereclamate", b"seqnamereclamateshad",
    b"featuredead",
];
const KEYS2: [&[u8]; 2] = [b"featurereclamate", b"featureburnt"];
const NK: usize = KEYS.len() + KEYS2.len();
// the longest key of the two tables
const MAXKEY: usize = 20;

type Found = [Option<(u32, u32)>; NK];

fn key_slot(key: &[u8]) -> Option<usize> {
    let mut i = 0;
    while i < NK {
        let k = if i < KEYS.len() { KEYS[i] } else { KEYS2[i - KEYS.len()] };
        if k == key {
            return Some(i);
        }
        i += 1;
    }
    None
}

// One pass over a section from just after its `{`: for every key of KEYS and KEYS2, the range (start, end) of the last
// field of that name written directly in the section.
fn scan_fields(t: &Tdf, mut p: u32) -> Found {
    let mut depth = 1u32;
    let mut found: Found = [None; NK];
    loop {
        p = skip_blanks(t, p);
        if p >= t.n {
            return found;
        }
        let (c, q) = ch(t, p);
        if c == b'}' {
            p = q;
            depth -= 1;
            if depth == 0 {
                return found;
            }
            continue;
        }
        if c == b'[' {
            p = skip_to(t, q, b']');
            p = skip_blanks(t, p);
            if p < t.n {
                let (c3, q3) = ch(t, p);
                if c3 == b'{' {
                    p = q3;
                    depth += 1;
                }
            }
            continue;
        }
        // a field: key, `=`, value, `;`
        let mut kb = [0u8; 32];
        let mut klen = 0usize;
        let mut last = 0usize;
        while p < t.n {
            let (c2, q2) = ch(t, p);
            p = q2;
            if c2 == b'=' {
                break;
            }
            if klen < 32 {
                kb[klen] = c2;
                klen += 1;
                if !blank(c2) {
                    last = klen;
                }
            } else {
                last = 33;
            }
        }
        let vs = p;
        let mut ve = p;
        while p < t.n {
            ve = p;
            let (c2, q2) = ch(t, p);
            p = q2;
            if c2 == b';' {
                break;
            }
            ve = p;
        }
        if depth == 1 && last <= MAXKEY {
            let mut i = 0;
            while i < NK {
                let k = if i < KEYS.len() { KEYS[i] } else { KEYS2[i - KEYS.len()] };
                if k.len() == last && eq_ic(&kb[..last], k) {
                    found[i] = Some((vs, ve));
                    break;
                }
                i += 1;
            }
        }
    }
}


// The first position at or after p, below t.n, whose byte is a or b; t.n when there is none. Eight bytes at a time.
fn find2(t: &Tdf, mut p: u32, a: u8, b: u8) -> u32 {
    const K: u64 = 0x0101_0101_0101_0101;
    const M7: u64 = 0x7f7f_7f7f_7f7f_7f7f;
    while p + 8 <= t.n {
        let w = unsafe { core::ptr::read_unaligned((t.b + p) as *const u64) };
        let x = w ^ (K * a as u64);
        let y = w ^ (K * b as u64);
        let z = !(((x & M7) + M7) | x | M7) | !(((y & M7) + M7) | y | M7);
        if z != 0 {
            return p + (z.trailing_zeros() >> 3);
        }
        p += 8;
    }
    while p < t.n {
        let c = r8(t.b + p) as u8;
        if c == a || c == b {
            return p;
        }
        p += 1;
    }
    t.n
}

// Reads as `while p < n { (c, q) = ch(p); p = q; if c == stop { break } }` does, and returns p.
#[inline(always)]
fn skip_to(t: &Tdf, mut p: u32, stop: u8) -> u32 {
    while p < t.n {
        let s = find2(t, p, stop, b'/');
        if s >= t.n {
            return t.n;
        }
        let (c, q) = ch(t, s);
        if c == stop {
            return q;
        }
        p = q;
    }
    p
}

// `walk` without a key: from just after a section's `{` to just after its matching `}`.
fn walk_end(t: &Tdf, mut p: u32) -> u32 {
    let mut depth = 1u32;
    loop {
        p = skip_blanks(t, p);
        if p >= t.n {
            return p;
        }
        let (c, q) = ch(t, p);
        if c == b'}' {
            p = q;
            depth -= 1;
            if depth == 0 {
                return p;
            }
            continue;
        }
        if c == b'[' {
            p = skip_to(t, q, b']');
            p = skip_blanks(t, p);
            if p < t.n {
                let (c3, q3) = ch(t, p);
                if c3 == b'{' {
                    p = q3;
                    depth += 1;
                }
            }
            continue;
        }
        p = skip_to(t, p, b'=');
        p = skip_to(t, p, b';');
    }
}

// The root's sections: for each, its hash, body position and name position. Counts them, or writes the entries.
fn scan_root(t: &Tdf, file: u32, mut out: u32) -> u32 {
    let mut cnt = 0;
    let mut p = 0u32;
    loop {
        p = skip_blanks(t, p);
        if p >= t.n {
            break;
        }
        let (c, q) = ch(t, p);
        if c != b'[' {
            break;
        }
        let mut nb = [0u8; 64];
        let (len, q2) = read_name(t, q, &mut nb);
        p = skip_blanks(t, q2);
        if p >= t.n {
            break;
        }
        let (c3, q3) = ch(t, p);
        if c3 != b'{' {
            break;
        }
        let body = q3;
        let e = walk_end(t, body);
        if out != 0 {
            w32(out, hash(&nb[..len]) as i32);
            w32(out + 4, file as i32);
            w32(out + 8, body as i32);
            w32(out + 12, q as i32);
            out += 16;
        }
        cnt += 1;
        p = e;
    }
    cnt
}

fn file_at(i: u32) -> Tdf {
    let a = unsafe { FL_FILES } + 8 * i;
    Tdf { b: r32(a) as u32, n: r32(a + 4) as u32 }
}

struct Rec {
    t: Tdf,
    f: Found,
}

// The record named `name`: the first section of the root, over the files in the list's order.
fn find_record(name: &[u8]) -> Option<Rec> {
    let idx = unsafe { FL_IDX };
    let n = unsafe { FL_NIDX };
    let h = hash(name);
    let mut i = 0;
    while i < n {
        let e = idx + 16 * i;
        if r32(e) as u32 == h {
            let t = file_at(r32(e + 4) as u32);
            let mut nb = [0u8; 64];
            let (len, _) = read_name(&t, r32(e + 12) as u32, &mut nb);
            let m = if name.len() > 64 { 64 } else { name.len() };
            if len == m && eq_ic(&nb[..len], &name[..m]) {
                let f = scan_fields(&t, r32(e + 8) as u32);
                return Some(Rec { t, f });
            }
        }
        i += 1;
    }
    None
}

fn fld(r: &Rec, key: &[u8]) -> Option<(u32, u32)> {
    key_slot(key).and_then(|i| r.f[i])
}

// The value's text, at most `cap` bytes, NUL-ended at `out`. Returns its length.
fn text(t: &Tdf, range: Option<(u32, u32)>, out: u32, cap: u32) -> u32 {
    let (s, e) = match range {
        Some(r) => r,
        None => {
            w8(out, 0);
            return 0;
        }
    };
    let mut p = s;
    let mut n = 0u32;
    let mut last = 0u32;
    let mut started = false;
    while p < e {
        let (c, q) = ch(t, p);
        p = q;
        if !started && blank(c) {
            continue;
        }
        started = true;
        n += 1;
        if n <= cap {
            w8(out + n - 1, c as u32);
        }
        if !blank(c) {
            last = n;
        }
    }
    let len = if last < cap { last } else { cap };
    w8(out + len, 0);
    len
}

fn num_blank(c: u8) -> bool {
    c == b' ' || (9..=13).contains(&c)
}

// The integer reading of a text.
fn int_of(s: &[u8]) -> i32 {
    let mut i = 0;
    while i < s.len() && num_blank(s[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    let mut v: u32 = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        v = v.wrapping_mul(10).wrapping_add((s[i] - b'0') as u32);
        i += 1;
    }
    if neg {
        v = v.wrapping_neg();
    }
    v as i32
}

// The double reading of a text.
fn double_of(s: &[u8]) -> f64 {
    let mut i = 0;
    while i < s.len() && num_blank(s[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    let mut mant: u64 = 0;
    let mut nd = 0;
    let mut e10: i32 = 0;
    let mut digits = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        digits += 1;
        if mant < 100_000_000_000_000_000 {
            mant = mant * 10 + (s[i] - b'0') as u64;
        } else {
            e10 += 1;
        }
        i += 1;
    }
    nd += digits;
    if i < s.len() && s[i] == b'.' {
        i += 1;
        while i < s.len() && s[i].is_ascii_digit() {
            nd += 1;
            if mant < 100_000_000_000_000_000 {
                mant = mant * 10 + (s[i] - b'0') as u64;
                e10 -= 1;
            }
            i += 1;
        }
    }
    if nd == 0 {
        return 0.0;
    }
    if i < s.len() && matches!(s[i], b'e' | b'E' | b'd' | b'D') {
        let mut j = i + 1;
        let mut eneg = false;
        if j < s.len() && (s[j] == b'+' || s[j] == b'-') {
            eneg = s[j] == b'-';
            j += 1;
        }
        if j < s.len() && s[j].is_ascii_digit() {
            let mut ev: i32 = 0;
            while j < s.len() && s[j].is_ascii_digit() {
                if ev < 100000 {
                    ev = ev * 10 + (s[j] - b'0') as i32;
                }
                j += 1;
            }
            e10 += if eneg { -ev } else { ev };
        }
    }
    let mut v = mant as f64;
    if mant != 0 {
        if e10 > 0 {
            let mut k = e10;
            while k > 0 && v < 1.0e300 {
                v *= 10.0;
                k -= 1;
            }
            if k > 0 {
                v = f64::INFINITY;
            }
        } else if e10 < 0 {
            let mut k = -e10;
            let mut d = 1.0f64;
            while k > 0 && k <= 22 {
                d *= 10.0;
                k -= 1;
            }
            v /= d;
            while k > 0 && v > 0.0 {
                v /= 10.0;
                k -= 1;
            }
        }
    }
    if neg {
        -v
    } else {
        v
    }
}

// An integer field of a record: the reading of its value, or `def` when absent.
fn field_int(r: &Rec, key: &[u8], def: i32) -> i32 {
    match fld(r, key) {
        None => def,
        Some(rg) => {
            let mut b = [0u8; 66];
            let n = text(&r.t, Some(rg), b.as_mut_ptr() as u32, 64) as usize;
            int_of(&b[..n])
        }
    }
}

fn field_double(r: &Rec, key: &[u8]) -> f64 {
    match fld(r, key) {
        None => 0.0,
        Some(rg) => {
            let mut b = [0u8; 66];
            let n = text(&r.t, Some(rg), b.as_mut_ptr() as u32, 64) as usize;
            double_of(&b[..n])
        }
    }
}

// ---- the list of feature files ----

fn add_file(path: u32) {
    let n = unsafe { FL_N };
    let size = unsafe { length_by_name(path) };
    if size <= 0 {
        return;
    }
    let buf = la(size as u32 + 8);
    if unsafe { read_at(path, buf, 0, size) } == 0 {
        return;
    }
    if n >= unsafe { FL_CAP } {
        let cap = 2 * n;
        let bigger = la(8 * cap);
        unsafe {
            core::ptr::copy(FL_FILES as *const u8, bigger as *mut u8, 8 * n as usize);
            FL_FILES = bigger;
            FL_CAP = cap;
        }
    }
    let a = unsafe { FL_FILES } + 8 * n;
    w32(a, buf as i32);
    w32(a + 4, size);
    unsafe { FL_N = n + 1 };
}

fn walk_dir(dir: &[u8], state: i32) {
    let m = la(1024);
    let pat = m;
    let fd = m + 304;
    let child = m + 600;
    let e = put(pat, dir);
    put(e, b"\\*");
    let h = unsafe { find_first(pat, fd, state, 0) };
    if h == -1 {
        return;
    }
    loop {
        let attrs = r32(fd) as u32;
        let name = cstr(fd + 20);
        // a path of more than 255 bytes is refused by the host: such an entry is skipped; a directory also needs the `\*`
        if name != b"." && name != b".." && dir.len() + 1 + name.len() <= 255 {
            let e = put(child, dir);
            w8(e, b'\\' as u32);
            put(e + 1, name);
            let cp = cstr(child);
            if attrs & 0x10 != 0 {
                if cp.len() <= 253 {
                    walk_dir(cp, state);
                }
            } else if name.len() >= 4 && eq_ic(&name[name.len() - 4..], b".tdf") {
                add_file(child);
            }
        }
        if unsafe { find_next(h, fd) } == -1 {
            break;
        }
    }
    unsafe { find_close(h) };
}

fn count_t(n: i32) -> i32 {
    let m = la(600);
    put(m, b"features\\*");
    let fd = m + 304;
    let h = unsafe { find_first(m, fd, n, 1) };
    if h == -1 {
        return 0;
    }
    let mut c = 1;
    while unsafe { find_next(h, fd) } != -1 {
        c += 1;
    }
    unsafe { find_close(h) };
    c
}

#[no_mangle]
pub extern "C" fn LoadFeatureFileList() {
    unsafe {
        FL_FILES = la(8 * FILE_CAP);
        FL_CAP = FILE_CAP;
        FL_N = 0;
        FL_IDX = 0;
        FL_NIDX = 0;
    }
    walk_dir(b"features", -1);
    let mut n = 0;
    let mut t = count_t(0);
    while t > 0 && n < 4096 {
        let t2 = count_t(n + 1);
        if t > t2 {
            walk_dir(b"features", n);
        }
        n += 1;
        t = t2;
    }
    // the index of the records
    let nf = unsafe { FL_N };
    let mut bound = 0;
    let mut f = 0;
    while f < nf {
        let tf = file_at(f);
        let mut p = find2(&tf, 0, b'[', b'[');
        while p < tf.n {
            bound += 1;
            p = find2(&tf, p + 1, b'[', b'[');
        }
        f += 1;
    }
    let idx = la(16 * bound + 16);
    let mut out = idx;
    f = 0;
    while f < nf {
        let tf = file_at(f);
        let c = scan_root(&tf, f, out);
        out += 16 * c;
        f += 1;
    }
    let total = (out - idx) / 16;
    unsafe {
        FL_IDX = idx;
        FL_NIDX = total;
    }
}

#[no_mangle]
pub extern "C" fn NopAfterFeatureEnum() {}

#[no_mangle]
pub extern "C" fn FreeFeatureFileList() {
    // the read keeps the table import alive (ABI 9.1); its value is not used
    let _ = unsafe { read_volatile(&raw const KEEP) };
    unsafe {
        FL_FILES = 0;
        FL_CAP = 0;
        FL_N = 0;
        FL_IDX = 0;
        FL_NIDX = 0;
    }
}

// ---- a loaded GAF ----

fn add_nz(a: u32, base: u32) {
    let v = r32(a);
    if v != 0 {
        w32(a, v.wrapping_add(base as i32));
    }
}

fn add_al(a: u32, base: u32) {
    w32(a, r32(a).wrapping_add(base as i32));
}

// The path `<dir>\<file without its last extension>.<ext>` into `out`.
fn make_path(out: u32, dir: &[u8], file: &[u8], ext: &[u8]) {
    let mut n = file.len();
    let mut i = file.len();
    while i > 0 {
        i -= 1;
        if file[i] == b'.' {
            n = i;
            break;
        }
    }
    let e = put(out, dir);
    let e = put(e, &file[..n]);
    put(e, ext);
}

// Reads the file whole into a new buffer of the load region; returns (buffer, size) or (0, 0).
fn read_file(path: u32) -> (u32, u32) {
    let size = unsafe { length_by_name(path) };
    if size <= 0 {
        return (0, 0);
    }
    let buf = la(size as u32 + 8);
    if unsafe { read_at(path, buf, 0, size) } == 0 {
        return (0, 0);
    }
    (buf, size as u32)
}

// Whether `len` bytes at the file offset `off` lie inside a file of `size` bytes.
fn inb(off: u32, len: u32, size: u32) -> bool {
    off <= size && len <= size - off
}

// Adds the base to the offset at `a` (checked to be a file offset of `len` bytes inside the file); false when it is not.
fn fix(a: u32, base: u32, len: u32, size: u32) -> bool {
    if !inb(r32(a) as u32, len, size) {
        return false;
    }
    add_al(a, base);
    true
}

// The file whole, its offsets made addresses; 0 when it does not hold together (the type then has no animation).
fn load_gaf(path: u32) -> u32 {
    let (base, size) = read_file(path);
    if base == 0 || size < 12 {
        return 0;
    }
    let c = r16s(base + 4);
    if c > 0 && !inb(12, 4 * c as u32, size) {
        return 0;
    }
    let mut k = 0;
    while k < c {
        let a = base + 12 + 4 * k as u32;
        if !fix(a, base, 46, size) {
            return 0;
        }
        let seq = r32(a) as u32;
        let cnt = r16(seq);
        if !inb(seq - base + 40, 8 * cnt, size) {
            return 0;
        }
        let mut j = 0;
        while j < cnt {
            let fa = seq + 40 + 8 * j;
            if !fix(fa, base, 20, size) {
                return 0;
            }
            let fr = r32(fa) as u32;
            if !fix(fr + 16, base, 0, size) {
                return 0;
            }
            let sub = r8(fr + 10);
            if sub != 0 {
                let list = r32(fr + 16) as u32;
                if !inb(list - base, 4 * sub, size) {
                    return 0;
                }
                let mut s = 0;
                while s < sub {
                    if !fix(list + 4 * s, base, 20, size) {
                        return 0;
                    }
                    let sr = r32(list + 4 * s) as u32;
                    if !fix(sr + 16, base, 0, size) {
                        return 0;
                    }
                    s += 1;
                }
            }
            j += 1;
        }
        k += 1;
    }
    base
}

fn find_seq(base: u32, name: &[u8]) -> u32 {
    let c = r16s(base + 4);
    let mut k = 0;
    while k < c {
        let rec = r32(base + 12 + 4 * k as u32) as u32;
        let mut n = 0;
        while n < 32 && r8(rec + 8 + n) != 0 {
            n += 1;
        }
        let nm = unsafe { core::slice::from_raw_parts((rec + 8) as *const u8, n as usize) };
        if eq_ic(nm, name) {
            return rec;
        }
        k += 1;
    }
    0
}

// ---- a loaded model ----

// The mean height of a face's vertices; None when an index leaves the file (`lo`..`hi`).
fn face_height(face: u32, verts: u32, lo: u32, hi: u32) -> Option<i32> {
    let cnt = r32(face + 4);
    let idx = r32(face + 12) as u32;
    let mut sum: i32 = 0;
    let mut i = 0;
    while i < cnt {
        let v = r16(idx + 2 * i as u32);
        let a = verts + 12 * v + 4;
        if a < lo || a > hi - 4 {
            return None;
        }
        sum = sum.wrapping_add(r32(a));
        i += 1;
    }
    Some(if cnt == 0 { 0 } else { sum.wrapping_div(cnt) })
}

fn bad_model(path: u32) -> u32 {
    fatal(b"malformed model ", cstr(path));
    0
}

fn load_model(path: u32) -> u32 {
    let (base, size) = read_file(path);
    if base == 0 {
        fatal(b"missing model ", cstr(path));
        return 0;
    }
    // a node takes 52 bytes: the file holds at most `max` of them, and each is treated once
    let max = size / 52;
    let stk = la(4 * (max + 2));
    let mut seen = 0;
    let mut sp = 1;
    w32(stk, base as i32);
    while sp > 0 {
        sp -= 1;
        let n = r32(stk + 4 * sp) as u32;
        seen += 1;
        if seen > max || !inb(n.wrapping_sub(base), 52, size) {
            return bad_model(path);
        }
        let (fc0, vc0) = (r32(n + 8) as u32, r32(n + 4) as u32);
        if fc0 > size / 32
            || vc0 > size / 12
            || !inb(r32(n + 40) as u32, 32 * fc0, size)
            || !inb(r32(n + 36) as u32, 12 * vc0, size)
        {
            return bad_model(path);
        }
        let mut f = 0;
        while f < fc0 {
            let fa = base + r32(n + 40) as u32 + 32 * f;
            let cnt = r32(fa + 4) as u32;
            if cnt > size / 2 || !inb(r32(fa + 12) as u32, 2 * cnt, size) {
                return bad_model(path);
            }
            f += 1;
        }
        add_nz(n + 28, base);
        add_nz(n + 32, base);
        add_al(n + 36, base);
        add_al(n + 40, base);
        add_nz(n + 44, base);
        add_nz(n + 48, base);
        let fc = r32(n + 8);
        let faces = r32(n + 40) as u32;
        let verts = r32(n + 36) as u32;
        let mut f = 0;
        while f < fc {
            let fa = faces + 32 * f as u32;
            add_nz(fa + 8, base);
            add_al(fa + 12, base);
            add_nz(fa + 16, base);
            f += 1;
        }
        let ff = r32(n + 12);
        if ff != -1 && fc > 0 {
            if ff > 0 && ff < fc {
                let a = faces + 32 * ff as u32;
                let mut tmp = [0u8; 32];
                unsafe {
                    core::ptr::copy(a as *const u8, tmp.as_mut_ptr(), 32);
                    core::ptr::copy(faces as *const u8, a as *mut u8, 32);
                    core::ptr::copy(tmp.as_ptr(), faces as *mut u8, 32);
                }
            }
            w32(n + 12, 0);
        }
        if fc > 2 {
            let hs = la(4 * fc as u32);
            let mut i = 1;
            while i < fc {
                match face_height(faces + 32 * i as u32, verts, base, base + size) {
                    Some(h) => w32(hs + 4 * i as u32, h),
                    None => return bad_model(path),
                }
                i += 1;
            }
            i = 2;
            while i < fc {
                let key = r32(hs + 4 * i as u32);
                let mut tmp = [0u8; 32];
                unsafe { core::ptr::copy((faces + 32 * i as u32) as *const u8, tmp.as_mut_ptr(), 32) };
                let mut j = i - 1;
                while j >= 1 && r32(hs + 4 * j as u32) > key {
                    unsafe {
                        core::ptr::copy(
                            (faces + 32 * j as u32) as *const u8,
                            (faces + 32 * (j + 1) as u32) as *mut u8,
                            32,
                        )
                    };
                    w32(hs + 4 * (j + 1) as u32, r32(hs + 4 * j as u32));
                    j -= 1;
                }
                unsafe { core::ptr::copy(tmp.as_ptr(), (faces + 32 * (j + 1) as u32) as *mut u8, 32) };
                w32(hs + 4 * (j + 1) as u32, key);
                i += 1;
            }
        }
        let vc = r32(n + 4);
        let mut v = 0;
        while v < vc {
            let a = verts + 12 * v as u32;
            w32(a, r32(a).wrapping_neg());
            w32(a + 8, r32(a + 8).wrapping_neg());
            v += 1;
        }
        w32(n + 16, r32(n + 16).wrapping_neg());
        w32(n + 24, r32(n + 24).wrapping_neg());
        let sib = r32(n + 44) as u32;
        let chd = r32(n + 48) as u32;
        if sib != 0 {
            w32(stk + 4 * sp, sib as i32);
            sp += 1;
        }
        if chd != 0 {
            w32(stk + 4 * sp, chd as i32);
            sp += 1;
        }
    }
    base
}

// ---- the table of types ----

#[allow(clippy::eq_op)] fn load_type(name: u32) -> i32 {
    let nm = cstr(name);
    let rec = match find_record(nm) {
        Some(r) => r,
        None => {
            fatal(b"feature record missing: ", nm);
            return 0;
        }
    };
    let sc = la(4096);
    let (obj_t, file_t, seq_t, burn_t, path_t) = (sc, sc + 264, sc + 528, sc + 792, sc + 1056);
    let n = gi(G_FEATURE_COUNT);
    let fo = gi(G_FEATURES) as u32;
    let a = if fo == 0 { 0 } else { base().wrapping_add(fo) };
    let nb = unsafe { sim_realloc(a, 256i32.wrapping_mul(n + 1)) };
    w32(game() + G_FEATURES, nb.wrapping_sub(base()) as i32);
    text(&rec.t, fld(&rec, b"burnweapon"), burn_t, 255);
    let bw = unsafe { find_weapon_by_name(burn_t) };
    let t = ftype(n as u32);

    // name and description
    let mut nl = nm.len();
    if nl > 127 {
        nl = 127;
    }
    put(t, &nm[..nl]);
    text(&rec.t, fld(&rec, b"description"), t + 128, 19);
    w16(t + 148, field_int(&rec, b"footprintx", 0));
    w16(t + 150, field_int(&rec, b"footprintz", 0));
    w8(t + 250, field_int(&rec, b"height", 0) as u32);
    w8(t + 251, field_int(&rec, b"spreadchance", 0) as u32);
    w8(t + 252, field_int(&rec, b"reproduce", 0) as u32);
    w8(t + 253, field_int(&rec, b"reproducearea", 0) as u32);
    let metal = (field_int(&rec, b"metal", 0) as u32 & 0xffff) as f32;
    let energy = (field_int(&rec, b"energy", 0) as u32 & 0xffff) as f32;
    w32(t + 240, metal.to_bits() as i32);
    w32(t + 236, energy.to_bits() as i32);
    w16(t + 234, field_int(&rec, b"damage", 0));
    let bt = field_double(&rec, b"sparktime") * 30.0;
    let bti: i64 = if bt != bt || bt >= 9.223372036854775808e18 || bt <= -9.223372036854775808e18 {
        0
    } else {
        bt as i64
    };
    w16(t + 232, bti as i32);

    let mut fl: u32 = 0;
    let keys: [(&[u8], u32, i32); 10] = [
        (b"animating", 1, 0),
        (b"animtrans", 2, 0),
        (b"shadtrans", 3, 0),
        (b"flamable", 4, 0),
        (b"geothermal", 5, 0),
        (b"blocking", 6, 0),
        (b"reclaimable", 7, 0),
        (b"autoreclaimable", 8, 1),
        (b"indestructible", 9, 0),
        (b"nodisplayinfo", 10, 0),
    ];
    for k in keys.iter() {
        fl |= ((field_int(&rec, k.0, k.2) as u32) & 1) << k.1;
    }
    let mut ndu = (field_int(&rec, b"nodrawundergray", 0) as u32) & 1;
    if eq_ic(nm, b"DragonsTeeth")
        || eq_ic(nm, b"DragonsTeeth_Core")
        || eq_ic(nm, b"Fortification")
        || eq_ic(nm, b"Fortification_Core")
    {
        ndu = 1;
    }
    fl |= ndu << 11;

    if let Some(rg) = fld(&rec, b"object") {
        text(&rec.t, Some(rg), obj_t, 255);
        make_path(path_t, b"objects3d\\", cstr(obj_t), b".3DO");
        let m = load_model(path_t);
        w32(t + 152, m as i32);
    } else {
        fl |= 1;
        let fl_len = text(&rec.t, fld(&rec, b"filename"), file_t, 255);
        let mut f16 = [0u8; 16];
        let mut i = 0;
        while i < 16 && i < fl_len as usize {
            f16[i] = r8(file_t + i as u32) as u8;
            i += 1;
        }
        let mut holder = -1;
        let mut i = 0;
        while i < n {
            let o = ftype(i as u32);
            if t_flags(o) & 1 != 0 {
                let mut same = true;
                let mut j = 0;
                while j < 16 {
                    if r8(o + 152 + j as u32) != f16[j] as u32 {
                        same = false;
                        break;
                    }
                    j += 1;
                }
                if same {
                    holder = i;
                    break;
                }
            }
            i += 1;
        }
        let gaf;
        if holder >= 0 {
            put(t + 152, b"REUSE");
            gaf = r32(ftype(holder as u32) + 168) as u32;
        } else {
            let mut j = 0;
            while j < 16 {
                w8(t + 152 + j as u32, f16[j as usize] as u32);
                j += 1;
            }
            make_path(path_t, b"anims\\", cstr(file_t), b".GAF");
            gaf = load_gaf(path_t);
            if gaf != 0 {
                w32(t + 168, gaf as i32);
            }
        }
        let seqs: [(&[u8], u32, bool); 8] = [
            (b"seqname", 172, false),
            (b"seqnameshad", 176, false),
            (b"seqnameburn", 180, true),
            (b"seqnameburnshad", 184, true),
            (b"seqnamedie", 188, true),
            (b"seqnamedieshad", 192, true),
            (b"seqnamereclamate", 196, true),
            (b"seqnamereclamateshad", 200, true),
        ];
        for s in seqs.iter() {
            let l = text(&rec.t, fld(&rec, s.0), seq_t, 255);
            if l == 0 || gaf == 0 {
                continue;
            }
            let sq = find_seq(gaf, cstr(seq_t));
            if sq != 0 {
                if s.2 {
                    w8(sq + 2, 0);
                }
                w32(t + s.1, sq as i32);
            }
        }
    }
    w16(t + 254, fl as i32);
    if fl & 2 != 0 {
        let sq = r32(t + 172) as u32;
        if sq != 0 {
            w32(t + 204 + 8, sq as i32);
            w16(t + 204 + 2, r16(sq + 44) as i32);
            w8(t + 204 + 4, r8(sq + 2));
        }
        let sq = r32(t + 176) as u32;
        if sq != 0 {
            w32(t + 216 + 8, sq as i32);
            w16(t + 216 + 2, r16(sq + 44) as i32);
            w8(t + 216 + 4, r8(sq + 2));
        }
    }
    w32(t + 228, if bw == 0 { 0 } else { bw.wrapping_sub(base()) as i32 });
    w32(game() + G_FEATURE_COUNT, n + 1);
    n
}

#[no_mangle]
pub extern "C" fn LoadFeatureType(name: u32) -> i32 {
    load_type(name)
}

fn find_or_load(name: u32) -> i32 {
    let nm = cstr(name);
    let n = gi(G_FEATURE_COUNT);
    let mut i = 0;
    while i < n {
        let tn = cstr(ftype(i as u32));
        let tn = if tn.len() > 128 { &tn[..128] } else { tn };
        if eq_ic(tn, nm) {
            return i & 0xffff;
        }
        i += 1;
    }
    load_type(name) & 0xffff
}

#[no_mangle]
pub extern "C" fn FindOrLoadFeatureType(name: u32) -> i32 {
    find_or_load(name)
}

#[no_mangle]
pub extern "C" fn ResolveFeatureLinks() {
    let sc = la(1024);
    let mut i = 0;
    while i < gi(G_FEATURE_COUNT) {
        let nm = cstr(ftype(i as u32));
        let mut l = nm.len();
        if l > 127 {
            l = 127;
        }
        put(sc, &nm[..l]);
        let rec = match find_record(cstr(sc)) {
            Some(r) => r,
            None => {
                fatal(b"feature record missing: ", cstr(sc));
                return;
            }
        };
        let keys: [(&[u8], u32); 3] = [(b"featuredead", 244), (b"featurereclamate", 248), (b"featureburnt", 246)];
        for k in keys.iter() {
            let v = match fld(&rec, k.0) {
                Some(rg) => {
                    text(&rec.t, Some(rg), sc + 256, 255);
                    find_or_load(sc + 256)
                }
                None => 0xffff,
            };
            w16(ftype(i as u32) + k.1, v);
        }
        i += 1;
    }
}

// ---- the pool ----

#[no_mangle]
pub extern "C" fn InitFeatureAnimPool(_info: u32) {
    let spots = unsafe { sim_alloc_tagged(b"FEATURE ANIM DATA\0".as_ptr(), 98304) };
    let unit = unsafe { sim_alloc_tagged(b"Feature Unit\0".as_ptr(), 280) };
    let g = game();
    let b = base();
    w32(g + G_POOL, spots.wrapping_sub(b) as i32);
    w32(g + G_POOL + 4, unit.wrapping_sub(b) as i32);
    w32(g + G_POOL + 8, -1);
    w32(g + G_POOL + 12, -1);
    w32(g + G_POOL + 16, 0);
    let mut i = 0;
    while i < 2048 {
        let s = spots + 48 * i as u32;
        w16(s, if i == 2047 { -1 } else { i + 1 });
        w16(s + 2, i - 1);
        i += 1;
    }
    w32(g + G_SCAN, 0);
    w32(g + G_FEATURE_COUNT, 0);
    w32(g + G_FEATURES, 0);
    w32(unit + 146, r32(g + G_DEFS));
    w16(unit + 166, 0);
    w32(unit + 272, 0x20000200);
    w32(unit + 276, 1);
}

// ---- the mission's features and the metal ----

#[no_mangle]
pub extern "C" fn PlaceMissionFeatures() {
    let mut i = 0;
    while i < unsafe { count_mission_features() } {
        let mut rec = [0i32; 3];
        unsafe { get_mission_feature(i, rec.as_mut_ptr()) };
        i += 1;
        let np = rec[0] as u32;
        if np == 0 || r8(np) == 0 {
            continue;
        }
        let nm = cstr(np);
        let cnt = gi(G_FEATURE_COUNT);
        let mut t = -1;
        let mut k = 0;
        while k < cnt {
            let tn = cstr(ftype(k as u32));
            let tn = if tn.len() > 128 { &tn[..128] } else { tn };
            if eq_ic(tn, nm) {
                t = k;
                break;
            }
            k += 1;
        }
        if t < 0 {
            t = load_type(np);
        }
        let ty = ftype(t as u32);
        let (x, y) = (rec[1], rec[2]);
        let c = if t_sprite(ty) {
            unsafe { get_map_cell(x, y) }
        } else {
            unsafe { get_map_cell(x - t_fx(ty) / 2, y - t_fz(ty) / 2) }
        };
        if c == 0 {
            continue;
        }
        place(c, t as u32, None, None, 10);
    }
}

#[no_mangle]
#[allow(clippy::eq_op)] pub extern "C" fn StampFeatureMetal() {
    let w = width();
    let h = height();
    let total = w.wrapping_mul(h);
    let count = gi(G_FEATURE_COUNT);
    let mut c = 0;
    while c < total {
        let f = c_feature(cell_at(c)) as i32;
        c += 1;
        let c0 = c - 1;
        if f >= 0xfffb || f >= count {
            continue;
        }
        let ty = ftype(f as u32);
        let mb = r32(ty + 240) as u32;
        if mb << 1 == 0 || t_flags(ty) & (1 << 9) == 0 {
            continue;
        }
        let m = f32::from_bits(mb);
        let v: i32 = if m != m || m >= 2147483648.0 || m < -2147483648.0 { 0 } else { m as i32 };
        let (cx, cz) = (c0 % w, c0 / w);
        let (fx, fz) = (t_fx(ty), t_fz(ty));
        let mut z = cz;
        while z < cz + fz {
            let mut x = cx;
            while x < cx + fx {
                let p = unsafe { get_map_cell(x, z) };
                if p != 0 {
                    w8(p + 7, v as u32);
                }
                x += 1;
            }
            z += 1;
        }
    }
}
