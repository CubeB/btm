// The five load slots (specs/units.md, section 4, "The load slots").
use super::*;

#[link(wasm_import_module = "services")]
extern "C" {
    #[link_name = "SimAllocTagged"]
    fn svc_sim_alloc_tagged(tag: u32, n: i32) -> u32;
    #[link_name = "LoadAlloc"]
    fn svc_load_alloc(n: i32) -> u32;
}
#[link(wasm_import_module = "files")]
extern "C" {
    #[link_name = "LengthByName"]
    fn files_length_by_name(path: u32) -> i32;
    #[link_name = "ReadAt"]
    fn files_read_at(path: u32, buf: u32, from: i32, size: i32) -> u32;
    #[link_name = "FindFirst"]
    fn files_find_first(path: u32, fd: u32, state: i32, recursive: i32) -> i32;
    #[link_name = "FindNext"]
    fn files_find_next(h: i32, fd: u32) -> i32;
    #[link_name = "FindClose"]
    fn files_find_close(h: i32) -> i32;
}
#[link(wasm_import_module = "orders")]
extern "C" {
    #[link_name = "MissionTypeFromName"]
    fn orders_mission_type_from_name(text: u32) -> i32;
}
#[link(wasm_import_module = "features")]
extern "C" {
    #[link_name = "FindOrLoadFeatureType"]
    fn features_find_or_load(text: u32) -> i32;
}
#[link(wasm_import_module = "weapons")]
extern "C" {
    #[link_name = "FindWeaponByName"]
    fn weapons_find_by_name(text: u32) -> u32;
}
#[link(wasm_import_module = "scripts")]
extern "C" {
    #[link_name = "LoadScript"]
    fn scripts_load_script(ty: u32, path: u32) -> i32;
}

const G_LOADPCT: u32 = 232817;
const G_ENUMDIRTY: u32 = 82839;
const G_BITS: u32 = 82835;
const G_BLDCOUNT: u32 = 233927;
const G_BLDLISTS: u32 = 233931;
const G_PERPLAYER: u32 = 82767;
const G_POOL: u32 = 82769;
const G_HOT: u32 = 82783;
const G_HOTRADAR: u32 = 82787;
const G_FOCUS: u32 = 82799;
const G_AUTOFOLLOW: u32 = 82803;
const G_MAXUNITS: u32 = 229094;
const G_WEAPONS: u32 = 11507;
const S_CLASSES: u32 = 676;
const P_FIRST: u32 = 111;
const P_LAST: u32 = 113;
const P_INDEX8: u32 = 326;
const CAT_CAP: usize = 255;

static mut TXT: [u8; 132] = [0; 132];
static mut PATH: [u8; 300] = [0; 300];
static mut FD: [u8; 280] = [0; 280];
static mut REC: [u8; 585] = [0; 585];
static mut FRESH: [u8; 16] = [0; 16];
/// The sound category names: address and length of each, in the file's order.
static mut SC: [(u32, u32); 128] = [(0, 0); 128];
static mut SC_N: u32 = 0;
/// The table of category names: text address, length and the mask's block offset.
static mut CAT: [(u32, u32, u32); CAT_CAP] = [(0, 0, 0); CAT_CAP];
static mut CAT_N: u32 = 0;
/// The names of the download files.
static mut DL: [u32; 256] = [0; 256];

// ---------------------------------------------------------------- text

#[inline(always)]
unsafe fn sl(p: u32, n: u32) -> &'static [u8] {
    if n == 0 {
        return &[];
    }
    core::slice::from_raw_parts(p as *const u8, n as usize)
}
/// The NUL-terminated text at `p`, at most `max` bytes.
unsafe fn cs(p: u32, max: u32) -> &'static [u8] {
    let mut n = 0;
    while n < max && r8(p + n) != 0 {
        n += 1;
    }
    sl(p, n)
}
fn eqi(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && {
        let mut i = 0;
        while i < a.len() && lower(a[i]) == lower(b[i]) {
            i += 1;
        }
        i == a.len()
    }
}
#[inline(always)]
fn bl(c: u32) -> bool {
    c == 32 || c == 9 || c == 13 || c == 10
}
unsafe fn atoi(p: u32, n: u32) -> i32 {
    crate::atof::atoi(sl(p, n))
}
unsafe fn atof(p: u32, n: u32) -> f64 {
    crate::atof::atof(sl(p, n))
}
// ---------------------------------------------------------------- files

unsafe fn blank_comments(p: u32, n: u32) {
    let mut i = 0;
    while i < n {
        let c = r8(p + i + 1) | (r8(p + i) << 8);
        i += 1;
        if i < n && (c == 0x2f2f || c == 0x2f2a) {
            let s = i - 1;
            i += 1;
            while i < n && if c == 0x2f2f { r8(p + i) != 10 } else { !(r8(p + i - 1) == 42 && r8(p + i) == 47 && i > s + 2) } {
                i += 1;
            }
            if c == 0x2f2a {
                i = (i + 1).min(n);
            }
            core::ptr::write_bytes((p + s) as *mut u8, 32, (i - s) as usize);
        }
    }
}

