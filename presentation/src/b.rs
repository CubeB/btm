//! Chapter 4.B: the features, the fog of war, the sight test and the animation clock (4.B).

use crate::formats::*;
use crate::mem::*;
use crate::tdf::*;
use crate::view::*;
use crate::{c, defs, display, e, fs};

const CAP: usize = 4096; // features of the table
const HS: usize = 16384; // slots of the table's name hash
const RCAP: usize = 8192; // feature records
const RHS: usize = 32768; // slots of the records' name hash
/// The most tiles of the fog across and down.
const MAX_TW: usize = tiles_over(crate::screen::MAX_W - 128);
const MAX_TH: usize = tiles_over(crate::screen::MAX_H - 64);
type Masks = [u8; MAX_TW * MAX_TH];

/// The view's size divided by 32, plus 2 (4.B.6). The division rounds up: the last tile has no cells for its far corners, and must
/// stay outside a view that is not whole tiles too.
const fn tiles_over(view: i32) -> usize {
    ((view + 31) / 32 + 2) as usize
}

/// The fog's tiles across and down: 18 and 15 at 640 by 480.
fn tiles() -> (usize, usize) {
    (tiles_over(crate::screen::vw()), tiles_over(crate::screen::vh()))
}

/// The state of the chapter, at the start of its region.
#[repr(C)]
struct B {
    table: u32,
    count: u32,
    hash: u32,
    recs: u32,
    rec_count: u32,
    rec_hash: u32,
    shadows_off: u32,
    dither: u32,
    lo: Masks,
    hi: Masks,
    /// The masks are taken anew when this is set (a camera operation, 4.B.6 rules 3 and 4, or a death, rule 5).
    fog_dirty: u32,
    /// The `sight`, its length and the `sightOptions` of the last frame that drew the fog; 0 before the first.
    prev_grid: u32,
    prev_len: u32,
    prev_opts: u32,
    have_prev: u32,
    /// The viewer's unit numbers in the view of the last frame that drew the fog (a bit set over the ids).
    ids: [u8; UNIT_IDS / 8 + 1],
    /// The ends (ticks) of the live death's watching points, at most 20.
    watch: [i32; 20],
    watch_n: u32,
    /// The viewer each watching point was made for, and the viewer of the last frame that drew the fog.
    watch_for: [u8; 20],
    prev_viewer: u32,
    /// The largest footprint (x, z) of the table's definitions, not below 0, and the count of definitions it was found for
    /// (`footprint_max`); the count is 0 before it is found.
    fp_max: (i32, i32),
    fp_count: u32,
    /// What `rows_scan` found, and the frame, tick, view and row count it scanned (`rows_view` 0 before a scan): whether the rows
    /// are in map order, and the count of rows with `model` and `drawn` 1 (`ROWS_MODEL`; above `ROWS_MODEL_CAP` when they did not fit).
    rows_frame: i32,
    rows_tick: i32,
    rows_view: u32,
    rows_n: u32,
    rows_sorted: u32,
    rows_models: u32,
    /// The scanned rows are those kept by `rows_keep` (`rows_same`), and what was kept: the rows' count (their places are at
    /// `R_ROWS`; `u32::MAX` for none) and the map's size given.
    rows_same: u32,
    kept_n: u32,
    kept_map: (u32, u32),
}

#[inline(always)]
fn st() -> &'static mut B {
    unsafe { &mut *(R_B as *mut B) }
}

/// A definition of the feature table. `rec` holds the records of the entries named by the eight `seq*` keys
/// (seqname, shad, burn, burnshad, die, dieshad, reclamate, reclamateshad) in the file's GAF: 0 for none.
#[repr(C)]
struct Feat {
    name: u32,
    name_len: u32,
    nodes: u32,
    node: u32,
    fname: u32,
    fname_len: u32,
    obj: u32,
    obj_len: u32,
    rec: [u32; 8],
    fx: i16,
    fz: i16,
    height: u8,
    /// 1 animating, 2 animtrans, 4 shadtrans, 8 object (model feature)
    flags: u8,
    resolved: u8,
    pad: u8,
}

const SEQ_KEYS: [&[u8]; 8] = [
    b"seqname",
    b"seqnameshad",
    b"seqnameburn",
    b"seqnameburnshad",
    b"seqnamedie",
    b"seqnamedieshad",
    b"seqnamereclamate",
    b"seqnamereclamateshad",
];

impl Feat {
    unsafe fn name(&self) -> &'static [u8] {
        bytes(self.name as usize, self.name_len as usize)
    }
    unsafe fn fname(&self) -> &'static [u8] {
        bytes(self.fname as usize, self.fname_len as usize)
    }
}

#[inline(always)]
unsafe fn feat(i: usize) -> &'static mut Feat {
    &mut *((st().table as usize + i * core::mem::size_of::<Feat>()) as *mut Feat)
}

fn hash_ci(s: &[u8]) -> usize {
    let mut h: u32 = 2166136261;
    for &c in s {
        h = (h ^ lc(c) as u32).wrapping_mul(16777619);
    }
    (h ^ (h >> 15)) as usize
}

// ---------------------------------------------------------------------------------------------------------------------
// The feature records of `features\**\*.tdf`.

/// A record: name pointer, length, the file's nodes, the section's node.
#[inline(never)]
unsafe fn find_rec(name: &[u8]) -> Option<(usize, u32)> {
    let s = st();
    if s.rec_hash == 0 {
        return None;
    }
    let mask = RHS - 1;
    let mut k = hash_ci(name) & mask;
    loop {
        let v = r32(s.rec_hash as usize + k * 4) as usize;
        if v == 0 {
            return None;
        }
        let e = s.recs as usize + (v - 1) * 16;
        if eq_ci(bytes(r32(e) as usize, r32(e + 4) as usize), name) {
            return Some((r32(e + 8) as usize, r32(e + 12)));
        }
        k = (k + 1) & mask;
    }
}