/// `dir` + `name` up to its last `.` + the decimal `num` (none when `!0`) + `ext`, NUL-ended, in PATH.
unsafe fn bp(dir: &[u8], name: &[u8], num: u32, ext: &[u8]) -> u32 {
    bpx(dir, name, num, ext, true)
}
/// `dir`, `name` (cut at its last `.` when `cut`), the decimal `num` (none when `!0`) and `ext`, in `PATH`.
#[inline(never)]
#[allow(clippy::while_immutable_condition)] unsafe fn bpx(dir: &[u8], name: &[u8], num: u32, ext: &[u8], cut: bool) -> u32 {
    let mut stem = name.len();
    let mut i = 0;
    while cut && i < name.len() {
        if *name.as_ptr().add(i) == b'.' {
            stem = i;
        }
        i += 1;
    }
    let mut d = [0u8; 10];
    let mut l = 10;
    let mut v = num;
    while num != !0 {
        l -= 1;
        *d.as_mut_ptr().add(l) = 48 + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let mut n = 0;
    let parts = [(dir.as_ptr(), dir.len()), (name.as_ptr(), stem), (d.as_ptr().add(l), 10 - l), (ext.as_ptr(), ext.len())];
    for (p, len) in parts {
        let k = len.min(298 - n);
        core::ptr::copy_nonoverlapping(p, PATH.as_mut_ptr().add(n), k);
        n += k;
    }
    *PATH.as_mut_ptr().add(n) = 0;
    PATH.as_ptr() as u32
}

/// The file at the path, whole, in a new buffer of the load region: its range, none when it is missing or empty.
unsafe fn read_file(path: u32) -> R {
    let n = files_length_by_name(path);
    if n > 0 {
        let b = svc_load_alloc(n + 1);
        if b != 0 && files_read_at(path, b, 0, n) != 0 {
            return mk(b, b + n as u32);
        }
    }
    NOR
}
/// A TDF file as a body: its comments blanked, none when it is missing or empty.
unsafe fn read_tdf(path: u32) -> R {
    let f = read_file(path);
    blank_comments(f.a(), f.n());
    f
}

// ---------------------------------------------------------------- the TDF reading

/// A range of bytes, from and up to, packed in one number: the TDF reading's values; 0 is none.
#[derive(Clone, Copy)]
struct R(u64);
impl R {
    #[inline(always)]
    fn a(self) -> u32 {
        self.0 as u32
    }
    #[inline(always)]
    fn b(self) -> u32 {
        (self.0 >> 32) as u32
    }
    #[inline(always)]
    fn n(self) -> u32 {
        self.b().wrapping_sub(self.a())
    }
}
#[inline(always)]
fn mk(a: u32, b: u32) -> R {
    R(a as u64 | (b as u64) << 32)
}
const NOR: R = R(0);
/// The name and the value of the item `item` found last.
static mut DEPTH: u32 = 0;
static mut INAME: R = NOR;
static mut IVAL: R = NOR;

unsafe fn trim(a: u32, b: u32) -> R {
    let (mut a, mut b) = (a, b);
    while a < b && bl(r8(a)) {
        a += 1;
    }
    while b > a && bl(r8(b - 1)) {
        b -= 1;
    }
    mk(a, b)
}
/// The next item of the body at `*pos` up to `end`: 0 at the end of the body, 1 a field, 2 a section; INAME is its name
/// and IVAL its value (a field's text, a section's body).
unsafe fn item(pos: &mut u32, end: u32) -> u32 {
    let p = scan(*pos, end, 0);
    *pos = end;
    if p >= end {
        return 0;
    }
    if r8(p) == 125 {
        *pos = p + 1;
        return 0;
    }
    let sect = r8(p) == 91;
    let q = scan(p + sect as u32, end, if sect { 93 } else { 61 });
    let name = trim(p + sect as u32, q);
    let q = q + 1;
    if sect {
        let q = scan(q, end, 0);
        if q >= end || r8(q) != 123 || DEPTH >= 24 {
            return 0;
        }
        let q = q + 1;
        let mut r = q;
        DEPTH += 1;
        while item(&mut r, end) != 0 {}
        DEPTH -= 1;
        *pos = r;
        INAME = name;
        IVAL = mk(q, if r > q && r8(r - 1) == 125 { r - 1 } else { r });
        return 2;
    }
    let e = scan(q, end, 59);
    if e >= end {
        return 0;
    }
    *pos = e + 1;
    INAME = name;
    IVAL = trim(q, e);
    1
}
/// The first position from `p` up to `end` that holds the byte `c` (any non-blank when `c` is 0).
#[inline(never)]
unsafe fn scan(mut p: u32, end: u32, c: u32) -> u32 {
    while p < end && if c == 0 { bl(r8(p)) } else { r8(p) != c } {
        p += 1;
    }
    p
}
/// The value of the last (or, for a section, the first) item of kind `kind` of `s` named `key`; none when there is no such.
unsafe fn find(s: R, kind: u32, key: &[u8]) -> R {
    let mut p = s.a();
    let mut r = NOR;
    loop {
        let k = item(&mut p, s.b());
        if k == 0 {
            return r;
        }
        if k == kind && eqi(txt(INAME), key) {
            r = IVAL;
            if kind == 2 {
                return r;
            }
        }
    }
}
/// The fields of the section `index` was last given, in order, while `IDX_OF` is that section: name and value.
static mut IDX: [(R, R); 256] = [(NOR, NOR); 256];
static mut IDX_N: usize = 0;
static mut IDX_OF: R = NOR;