#[inline(never)]
unsafe fn add_rec(name: &'static [u8], nodes: usize, node: u32) {
    let s = st();
    if s.rec_count as usize >= RCAP || find_rec(name).is_some() {
        return;
    }
    let mask = RHS - 1;
    let mut k = hash_ci(name) & mask;
    while r32(s.rec_hash as usize + k * 4) != 0 {
        k = (k + 1) & mask;
    }
    let e = s.recs as usize + s.rec_count as usize * 16;
    w32(e, name.as_ptr() as u32);
    w32(e + 4, name.len() as u32);
    w32(e + 8, nodes as u32);
    w32(e + 12, node);
    s.rec_count += 1;
    w32(s.rec_hash as usize + k * 4, s.rec_count);
}

/// Reads the `*.tdf` files of one directory (`dir` ends with a backslash or is empty after `features\`).
#[inline(never)]
unsafe fn scan_dir(dir: &[u8]) {
    let m = tmp_mark();
    let mut p = Sb::new();
    p.s(b"features\\").s(dir).s(b"*.tdf");
    let (arr, n) = fs::list(p.bytes());
    for i in 0..n {
        let mut b = Sb::new();
        b.s(b"features\\").s(dir).s(fs::list_name(arr, i));
        if let Some(t) = load_perm(b.bytes()) {
            let mut c = t.first(0);
            while c != 0 {
                if t.is_sec(c) && t.node(c).nlen != 0 {
                    add_rec(t.name(c), t.nodes, c);
                }
                c = t.next(c);
            }
        }
    }
    tmp_release(m);
}

unsafe fn load_records() {
    let s = st();
    s.recs = alloc(RCAP * 16) as u32;
    s.rec_hash = alloc(RHS * 4) as u32;
    scan_tree(b"", 0);
}

/// The records of `features\<dir>*.tdf`, then of every directory under it (`features/**/*.tdf`, 4.B.2).
#[inline(never)]
unsafe fn scan_tree(dir: &[u8], depth: usize) {
    scan_dir(dir);
    if depth >= 8 {
        return;
    }
    let m = tmp_mark();
    let mut pat = Sb::new();
    pat.s(b"features\\").s(dir).s(b"*");
    let (arr, n) = fs::list_dirs(pat.bytes());
    for i in 0..n {
        let mut d = Sb::new();
        d.s(dir).s(fs::list_name(arr, i)).s(b"\\");
        // the path lives in the temporary arena while the directory below it is walked
        let len = d.bytes().len();
        let keep = tmp_alloc(len + 1);
        copy(keep, d.ptr() as usize, len);
        w8(keep + len, 0);
        scan_tree(bytes(keep, len), depth + 1);
    }
    tmp_release(m);
}

// ---------------------------------------------------------------------------------------------------------------------
// The feature table (4.B.2).

/// Fills the definition from its record.
#[inline(never)]
unsafe fn fill(f: &mut Feat, name: &'static [u8]) {
    f.name = name.as_ptr() as u32;
    f.name_len = name.len() as u32;
    if let Some((nodes, node)) = find_rec(name) {
        let t = Tdf { nodes, n: 0 };
        f.nodes = nodes as u32;
        f.node = node;
        f.fx = t.int(node, b"footprintx") as i16;
        f.fz = t.int(node, b"footprintz") as i16;
        f.height = t.int(node, b"height") as u8;
        let mut fl = (t.int(node, b"animating") & 1) as u8;
        fl |= ((t.int(node, b"animtrans") & 1) as u8) << 1;
        fl |= ((t.int(node, b"shadtrans") & 1) as u8) << 2;
        if let Some(v) = t.get(node, b"object") {
            fl |= 8;
            f.obj = v.as_ptr() as u32;
            f.obj_len = v.len() as u32;
        }
        f.flags = fl;
        if let Some(v) = t.get(node, b"filename") {
            f.fname = v.as_ptr() as u32;
            f.fname_len = v.len() as u32;
        }
    }
}

/// Adds a feature; with `unique` only when no feature of that name (ignoring case) is in the table.
#[inline(never)]
unsafe fn push(name: &'static [u8], unique: bool) {
    let s = st();
    if s.count as usize >= CAP {
        return;
    }
    let mask = HS - 1;
    let mut k = hash_ci(name) & mask;
    let mut slot = usize::MAX;
    loop {
        let v = r32(s.hash as usize + k * 4) as usize;
        if v == 0 {
            slot = k;
            break;
        }
        if eq_ci(feat(v - 1).name(), name) {
            if unique {
                return;
            }
            break;
        }
        k = (k + 1) & mask;
    }
    let i = s.count as usize;
    s.count += 1;
    fill(feat(i), name);
    if slot != usize::MAX {
        w32(s.hash as usize + slot * 4, (i + 1) as u32);
    }
}

/// The map file's version word.
#[inline(never)]
unsafe fn map_version() -> u32 {
    let m = tmp_mark();
    let a = tmp_alloc(8);
    zero(a, 8);
    let mut b = Sb::new();
    b.s(b"maps\\").s(cstr_at(g().map_file.as_ptr() as usize)).s(b".tnt");
    let v = if fs::read_range(b.bytes(), 0, a, 4) == 4 { r32(a) } else { 0 };
    tmp_release(m);
    v
}

/// The first view of a match: builds the feature table (4.B.2).
#[inline(never)]
pub unsafe fn match_start() {
    let s = st();
    // the options are the player's settings: a match start does not turn them back (4.B.4, 4.B.6)
    let (keep_dither, keep_shadows) = (s.dither, s.shadows_off);
    zero(R_B, core::mem::size_of::<B>());
    zero(PREFIX, PREFIX_N * PREFIX_SIZE);
    s.dither = keep_dither;
    s.shadows_off = keep_shadows;
    s.table = alloc(CAP * core::mem::size_of::<Feat>()) as u32;
    s.hash = alloc(HS * 4) as u32;
    {
        let v = g().view;
        let n = (ri32(v + V_GRID_WIDTH).max(0) as usize) * (ri32(v + V_GRID_HEIGHT).max(0) as usize);
        if v != 0 && n > 0 && n <= SIGHT_MAX {
            s.prev_grid = alloc(n) as u32;
        }
    }
    load_records();
    // 1. the names of the map file
    let dd = defs::d();
    for i in 0..dd.tnt_name_count as usize {
        push(defs::tnt_name(i), false);
    }
    // 2. the features the mission file places
    if g().from_save == 0 && dd.schema != 0 && map_version() == 0x2000 {
        if let Some(t) = defs::ota() {
            let fs_ = t.sec(dd.schema, b"features");
            let mut c = if fs_ != 0 { t.first(fs_) } else { 0 };
            while c != 0 {
                if t.is_sec(c) {
                    let name = t.get(c, b"featurename").unwrap_or(b"");
                    let x = t.get(c, b"xpos").map(atoi).unwrap_or(-1);
                    let z = t.get(c, b"zpos").map(atoi).unwrap_or(-1);
                    if !name.is_empty() && x >= 0 && z >= 0 {
                        push(name, true);
                    }
                }
                c = t.next(c);
            }
        }
    }
    // 3. the corpse of each unit type
    for i in 1..=defs::unit_count() as u32 {
        if let Some(u) = defs::unit(i) {
            if let Some(n) = u.key(b"corpse") {
                push(n, true);
            }
        }
    }
    // 4. the links, over the growing table
    let mut i = 0usize;
    while i < s.count as usize {
        let f = feat(i);
        if f.node != 0 {
            let t = Tdf { nodes: f.nodes as usize, n: 0 };
            let node = f.node;
            for k in [&b"featuredead"[..], b"featurereclamate", b"featureburnt"] {
                if let Some(n) = t.get(node, k) {
                    push(n, true);
                }
            }
        }
        i += 1;
    }
}

/// The number of features of the table.
pub unsafe fn feature_count() -> usize {
    st().count as usize
}

/// The definition's name as the files spell it (empty when the index is out of the table).
pub unsafe fn feature_name(i: u32) -> &'static [u8] {
    if (i as usize) < st().count as usize {
        feat(i as usize).name()
    } else {
        b""
    }
}

/// The 3DO name of a model feature (the key `object` without directory and extension; not lower-cased); None for a sprite
/// feature or an index outside the table.
#[inline(never)]
pub unsafe fn feature_object(i: u32) -> Option<&'static [u8]> {
    if (i as usize) >= st().count as usize {
        return None;
    }
    let f = feat(i as usize);
    if f.flags & 8 == 0 {
        return None;
    }
    let mut o = bytes(f.obj as usize, f.obj_len as usize);
    if let Some(p) = o.iter().rposition(|&c| c == b'/' || c == b'\\') {
        o = &o[p + 1..];
    }
    if let Some(p) = o.iter().rposition(|&c| c == b'.') {
        o = &o[..p];
    }
    Some(o)
}

/// The definition's footprint (footprintx, footprintz) in cells; (0, 0) for an index outside the table.
pub unsafe fn footprint(feature_index: u32) -> (i32, i32) {
    if (feature_index as usize) < st().count as usize {
        let f = feat(feature_index as usize);
        (f.fx as i32, f.fz as i32)
    } else {
        (0, 0)
    }
}

/// The largest `footprint` of any feature index, in x and in z (0 at least, as `footprint` is outside the table).
#[inline(never)]
pub unsafe fn footprint_max() -> (i32, i32) {
    let s = st();
    if s.fp_count != s.count || s.count == 0 {
        let mut m = (0, 0);
        for i in 0..s.count as usize {
            let f = feat(i);
            m = (m.0.max(f.fx as i32), m.1.max(f.fz as i32));
        }
        s.fp_max = m;
        s.fp_count = s.count;
    }
    s.fp_max
}

/// An integer key of the feature definition `i` (0 when absent or the definition has no record).
#[inline(never)]
pub unsafe fn feature_int(i: u32, key: &[u8]) -> i32 {
    if i as usize >= st().count as usize {
        return 0;
    }
    let f = feat(i as usize);
    if f.node == 0 {
        return 0;
    }
    Tdf { nodes: f.nodes as usize, n: 0 }.int(f.node, key)
}

/// A text key of the feature definition `i` (the last value given); None when absent or the definition has no record.
#[inline(never)]
pub unsafe fn feature_str(i: u32, key: &[u8]) -> Option<&'static [u8]> {
    if i as usize >= st().count as usize {
        return None;
    }
    let f = feat(i as usize);
    if f.node == 0 {
        return None;
    }
    Tdf { nodes: f.nodes as usize, n: 0 }.get(f.node, key)
}

// ---------------------------------------------------------------------------------------------------------------------
// Options.

pub unsafe fn set_feature_shadows(on: bool) {
    st().shadows_off = !on as u32;
}
pub unsafe fn feature_shadows() -> bool {
    st().shadows_off == 0
}
pub unsafe fn set_dither(on: bool) {
    st().dither = on as u32;
}
pub unsafe fn dither() -> bool {
    st().dither != 0
}

// ---------------------------------------------------------------------------------------------------------------------
// The window (4.B.3, 4.A.2.2): (x0, y0, w, h, skip).

#[inline(never)]
pub unsafe fn window() -> (i32, i32, i32, i32, i32) {
    let v = g().view;
    let mw = ri32(v + V_MAP_WIDTH);
    let mh = ri32(v + V_MAP_HEIGHT);
    let vx = e::scroll_x() / 16;
    let vy = e::scroll_y() / 16;
    let mut y0 = vy.wrapping_sub(16);
    let mut h = crate::a::unit_rows();
    let skip;
    if y0 < 0 {
        skip = y0.wrapping_neg();
        h -= skip;
        y0 = 0;
    } else {
        skip = 0;
    }
    if h.wrapping_add(y0) > mh - 1 {
        h = mh.wrapping_sub(y0).wrapping_sub(1);
    }
    let mut x0 = vx.wrapping_sub(10);
    let mut w = crate::a::row_slots();
    if x0 < 0 {
        w += x0;
        x0 = 0;
    }
    if w.wrapping_add(x0) > mw - 1 {
        w = mw.wrapping_sub(x0).wrapping_sub(1);
    }
    (x0, y0, w, h, skip)
}

// ---------------------------------------------------------------------------------------------------------------------
// The clock (4.B.10).