/// Lists the fields of `s` for `fld`, which without the list reads the whole section for each key. A section with more
/// fields than the list holds has none. `IDX_OF` must be `NOR` again before the text's memory can hold another text.
#[inline(never)]
unsafe fn index(s: R) {
    IDX_OF = NOR;
    IDX_N = 0;
    let mut p = s.a();
    loop {
        match item(&mut p, s.b()) {
            0 => break,
            1 if IDX_N == 256 => return,
            1 => {
                *IDX.as_mut_ptr().add(IDX_N) = (INAME, IVAL);
                IDX_N += 1;
            }
            _ => {}
        }
    }
    IDX_OF = s;
}
/// The value of the last field of `s` named `key`; none when there is no such.
#[inline(never)]
unsafe fn fld(s: R, key: &[u8]) -> R {
    if s.a() == 0 || s.0 != IDX_OF.0 {
        return find(s, 1, key);
    }
    let mut i = IDX_N;
    while i != 0 {
        i -= 1;
        let (name, value) = *IDX.as_ptr().add(i);
        if name.n() as usize == key.len() && eqi(txt(name), key) {
            return value;
        }
    }
    NOR
}
unsafe fn sec(s: R, key: &[u8]) -> R {
    find(s, 2, key)
}
unsafe fn geti(s: R, key: &[u8], d: i32) -> i32 {
    let v = fld(s, key);
    if v.a() == 0 {
        d
    } else {
        atoi(v.a(), v.n())
    }
}
/// *text*(`key`, `max`): the value cut to `max` - 1 bytes, none when the field is not there.
unsafe fn gett(s: R, key: &[u8], max: u32) -> R {
    let v = fld(s, key);
    mk(v.a(), v.a() + v.n().min(max - 1))
}
/// A copy that does nothing for 0 bytes (an absent field has no address).
unsafe fn cpy(dst: *mut u8, src: *const u8, n: usize) {
    if n != 0 {
        core::ptr::copy(src, dst, n);
    }
}
/// A text as a C string in TXT (at most 131 bytes).
#[inline(never)]
unsafe fn cz(t: R) -> u32 {
    let n = t.n().min(131);
    cpy(TXT.as_mut_ptr(), t.a() as *const u8, n as usize);
    TXT[n as usize] = 0;
    TXT.as_ptr() as u32
}
/// A text into a record's text field of `max` bytes, the rest zero.
#[inline(never)]
unsafe fn put_text(dst: u32, max: u32, t: R) {
    core::ptr::write_bytes(dst as *mut u8, 0, max as usize);
    cpy(dst as *mut u8, t.a() as *const u8, t.n().min(max - 1) as usize);
}
unsafe fn txt(t: R) -> &'static [u8] {
    sl(t.a(), t.n())
}

// ---------------------------------------------------------------- the categories

unsafe fn mask_of(t: &[u8]) -> u32 {
    let mut i = 0;
    while i < CAT_N as usize {
        let e = *CAT.as_ptr().add(i);
        if eqi(sl(e.0, e.1), t) {
            return e.2;
        }
        i += 1;
    }
    if CAT_N as usize >= CAT_CAP {
        return 0;
    }
    let m = of(svc_sim_alloc_tagged(b"CATEGORY MASK\0".as_ptr() as u32, 64));
    *CAT.as_mut_ptr().add(CAT_N as usize) = (t.as_ptr() as u32, t.len() as u32, m);
    CAT_N += 1;
    m
}
unsafe fn add_to(t: &[u8], id: u32) {
    let m = ad(mask_of(t));
    if m == 0 || id >= 512 {
        return;
    }
    let m = m + 4 * (id >> 5);
    w32(m, r32(m) | (1 << (id & 31)));
}

// ---------------------------------------------------------------- a movement class

unsafe fn class_read(c: u32, s: R) {
    w16(c + 4, geti(s, b"FootPrintX", 0) as u32);
    w16(c + 6, geti(s, b"FootPrintZ", 0) as u32);
    w16(c + 8, geti(s, b"maxwaterdepth", r16s(c + 8)) as u32);
    w16(c + 10, geti(s, b"minwaterdepth", r16s(c + 10)) as u32);
    let ms = geti(s, b"maxslope", r8(c + 12) as i32) as u8 as u32;
    w8(c + 12, ms);
    w8(c + 13, geti(s, b"badslope", (ms / 2) as i32) as u32);
    let ws = geti(s, b"maxwaterslope", r8(c + 14) as i32) as u8 as u32;
    w8(c + 14, ws);
    w8(c + 15, geti(s, b"badwaterslope", (ws / 2) as i32) as u32);
    if r8(c + 12) > r8(c + 14) {
        w8(c + 12, r8(c + 14));
    }
    if r8(c + 13) > r8(c + 12) {
        w8(c + 13, r8(c + 12));
    }
    if r8(c + 15) > r8(c + 14) {
        w8(c + 15, r8(c + 14));
    }
}

// ---------------------------------------------------------------- a model

unsafe fn face_height(n: u32, f: u32) -> i32 {
    let c = r32(f + 4) as i32;
    if c <= 0 {
        return 0;
    }
    let (ix, vs) = (r32(f + 12), r32(n + 36));
    let mut s: i32 = 0;
    let mut i = 0;
    while i < c as u32 {
        s = s.wrapping_add(r32(vs + 12 * r16(ix + 2 * i) + 4) as i32);
        i += 1;
    }
    s.wrapping_div(c)
}
#[inline(never)]
unsafe fn swap_faces(a: u32, b: u32) {
    let t = REC.as_mut_ptr();
    core::ptr::copy(a as *const u8, t, 32);
    core::ptr::copy(b as *const u8, a as *mut u8, 32);
    core::ptr::copy(t as *const u8, b as *mut u8, 32);
}
/// Makes the words at `a` + `from` to `a` + `to` (every 4 bytes) addresses of the file at `b`: those at `always` whatever
/// they hold, the others when they are not 0.
unsafe fn rel(a: u32, from: u32, to: u32, always: &[u32], b: u32) {
    let mut o = from;
    while o <= to {
        let v = r32(a + o);
        if v != 0 || always.contains(&o) {
            w32(a + o, b.wrapping_add(v));
        }
        o += 4;
    }
}
/// Whether `cnt` records of `sz` bytes at the file offset `o` lie within the `len` bytes of the file.
fn within(len: u32, o: u32, cnt: i32, sz: u32) -> bool {
    cnt >= 0 && o as u64 + cnt as u64 * sz as u64 <= len as u64
}
static mut CLAIM: [(u32, u32); 512] = [(0, 0); 512];
static mut CLAIM_N: usize = 0;
/// Records the file bytes `a..z` as relocated by `make_model`; false when they overlap bytes recorded before (a node or a
/// face list reached twice would be relocated twice) or the record is full.
unsafe fn claim(a: u32, z: u32) -> bool {
    let mut i = 0;
    while i < CLAIM_N {
        let e = *CLAIM.as_ptr().add(i);
        if a < e.1 && e.0 < z {
            return false;
        }
        i += 1;
    }
    if CLAIM_N == 512 {
        return false;
    }
    *CLAIM.as_mut_ptr().add(CLAIM_N) = (a, z);
    CLAIM_N += 1;
    true
}
/// Whether the node at the file offset `o` of the file at `b` (`len` bytes), its siblings and its children keep to the file
/// (the nodes, their vertices, faces and index lists, the face a node names as first) and to a depth the stack bears;
/// `left` bounds the nodes visited.
unsafe fn model_ok(b: u32, len: u32, mut o: u32, depth: u32, left: &mut u32) -> bool {
    loop {
        if depth > 16 || *left == 0 || !within(len, o, 1, 52) {
            return false;
        }
        *left -= 1;
        if !claim(o, o + 52) {
            return false;
        }
        let n = b + o;
        let (vc, fc, first) = (r32(n + 4) as i32, r32(n + 8) as i32, r32(n + 12) as i32);
        let (vs, fs) = (r32(n + 36), r32(n + 40));
        if !within(len, vs, vc, 12) || !within(len, fs, fc, 32) || (first != -1 && fc > 0 && (first < 0 || first >= fc)) {
            return false;
        }
        if fc > 0 && !claim(fs, fs + 32 * fc as u32) {
            return false;
        }
        let mut i = 0;
        while i < fc as u32 {
            let f = b + fs + 32 * i;
            let (c, ix) = (r32(f + 4) as i32, r32(f + 12));
            if c > 0 {
                if !within(len, ix, c, 2) {
                    return false;
                }
                let mut k = 0;
                while k < c as u32 {
                    if r16(b + ix + 2 * k) as i32 >= vc {
                        return false;
                    }
                    k += 1;
                }
            }
            i += 1;
        }
        let (sib, ch) = (r32(n + 44), r32(n + 48));
        if ch != 0 && !model_ok(b, len, ch, depth + 1, left) {
            return false;
        }
        if sib == 0 {
            return true;
        }
        o = sib;
    }
}
/// Relocates, sorts and mirrors the node `n` of the file at `b`, its siblings and its children.
unsafe fn make_model(mut n: u32, b: u32) {
    loop {
        let (sib, ch) = (r32(n + 44), r32(n + 48));
        rel(n, 28, 48, &[36, 40], b);
        let (fc, fs) = (r32(n + 8) as i32, r32(n + 40));
        let mut i = 0;
        while i < fc {
            rel(fs + 32 * i as u32, 8, 16, &[12], b);
            i += 1;
        }
        let first = r32(n + 12) as i32;
        if first != -1 && fc > 0 {
            swap_faces(fs, fs + 32 * first as u32);
            w32(n + 12, 0);
        }
        loop {
            let mut sw = false;
            let mut i = 1;
            while i < fc - 1 {
                let (f, g) = (fs + 32 * i as u32, fs + 32 * (i as u32 + 1));
                if face_height(n, f) > face_height(n, g) {
                    swap_faces(f, g);
                    sw = true;
                }
                i += 1;
            }
            if !sw {
                break;
            }
        }
        let (vc, vs) = (r32(n + 4) as i32, r32(n + 36));
        let mut i = 0;
        while i < vc {
            let v = vs + 12 * i as u32;
            w32(v, r32(v).wrapping_neg());
            w32(v + 8, r32(v + 8).wrapping_neg());
            i += 1;
        }
        w32(n + 16, r32(n + 16).wrapping_neg());
        w32(n + 24, r32(n + 24).wrapping_neg());
        if ch != 0 {
            make_model(b.wrapping_add(ch), b);
        }
        if sib == 0 {
            return;
        }
        n = b.wrapping_add(sib);
    }
}
unsafe fn model_height(mut n: u32) -> i32 {
    let mut m: i32 = 0;
    loop {
        let by = r32(n + 20) as i32;
        let (vc, vs) = (r32(n + 4) as i32, r32(n + 36));
        let mut i = 0;
        while i < vc {
            let y = (r32(vs + 12 * i as u32 + 4) as i32).wrapping_add(by);
            if y > m {
                m = y;
            }
            i += 1;
        }
        let ch = r32(n + 48);
        if ch != 0 {
            let h = model_height(ch).wrapping_add(by);
            if h > m {
                m = h;
            }
        }
        n = r32(n + 44);
        if n == 0 {
            return m;
        }
    }
}

// ---------------------------------------------------------------- the FBI rules

include!("fbi_tab.rs");
static YARD: [u8; 10] = *b".focOwCyYG";
static YARD_CODE: [u8; 10] = [0, 0x6f, 0x2f, 0x2d, 0x2b, 0x37, 0x35, 0x29, 0x31, 0x8f];
static WKEYS: [&[u8]; 5] = [b"Weapon1", b"Weapon2", b"Weapon3", b"explodeas", b"selfdestructas"];

unsafe fn bits(f: u32, at: u32, w: u32, v: i32) -> u32 {
    let m = ((1u32 << w) - 1) << at;
    (f & !m) | (((v as u32) << at) & m)
}