/// The frame of the entry record `rec` after `n` ticks; None when a once entry is over or the entry has no frame.
#[inline(never)]
unsafe fn clock(rec: usize, n: i32) -> Option<usize> {
    let frames = r16(rec) as usize;
    if frames == 0 {
        return None;
    }
    let ge = GafEntry { rec, frames, kind: r8(rec + 2) };
    let mut p: i64 = 0;
    for i in 0..frames {
        p += (ge.duration(i) as i64).max(1);
    }
    let mut t = (n as i64).max(0);
    if ge.kind == 1 {
        t %= p;
    } else if t >= p {
        return None;
    }
    let mut c: i64 = 0;
    for i in 0..frames {
        c += (ge.duration(i) as i64).max(1);
        if t < c {
            return Some(i);
        }
    }
    None
}

/// `N` of 4.B.10.
unsafe fn ticks_run() -> i32 {
    let gg = g();
    if gg.from_save != 0 {
        gg.tick.wrapping_sub(gg.t0)
    } else {
        gg.tick
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The items of a feature (4.B.4).

/// Finds the entries of the definition's file the eight keys name (once).
#[inline(never)]
unsafe fn resolve(f: &mut Feat) {
    if f.resolved != 0 {
        return;
    }
    f.resolved = 1;
    if f.node == 0 || f.fname_len == 0 {
        return;
    }
    let mut p = Sb::new();
    p.s(b"anims\\").lower(f.fname()).s(b".gaf");
    let gaf = match Gaf::open(p.bytes()) {
        Some(g) => g,
        None => return,
    };
    let t = Tdf { nodes: f.nodes as usize, n: 0 };
    for k in 0..8 {
        if let Some(n) = t.get(f.node, SEQ_KEYS[k]) {
            if !n.is_empty() {
                if let Some(en) = gaf.entry(n) {
                    f.rec[k] = en.rec as u32;
                }
            }
        }
    }
}

/// The names' starts `anims/<file>.gaf:<entry>:` that `draw_pic` has made, by entry record: a direct-mapped cache of `PREFIX_N`
/// entries in the chapter's region, each the record, the file name's address and length (the key; a record 0 is an empty entry),
/// the start's length (with `PREFIX_PLAIN` when no byte of it needs spelling) and its bytes. A match's start empties it
/// (`match_start`): records and names live in the arena.
const PREFIX: usize = ROWS_MODEL + ROWS_MODEL_CAP * 2;
const PREFIX_N: usize = 256;
const PREFIX_SIZE: usize = 80;
const PREFIX_MAX: usize = PREFIX_SIZE - 16;
const PREFIX_PLAIN: u32 = 1 << 31;
const _: () = assert!(PREFIX + PREFIX_N * PREFIX_SIZE <= R_DEFS);

/// The picture `anims/<file>.gaf:<entry>:<frame>`, drawn by `call` at (x, y).
#[inline(never)]
unsafe fn draw_pic(f: &Feat, rec: u32, frame: usize, x: i32, y: i32, blend: bool) {
    let mut b = Sb::new();
    let e = PREFIX + (((rec >> 2) ^ (rec >> 11)) as usize & (PREFIX_N - 1)) * PREFIX_SIZE;
    let mut plain = false;
    if r32(e) == rec && r32(e + 4) == f.fname && r32(e + 8) == f.fname_len {
        let w = r32(e + 12);
        b.s(bytes(e + 16, (w & !PREFIX_PLAIN) as usize));
        plain = w & PREFIX_PLAIN != 0;
    } else {
        let en = GafEntry { rec: rec as usize, frames: r16(rec as usize) as usize, kind: 0 };
        b.s(b"anims/").lower(f.fname()).s(b".gaf:").s(en.name()).c(b':');
        let n = b.bytes().len();
        if rec != 0 && n <= PREFIX_MAX {
            let ok = b.bytes().iter().all(|&c| c >= 0x21 && c <= 0x7e && c != b'%');
            copy(e + 16, b.ptr() as usize, n);
            w32(e, rec);
            w32(e + 4, f.fname);
            w32(e + 8, f.fname_len);
            w32(e + 12, n as u32 | if ok { PREFIX_PLAIN } else { 0 });
        }
    }
    // the frame's digits need no spelling either
    b.i(frame as i32);
    match (blend, plain) {
        (true, true) => display::SpriteBlend_plain(b.ptr(), x, y),
        (true, false) => display::SpriteBlend(b.ptr(), x, y),
        (false, true) => display::Sprite_plain(b.ptr(), x, y),
        (false, false) => display::Sprite(b.ptr(), x, y),
    }
}

unsafe fn frames_of(rec: u32) -> usize {
    if rec == 0 {
        0
    } else {
        r16(rec as usize) as usize
    }
}

/// The items of the feature row at `row`.
#[inline(never)]
unsafe fn draw_feature(row: usize) {
    let idx = r16(row + F_FEATURE_INDEX) as usize;
    if idx >= st().count as usize {
        return;
    }
    let f = feat(idx);
    if r8(row + F_MODEL) != 0 {
        c::draw_feature_model(row);
        return;
    }
    resolve(f);
    let v = g().view;
    let w = ri32(v + V_MAP_WIDTH);
    let cx = r16(row + F_CELL_X) as i32;
    let cz = r16(row + F_CELL_Z) as i32;
    let cc = cz.wrapping_mul(w).wrapping_add(cx) as usize;
    let sum = defs::cell_lin(cc) + defs::cell_lin(cc + 1) + defs::cell_lin(cc + w as usize) + defs::cell_lin(cc + w as usize + 1);
    let shade = sum >> 3;
    let x = (f.fx as i32 * 8).wrapping_add((cx + 8) * 16).wrapping_sub(e::scroll_x());
    let y = (f.fz as i32 * 8).wrapping_sub(shade).wrapping_add((cz + 2) * 16).wrapping_sub(e::scroll_y());
    let shadows = st().shadows_off == 0;
    let spot = r16(row + F_SPOT);
    if spot & 0x800 == 0 {
        let anim = f.flags & 1 != 0;
        let n = ticks_run();
        if f.rec[1] != 0 && shadows {
            let fr = if anim { clock(f.rec[1] as usize, n) } else if frames_of(f.rec[1]) > 0 { Some(0) } else { None };
            if let Some(fr) = fr {
                draw_pic(f, f.rec[1], fr, x, y, f.flags & 4 != 0);
            }
        }
        if f.rec[0] != 0 {
            let fr = if anim { clock(f.rec[0] as usize, n) } else if frames_of(f.rec[0]) > 0 { Some(0) } else { None };
            if let Some(fr) = fr {
                draw_pic(f, f.rec[0], fr, x, y, f.flags & 2 != 0);
            }
        }
    } else {
        let kind = ((spot >> 12) & 3) as usize;
        if kind == 0 {
            return;
        }
        let (a, s) = (f.rec[kind * 2], f.rec[kind * 2 + 1]);
        let sf = r16(row + F_SHADOW_FRAME) as usize;
        if s != 0 && shadows && sf < frames_of(s) {
            draw_pic(f, s, sf, x, y, false);
        }
        let fr = r16(row + F_FRAME) as usize;
        if a != 0 && fr < frames_of(a) {
            draw_pic(f, a, fr, x, y, false);
        }
    }
}

/// The rows of the window that are drawn, of the pass: `row` is the map row for pass 2 (-1 for pass 1).
#[inline(never)]
unsafe fn stage(pass2: bool, row: i32) {
    let v = g().view;
    if v == 0 {
        return;
    }
    let (x0, y0, w, h, _) = window();
    if pass2 && (row < y0 || row >= y0 + h) {
        return;
    }
    let n = r32(v + V_FEATURE_COUNT) as usize;
    let count = st().count as usize;
    let mut a = v + V_FEATURES;
    for _ in 0..n {
        let cz = r16(a + F_CELL_Z) as i32;
        let cx = r16(a + F_CELL_X) as i32;
        if (!pass2 || cz == row) && r8(a + F_DRAWN) == 1 && cx >= x0 && cx < x0 + w && cz >= y0 && cz < y0 + h {
            let idx = r16(a + F_FEATURE_INDEX) as usize;
            if idx < count && (feat(idx).height >= 10) == pass2 {
                draw_feature(a);
            }
        }
        a += F_SIZE;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The view's feature rows, scanned once a frame. The view has them in map order, `cellZ` rising and inside a map row `cellX` rising
// (4.B.3, B.F1), so that the rows of a cell, or the first row of a map row, can be found by halving. The module does not take that on
// trust: the scan notes whether this frame's rows are in that order, and a search is made only when they are; otherwise the rows are
// scanned as before. The scan also lists the rows with `model` and `drawn` 1 (`c::sync_feature_spots`), in the order of the rows.

/// The places of the rows `rows_keep` kept: u32 each, as `row_key` gives them.
const KEPT_CAP: usize = (R_C + 0x10_0000 - R_ROWS) / 4;

/// The rows with `model` and `drawn` 1 (u16 places in the view's table), after the lists of stage `B.F1`.
const ROWS_MODEL: usize = TALL_RAW + TALL_CAP * 4;
const ROWS_MODEL_CAP: usize = 8192;
const _: () = assert!(ROWS_MODEL + ROWS_MODEL_CAP * 2 <= R_DEFS && F_DRAWN == F_MODEL + 1);

/// A row's place in map order: `cellZ` in the high 16 bits, `cellX` in the low (the two little-endian words, `cellZ` after `cellX`).
#[inline(always)]
pub unsafe fn row_key(f: usize) -> u32 {
    const _: () = assert!(F_CELL_Z == F_CELL_X + 2);
    r32(f + F_CELL_X)
}

/// The scan of this frame's rows, made by the first that needs it.
#[inline(never)]
unsafe fn rows_scan() {
    let s = st();
    let v = g().view;
    let n = if v != 0 { r32(v + V_FEATURE_COUNT) } else { 0 };
    if s.rows_view == v as u32 && s.rows_frame == g().frame && s.rows_tick == g().tick && s.rows_n == n {
        return;
    }
    // the order and the sameness are gathered without branches (a row out of order, a place unlike the kept one): the scan runs
    // over every row of every frame
    let kept = s.kept_n == n;
    let (mut unsorted, mut diff) = (0u32, 0u32);
    let mut last = 0;
    let mut m = 0usize;
    let mut f = v + V_FEATURES;
    let mut k = R_ROWS;
    for i in 0..n as usize {
        let key = row_key(f);
        unsorted |= (key < last) as u32;
        last = key;
        if kept {
            diff |= r32(k) ^ key;
        }
        // `model` and `drawn` (adjacent bytes) both 1
        if r16(f + F_MODEL) == 0x0101 {
            if m < ROWS_MODEL_CAP {
                w16(ROWS_MODEL + m * 2, i as u32);
            }
            m += 1;
        }
        f += F_SIZE;
        k += 4;
    }
    let (sorted, same) = (unsorted == 0, kept && diff == 0);
    s.rows_frame = g().frame;
    s.rows_tick = g().tick;
    s.rows_view = v as u32;
    s.rows_n = n;
    s.rows_sorted = sorted as u32;
    s.rows_models = m.min(ROWS_MODEL_CAP + 1) as u32;
    s.rows_same = same as u32;
}

/// This frame's rows, all of them in place and order, are those `rows_keep` kept with the map's size `map`.
pub unsafe fn rows_kept(map: (u32, u32)) -> bool {
    if g().view == 0 {
        return false;
    }
    rows_scan();
    let s = st();
    s.rows_same != 0 && s.kept_map == map
}

/// Keeps the places of this frame's rows, with the map's size `map` (`a::note_anchors`: the rows whose anchors it noted).
#[inline(never)]
pub unsafe fn rows_keep(map: (u32, u32)) {
    let v = g().view;
    if v == 0 {
        return;
    }
    rows_scan();
    let s = st();
    let n = r32(v + V_FEATURE_COUNT) as usize;
    if n > KEPT_CAP {
        s.kept_n = u32::MAX;
        s.rows_same = 0;
        return;
    }
    for i in 0..n {
        w32(R_ROWS + i * 4, row_key(v + V_FEATURES + i * F_SIZE));
    }
    s.kept_n = n as u32;
    s.kept_map = map;
    s.rows_same = 1;
}

/// Nothing is kept (the anchor memory is new).
pub unsafe fn rows_forget() {
    st().kept_n = u32::MAX;
}

/// This frame has a view, and its rows are in map order.
pub unsafe fn rows_sorted() -> bool {
    if g().view == 0 {
        return false;
    }
    rows_scan();
    st().rows_sorted != 0
}

/// This frame's rows with `model` and `drawn` 1: the address of their places (u16 each) and their count; None when they are too
/// many to list.
pub unsafe fn model_rows() -> Option<(usize, usize)> {
    if g().view == 0 {
        return None;
    }
    rows_scan();
    let m = st().rows_models as usize;
    if m <= ROWS_MODEL_CAP {
        Some((ROWS_MODEL, m))
    } else {
        None
    }
}

/// The first of the `n` rows (in map order) whose `row_key` is not below `key`; `n` when there is none.
pub unsafe fn first_row(v: usize, n: usize, key: u32) -> usize {
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if row_key(v + V_FEATURES + mid * F_SIZE) < key {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The features of pass 2 in the window, gathered by stage `B.F1`'s scan of the table so that stage `B.F2` need not scan the whole
/// table again for each row. They are kept by row, in the table's order within a row: the order in which `stage(true, row)` finds
/// them. The lists live in the chapter's region past its state: `TALL_ROWS + 1` row starts (u32), then the features' places in
/// the view's table (u16), then the gathered features before the sort (u32: the row in the window above the place).
const TALL: usize = R_B + 0x1_0000;
const TALL_ROWS: usize = 256;
const TALL_CAP: usize = (V_PROJECTILES - V_FEATURES) / F_SIZE;
const TALL_LIST: usize = TALL + (TALL_ROWS + 1) * 4;
const TALL_RAW: usize = TALL_LIST + TALL_CAP * 2;
const _: () = assert!(core::mem::size_of::<B>() <= TALL - R_B && TALL_RAW + TALL_CAP * 4 <= R_DEFS && TALL_CAP <= 0x1_0000);

/// What stage `B.F1` gathered for stage `B.F2`: the window's first row and its rows, or `None` when stage `B.F2` scans the table.
pub struct Tall(Option<(i32, i32)>);

/// Stage `B.F1`: the features of pass 1 in the window. The features of pass 2 are gathered for stage `B.F2`.
#[inline(never)]
pub unsafe fn stage_f1() -> Tall {
    let v = g().view;
    if v == 0 {
        return Tall(None);
    }
    let (x0, y0, w, h, _) = window();
    let n = r32(v + V_FEATURE_COUNT) as usize;
    if h > TALL_ROWS as i32 || n > TALL_CAP {
        stage(false, 0);
        return Tall(None);
    }
    let count = st().count as usize;
    let mut k = 0usize;
    // no row is in a window without width or height; rows in map order outside the window's map rows are passed over
    let (from, n) = if w <= 0 || h <= 0 {
        (0, 0)
    } else if rows_sorted() {
        (first_row(v, n, (y0 as u32) << 16), first_row(v, n, ((y0 + h) as u32) << 16))
    } else {
        (0, n)
    };
    let mut a = v + V_FEATURES + from * F_SIZE;
    for i in from..n {
        let xz = r32(a + F_CELL_X);
        let (cx, cz) = ((xz & 0xffff) as i32, (xz >> 16) as i32);
        // x0 <= cx < x0 + w and y0 <= cz < y0 + h
        if (cx.wrapping_sub(x0) as u32) < w as u32 && (cz.wrapping_sub(y0) as u32) < h as u32 && r8(a + F_DRAWN) == 1 {
            let idx = r16(a + F_FEATURE_INDEX) as usize;
            if idx < count {
                if feat(idx).height >= 10 {
                    w32(TALL_RAW + k * 4, ((cz - y0) as u32) << 16 | i as u32);
                    k += 1;
                } else {
                    draw_feature(a);
                }
            }
        }
        a += F_SIZE;
    }
    // a counting sort by row, which keeps the table's order within a row: TALL[r + 1] counts row r, then becomes row r's start
    let rows = h.max(0) as usize;
    zero(TALL, (rows + 1) * 4);
    for j in 0..k {
        let r = TALL + 4 + (r32(TALL_RAW + j * 4) >> 16) as usize * 4;
        w32(r, r32(r) + 1);
    }
    let mut at = 0;
    for r in 1..=rows {
        let c = r32(TALL + r * 4);
        w32(TALL + r * 4, at);
        at += c;
    }
    for j in 0..k {
        let e = r32(TALL_RAW + j * 4);
        let r = TALL + 4 + (e >> 16) as usize * 4;
        let at = r32(r);
        w32(r, at + 1);
        w16(TALL_LIST + at as usize * 2, e & 0xffff);
    }
    // now TALL[r + 1] is the end of row r, so TALL[r] (and TALL[0] = 0) its start
    Tall(Some((y0, h)))
}

/// Stage `B.F2(r)`: the features of pass 2 of map row `r`.
#[inline(never)]
pub unsafe fn stage_f2(tall: &Tall, row: i32) {
    let Some((y0, h)) = tall.0 else {
        stage(true, row);
        return;
    };
    if row < y0 || row >= y0 + h {
        return;
    }
    let r = (row - y0) as usize;
    let v = g().view;
    for i in r32(TALL + r * 4)..r32(TALL + (r + 1) * 4) {
        draw_feature(v + V_FEATURES + r16(TALL_LIST + i as usize * 2) as usize * F_SIZE);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The fog (4.B.6).

#[inline(always)]
fn or_bit(a: &mut Masks, (tw, th): (usize, usize), i: i32, j: i32, bit: u8) {
    if i >= 0 && j >= 0 && (i as usize) < tw && (j as usize) < th {
        a[j as usize * tw + i as usize] |= bit;
    }
}

fn copy_bit(a: &mut Masks, t: usize, from: u8, to: u8) {
    if a[t] & from != 0 {
        a[t] |= to;
    }
}

/// The edge copies on one mask array.
#[inline(never)]
fn edges(a: &mut Masks, gx0: i32, gy0: i32, mw: i32, mh: i32) {
    let (tw, th) = tiles();
    // The tile over the far edge of a map of `cells` sight cells. Where the view is whole tiles it is the last but one (4.B.6); another
    // view, or one larger than the map, can have it at any place.
    let last = |cells: i32, view: i32, g0: i32, n: usize| {
        if view % 32 == 0 && cells * 32 >= view {
            if g0 + n as i32 > cells { Some(n - 2) } else { None }
        } else {
            usize::try_from(cells - 1 - g0).ok().filter(|&t| t < n)
        }
    };
    if gy0 < 0 {
        for i in 0..tw {
            copy_bit(a, i, 4, 1);
            copy_bit(a, i, 8, 2);
        }
    }
    if let Some(row) = last(mh / 2, crate::screen::vh(), gy0, th) {
        for i in 0..tw {
            let t = row * tw + i;
            copy_bit(a, t, 1, 4);
            copy_bit(a, t, 2, 8);
        }
    }
    if gx0 < 0 {
        for j in 0..th {
            let t = j * tw;
            copy_bit(a, t, 8, 4);
            copy_bit(a, t, 2, 1);
        }
    }
    if let Some(col) = last(mw / 2, crate::screen::vw(), gx0, tw) {
        for j in 0..th {
            let t = j * tw + col;
            copy_bit(a, t, 4, 8);
            copy_bit(a, t, 1, 2);
        }
    }
}

#[inline(never)]
unsafe fn fog_pic(sprite: bool, name: &[u8], v: i32, mask: u8, x: i32, y: i32, parity: i32, erase: bool) {
    let mut b = Sb::new();
    b.s(b"anims/fog.gaf:").s(name).i(v + 1).c(b':').i(mask as i32 - 1);
    // the name is letters, digits and signs: it needs no spelling
    if sprite {
        display::Sprite_plain(b.ptr(), x, y);
    } else if erase {
        display::SpriteErase_plain(b.ptr(), x, y, parity);
    } else {
        display::SpriteGray_plain(b.ptr(), x, y);
    }
}

/// Whether this frame takes the fog's masks anew (4.B.6, "When the masks are taken"); keeps what the next frame compares with.
/// The most cells of a sight grid the module compares between frames (the arena holds a copy).
const SIGHT_MAX: usize = 1_048_576;

/// Whether a cell of the sight grids at `a` and `b` (`n` cells) differs in its low two bits: 32 bytes a step (the grid can be
/// hundreds of kilobytes, and is compared every frame), then 4, then 1.
#[inline(never)]
unsafe fn sight_differs(a: usize, b: usize, n: usize) -> bool {
    const M: u64 = 0x0303_0303_0303_0303;
    let r64 = |p: usize| core::ptr::read_unaligned(p as *const u64);
    let blocks = n / 32;
    for i in 0..blocks {
        let (p, q) = (a + i * 32, b + i * 32);
        let d = (r64(p) ^ r64(q)) | (r64(p + 8) ^ r64(q + 8)) | (r64(p + 16) ^ r64(q + 16)) | (r64(p + 24) ^ r64(q + 24));
        if d & M != 0 {
            return true;
        }
    }
    for i in blocks * 8..n / 4 {
        if (r32(a + i * 4) ^ r32(b + i * 4)) & 0x0303_0303 != 0 {
            return true;
        }
    }
    for j in n / 4 * 4..n {
        if (r8(a + j) ^ r8(b + j)) & 3 != 0 {
            return true;
        }
    }
    false
}

#[inline(never)]
unsafe fn take_anew(v: usize, src: usize, n: usize, opts: u32, los: bool) -> bool {
    let s = st();
    let viewer = r8(v + V_VIEWER);
    // a change of the viewer takes nothing by rules 2, 5 or 6 (4.B.6): the masks kept are drawn, and this frame becomes the baseline
    let switched = s.have_prev != 0 && s.prev_viewer != viewer as u32;
    let mut anew = s.have_prev == 0 || s.fog_dirty != 0 || (!switched && (s.prev_len as usize != n || s.prev_opts != opts));
    // the viewer's unit numbers now, against those of the last frame that drew the fog
    let nu = r32(v + V_UNIT_COUNT) as usize;
    let mark = tmp_mark();
    let now = tmp_alloc(s.ids.len());
    zero(now, s.ids.len());
    let mut fresh = false;
    for i in 0..nu {
        let u = v + V_UNITS + i * U_SIZE;
        if r8(u + U_OWNER) == viewer {
            let id = r16(u + U_ID) as usize;
            if id < UNIT_IDS {
                w8(now + (id >> 3), r8(now + (id >> 3)) | 1 << (id & 7));
                if s.ids[id >> 3] & (1 << (id & 7)) == 0 {
                    fresh = true;
                }
            }
        }
    }
    if los && fresh && !switched {
        anew = true;
    }
    copy(s.ids.as_mut_ptr() as usize, now, s.ids.len());
    tmp_release(mark);
    if !anew && !switched && n > 0 && s.prev_grid != 0 {
        // the sight grid itself
        anew = sight_differs(src, s.prev_grid as usize, n);
    }
    s.prev_viewer = viewer as u32;
    if anew || switched {
        if n > 0 && s.prev_grid != 0 {
            copy(s.prev_grid as usize, src, n);
        }
        s.prev_len = n as u32;
        s.prev_opts = opts;
        s.have_prev = 1;
        s.fog_dirty = 0;
    }
    anew
}

#[inline(never)]
unsafe fn take_masks(src: usize, gx0: i32, gy0: i32, gw: i32, gh: i32, mw: i32, mh: i32, los: bool) {
    let s = st();
    let t = tiles();
    s.lo[..t.0 * t.1].fill(0);
    s.hi[..t.0 * t.1].fill(0);
    for cj in 0..t.1 as i32 {
        let gy = gy0.wrapping_add(cj);
        if gy < 0 || gy >= gh {
            continue;
        }
        for ci in 0..t.0 as i32 {
            let gx = gx0.wrapping_add(ci);
            if gx < 0 || gx >= gw {
                continue;
            }
            let idx = (gy as usize) * gw as usize + gx as usize;
            let sv = if idx < SIGHT_MAX { r8(src + idx) & 3 } else { 0 };
            if los && sv != 2 {
                or_bit(&mut s.hi, t, ci, cj, 1);
                or_bit(&mut s.hi, t, ci - 1, cj, 2);
                or_bit(&mut s.hi, t, ci, cj - 1, 4);
                or_bit(&mut s.hi, t, ci - 1, cj - 1, 8);
            }
            if sv == 0 {
                or_bit(&mut s.lo, t, ci, cj, 1);
                or_bit(&mut s.lo, t, ci - 1, cj, 2);
                or_bit(&mut s.lo, t, ci, cj - 1, 4);
                or_bit(&mut s.lo, t, ci - 1, cj - 1, 8);
            }
        }
    }
    edges(&mut s.lo, gx0, gy0, mw, mh);
    if los {
        edges(&mut s.hi, gx0, gy0, mw, mh);
    }
}

/// Stage `B.Fog`.
#[inline(never)]
pub unsafe fn stage_fog() {
    let v = g().view;
    if v == 0 {
        return;
    }
    let s = st();
    let sx = e::scroll_x();
    let sy = e::scroll_y();
    let (rx, ry) = (sx % 32, sy % 32);
    let fx = if rx < 16 { -16 - rx } else { 16 - rx };
    let fy = if ry < 16 { -16 - ry } else { 16 - ry };
    let gx0 = if rx < 16 { sx / 32 - 1 } else { sx / 32 };
    let gy0 = if ry < 16 { sy / 32 - 1 } else { sy / 32 };
    let gw = ri32(v + V_GRID_WIDTH);
    let gh = ri32(v + V_GRID_HEIGHT);
    let mw = ri32(v + V_MAP_WIDTH);
    let mh = ri32(v + V_MAP_HEIGHT);
    let src = v + V_SIGHT;
    let opts = r16(v + V_SIGHT_OPTIONS);
    let n = (gw.max(0) as usize) * (gh.max(0) as usize);
    let los = opts & 2 != 0;
    if take_anew(v, src, n, opts, los) {
        take_masks(src, gx0, gy0, gw, gh, mw, mh, los);
    }
    let q = (sx + 16) / 32 + (sy + 16) / 32;
    let parity = (sx.wrapping_add(sy)) & 1;
    let dith = s.dither != 0;
    let (tw, th) = tiles();
    for j in 0..th as i32 {
        for i in 0..tw as i32 {
            let t = j as usize * tw + i as usize;
            let (lo, hi) = (s.lo[t], s.hi[t]);
            let l = 128 + fx + 32 * i;
            let tp = 32 + fy + 32 * j;
            if lo == 15 {
                display::Fill(l, tp, l + 32, tp + 32, 0);
                continue;
            }
            let vv = (q + i + j) & 3;
            if hi >= 1 && hi <= 14 {
                fog_pic(false, b"Gray", vv, hi, l, tp, parity, dith);
            } else if hi == 15 {
                if dith {
                    display::Dither(l, tp, l + 32, tp + 32, parity);
                } else {
                    display::Gray(l, tp, l + 32, tp + 32);
                }
            }
            if lo >= 1 && lo <= 14 {
                fog_pic(true, b"Black", vv, lo, l, tp, 0, false);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The sight test (4.B.7).

/// `B-Sight`: the point (16.16 coordinates) is in sight.
#[inline(never)]
pub unsafe fn in_sight(x: i32, y: i32, z: i32) -> bool {
    let v = g().view;
    if v == 0 {
        return false;
    }
    let xw = (x >> 16) as i16 as i32;
    let yw = (y >> 16) as i16 as i32;
    let zw = (z >> 16) as i16 as i32;
    let c = xw >> 5;
    let r = (zw - (yw >> 1)) >> 5;
    let gw = ri32(v + V_GRID_WIDTH);
    let gh = ri32(v + V_GRID_HEIGHT);
    if c < 0 || c >= gw || r < 0 || r >= gh {
        return false;
    }
    let idx = r as usize * gw as usize + c as usize;
    let sv = if idx < SIGHT_MAX { r8(v + V_SIGHT + idx) & 3 } else { 0 };
    if r16(v + V_SIGHT_OPTIONS) & 2 != 0 {
        sv == 2
    } else {
        sv != 0
    }
}

/// The feature definition `idx` of the feature table: its name and its `object` key (the 3DO file), as the files spell them;
/// None when the index has no definition. Used by chapter C's `draw_feature_model` (4.C.8).
pub unsafe fn feature_def_names(idx: u32) -> Option<(&'static [u8], &'static [u8])> {
    if idx as usize >= feature_count() {
        return None;
    }
    let obj = feature_object(idx)?;
    Some((feature_name(idx), obj))
}

/// A camera operation (`Place`, `Restore`, a centring, a mouse-scroll's frame, `Focus`, `FocusPoint`) or a tick step of the camera
/// that had a follow position or found `scroll` off its target: the next frame that draws the fog takes the masks anew.
pub unsafe fn fog_touch() {
    st().fog_dirty = 1;
}

/// A tick the frame runs: the end of a death's watching point takes the masks anew (4.B.6, rule 5).
#[inline(never)]
pub unsafe fn fog_tick(t: i32) {
    let s = st();
    let mut i = 0;
    while i < s.watch_n as usize {
        if s.watch[i] == t {
            let v = g().view;
            if v != 0 && r8(v + V_VIEWER) == s.watch_for[i] as u32 {
                s.fog_dirty = 1;
            }
            s.watch_n -= 1;
            s.watch[i] = s.watch[s.watch_n as usize];
            s.watch_for[i] = s.watch_for[s.watch_n as usize];
        } else {
            i += 1;
        }
    }
}

/// A sim event, at tick `t`: the death of a unit of the viewer's takes the masks anew and leaves a watching point (rule 5).
#[inline(never)]
pub unsafe fn event(ev: usize, t: i32) {
    use crate::frame::*;
    if ev_kind(ev) != EV_REMOVE_UNIT_SPEECH {
        return;
    }
    let v = g().view;
    if v == 0 || r16(v + V_SIGHT_OPTIONS) & 2 == 0 {
        return;
    }
    let unit = ev_arg(ev, 0);
    let viewer = r8(v + V_VIEWER) as usize;
    let p = v + V_PLAYERS + viewer.min(9) * P_SIZE;
    let first = r16(p + P_FIRST_UNIT) as i32;
    let slots = r32(p + P_UNIT_SLOTS) as i32;
    if unit >= first && unit < first + slots {
        let s = st();
        s.fog_dirty = 1;
        if (s.watch_n as usize) < 20 {
            s.watch[s.watch_n as usize] = t + 61;
            s.watch_for[s.watch_n as usize] = viewer as u8;
            s.watch_n += 1;
        }
    }
}