#[inline(never)]
unsafe fn fbi(d: u32, id: u32, s: R) {
    put_text(d + 32, 32, gett(s, b"unitname", 32));
    put_text(d, 32, gett(s, b"name", 32));
    put_text(d + 64, 64, gett(s, b"description", 64));
    w8(d + 560, orders_mission_type_from_name(cz(gett(s, b"defaultmissiontype", 100))) as u32);
    let mut k = 0;
    for key in [&b"wpri_badTargetCategory"[..], b"wsec_badTargetCategory", b"wspe_badTargetCategory", b"noChaseCategory"] {
        let t = gett(s, key, 100);
        let m = mask_of(if t.a() == 0 { b"none" } else { txt(t) });
        w32(d + if k < 3 { 561 + 4 * k } else { 573 }, m);
        k += 1;
    }
    let t = gett(s, b"objectname", 32);
    put_text(d + 128, 32, if t.a() == 0 { gett(s, b"unitname", 32) } else { t });
    let mut f1 = r32(d + D_FLAGS1);
    let mut f2 = r32(d + D_FLAGS2);
    let mut p = FBI_T.as_ptr() as u32;
    while r8(p) != 0 {
        let (kind, o) = (r8(p), r16(p + 1));
        let mut q = p + 3;
        while r8(q) != 0 {
            q += 1;
        }
        let key = sl(p + 3, q - p - 3);
        p = q + 1;
        let off = d + o;
        match kind {
            49 => w8(off, geti(s, key, 0) as u32),
            50 => w16(off, geti(s, key, 0) as u32),
            52 => w32(off, geti(s, key, 0) as u32),
            102 => w32(off, (geti(s, key, 0) as f32).to_bits()),
            100 => {
                let v = fld(s, key);
                w32(off, (atof(v.a(), v.n()) as f32).to_bits())
            }
            99 => w32(off, (geti(s, key, geti(s, b"cloakcost", 0)) as f32).to_bits()),
            70 | 83 => f1 = bits(f1, o & 255, o >> 8, geti(s, key, if kind == 83 { 2 } else { 0 })),
            71 => f2 = bits(f2, o & 255, o >> 8, geti(s, key, 0)),
            _ => {
                let v = fld(s, key);
                w32(
                    off,
                    if v.a() != 0 {
                        ftol(atof(v.a(), v.n()) * 65536.0) as u32
                    } else if kind == 98 {
                        0x10000
                    } else if kind == 109 {
                        r32(d + D_MAXVEL).wrapping_mul(2)
                    } else {
                        0
                    },
                );
            }
        }
    }
    f2 = bits(f2, 13, 1, (geti(s, b"cloakcost", 0) > 0) as i32);
    f2 = bits(f2, 20, 3, geti(s, b"selfdestructcountdown", 5));
    // the categories: the words, the extra words a text of two or more words can have, then ALL
    let cat = gett(s, b"category", 100);
    let n = cat.n();
    let (mut s1, mut k, mut p) = (0, 0, 0);
    while p < n {
        while p < n && bl(r8(cat.a() + p)) {
            p += 1;
        }
        let a = p;
        while p < n && !bl(r8(cat.a() + p)) {
            p += 1;
        }
        if p > a {
            k = a - s1;
            s1 = a;
            add_to(sl(cat.a() + a, p - a), id);
        }
    }
    p = s1 + k;
    while k != 0 && p < n {
        add_to(sl(cat.a() + p, n - p), id);
        p += k;
    }
    add_to(b"ALL", id);
    // the sound category
    let t = gett(s, b"soundcategory", 100);
    let mut sc = atoi(t.a(), t.n());
    let mut j = 0;
    while t.a() != 0 && j < SC_N as usize {
        let e = *SC.as_ptr().add(j);
        if eqi(sl(e.0, e.1), txt(t)) {
            sc = j as i32;
            break;
        }
        j += 1;
    }
    w16(d + 526, sc as u32);
    let t = gett(s, b"corpse", 100);
    w16(d + D_CORPSE, if t.a() != 0 { features_find_or_load(cz(t)) as u32 } else { 0xffff });
    // the movement class
    w32(d + 438, 0);
    let t = gett(s, b"movementclass", 100);
    let mut c = 0;
    let mut i = 0;
    while t.a() != 0 && i < 32 {
        let cc = sim() + S_CLASSES + 16 * i;
        if r32(cc) != 0 && eqi(cs(r32(cc), 100), txt(t)) {
            w32(d + 438, of(cc));
            c = cc;
            break;
        }
        i += 1;
    }
    if c == 0 {
        c = FRESH.as_ptr() as u32;
        core::ptr::write_bytes(c as *mut u8, 0, 8);
        w16(c + 8, 10000);
        w16(c + 10, -10000i32 as u32);
        w32(c + 12, 0xffffffff);
        class_read(c, s);
    }
    let (fx, fz) = (r16s(c + 4), r16s(c + 6));
    w16(d + 330, fx as u32);
    w16(d + 332, fz as u32);
    w16(d + D_MAXWATER, r16(c + 8));
    w16(d + D_MINWATER, r16(c + 10));
    w8(d + 552, r8(c + 12));
    w8(d + 553, r8(c + 14));
    let mv = r32(d + D_MAXVEL) as i32 as i64;
    w32(d + 406, ((mv * 65536) / ((r8(c + 12) as i64 + 1) * 65536)) as u32);
    // the weapons
    let def = of(game() + G_WEAPONS);
    let mut all = true;
    let mut i = 0;
    for key in WKEYS.iter() {
        let mut o = of(weapons_find_by_name(cz(gett(s, key, 128))));
        if o == 0 {
            o = def;
        }
        w32(d + if i < 3 { 494 + 4 * i } else { 544 + 4 * (i - 3) }, o);
        if i < 3 && o != def {
            all = false;
        }
        i += 1;
    }
    f1 = bits(f1, 16, 1, (!all) as i32);
    // the yard map
    w32(d + 334, 0);
    if r8(d + 559) == 0 {
        let y = txt(gett(s, b"YardMap", 1024));
        let cells = (fx * fz).max(0) as u32;
        let ym = svc_sim_alloc_tagged(b"BUILDING YARD\0".as_ptr() as u32, cells as i32);
        w32(d + 334, of(ym));
        let mut cur = 0;
        let mut i = 0;
        while ym != 0 && i < cells && !y.is_empty() {
            let mut code = 0;
            while cur < y.len() {
                let mut k = 0;
                while k < 10 && YARD[k] != y[cur] {
                    k += 1;
                }
                code = YARD_CODE[k.min(9)];
                if k < 10 || cur == y.len() - 1 {
                    break;
                }
                cur += 1;
            }
            w8(ym + i, code as u32);
            if cur < y.len() - 1 {
                cur += 1;
            }
            i += 1;
        }
    }
    // the model's size
    let (fx, fz) = (fx as i32, fz as i32);
    let ex = fx.wrapping_mul(0x100000) / 2;
    let ez = fz.wrapping_mul(0x100000) / 2;
    let (nx, nz) = (fx.wrapping_mul(-0x100000) / 2, fz.wrapping_mul(-0x100000) / 2);
    w32(d + 350, nx as u32);
    w32(d + 358, nz as u32);
    w32(d + 362, ex as u32);
    w32(d + 370, ez as u32);
    let sx = ex.wrapping_sub(nx);
    let sz = ez.wrapping_sub(nz);
    w32(d + 374, sx as u32);
    w32(d + 382, sz as u32);
    w32(d + 378, r32(d + 366).wrapping_sub(r32(d + 354)));
    w32(d + 386, sz.wrapping_add(sx).wrapping_div(3) as u32);
    if f2 & 0x2000 != 0 && r16(d + 520) == 0 {
        w16(d + 520, 80);
    }
    w32(d + D_FLAGS1, f1);
    w32(d + D_FLAGS2, f2);
}

// ---------------------------------------------------------------- the custom keys

/// The mod region's header word `unitCustomKeys`.
#[cfg(feature = "mods")]
const UNIT_CUSTOM_KEYS: u32 = 48;

/// The keys of the FBI rules besides FBI_T's, the class reading's included (specs/units.md, "The custom keys").
#[cfg(feature = "mods")]
static KNOWN: [&[u8]; 28] = [
    b"unitname",
    b"name",
    b"description",
    b"defaultmissiontype",
    b"wpri_badTargetCategory",
    b"wsec_badTargetCategory",
    b"wspe_badTargetCategory",
    b"noChaseCategory",
    b"objectname",
    b"selfdestructcountdown",
    b"category",
    b"soundcategory",
    b"corpse",
    b"movementclass",
    b"Weapon1",
    b"Weapon2",
    b"Weapon3",
    b"explodeas",
    b"selfdestructas",
    b"YardMap",
    b"FootPrintX",
    b"FootPrintZ",
    b"maxwaterdepth",
    b"minwaterdepth",
    b"maxslope",
    b"badslope",
    b"maxwaterslope",
    b"badwaterslope",
];

#[cfg(feature = "mods")]
unsafe fn known(key: &[u8]) -> bool {
    if KNOWN.iter().any(|k| eqi(k, key)) {
        return true;
    }
    let mut p = FBI_T.as_ptr() as u32;
    while r8(p) != 0 {
        let mut q = p + 3;
        while r8(q) != 0 {
            q += 1;
        }
        if eqi(sl(p + 3, q - p - 3), key) {
            return true;
        }
        p = q + 1;
    }
    false
}

/// Calls `f` once for each custom key of the section `s`, with the name and value of the last field of that name.
#[cfg(feature = "mods")]
unsafe fn each_custom_key(s: R, mut f: impl FnMut(&[u8], &[u8])) {
    let mut p = s.a();
    loop {
        let k = item(&mut p, s.b());
        if k == 0 {
            return;
        }
        if k != 1 || known(txt(INAME)) {
            continue;
        }
        let (name, value) = (INAME, IVAL);
        let mut q = p;
        let mut last = true;
        loop {
            let k = item(&mut q, s.b());
            if k == 0 {
                break;
            }
            if k == 1 && eqi(txt(INAME), txt(name)) {
                last = false;
                break;
            }
        }
        if last {
            f(txt(name), txt(value));
        }
    }
}

/// The custom-key list of the section `s`: its address in the area, 0 when it has no custom key.
#[cfg(feature = "mods")]
unsafe fn custom_keys(a: crate::ckeys::Area, s: R) -> u32 {
    let mut n = 0;
    each_custom_key(s, |_, _| n += 1);
    if n == 0 {
        return 0;
    }
    let l = a.list(n);
    each_custom_key(s, |k, v| a.add(l, k, v));
    l
}

// ---------------------------------------------------------------- the slots

#[no_mangle]
pub unsafe extern "C" fn InitUnitCategories() {
    CAT_N = 0;
}

#[no_mangle]
pub unsafe extern "C" fn LoadUnitTypes() {
    let g = game();
    // 1. the movement classes
    let f = read_tdf(b"gamedata\\moveinfo.TDF\0".as_ptr() as u32);
    let mut i = 0;
    while i < 32 {
        let s = sec(f, cs(bp(b"CLASS", b"", i, b""), 20));
        if s.a() != 0 {
            let c = sim() + S_CLASSES + 16 * i;
            let t = gett(s, b"name", 100);
            let b = svc_load_alloc(104);
            cpy(b as *mut u8, t.a() as *const u8, t.n() as usize);
            w32(c, b);
            class_read(c, s);
        }
        i += 1;
    }
    // 2. filter, sort and number
    let mut cnt = r32(g + G_DEFCOUNT);
    let mut w = 1;
    let mut u = 1;
    while u < cnt {
        if r32(def_at(u) + D_FLAGS1) & 0x800000 != 0 {
            core::ptr::copy(def_at(u) as *const u8, def_at(w) as *mut u8, D_SIZE as usize);
            w += 1;
        }
        u += 1;
    }
    cnt = w;
    w32(g + G_DEFCOUNT, cnt);
    let rec = REC.as_mut_ptr();
    let mut i = 2;
    while i < cnt {
        core::ptr::copy(def_at(i) as *const u8, rec, D_SIZE as usize);
        let mut j = i;
        while j > 1 && strcmpi(def_at(j - 1) + D_NAME, rec as u32 + D_NAME, 32) > 0 {
            core::ptr::copy(def_at(j - 1) as *const u8, def_at(j) as *mut u8, D_SIZE as usize);
            j -= 1;
        }
        core::ptr::copy(rec as *const u8, def_at(j) as *mut u8, D_SIZE as usize);
        i += 1;
    }
    w32(g + G_BITS, 32 - cnt.leading_zeros());
    #[cfg(feature = "mods")]
    let ck = crate::ckeys::area().map(|a| (a, a.table(UNIT_CUSTOM_KEYS, cnt)));
    // 3. the sound categories
    SC_N = 0;
    let f = read_tdf(b"gamedata\\sound.TDF\0".as_ptr() as u32);
    let mut p = f.a();
    loop {
        let k = item(&mut p, f.b());
        if k == 0 || SC_N >= 128 {
            break;
        }
        if k == 2 {
            *SC.as_mut_ptr().add(SC_N as usize) = (INAME.a(), INAME.n().min(63));
            SC_N += 1;
        }
    }
    // 4. the model table
    let mt = svc_sim_alloc_tagged(b"MODEL PTRS\0".as_ptr() as u32, 4 * cnt as i32);
    w32(g + G_TYPES, of(mt));
    // 5. the types
    let mut u = 1;
    while u < cnt {
        let d = def_at(u);
        w8(g + G_LOADPCT, (u * 100) / cnt);
        w16(d + D_ID, u);
        let f = read_tdf(bp(b"units\\", cs(d + D_NAME, 32), !0, b".FBI"));
        let s = sec(f, b"UNITINFO");
        if s.a() != 0 {
            index(s);
            fbi(d, u, s);
            IDX_OF = NOR;
            #[cfg(feature = "mods")]
            if let Some((a, t)) = ck {
                a.set(t, u, custom_keys(a, s));
            }
        }
        let f = read_file(bp(b"objects3d\\", cs(d + 128, 31), !0, b".3DO"));
        let mut left = f.n() / 52 + 1;
        CLAIM_N = 0;
        if f.a() != 0 && model_ok(f.a(), f.n(), 0, 0, &mut left) {
            make_model(f.a(), f.a());
            w32(mt + 4 * u, f.a());
            let h = model_height(f.a()) as u32;
            w32(d + 354, 0);
            w32(d + 366, h);
            w32(d + 378, h);
        }
        let uname = cs(d + D_NAME, 32);
        let gui0 = files_length_by_name(bp(b"guis\\", uname, 0, b".GUI")) != 0;
        w32(d + D_FLAGS1, bits(r32(d + D_FLAGS1), 31, 1, gui0 as i32));
        let mut n = 1;
        while files_length_by_name(bp(b"guis\\", uname, n, b".GUI")) != 0 {
            n += 1;
        }
        w8(d + 558, if n > 1 { n } else { gui0 as u32 });
        scripts_load_script(d, bp(b"scripts\\", uname, !0, b".COB"));
        u += 1;
    }
    // 6. what builders build
    let cb = sec(read_tdf(b"gamedata\\sidedata.TDF\0".as_ptr() as u32), b"CANBUILD");
    let mut u = 1;
    while u < cnt {
        let d = def_at(u);
        w32(d + 338, 0);
        w32(d + 342, 0);
        if r32(d + D_FLAGS1) & 0x40 != 0 {
            let s = sec(cb, cs(d + D_NAME, 32));
            let p = svc_sim_alloc_tagged(bpx(b"CANBUILD ", cs(d + D_NAME, 32), !0, b"", false), 60);
            w32(d + 342, of(p));
            let mut n = 0;
            let mut k = 1;
            while p != 0 && s.a() != 0 && n < 30 {
                let t = gett(s, cs(bp(b"canbuild", b"", k, b""), 20), 32);
                if t.a() == 0 {
                    break;
                }
                let id = find_type(cz(t));
                if id != 0 {
                    w16(p + 2 * n, id);
                    n += 1;
                }
                k += 1;
            }
            w32(d + 338, n);
        }
        u += 1;
    }
    w8(g + G_LOADPCT, 100);
    w32(g + G_ENUMDIRTY, 1);
}

#[no_mangle]
#[allow(clippy::while_immutable_condition)] pub unsafe extern "C" fn LoadDownloadMenus() {
    let g = game();
    let fd = FD.as_ptr() as u32;
    let mut n = 0u32;
    let h = files_find_first(b"download\\*.TDF\0".as_ptr() as u32, fd, -1, 1);
    while h != -1 {
        let nm = cs(fd + 20, 259);
        if nm != b"." && nm != b".." && n < 256 {
            let b = svc_load_alloc(nm.len() as i32 + 1);
            core::ptr::copy(nm.as_ptr(), b as *mut u8, nm.len());
            *DL.as_mut_ptr().add(n as usize) = b;
            n += 1;
        }
        if files_find_next(h, fd) == -1 {
            files_find_close(h);
            break;
        }
    }
    let lists = svc_sim_alloc_tagged(b"DOWNLOADMENU\0".as_ptr() as u32, 189 * n as i32);
    w32(g + G_BLDCOUNT, n);
    w32(g + G_BLDLISTS, of(lists));
    // each list of each file, then the page counts, the download flag and what builders also build, which the entries
    // of one list give without the others
    let mut i = 0;
    while i < n {
        let l = lists + 189 * i;
        let f = read_tdf(bp(b"download\\", cs(*DL.as_ptr().add(i as usize), 259), !0, b".TDF"));
        let mut p = f.a();
        let mut j = 0;
        loop {
            let k = item(&mut p, f.b());
            if k == 0 {
                break;
            }
            if k == 2 && j < 5 {
                let s = IVAL;
                w32(l, j + 1);
                let t = gett(s, b"UNITMENU", 32);
                let ty = if t.a() != 0 { find_type(cz(t)) } else { 0 };
                if ty != 0 {
                    let e = l + 4 + 37 * j;
                    let (page, d) = (geti(s, b"MENU", 0) as u32 & 255, def_at(ty));
                    w16(e, ty);
                    w8(e + 2, page);
                    w8(e + 3, geti(s, b"BUTTON", 0) as u32);
                    put_text(e + 4, 33, gett(s, b"UNITNAME", 32));
                    if r8(d + 558) < page {
                        w8(d + 558, page);
                    }
                    let c = r32(d + 338);
                    if r32(d + D_IDS) != 0 && c <= 30 {
                        let id = find_type(e + 4);
                        if id != 0 {
                            if c < 30 {
                                w16(ad(r32(d + D_IDS)) + 2 * c, id);
                            }
                            w32(d + 338, c + 1);
                        }
                    }
                }
                j += 1;
            }
        }
        let t = find_type(l + 8);
        if t != 0 {
            w32(def_at(t) + D_FLAGS1, r32(def_at(t) + D_FLAGS1) | 0x20);
        }
        i += 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn AllocateUnitMemory() {
    let g = game();
    let mx = r16(g + G_MAXUNITS);
    w16(g + G_FOCUS, 0);
    w32(g + G_AUTOFOLLOW, r32(g + G_AUTOFOLLOW) & !2);
    w16(g + G_PERPLAYER, mx);
    let pool = (mx * 10 + 1) & 0xffff;
    w16(g + G_POOL, pool);
    let um = svc_sim_alloc_tagged(b"UNIT MEMORY\0".as_ptr() as u32, (pool * 280) as i32);
    w32(g + G_UNITS, of(um));
    let hot = svc_sim_alloc_tagged(b"HOT UNITS\0".as_ptr() as u32, (mx * 20) as i32);
    w32(g + G_HOT, of(hot));
    let hr = svc_sim_alloc_tagged(b"HOT RADAR UNITS\0".as_ptr() as u32, (mx * 100) as i32);
    w32(g + G_HOTRADAR, of(hr));
    w32(g + G_UNITSEND, of(um + 280 * (pool - 1)));
    let defs = r32(g + G_DEFS);
    let mut n = 0;
    while n < pool {
        let u = um + 280 * n;
        w16(u + U_ID, n);
        w32(u + U_DEF, defs);
        n += 1;
    }
    w8(um + U_PINDEX, 255);
    // the players in order
    let pl = g + G_PLAYERS;
    let mut l = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9u32];
    let before = |e: u32, q: u32| -> bool {
        if mission_get_game_type() == 3 {
            r32(pl + PLAYER_SIZE * e + P_ID) < r32(pl + PLAYER_SIZE * q + P_ID)
        } else {
            e < q
        }
    };
    let mut i = 1;
    while i < 10 {
        let lp = l.as_mut_ptr();
        let e = *lp.add(i);
        let mut j = i;
        if before(e, *lp) {
            j = 0;
        } else {
            while j > 0 && before(e, *lp.add(j - 1)) {
                j -= 1;
            }
        }
        let mut k = i;
        while k > j {
            *lp.add(k) = *lp.add(k - 1);
            k -= 1;
        }
        *lp.add(j) = e;
        i += 1;
    }
    let mut i = 0;
    while i < 10 {
        let p = pl + PLAYER_SIZE * *l.as_ptr().add(i);
        let c = mx * i as u32 + 1;
        w32(p + P_UBEGIN, of(um + 280 * c));
        w32(p + P_UEND, of(um + 280 * (c + mx - 1)));
        w16(p + P_FIRST, c);
        w16(p + P_LAST, c + mx - 1);
        let mut k = c;
        while k < c + mx && k < pool {
            let u = um + 280 * k;
            w32(u + U_PLAYER, of(p));
            w8(u + U_PINDEX, r8(p + P_INDEX8));
            w32(u + U_GROUP, 0xffffffff);
            k += 1;
        }
        i += 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn GetMovementLimits(out: u32, cap: i32) -> i32 {
    let mut n = 0;
    let mut i = 0;
    while i < 32 && n < cap {
        let c = sim() + S_CLASSES + 16 * i;
        if r32(c) != 0 {
            let o = out.wrapping_add(16 * n as u32);
            if !mem_ok(o, 16) {
                break;
            }
            w32(o, i);
            core::ptr::copy((c + 4) as *const u8, (o + 4) as *mut u8, 12);
            n += 1;
        }
        i += 1;
    }
    n
}

#[cfg(all(test, feature = "mods"))]
#[path = "load_tests.rs"]
mod tests;
