//! The multiplayer battle room, its dialogs, the unit restrictions and the saved-game screens (frontend spec 4.G).
//!
//! The lobby model (4.G.2.1) is the module's own state: no input carries it (G-Gap 1), the screens are functions of it. Every text,
//! file name and gadget name is written with `text!` (FRONTEND.md); a section number in a comment names the rule.

use crate::fe::*;
use crate::gui::{self, gad, Gadget, Layer};
use crate::mem::*;
use crate::{display, files};

macro_rules! t {
    ($s:literal) => {
        crate::text!($s)
    };
}

// ---------------------------------------------------------------------------------------------------------------------
// The state.

/// The module's region inside the frontend's (FRONTEND.md, "The memory"): the state, the map list, the unit rows, the file list.
const BASE: usize = R_FE + 0x1C_0000;
/// The names of the map list (4.G.3.1): 32 bytes each, the sorted list.
const MAPS: usize = BASE + 0x4000;
const MAP_MAX: usize = 1024;
/// The full names of the map list (up to 255 bytes, 4.C.5), `MAP_NAME` bytes each, beside the kit's 32-byte rows at `MAPS`.
const MAPN: usize = R_FE + 0x2E_0000;
const MAP_NAME: usize = 256;
/// The rows of the unit restrictions (4.G.6.1): `Row` each, sorted.
const ROWS: usize = R_FE + 0x33_0000;
const ROW_MAX: usize = 2048;
/// The file list of the limit lists dialogs (4.G.7): 32 bytes of name, then the write time (4 bytes) and 4 bytes of zero.
const FILES: usize = R_FE + 0x28_0000;
const FILE_MAX: usize = 1000;
/// An entry of the file list: the name (up to 255 bytes) and the write time at 256.
const FILE_ENT: usize = 264;

const _: () = assert!(core::mem::size_of::<S>() <= MAPS - BASE);
const _: () = assert!(ROWS + ROW_MAX * core::mem::size_of::<Row>() <= R_FE + 0x40_0000);
const _: () = assert!(FILES + FILE_MAX * FILE_ENT <= ROWS_L);

// The templates of the slot gadgets, in the order the room appends them (4.G.2.3).
const K_PLAYER: usize = 0;
const K_READY: usize = 1;
const K_LOGO: usize = 2;
const K_SIDE: usize = 3;
const K_PING: usize = 4;
const K_MEM: usize = 5;
const K_RES: usize = 6;
const K_ALLY: usize = 7;
const K_CD: usize = 8;
const K_TEAM: usize = 9;

// The stages and the pending actions of this module.
const ST_ROOM: i32 = ST_SAVE;
const P_LEAVE: i32 = P_SAVE + 1;
const P_START_ROOM: i32 = P_SAVE + 2;

/// One slot of the lobby model (4.G.2.1).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LSlot {
    /// 0 open, 1 a human on this machine, 2 a computer player on this machine, 3 a remote player, 4 blocked.
    pub ty: i32,
    pub active: i32,
    /// The game index: the slot's own number when it is in the match, 10 when it is not.
    pub gidx: i32,
    pub ready: i32,
    /// 0 to 9, 255 for none.
    pub color: i32,
    pub side: i32,
    pub watcher: i32,
    /// 0 to 4 a team, 5 none.
    pub team: i32,
    pub ping: i32,
    pub memory: i32,
    pub width: i32,
    pub height: i32,
    pub has_cd: i32,
    /// For a remote player: 1 a human, 2 a computer player.
    pub kind: i32,
    pub vmaj: i32,
    pub vmin: i32,
    pub host: i32,
    pub join_time: i32,
    pub unit_count: i32,
    pub units_created: i32,
    /// The allied-victory flag.
    pub victory: i32,
    pub allied: [u8; 10],
    pub allied_by: [u8; 10],
    pub name: [u8; 32],
}

/// The game's fields, kept in the host's slot and shown to everyone (4.G.2.1). The host's slot and the local slot's record are one
/// record here: no input tells them apart.
#[repr(C)]
pub struct Game {
    pub commander: i32,
    pub mapping: i32,
    pub los: i32,
    pub los_type: i32,
    pub watching: i32,
    pub cheating: i32,
    pub fixedloc: i32,
    pub closed: i32,
    pub locked: i32,
    pub max_units: i32,
    /// In hundreds.
    pub metal: i32,
    pub energy: i32,
    pub ping_limit: i32,
    pub map_crc: u32,
    pub map: [u8; 256],
}

#[repr(C)]
pub struct S {
    pub slots: [LSlot; 10],
    /// L's record of the game's fields; the host's slot's record is the same one when L is the host.
    pub gm: Game,
    /// The host's slot's record when the host is another slot (a model input: no input of the module carries it).
    pub gh: Game,
    /// The local slot L.
    pub local: i32,
    /// L's reject reason (4.G.2.5, step 2).
    pub reject: i32,
    /// The unit sync's all-synced (network: out of scope; 0 until the network side says).
    pub synced: i32,
    /// The saved settings' display size and maximum of units.
    pub saved_max_units: i32,
    // the room (4.G.2)
    pub dirty: i32,
    pub built: i32,
    pub base: i32,
    pub bs_index: i32,
    pub start_clock: i32,
    pub last_light: i32,
    pub min_ping: i32,
    pub chat_head: i32,
    pub chat_tail: i32,
    pub fatal: i32,
    pub started: i32,
    // the current map (4.G.3.2, 4.G.2.6)
    pub cur_ok: i32,
    pub tnt_len: i32,
    pub crc: u32,
    pub cur: [u8; 256],
    pub desc: [u8; 128],
    pub mem: [u8; 32],
    pub np: [u8; 32],
    // the selector and the viewer
    pub mp_sel: i32,
    pub sel_seen: i32,
    pub sel_handled: i32,
    pub n_maps: i32,
    pub radar_live: i32,
    pub old_map: [u8; 256],
    // the dialogs
    pub reject_slot: i32,
    pub allies_open: i32,
    pub dlg_slot: i32,
    // the unit restrictions (4.G.6)
    pub n_rows: i32,
    pub n_defs: i32,
    pub pr_clock: i32,
    pub pr_next: i32,
    pub rs_open: i32,
    // the limit lists and the saved games (4.G.7, 4.G.8)
    pub n_files: i32,
    pub list_open: i32,
    pub list_seen: i32,
    pub load_flag: i32,
    // the match record (4.G.2.10)
    pub rec: [u8; 320],
    pub sides: [[u8; 24]; 10],
    pub map_buf: [u8; 256],
    pub chat: [[u8; 32]; 30],
    pub out_rows: [[u8; 32]; 30],
}

/// One row of the unit restrictions (4.G.6.1).
#[repr(C)]
pub struct Row {
    /// The row text `<name>\r<side> <metal>M  <energy>E`, NUL ended.
    pub text: [u8; 80],
    /// The unit's name for the portrait's file.
    pub uname: [u8; 24],
    /// The definition's index (its place in the listing plus 1).
    pub idx: i32,
    /// The limit: -1 none, 0 to 100, 101 never touched.
    pub max: i32,
    pub peer: i32,
    pub old: i32,
    pub wacky: i32,
    pub crc: u32,
    /// The flag byte of the change rule (4.G.6.4).
    pub flags: i32,
    /// The portrait: its width and height (0 when none loaded), the hash of its pixels.
    pub pw: i32,
    pub ph: i32,
    pub phash: u64,
}

#[inline(always)]
unsafe fn st() -> &'static mut S {
    &mut *(BASE as *mut S)
}

#[inline(always)]
unsafe fn sl(i: usize) -> &'static mut LSlot {
    &mut *st().slots.as_mut_ptr().add(i)
}

#[inline(always)]
unsafe fn row(i: usize) -> &'static mut Row {
    &mut *((ROWS + i * core::mem::size_of::<Row>()) as *mut Row)
}

/// Makes the module's state at `Load` (FRONTEND.md): the lobby holds the local human alone, the settings their first values.
#[inline(never)]
pub unsafe fn load() {
    zero(BASE, 0x4_0000);
    let s = st();
    for i in 0..10 {
        let x = sl(i);
        x.gidx = 10;
        x.color = 255;
        x.team = 5;
    }
    let me = sl(0);
    me.ty = 1;
    me.active = 1;
    me.gidx = 0;
    me.color = 0;
    me.kind = 1;
    me.has_cd = 1;
    s.local = 0;
    s.saved_max_units = 200;
    s.gm.max_units = 200;
    s.gm.metal = 10;
    s.gm.energy = 10;
    s.gm.ping_limit = i32::MAX;
}

/// The local slot's name is the player's nickname (4.E, the settings): the multiplayer menus give it here.
#[inline(never)]
pub unsafe fn set_local_name(name: &[u8]) {
    let s = st();
    let n = name.len().min(30);
    let x = sl(s.local as usize);
    x.name = [0; 32];
    x.name[..n].copy_from_slice(&name[..n]);
}

// ---------------------------------------------------------------------------------------------------------------------
// The words of 4.G (Words, 4.G.2.1).

unsafe fn lc_i(i: usize) -> &'static mut LSlot {
    sl(i.min(9))
}

/// playing(n): active, type 1, 2 or 3, and not left the match.
unsafe fn playing(n: usize) -> bool {
    let x = lc_i(n);
    x.active != 0 && (1..=3).contains(&x.ty) && x.gidx != 10
}

unsafe fn watcher(n: usize) -> bool {
    let x = lc_i(n);
    x.active != 0 && x.watcher != 0
}

unsafe fn local(n: usize) -> bool {
    let x = lc_i(n);
    x.active != 0 && (x.ty == 1 || x.ty == 2)
}

unsafe fn local_human(n: usize) -> bool {
    let x = lc_i(n);
    x.active != 0 && x.ty == 1
}

unsafe fn local_ai(n: usize) -> bool {
    let x = lc_i(n);
    x.active != 0 && x.ty == 2
}

unsafe fn remote_human(n: usize) -> bool {
    let x = lc_i(n);
    x.active != 0 && x.ty == 3 && x.kind == 1
}

unsafe fn remote_ai(n: usize) -> bool {
    let x = lc_i(n);
    x.active != 0 && x.ty == 3 && x.kind == 2
}

/// counted(n): type 1, 2 or 3, and the player still has a unit or has made none.
unsafe fn counted(n: usize) -> bool {
    let x = lc_i(n);
    (1..=3).contains(&x.ty) && (x.unit_count != 0 || x.units_created == 0)
}

/// teamSize(a): 0 for a = 5, else the slots of team a that are playing and, when the match is running, counted.
#[inline(never)]
unsafe fn team_size(a: i32, running: bool) -> i32 {
    if a == 5 {
        return 0;
    }
    let mut c = 0;
    for n in 0..10 {
        if sl(n).team == a && playing(n) && (!running || counted(n)) {
            c += 1;
        }
    }
    c
}

unsafe fn nplayers() -> i32 {
    (0..10).filter(|&n| playing(n)).count() as i32
}

unsafe fn lloc() -> usize {
    (st().local.max(0) as usize).min(9)
}

/// The host's slot: the slot with the `host` flag; none: the local slot stands for it (4.G.2.1).
#[inline(never)]
unsafe fn host_slot() -> usize {
    for n in 0..10 {
        if sl(n).host != 0 {
            return n;
        }
    }
    lloc()
}

unsafe fn host_exists() -> bool {
    (0..10).any(|n| sl(n).host != 0)
}

unsafe fn is_host() -> bool {
    host_slot() == lloc()
}

/// The host's slot's record of the game's fields (4.G.2.1): L's own record when L is the host or no slot is.
#[inline(never)]
unsafe fn hg() -> &'static mut Game {
    let s = st();
    if host_exists() && host_slot() != lloc() {
        &mut s.gh
    } else {
        &mut s.gm
    }
}

/// The menu tick T (4.B.1) of the frame.
unsafe fn tick() -> i32 {
    menu_tick(g().frame)
}

// ---------------------------------------------------------------------------------------------------------------------
// Strings and gadgets.

/// The string builder's text as a slice that outlives the builder (a slot of the ring).
#[inline(never)]
unsafe fn dec(v: i32) -> &'static [u8] {
    let mut b = Sb::new();
    b.i(v);
    b.bytes()
}

#[inline(never)]
fn cstr(b: &[u8]) -> &[u8] {
    let mut n = 0;
    while n < b.len() && b[n] != 0 {
        n += 1;
    }
    &b[..n]
}

/// Copies `s` into the NUL-ended buffer `dst` (cut to fit).
fn put(dst: &mut [u8], s: &[u8]) {
    strcopy(dst, s);
}

/// Fit (4.G Words): while the text's width in the gadget's font is more than w - 6, its last character goes. The small font is the
/// label's and the button's with `attribs` 0x8000, else the large one.
#[inline(never)]
unsafe fn fit_len(text: &[u8], w: i32, small: bool) -> usize {
    let f = match gui::font(small) {
        Some(f) => f,
        None => return text.len(),
    };
    let mut n = text.len();
    while n > 0 && f.width(&text[..n]) > w - 6 {
        n -= 1;
    }
    n
}

unsafe fn is_small(g: &Gadget) -> bool {
    g.kind == gui::K_LABEL || g.attribs & 0x8000 != 0
}

/// A gadget by its name (the first 16 characters compared); the by-name operations do nothing when it is missing (4.G Words).
#[inline(never)]
unsafe fn by(l: &Layer, name: &[u8]) -> Option<&'static mut Gadget> {
    match gui::find_exact(l, name) {
        Some(i) => Some(gad(l, i)),
        None => None,
    }
}

unsafe fn set_txt(l: &Layer, name: &[u8], text: &[u8]) {
    if let Some(i) = gui::find_exact(l, name) {
        gui::set_text(l, i, text, true);
    }
}

unsafe fn set_active(l: &Layer, name: &[u8], on: bool) {
    if let Some(g) = by(l, name) {
        g.active = on as i32;
    }
}

/// Grayed on a slider locks it and grays its two end buttons; on a list it adds the grayed bit; on the rest it is the kit's state
/// (4.G Words).
#[inline(never)]
unsafe fn gray_idx(l: &Layer, i: usize, on: bool) {
    let g = gad(l, i);
    g.grayed = on as i32;
    if g.kind == gui::K_SLIDER {
        g.locked = on as i32;
        let grp = g.assoc;
        for j in 1..l.ngad as usize {
            let b = gad(l, j);
            if b.kind == gui::K_BUTTON && b.assoc == grp && b.attribs & 0x1800 != 0 {
                b.grayed = on as i32;
            }
        }
    } else if g.kind == gui::K_LIST {
        if on {
            g.attribs |= 0x100;
        } else {
            g.attribs &= !0x100;
        }
    }
}

unsafe fn gray(l: &Layer, name: &[u8], on: bool) {
    if let Some(i) = gui::find_exact(l, name) {
        gray_idx(l, i, on);
    }
}

unsafe fn set_stage(l: &Layer, name: &[u8], stage: i32) {
    if let Some(g) = by(l, name) {
        g.stage = stage;
    }
}

/// A slider's value (4.8.6): trunc(knob / (range - 1) x top) in single precision, 0 when range <= 1.
#[inline(never)]
unsafe fn sl_value(g: &Gadget) -> i32 {
    if g.range <= 1 {
        return 0;
    }
    let q = (g.knob as f32) / ((g.range - 1) as f32);
    (q * (g.top as f32)) as i32
}

/// Sets a slider's knob from a value (4.8.6, G-Q7): v limited to the top, f = v x (range - 1) x (1 / top) in single precision, the
/// knob f truncated, plus 1 when f is not whole. The knob is not limited to range - 1.
#[inline(never)]
unsafe fn sl_set(g: &mut Gadget, v: i32, top: i32) {
    g.top = top;
    if top <= 0 {
        g.knob = 0;
        return;
    }
    let v = v.min(top).max(0);
    let r = 1.0f32 / (top as f32);
    let f = (v as f32) * ((g.range - 1) as f32) * r;
    let mut k = f as i32;
    if f != (k as f32) {
        k += 1;
    }
    g.knob = k as i16 as i32;
}


// ---------------------------------------------------------------------------------------------------------------------
// The maps (4.G.2.6 checks, 4.G.3.1 list, 4.G.3.2 texts and picture).

use crate::tdf::{self, Tdf};

/// The section `Schema <k>` of a map file (a sub-section of `GlobalHeader`; a top-level one is never looked at, 4.C.5).
#[inline(never)]
unsafe fn schema(tf: &Tdf, k: i32) -> u32 {
    let mut nb = Sb::new();
    nb.s(t!("Schema ")).i(k);
    let gh = tf.sec(0, t!("GlobalHeader"));
    if gh != 0 {
        let s = tf.sec(gh, nb.bytes());
        if s != 0 {
            return s;
        }
    }
    0
}

/// Whether the section is a multiplayer schema: its `type` is `Network 1` to `Network 4` (4.G.3.1).
#[inline(never)]
unsafe fn is_net(tf: &Tdf, sc: u32) -> bool {
    match tf.get(sc, t!("type")) {
        Some(ty) => eq_ci(ty, t!("Network 1")) || eq_ci(ty, t!("Network 2")) || eq_ci(ty, t!("Network 3")) || eq_ci(ty, t!("Network 4")),
        None => false,
    }
}

/// Whether the map file `maps/<base>.OTA` makes an entry of the list (4.G.3.1, step 2).
#[inline(never)]
unsafe fn map_listed(base: &[u8]) -> bool {
    let m = tmp_mark();
    let mut ok = false;
    let mut p = Sb::new();
    p.s(t!("maps/")).s(base).s(t!(".OTA"));
    if let Some(tf) = tdf::load_tmp(p.bytes()) {
        if tf.sec(0, t!("GlobalHeader")) != 0 {
            let mut k = 0;
            loop {
                let sc = schema(&tf, k);
                if sc == 0 {
                    break;
                }
                if is_net(&tf, sc) {
                    ok = true;
                }
                k += 1;
            }
        }
    }
    tmp_release(m);
    ok
}

/// The number of `StartPos` sub-sections of a schema's `specials` (4.C.5, the count of a candidate).
#[inline(never)]
unsafe fn start_count(tf: &Tdf, sc: u32) -> i32 {
    let sp = tf.sec(sc, t!("specials"));
    let mut c = 0;
    if sp != 0 {
        let mut ch = tf.first(sp);
        while ch != 0 {
            if tf.is_sec(ch) {
                if let Some(w) = tf.get(ch, t!("specialwhat")) {
                    if starts_ci(w, t!("StartPos")) {
                        c += 1;
                    }
                }
            }
            ch = tf.next(ch);
        }
    }
    c
}

#[inline(never)]
fn base_of(name: &[u8]) -> &[u8] {
    let mut end = name.len();
    for (i, &c) in name.iter().enumerate() {
        if c == b'.' {
            end = i;
        }
    }
    &name[..end]
}

unsafe fn map_name_at(r: usize) -> &'static [u8] {
    cstr_at(MAPN + r * MAP_NAME)
}

/// The list of maps for the game (4.G.3.1, step 2): every `maps\*.ota` whose header has a multiplayer schema, sorted without regard
/// to case (a stable insertion sort). `first_only` stops at the first map of the listing. Returns the number of maps.
#[inline(never)]
unsafe fn maps_build(first_only: bool) -> usize {
    let m = tmp_mark();
    let (arr, n) = crate::fs::list(t!("maps/*.ota"));
    let mut c = 0usize;
    for i in 0..n {
        let name = crate::fs::list_name(arr, i);
        if name == t!(".") || name == t!("..") {
            continue;
        }
        let base = base_of(name);
        if c < MAP_MAX && base.len() < MAP_NAME && map_listed(base) {
            let k = base.len().min(MAP_NAME - 1);
            zero(MAPN + c * MAP_NAME, MAP_NAME);
            copy(MAPN + c * MAP_NAME, base.as_ptr() as usize, k);
            c += 1;
            if first_only {
                break;
            }
        }
    }
    tmp_release(m);
    if !first_only {
        sort_rows(MAPN, MAP_NAME, c, name_after);
        // the kit's rows of the list
        for i in 0..c {
            zero(MAPS + i * 32, 32);
            copy(MAPS + i * 32, MAPN + i * MAP_NAME, map_name_at(i).len().min(31));
        }
    }
    c
}

/// The map list's order: without regard to case (a stable sort).
unsafe fn name_after(a: usize, b: usize) -> bool {
    cmp_ci(cstr_at(a), cstr_at(b)) == core::cmp::Ordering::Greater
}

/// The saved games' order: the latest write time first.
unsafe fn newer_first(a: usize, b: usize) -> bool {
    r32(a + 256) < r32(b + 256)
}

/// The checksum of n bytes (4.G.2.6): four bytes a, b, c, e fed one byte at a time.
struct Chk {
    a: u32,
    b: u32,
    c: u32,
    e: u32,
    i: u32,
}

impl Chk {
    fn new() -> Chk {
        Chk { a: 0, b: 0, c: 0, e: 0, i: 0 }
    }
    fn feed(&mut self, d: &[u8]) {
        for &x in d {
            let x = x as u32;
            self.a = (self.a + x) & 255;
            self.b ^= x;
            self.c = (self.c + ((self.i & 255) ^ x)) & 255;
            self.e ^= (self.i + x) & 255;
            self.i = self.i.wrapping_add(1);
        }
    }
    fn done(&self) -> u32 {
        (self.e << 24) | (self.c << 16) | (self.b << 8) | self.a
    }
}

/// The checksum of `size` bytes of the file from `pos`, read with `ReadAt` in pieces.
#[inline(never)]
unsafe fn chk_range(path: &[u8], pos: usize, size: usize) -> u32 {
    let m = tmp_mark();
    let buf = tmp_alloc(4096);
    let b = {
        let mut sb = Sb::new();
        for &c in path {
            sb.c(if c == b'/' { b'\\' } else { c });
        }
        sb
    };
    let mut ck = Chk::new();
    let mut done = 0usize;
    while done < size {
        let n = (size - done).min(4096);
        let got = files::ReadAt(b.ptr(), buf as i32, (pos + done) as i32, n as i32);
        if got <= 0 {
            break;
        }
        ck.feed(bytes(buf, got as usize));
        done += got as usize;
    }
    tmp_release(m);
    ck.done()
}

/// The checksum of a whole file (a unit's `.fbi`, 4.G.7.3) from its bytes.
fn chk_bytes(d: &[u8]) -> u32 {
    let mut ck = Chk::new();
    ck.feed(d);
    ck.done()
}

/// The local map checksum (4.G.2.6): the header checksum (G-Gap 5: the module cannot read the engine's section checksum, it reads 0)
/// exclusive or the checksum of the TNT's first 0x40 bytes, its plot data and its feature data; 0 for a TNT that is missing or whose
/// first field is not 0x2000.
#[inline(never)]
unsafe fn map_checksum(name: &[u8]) -> u32 {
    let mut p = Sb::new();
    p.s(t!("maps/")).s(name).s(t!(".tnt"));
    let path = p.bytes();
    let m = tmp_mark();
    let hdr = tmp_alloc(0x40);
    zero(hdr, 0x40);
    let mut sb = Sb::new();
    for &c in path {
        sb.c(if c == b'/' { b'\\' } else { c });
    }
    let got = files::ReadAt(sb.ptr(), hdr as i32, 0, 0x40);
    let mut r = 0u32;
    if got >= 0x40 && r32(hdr) == 0x2000 {
        r = chk_bytes(bytes(hdr, 0x40));
        let (w, h) = (r32(hdr + 4) as usize, r32(hdr + 8) as usize);
        r ^= chk_range(path, r32(hdr + 0x10) as usize, w.wrapping_mul(h).wrapping_mul(4));
        let nf = r32(hdr + 0x1c) as usize;
        if nf != 0 {
            r ^= chk_range(path, r32(hdr + 0x20) as usize, nf.wrapping_mul(0x84));
        }
    }
    tmp_release(m);
    r
}

/// The map's memory tier (4.G.2.6) from the size of its TNT file.
#[inline(never)]
unsafe fn map_tier() -> i32 {
    let n = st().tnt_len as u32;
    if n < 0x3e6666 {
        16
    } else if n < 0x600000 {
        24
    } else if n < 0x800000 {
        32
    } else if n < 0xa00000 {
        48
    } else if n < 0xc00000 {
        64
    } else {
        128
    }
}

/// "Loading the map `name`" (4.C.5, 4.G.3.2): its `.OTA` as a TDF with a `GlobalHeader` and a start position in a multiplayer schema; the
/// header's texts and the TNT's size and checksum are kept. False (nothing changed) when it fails.
#[inline(never)]
unsafe fn map_load(name: &[u8]) -> bool {
    // the map that is loaded already is not read again (the engine reads a map's checksum once and keeps it)
    if st().cur_ok != 0 && cstr(&st().cur) == name {
        return true;
    }
    let m = tmp_mark();
    let mut ok = false;
    let mut p = Sb::new();
    p.s(t!("maps/")).s(name).s(t!(".OTA"));
    if let Some(tf) = tdf::load_tmp(p.bytes()) {
        let gh = tf.sec(0, t!("GlobalHeader"));
        let mut any = false;
        let mut k = 0;
        loop {
            let sc = schema(&tf, k);
            if sc == 0 {
                break;
            }
            if is_net(&tf, sc) && start_count(&tf, sc) != 0 {
                any = true;
            }
            k += 1;
        }
        if gh != 0 {
            // the header is read before the schema choice: a load that fails there has the asked name and the new map's texts
            let s = st();
            put(&mut s.desc, tf.get(gh, t!("missiondescription")).unwrap_or(t!("No description available")));
            put(&mut s.mem, tf.get(gh, t!("memory")).unwrap_or(b""));
            put(&mut s.np, tf.get(gh, t!("numplayers")).unwrap_or(b""));
            ok = any;
            if !any {
                put(&mut s.cur, name);
                s.cur_ok = 0;
            }
        }
    }
    tmp_release(m);
    if ok {
        let s = st();
        put(&mut s.cur, name);
        s.cur_ok = 1;
        let mut tp = Sb::new();
        tp.s(t!("maps/")).s(name).s(t!(".tnt"));
        s.tnt_len = crate::fs::length(tp.bytes()) as i32;
        s.crc = map_checksum(name);
    }
    ok
}

unsafe fn cur_name() -> &'static [u8] {
    cstr_at(st().cur.as_ptr() as usize)
}

/// The map's picture (4.G.3.2, 4.C.6): made from the TNT's minimap into the 125 by 125 picture of the hot spot `MAPPIC`.
unsafe fn map_picture(l: &Layer, name: &[u8]) {
    let m = tmp_mark();
    map_picture_in(l, name);
    tmp_release(m);
}

#[inline(never)]
unsafe fn map_picture_in(l: &Layer, name: &[u8]) {
    let g_ = match by(l, t!("MAPPIC")) {
        Some(g) => g,
        None => return,
    };
    let mut p = Sb::new();
    p.s(t!("maps/")).s(name).s(t!(".TNT"));
    let hdr = tmp_alloc(64);
    zero(hdr, 64);
    if crate::fs::read_range(p.bytes(), 0, hdr, 0x30) < 0x30 {
        g_.hotspot_pic = 0;
        return;
    }
    let cw = r32(hdr + 4) as i32;
    let ch = r32(hdr + 8) as i32;
    let off = r32(hdr + 0x28) as usize;
    let dim = tmp_alloc(8);
    if r32(hdr + 0x2c) & 1 == 0 || off == 0 || crate::fs::read_range(p.bytes(), off, dim, 8) < 8 {
        g_.hotspot_pic = 0;
        return;
    }
    let (tw, th) = (r32(dim) as usize, r32(dim + 4) as usize);
    let tx = tmp_alloc(252 * 252);
    if tw != 252 || th != 252 || crate::fs::read_range(p.bytes(), off + 8, tx, 252 * 252) < 252 * 252 {
        g_.hotspot_pic = 0;
        return;
    }
    // the products of the formula stay below 2^31 for the sizes the game makes (4.C.6, 5.C.6); a header beyond them has no picture
    if cw > 4000 || ch > 4000 {
        g_.hotspot_pic = 0;
        return;
    }
    let mw = 16 * cw - 32;
    let mh = 16 * ch - 128;
    if mw <= 0 || mh <= 0 {
        g_.hotspot_pic = 0;
        return;
    }
    let s_ = 125i32;
    let (dwx, dhy, sw, sh, ox, oy);
    if mw >= mh {
        dwx = s_;
        dhy = mh * s_ / mw;
        sw = 252;
        sh = mh * 252 / mw;
        ox = 0;
        oy = (s_ - dhy) / 2;
    } else {
        dwx = mw * s_ / mh;
        dhy = s_;
        sw = mw * 252 / mh;
        sh = 252;
        ox = (s_ - dwx) / 2;
        oy = 0;
    }
    let dty = ((sh - 1) << 16) / dhy.max(1);
    let rs = ((sw - 1) << 16) / dwx.max(1);
    let out = tmp_alloc(125 * 125);
    zero(out, 125 * 125);
    for r in 0..dhy {
        for k in 0..dwx {
            if oy + r <= 123 && ox + k <= 123 {
                let v = r8(tx + (((r * dty) >> 16) * 252 + ((k * rs) >> 16)) as usize);
                w8(out + ((oy + r) * 125 + ox + k) as usize, v);
            }
        }
    }
    let h1 = hb(bytes(tx, 252 * 252));
    let h2 = hb(bytes(out, 125 * 125));
    let mut na = Sb::new();
    na.s(t!("@RADARPIC:252x252:")).hex(h1, 16);
    let mut nt = Sb::new();
    nt.s(t!("@TEMP RADAR PIC:252x252:")).hex(h1, 16);
    display::TargetCreate(cs(t!("TEMP RADAR PIC")), 252, 252);
    display::Picture(na.ptr(), 252, 252, 0, 0, 0, tx as i32);
    display::Target(cs(t!("TEMP RADAR PIC")));
    display::Sprite(na.ptr(), 0, 0);
    let s = st();
    if s.radar_live != 0 {
        display::TargetFree(cs(t!("RADARPIC")));
    }
    display::TargetCreate(cs(t!("RADARPIC")), 125, 125);
    s.radar_live = 1;
    display::Target(cs(t!("RADARPIC")));
    display::Clear(0);
    display::Picture(nt.ptr(), 252, 252, 0, 0, 0, tx as i32);
    let q = tmp_alloc(64);
    let dst = [ox, oy, ox + dwx, oy, ox + dwx, oy + dhy, ox, oy + dhy];
    let src = [0, 0, sw - 1, 0, sw - 1, sh - 1, 0, sh - 1];
    for k in 0..8 {
        wi32(q + k * 4, dst[k]);
        wi32(q + 32 + k * 4, src[k]);
    }
    display::Quad(nt.ptr(), q as i32, (q + 32) as i32);
    display::TargetFree(cs(t!("TEMP RADAR PIC")));
    let mut no = Sb::new();
    no.s(t!("@RADARPIC:125x125:")).hex(h2, 16);
    display::Picture(no.ptr(), 125, 125, 0, 0, 0, out as i32);
    g_.hotspot_pic = 2;
    put(&mut g_.pic_path, no.bytes());
    g_.nframes = 125;
    g_.itemh = 125;
}

/// The current map's texts and picture on the top layer (4.G.3.2): `MAPNAME`, `SIZE`, `MAPPIC`, `DESCRIPTION`; the changed flag is set.
#[inline(never)]
unsafe fn map_texts(l: &Layer) {
    let s = st();
    set_txt(l, t!("MAPNAME"), cur_name());
    let mut sb = Sb::new();
    sb.s(cstr(&s.mem)).s(t!("  Players: ")).s(cstr(&s.np));
    set_txt(l, t!("SIZE"), sb.bytes());
    map_picture(l, cur_name());
    set_txt(l, t!("DESCRIPTION"), cstr(&s.desc));
    gui::w().changed = 1;
}

/// The map's change rule (4.G.3.1): the map of a row is loaded; when that fails `MAPPIC` is inactive, else active and its texts are
/// shown.
#[inline(never)]
unsafe fn map_rule(l: &Layer, name: &[u8]) {
    if map_load(name) {
        set_active(l, t!("MAPPIC"), true);
        map_texts(l);
    } else {
        set_active(l, t!("MAPPIC"), false);
    }
}

/// Frees what the map's picture holds (the cleanup of the selector and the viewer).
#[inline(never)]
unsafe fn map_free() {
    let s = st();
    if s.radar_live != 0 {
        display::TargetFree(cs(t!("RADARPIC")));
        s.radar_live = 0;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The common parts of the dialogs: opening, the logos, the player list, the teams (4.G.1, 4.G.2.7, 4.G.5.2).

/// The layer just opened: its keyboard mode on and one redraw (4.G.1, "The opening sequence of every screen of this chapter").
unsafe fn open_done(l: &mut Layer) {
    l.kbmode = 1;
    gui::redraw(l, l.modes & gui::M_NOBG == 0, false);
}

/// A hot spot that shows frame `color` of the entry `32xlogos` of `textures/logos.gaf` (4.G.2.3, 4.G.4.2, 4.G.5.2).
#[inline(never)]
unsafe fn set_logo(g: &mut Gadget, color: i32) {
    g.hotspot_pic = 1;
    put(&mut g.pic_path, t!("textures/logos.gaf"));
    put(&mut g.ent_name, t!("32xlogos"));
    g.frame_base = color;
}

#[inline(never)]
unsafe fn name_n(base: &[u8], n: usize) -> Sb {
    let mut b = Sb::new();
    b.s(base).i(n as i32);
    b
}

unsafe fn by_n(l: &Layer, base: &[u8], n: usize) -> Option<&'static mut Gadget> {
    let b = name_n(base, n);
    by(l, b.bytes())
}

/// The player list of the control and allies dialogs (4.G.5.2): for the slots that qualify, the rows PLAYER, LOGO, ALLY and TEAMICONS;
/// the match is running. The control dialog (`control`) leaves the local slot out and takes the first nine.
#[inline(never)]
unsafe fn player_list(l: &Layer, control: bool) {
    for i in 0..10 {
        for k in 0..4 {
            let b = match k {
                0 => t!("PLAYER"),
                1 => t!("LOGO"),
                2 => t!("ALLY"),
                _ => t!("TEAMICONS"),
            };
            if let Some(g) = by_n(l, b, i) {
                g.active = 0;
            }
        }
    }
    let loc = lloc();
    let mut n = 0usize;
    for i in 0..10 {
        let x = lc_i(i);
        let q = !watcher(i) && playing(i) && (i != loc || !control) && counted(i) && x.color != 255;
        if !q || n >= 10 || (control && n >= 9) {
            continue;
        }
        let len = cstr(&x.name).len().min(127);
        if let Some(g) = by_n(l, t!("PLAYER"), n) {
            let gi = gui::find_exact(l, g.name()).unwrap_or(0);
            gui::set_text(l, gi, &x.name[..len], true);
            g.active = 1;
            let mut nm = Sb::new();
            nm.s(t!("LIVEPLYR")).i(i as i32);
            g.set_name(nm.bytes());
        }
        if let Some(g) = by_n(l, t!("ALLY"), n) {
            let lo = lc_i(loc);
            let can = playing(i) && x.ty == 3 && x.kind != 2 && counted(i) && lo.active != 0 && (1..=3).contains(&lo.ty) && lo.gidx != 10 && counted(loc);
            g.active = can as i32;
            let mut nm = Sb::new();
            nm.s(t!("LIVEALLY")).i(i as i32);
            g.set_name(nm.bytes());
            g.grayed = (x.team == lo.team && x.team != 5) as i32;
        }
        if let Some(g) = by_n(l, t!("TEAMICONS"), n) {
            g.active = 1;
            // grayed unless the slot is active with type 1 or 2 and the match is not running (a dialog opened over a battle: always)
            g.grayed = 1;
        }
        if let Some(g) = by_n(l, t!("LOGO"), n) {
            g.active = 1;
            g.attribs &= !1;
            set_logo(g, x.color);
        }
        n += 1;
    }
}

/// The ally buttons' stages (4.G.5.3), on the allies layer.
#[inline(never)]
unsafe fn ally_stages(l: &Layer) {
    let loc = lloc();
    let lo = lc_i(loc);
    for i in 0..10 {
        let x = lc_i(i);
        if i == loc || x.active == 0 || x.watcher != 0 || !(1..=3).contains(&x.ty) || x.gidx == 10 || !counted(i) || x.color == 255 {
            continue;
        }
        let mut nm = Sb::new();
        nm.s(t!("LIVEALLY")).i(i as i32);
        if let Some(g) = by(l, nm.bytes()) {
            g.stage = lo.allied_by[i] as i32 * 2 + lo.allied[i] as i32;
        }
    }
    gui::w().changed = 1;
}

/// The mutual alliances (4.G.2.7).
#[inline(never)]
unsafe fn mutual_alliances() {
    for n in 0..10 {
        let x = sl(n);
        if x.active == 0 || !(1..=3).contains(&x.ty) || x.gidx == 10 {
            continue;
        }
        for k in 0..10 {
            let y = sl(k);
            if (y.ty != 0 && y.team == x.team && x.team != 5) || k == n {
                x.allied[k] = 1;
                x.allied_by[k] = 1;
                x.victory = 1;
                y.victory = 1;
            }
        }
        if team_size(x.team, false) < 2 {
            x.victory = 0;
        }
    }
}

/// The team icons (4.G.2.7): the stage of `TEAMICONS<k>` of every slot that has one; the screen is marked dirty.
#[inline(never)]
unsafe fn team_icons(l: &Layer, running: bool) {
    let mut cnt = 0usize;
    for n in 0..10 {
        let x = sl(n);
        if !(playing(n) && x.ty != 4 && (!running || (counted(n) && x.color != 255))) {
            continue;
        }
        let k = if running { cnt } else { n };
        let sz = team_size(x.team, running);
        let stage = if x.team == 5 || sz == 0 {
            10
        } else if sz == 1 {
            2 * x.team + 1
        } else {
            2 * x.team
        };
        if let Some(g) = by_n(l, t!("TEAMICONS"), k) {
            g.stage = stage;
        }
        cnt += 1;
    }
    st().dirty = 1;
}

/// A message box (4.F.9) with the text, wide `wrap`, `OK` shown and its width fitted.
unsafe fn msg(text: &[u8], wrap: i32) {
    crate::fe_msg::open(text, wrap, true, true);
}

// ---------------------------------------------------------------------------------------------------------------------
// The multiplayer map selector and the map viewer (4.G.3).

/// The row of the list `MAPNAMES` becomes the first shown row and the selected one (4.G.3.1, step 4), the slider follows.
#[inline(never)]
unsafe fn list_to_row(l: &Layer, li: usize, row: i32) {
    let (assoc, step, h, n) = {
        let g = gad(l, li);
        (g.assoc, g.itemh.max(1), g.h, g.nrows)
    };
    let f = h / step;
    let largest = if f >= 1 && f < n { n - f } else if f >= n { 0 } else { n - 1 };
    let first = row.min(largest).max(0);
    let g = gad(l, li);
    g.first_row = first;
    g.sel = first;
    for j in 1..l.ngad as usize {
        let b = gad(l, j);
        if b.kind == gui::K_SLIDER && b.assoc == assoc && b.w < b.h && largest > 0 {
            b.knob = ((b.range as f64) * (first as f64) / (largest as f64)) as i32;
        }
    }
}

/// Opens the selector (4.G.3.1). Called by `MAP` for the host and by `START` when no map is chosen.
#[inline(never)]
unsafe fn open_selector() {
    let s = st();
    put(&mut s.old_map, cur_name());
    let n = maps_build(false);
    s.n_maps = n as i32;
    if cur_name().is_empty() || n == 0 {
        msg(t!("There are no multiplayer maps to choose from"), 320);
        return;
    }
    if !gui::open(t!("SELMAP.GUI"), gui::M_DIM | gui::M_CENTRED | gui::M_NOBG, gui::LK_FE) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    backing_target(l, t!("DSELECTMAP2.PCX"));
    s.mp_sel = 1;
    s.sel_seen = -1;
    if let Some(li) = gui::find_exact(l, t!("MAPNAMES")) {
        {
            let g = gad(l, li);
            g.rows = MAPS as u32;
            g.nrows = n as i32;
            g.first_row = 0;
            g.sel = 0;
            g.attribs |= 0x10;
        }
        gui::bar_from_list(l, li);
        let mut row = 0;
        for r in 0..n {
            if map_name_at(r) == cstr(&s.old_map) {
                row = r as i32;
                break;
            }
        }
        list_to_row(l, li, row);
        sel_check(l);
    }
    open_done(l);
}

/// The list's change rule (4.G.3.1): a changed selected row loads its map.
#[inline(never)]
unsafe fn sel_check(l: &Layer) {
    let s = st();
    if s.mp_sel == 0 {
        return;
    }
    if let Some(g) = by(l, t!("MAPNAMES")) {
        if g.sel != s.sel_seen && g.sel >= 0 && g.sel < s.n_maps {
            s.sel_seen = g.sel;
            let mut e = [0u8; 32];
            put(&mut e, map_name_at(g.sel as usize));
            map_rule(l, cstr(&e));
        }
    }
}

/// The selector's controls (4.G.3.1). True when it stays.
#[inline(never)]
unsafe fn sel_selected(l: &mut Layer, gi: usize) -> bool {
    let s = st();
    let n = gad(l, gi).name();
    if n == t!("MAPNAMES") || n == t!("LOAD") {
        play(t!("MULTI"));
        let sel = by(l, t!("MAPNAMES")).map(|g| g.sel).unwrap_or(-1);
        // L's record: the selected row's name and the map checksum, whatever the load made of the map (broadcast, event 5, game info:
        // out of scope)
        let mut nm = [0u8; 256];
        if sel >= 0 && sel < s.n_maps {
            put(&mut nm, map_name_at(sel as usize));
            map_load(cstr(&nm));
        } else {
            put(&mut nm, cur_name());
        }
        let g = &mut s.gm;
        put(&mut g.map, cstr(&nm));
        g.map_crc = s.crc;
        for k in 0..10 {
            if !local(k) {
                sl(k).ready = 0;
            }
        }
        s.dirty = 1;
        s.sel_handled = 1;
        return false;
    }
    if n == t!("PREVMENU") {
        play(t!("PREVIOUS"));
        map_load(cstr(&s.old_map));
        s.sel_handled = 1;
        return false;
    }
    gui::w().hot = -1;
    true
}

/// The selector's cleanup (4.G.3.1): the picture and the lists are freed, the old map's name is dropped.
#[inline(never)]
unsafe fn selector_closed() {
    let s = st();
    if s.mp_sel == 0 {
        return;
    }
    if s.sel_handled == 0 {
        // closed by another owner's rule (fe.rs routes SELMAP.GUI to fe_skirm): the cancel, the old map is loaded again
        map_load(cstr(&s.old_map));
        s.dirty = 1;
    }
    map_free();
    s.mp_sel = 0;
    s.sel_handled = 0;
    s.old_map = [0; 256];
}

/// Opens the viewer (4.G.3.3).
#[inline(never)]
unsafe fn open_viewer() {
    if !gui::open(t!("VIEWMAP.GUI"), gui::M_DIM | gui::M_CENTRED, gui::LK_FE) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    backing_target(l, t!("DVIEWMAP.PCX"));
    if let Some(g) = by(l, t!("MAPPIC")) {
        g.attribs |= 1;
    }
    map_texts(l);
    open_done(l);
}

// ---------------------------------------------------------------------------------------------------------------------
// The reject question, the control dialog and the allies dialog (4.G.4, 4.G.5).

/// The reject question for slot `i` (4.G.4.1).
#[inline(never)]
unsafe fn open_reject(i: usize) {
    if !gui::open(t!("YESORNO.GUI"), gui::M_CENTRED, gui::LK_FE) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    st().reject_slot = i as i32;
    set_txt(l, t!("CHOICE1"), t!("Yes"));
    set_txt(l, t!("CHOICE2"), t!("No"));
    let mut b = Sb::new();
    b.s(t!("Reject ")).s(cstr(&lc_i(i).name)).c(b'?');
    set_txt(l, t!("TITLE"), b.bytes());
    open_done(l);
}

/// The lobby model of a dialog opened over a battle (4.G, Words: "In a match, `ViewPlayer.type`"): the slots are the view's players, the local
/// slot is the controller. What the view lacks (the team, `alliedBy`, whether a player of another machine is human, 4.G.5.1) is the lobby's
/// default: team 5, `alliedBy` 0, a human. The fields the room keeps (ready, ping, the game's fields) stay as they are.
#[inline(never)]
unsafe fn model_from_view() {
    let v = crate::mem::g().view;
    if v == 0 {
        return;
    }
    let s = st();
    s.local = (r8(v + crate::view::V_CONTROLLER) as i32).min(9);
    for i in 0..10usize {
        let p = v + crate::view::V_PLAYERS + i * crate::view::P_SIZE;
        let x = sl(i);
        x.active = (r8(p + crate::view::P_ACTIVE) != 0) as i32;
        x.ty = r8(p + crate::view::P_TYPE) as i32;
        x.color = r8(p + crate::view::P_COLOR) as i32;
        x.watcher = (r8(p + crate::view::P_WATCHING) != 0) as i32;
        x.unit_count = r16(p + crate::view::P_UNIT_COUNT) as i32;
        x.units_created = r32(p + crate::view::P_UNITS_CREATED) as i32;
        x.gidx = i as i32;
        x.kind = if x.ty == 3 { 1 } else { 0 };
        x.team = 5;
        x.allied_by = [0; 10];
        let nm = v + crate::view::V_PLAYER_NAMES + i * 32;
        x.name = [0; 32];
        for k in 0..31 {
            x.name[k] = r8(nm + k) as u8;
        }
    }
    // L's `allied[i]` is the view's `allied` (1 for a player allied to the viewer)
    let loc = lloc();
    for i in 0..10usize {
        let p = v + crate::view::V_PLAYERS + i * crate::view::P_SIZE;
        sl(loc).allied[i] = r8(p + crate::view::P_ALLIED) as u8;
    }
}

/// The control dialog (4.G.4.2), opened over a battle by the tab menu's `CONTROL`; nothing opens for a watcher.
#[inline(never)]
pub unsafe fn open_control() {
    model_from_view();
    if lc_i(lloc()).watcher != 0 {
        return;
    }
    if !gui::open(t!("CONTROL.GUI"), gui::M_DIM, gui::LK_FE) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    player_list(l, true);
    set_stage(l, t!("WATCHING"), st().gm.watching);
    gui::w().changed = 1;
    // over a battle the layer's own target is the one the redraw draws on (the interface's dialogs do the same)
    crate::ui::target_layer(l);
    open_done(l);
}

/// The allies dialog (4.G.5.1), opened over a battle by the tab menu's `ALLIES`.
#[inline(never)]
pub unsafe fn open_allies() {
    model_from_view();
    if !gui::open(t!("ALLIES.GUI"), gui::M_DIM, gui::LK_FE) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    // the names of the ten ALLYx and of the ten TEAMICONSx are made ALLY0 to ALLY9 and TEAMICONS0 to TEAMICONS9 in file order
    let (mut a, mut tm) = (0usize, 0usize);
    for i in 1..l.ngad as usize {
        let g = gad(l, i);
        if g.name() == t!("ALLYx") {
            let nm = name_n(t!("ALLY"), a);
            g.set_name(nm.bytes());
            a += 1;
        } else if g.name() == t!("TEAMICONSx") {
            let nm = name_n(t!("TEAMICONS"), tm);
            g.set_name(nm.bytes());
            tm += 1;
        }
    }
    let s = st();
    s.allies_open = 1;
    player_list(l, false);
    ally_stages(l);
    team_icons(l, true);
    let loc = lloc();
    let lo = lc_i(loc);
    if let Some(i) = gui::find_exact(l, t!("VICTORY")) {
        gad(l, i).stage = lo.victory;
        gray_idx(l, i, team_size(lo.team, true) > 1 || lo.watcher != 0);
    }
    crate::ui::target_layer(l);
    open_done(l);
}

// ---------------------------------------------------------------------------------------------------------------------
// The multiplayer battle room (4.G.2): opening, the slot gadgets, the rows, the frame.

#[inline(never)]
unsafe fn room_layer() -> Option<&'static mut Layer> {
    match gui::find_layer(t!("LOUNGE2.GUI")) {
        Some(i) => Some(gui::layer(i)),
        None => None,
    }
}

unsafe fn all_ready() -> bool {
    (0..10).all(|n| !playing(n) || sl(n).ready != 0)
}

/// Whether the map's checksum matches the host's (4.G.2.6).
#[inline(never)]
unsafe fn crc_match() -> bool {
    let s = st();
    if s.cur_ok == 0 || s.tnt_len == 0 {
        return false;
    }
    if !host_exists() {
        return true;
    }
    let h = sl(host_slot());
    let new_enough = h.vmaj >= 2 || (h.vmaj == 1 && h.vmin >= 2);
    !new_enough || s.crc == hg().map_crc
}

/// A fatal message: the game ends with it (4.G.2.2 step 13): the box opens and the frontend leaves when it is closed.
unsafe fn fatal(text: &[u8]) {
    st().fatal = 1;
    msg(text, 320);
}

/// The slot gadget of template `k` for slot `p` (4.G.2.3).
unsafe fn sg(l: &Layer, k: usize, p: usize) -> &'static mut Gadget {
    gad(l, st().base as usize + p * 10 + k)
}

#[inline(never)]
unsafe fn template_name(k: usize) -> &'static [u8] {
    match k {
        0 => t!("PLAYERx"),
        1 => t!("READYx"),
        2 => t!("LOGOx"),
        3 => t!("SIDEx"),
        4 => t!("PINGx"),
        5 => t!("MEMx"),
        6 => t!("RESx"),
        7 => t!("ALLYx"),
        8 => t!("CDx"),
        _ => t!("TEAMICONSx"),
    }
}

/// A button becomes a label (4.G.2.3): its text fitted, its y + 2, `attribs` 0x10.
#[inline(never)]
unsafe fn to_label(g: &mut Gadget) {
    let n = fit_len(g.text(), g.w, true);
    g.tlen = n as i32;
    zero(g.text.as_mut_ptr() as usize + n, 128 - n);
    g.kind = gui::K_LABEL;
    g.y += 2;
    g.attribs = 0x10;
    g.quick = 0;
    g.stages = 0;
    g.colorf = 0;
}

/// The change of the copy of template `k` for slot `p` (4.G.2.3, the table).
#[inline(never)]
unsafe fn slot_rules(g: &mut Gadget, k: usize, p: usize, idx: usize) {
    let loc = lloc();
    let x = lc_i(p);
    match k {
        K_PLAYER => {
            if p == loc {
                if g.kind == gui::K_BUTTON {
                    to_label(g);
                }
                g.attribs = 1;
            } else {
                g.attribs |= 0x8000;
            }
        }
        K_READY => {
            if p != loc {
                g.grayed = 1;
                g.status = 0;
            } else {
                g.quick = b'r' as i32;
            }
        }
        K_LOGO => {
            g.active = local(p) as i32;
            g.attribs |= 1;
            set_logo(g, x.color);
        }
        K_SIDE => {
            g.grayed = (!local(p)) as i32;
            g.active = 0;
        }
        K_RES => {
            if p != loc && g.kind == gui::K_BUTTON {
                to_label(g);
                g.attribs = 0x10;
            }
            if x.active != 0 && x.ty == 2 {
                g.active = 0;
            }
        }
        K_ALLY => {
            if p == loc {
                g.active = 0;
            }
        }
        K_TEAM => {
            g.active = 0;
            g.stage = 10;
        }
        _ => {}
    }
    let _ = idx;
}

/// Builds the slot gadgets (4.G.2.3): after the file's gadgets, for each slot one copy of each template; a second build drops what the
/// first made.
#[inline(never)]
unsafe fn build_slots(l: &mut Layer) {
    let s = st();
    if s.base == 0 {
        s.base = l.ngad;
    } else {
        l.ngad = s.base;
    }
    let mut ti = [0usize; 10];
    for k in 0..10 {
        ti[k] = gui::find_exact(l, template_name(k)).unwrap_or(0);
    }
    let sz = core::mem::size_of::<Gadget>();
    for p in 0..10 {
        for k in 0..10 {
            let Some(ni) = new_gadget(l) else { continue };
            copy(gad(l, ni) as *mut Gadget as usize, gad(l, ti[k]) as *mut Gadget as usize, sz);
            let g = gad(l, ni);
            let mut nm = Sb::new();
            let tn = g.name();
            nm.s(&tn[..tn.len().saturating_sub(1)]).i(p as i32);
            g.set_name(nm.bytes());
            g.y += 20 * p as i32;
            g.assoc = 0;
            g.active = 1;
            slot_rules(g, k, p, ni);
        }
    }
    // READY<L> is the layer's Enter gadget
    l.enter_g = (s.base as usize + lloc() * 10 + K_READY) as i32;
    s.built = 1;
}

/// R1 (4.G.2.4): the chat ring, 30 lines; the rows of `OUTPUT` are the lines from head to tail.
#[inline(never)]
unsafe fn r1_chat(l: &Layer) {
    let s = st();
    let mut n = (s.chat_tail - s.chat_head + 30) % 30;
    let lh = gui::font(false).map(|f| f.lh()).unwrap_or(14);
    if n > 96 / (lh + 2) {
        s.chat_head = (s.chat_head + 1) % 30;
        n -= 1;
    }
    for r in 0..n {
        let src = &s.chat[((s.chat_head + r) % 30) as usize];
        s.out_rows[r as usize] = *src;
    }
    if let Some(g) = by(l, t!("OUTPUT")) {
        g.rows = s.out_rows.as_ptr() as u32;
        g.nrows = n;
        g.first_row = 0;
        g.sel = 0;
    }
}

/// R2: the seven option buttons' stages from the host's slot (4.G.2.4).
#[inline(never)]
unsafe fn r2_options(l: &Layer) {
    let g = &*hg();
    set_stage(l, t!("COMMANDER"), g.commander);
    set_stage(l, t!("MAPPING"), (g.mapping == 0) as i32);
    set_stage(l, t!("LOSTYPE"), if g.los == 0 { 2 } else if g.los_type == 1 { 0 } else { 1 });
    set_stage(l, t!("WATCHING"), g.watching);
    set_stage(l, t!("CHEATING"), g.cheating);
    set_stage(l, t!("FIXEDLOC"), g.fixedloc);
    set_stage(l, t!("GAMEOPEN"), (g.closed == 0) as i32);
}

/// R3: the map name (4.G.2.4).
#[inline(never)]
unsafe fn r3_map(l: &Layer) {
    let s = st();
    let m = match by(l, t!("MAPNAME")) {
        Some(m) => m,
        None => return,
    };
    let mi = gui::find_exact(l, t!("MAPNAME")).unwrap_or(0);
    if s.cur_ok == 0 {
        m.colorb = 12;
        gui::set_text(l, mi, t!("NOT SELECTED"), false);
        return;
    }
    let differs = m.text() != cur_name();
    if differs {
        if gui::top_is(t!("VIEWMAP.GUI")) {
            if let Some(v) = gui::top() {
                map_texts(v);
            }
        } else {
            let mut o = [0u8; 256];
            put(&mut o, cur_name());
            map_load(cstr(&o));
        }
    }
    if !crc_match() {
        m.colorb = if (tick() / 30) % 2 == 1 { 12 } else { 0 };
        if differs {
            // the chat line `does not have this map` (network: out of scope)
            sl(lloc()).ready = 0;
            sg(l, K_READY, lloc()).status = 0;
        }
        if !is_host() {
            gray(l, t!("MAP"), true);
        }
    } else {
        m.colorb = 0;
        gray(l, t!("MAP"), false);
    }
    gui::set_text(l, mi, cur_name(), false);
}

/// The text for slot `n`'s `PLAYER` gadget, cut to 30 characters and fitted (4.G.2.4 R7).
#[inline(never)]
unsafe fn player_text(l: &Layer, n: usize, text: &[u8]) {
    let g = sg(l, K_PLAYER, n);
    let c = text.len().min(30);
    let f = fit_len(&text[..c], g.w, is_small(g));
    gui::set_text(l, st().base as usize + n * 10 + K_PLAYER, &text[..f], true);
}

/// R7, a slot that is not playing and not a watcher.
#[inline(never)]
unsafe fn row_unused(l: &Layer, n: usize) {
    let loc = lloc();
    let ready_l = sl(loc).ready != 0;
    {
        let g = sg(l, K_CD, n);
        g.active = 0;
        g.grayed = 0;
    }
    let tx: &[u8] = if sl(n).ty == 4 { t!("[BLOCKED]") } else { t!("UNUSED") };
    player_text(l, n, tx);
    sg(l, K_PLAYER, n).grayed = ready_l as i32;
    for k in [K_LOGO, K_SIDE, K_TEAM, K_RES, K_PING, K_MEM] {
        sg(l, k, n).active = 0;
    }
    if n != loc {
        sg(l, K_ALLY, n).active = 0;
    }
    let r = sg(l, K_READY, n);
    r.grayed = 1;
    r.status = 0;
    r.active = 0;
}

/// R7, a slot that plays or watches.
#[inline(never)]
unsafe fn row_used(l: &Layer, n: usize) {
    let s = st();
    let loc = lloc();
    let x = lc_i(n);
    let ready_l = sl(loc).ready != 0;
    let human = local_human(n) || remote_human(n);
    {
        let g = sg(l, K_CD, n);
        g.active = (human && x.has_cd != 0) as i32;
        g.grayed = 0;
    }
    {
        let g = sg(l, K_LOGO, n);
        g.active = (x.color != 255 || ready_l) as i32;
        if ready_l {
            g.attribs &= !1;
        } else {
            g.attribs |= 1;
        }
        g.frame_base = x.color;
    }
    player_text(l, n, cstr(&x.name));
    sg(l, K_PLAYER, n).grayed = ready_l as i32;
    {
        let g = sg(l, K_SIDE, n);
        g.stage = if watcher(n) { 2 } else { x.side };
        g.active = 1;
        g.grayed = (!(local(n) && !ready_l)) as i32;
    }
    {
        let g = sg(l, K_ALLY, n);
        // the stages of ALLY<n> are alliedBy[n] x 2 + allied[n] of the local slot's record (4.G.2.3)
        let lo = lc_i(loc);
        g.stage = lo.allied_by[n] as i32 * 2 + lo.allied[n] as i32;
        g.active = (!(local_human(n) || watcher(n) || local_ai(n) || remote_ai(n) || watcher(loc))) as i32;
        g.grayed = ready_l as i32;
    }
    {
        let g = sg(l, K_TEAM, n);
        g.active = (!watcher(n)) as i32;
        g.grayed = (!(local(n) && !ready_l)) as i32;
    }
    {
        let tx = if human {
            let mut b = Sb::new();
            b.i(x.width).c(b'x').i(x.height);
            b.bytes()
        } else {
            t!("n/a")
        };
        gui::set_text(l, s.base as usize + n * 10 + K_RES, tx, true);
        let g = sg(l, K_RES, n);
        g.active = 1;
        g.grayed = (local_human(n) && ready_l) as i32;
    }
    {
        let tx = if remote_human(n) {
            if x.ping < s.min_ping {
                s.min_ping = x.ping;
            }
            dec(x.ping)
        } else {
            t!("n/a")
        };
        gui::set_text(l, s.base as usize + n * 10 + K_PING, tx, true);
        sg(l, K_PING, n).active = 1;
    }
    {
        let tx = if human { dec(x.memory) } else { t!("n/a") };
        gui::set_text(l, s.base as usize + n * 10 + K_MEM, tx, true);
        let g = sg(l, K_MEM, n);
        g.colorb = if x.memory < map_tier() { 12 } else { 0 };
        g.active = 1;
    }
    {
        let g = sg(l, K_READY, n);
        g.status = x.ready;
        g.active = 1;
        g.grayed = (!local_human(n)) as i32;
    }
}

/// The refresh (4.G.2.4): R1 to R8.
#[inline(never)]
unsafe fn refresh(l: &Layer) {
    let s = st();
    s.min_ping = i32::MAX;
    r1_chat(l);
    r2_options(l);
    r3_map(l);
    let rl = sl(lloc()).ready;
    for n in 0..10 {
        if local(n) {
            sl(n).ready = rl;
        }
    }
    // R5: the watcher flag of a slot when the host's `watching` is 0 (the removal of the computer players is the network's)
    if host_exists() && hg().watching == 0 {
        for n in 0..10 {
            if watcher(n) {
                sl(n).watcher = 0;
                sl(n).side = 0;
            }
        }
    }
    mutual_alliances();
    team_icons(l, false);
    for n in 0..10 {
        if !playing(n) && !watcher(n) {
            row_unused(l, n);
        } else {
            row_used(l, n);
        }
    }
    gui::w().changed = 1;
    if is_host() && s.min_ping < s.gm.ping_limit {
        s.gm.ping_limit = s.min_ping;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The room: opening (4.G.2.2), the frame (4.G.2.5), the start (4.G.2.9, 4.G.2.10).

/// The slider's change rule (4.G.2.2 step 12): `METAL` and `ENERGY` show the value read, divided by 100 and multiplied by 100, and the
/// record keeps it divided by 100; `MAXUNITS` shows the value read plus 20.
#[inline(never)]
unsafe fn room_slider_rule(l: &Layer, gi: usize) {
    let g = &*gad(l, gi);
    let v = sl_value(g);
    let s = st();
    if g.name() == t!("METAL") {
        let sh = v / 100 * 100;
        set_txt(l, t!("METALTEXT"), dec(sh));
        s.gm.metal = sh / 100;
    } else if g.name() == t!("ENERGY") {
        let sh = v / 100 * 100;
        set_txt(l, t!("ENERGYTEXT"), dec(sh));
        s.gm.energy = sh / 100;
    } else if g.name() == t!("MAXUNITS") {
        // the host's maxUnits is read instead when the host is another slot (4.G.2.2 step 12)
        let n = if host_exists() && !is_host() && hg().max_units > 20 { hg().max_units } else { v + 20 };
        set_txt(l, t!("MAXUNITSTEXT"), dec(n));
        s.gm.max_units = n;
    }
}

/// "Bound": the slider's top and knob are set from the value and the change rule runs once.
#[inline(never)]
unsafe fn bind(l: &Layer, name: &[u8], top: i32, value: i32) {
    if let Some(i) = gui::find_exact(l, name) {
        sl_set(gad(l, i), value, top);
        room_slider_rule(l, i);
    }
}

/// The three sliders get the host's values (4.G.2.5 step 4c) or the defaults of the opening (step 12).
unsafe fn bind_sliders(l: &Layer, metal: i32, energy: i32, max_units: i32) {
    bind(l, t!("METAL"), 10001, metal);
    bind(l, t!("MAXUNITS"), max_units - 20, max_units - 20);
    bind(l, t!("ENERGY"), 10001, energy);
}

/// The backing picture `battleroom` and the screen palette set from the picture's own colours (4.G.1).
#[inline(never)]
unsafe fn room_backdrop(l: &mut Layer) {
    if let Some(i) = pic_request(t!("battleroom"), false) {
        set_backdrop(l, t!("battleroom"));
        give_palette(fe().pc[i].pal.as_ptr() as usize);
    }
}

/// Opens the multiplayer battle room (4.G.2.2); the multiplayer menus (fe_mp.rs) call it where the room opens.
#[inline(never)]
pub unsafe fn open_room() {
    let s = st();
    let loc = lloc();
    // 1.
    s.fatal = 0;
    s.dirty = 1;
    s.built = 0;
    s.base = 0;
    s.bs_index = 0;
    s.start_clock = 0;
    s.last_light = 0;
    s.started = 0;
    {
        let me = sl(loc);
        let (dw, dh) = crate::fe_opt::display_size();
        me.width = dw;
        me.height = dh;
        me.has_cd = 1;
    }
    if is_host() {
        s.gm.max_units = s.saved_max_units;
    }
    // 2.
    {
        let f = fe();
        f.mode = MODE_MENUS;
        f.stage = ST_ROOM;
    }
    if !gui::open(t!("LOUNGE2.GUI"), 0, gui::LK_FE) {
        recover_if_empty();
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    room_backdrop(l);
    // 3. 4.
    let host = is_host();
    if let Some(g) = by(l, t!("MESSAGE")) {
        g.maxchars = 127;
    }
    if !host {
        if let Some(g) = by(l, t!("MAP")) {
            g.attribs = 2;
        }
        set_txt(l, t!("MAP"), t!("View Map"));
    }
    // 5. the rules come from the saved settings (the stored settings of the skirmish screen, 4.C.4)
    if host {
        let st_ = &crate::fe_skirm::sk().st;
        s.gm.mapping = st_.mapping;
        s.gm.los = st_.los;
        s.gm.los_type = st_.los_type;
        s.gm.fixedloc = st_.fixed;
        s.gm.commander = st_.commander_death;
    }
    // 6.
    let off = !host || hg().locked != 0;
    for nm in [t!("COMMANDER"), t!("MAPPING"), t!("LOSTYPE"), t!("WATCHING"), t!("CHEATING"), t!("FIXEDLOC"), t!("GAMEOPEN")] {
        gray(l, nm, off);
    }
    // 7.
    r2_options(l);
    // 8.
    if let Some(i) = gui::find_exact(l, t!("OUTPUT")) {
        let g = gad(l, i);
        g.rows = 0;
        g.nrows = 0;
        g.first_row = 0;
        g.sel = 0;
        gray_idx(l, i, true);
    }
    // 9.
    {
        let me = lc_i(loc);
        set_txt(l, t!("MEMx"), dec(me.memory));
        if let Some(g) = by(l, t!("MEMx")) {
            g.colorb = if me.memory < map_tier() { 12 } else { 0 };
        }
    }
    // 10.
    set_active(l, t!("START"), s.synced != 0);
    gray(l, t!("START"), !(host && all_ready() && s.synced != 0));
    gray(l, t!("RESTRICTIONS"), false);
    // 11.
    set_txt(l, t!("METALTEXT"), t!("0"));
    set_txt(l, t!("ENERGYTEXT"), t!("0"));
    // 12.
    bind_sliders(l, 1000, 1000, s.gm.max_units);
    for nm in [t!("MAXUNITS"), t!("ENERGY"), t!("METAL")] {
        gray(l, nm, off);
    }
    // 13. the map list for multiplayer: the first listed map of the unsorted list becomes the current map; the room goes on with its
    // name whether or not it loaded (4.C.5, "Listed and loadable")
    s.cur_ok = 0;
    s.cur = [0; 256];
    if maps_build(true) > 0 {
        map_load(map_name_at(0));
    }
    if cur_name().is_empty() {
        fatal(t!("Could not find the multiplayer map!!"));
    } else {
        let g = &mut s.gm;
        put(&mut g.map, cur_name());
        g.map_crc = s.crc;
    }
    // 14. `MESSAGE` takes the keyboard focus, the caret at the end of its text
    if let Some(i) = gui::find_exact(l, t!("MESSAGE")) {
        let g = gad(l, i);
        g.caret = g.tlen;
        gui::w().focus = i as i32;
        l.cur = i as i32;
        crate::ui::keys_clear();
    }
    // 15. the templates are inactive, the slot gadgets are built, the icons and the rows are in place
    for k in 0..10 {
        set_active(l, template_name(k), false);
    }
    build_slots(l);
    team_icons(l, false);
    refresh(l);
    for i in 1..l.ngad as usize {
        let g = gad(l, i);
        if g.kind == gui::K_LABEL {
            g.attribs |= 8;
        }
    }
    // 16. the hot spot `battlestart` takes its entry of the panel archive, index 0, clickable
    if let Some(g) = by(l, t!("battlestart")) {
        g.hotspot_pic = 1;
        put(&mut g.pic_path, t!("anims/lounge2.gaf"));
        put(&mut g.ent_name, t!("battlestart"));
        g.frame_base = 0;
        g.attribs |= 1;
        g.active = 1;
    }
    // 17.
    open_done(l);
}

/// The versions' strings on `screen` (4.G.2.5 step 5): `<major>.<minor>` for each slot of type neither 0 nor 4, centred on the logo.
#[inline(never)]
unsafe fn draw_versions(l: &Layer) {
    let f = match gui::font(true) {
        Some(f) => f,
        None => return,
    };
    gui::target_screen();
    for n in 0..10 {
        let x = lc_i(n);
        if x.ty == 0 || x.ty == 4 {
            continue;
        }
        let g = &*sg(l, K_LOGO, n);
        let mut b = Sb::new();
        b.i(x.vmaj).c(b'.').i(x.vmin);
        let w = f.width(b.bytes());
        let (left, right, top, bottom) = (g.x + l.x, g.x + l.x + 15, g.y + l.y, g.y + l.y + 15);
        f.draw((left + right - w) / 2, (top + bottom - f.lh()) / 2, b.bytes(), Some(w), 0);
    }
}

/// The compaction of the slots (4.G.2.5 step 4a): the playing slots move to the front, the blocked ones stay; each vacated slot becomes
/// open and inactive; the game indices are renumbered.
#[inline(never)]
unsafe fn compact() {
    let m = tmp_mark();
    let sz = core::mem::size_of::<LSlot>();
    let buf = tmp_alloc(10 * sz);
    let (mut pl, mut np) = ([0usize; 10], 0usize);
    let (mut fr, mut nf) = ([0usize; 10], 0usize);
    for n in 0..10 {
        if playing(n) {
            pl[np] = n;
            np += 1;
        }
        if sl(n).ty != 4 {
            fr[nf] = n;
            nf += 1;
        }
    }
    copy(buf, sl(0) as *mut LSlot as usize, 10 * sz);
    for i in 0..nf {
        let dst = sl(fr[i]);
        if i < np {
            copy(dst as *mut LSlot as usize, buf + pl[i] * sz, sz);
        } else {
            zero(dst as *mut LSlot as usize, sz);
            dst.gidx = 10;
            dst.color = 255;
            dst.team = 5;
        }
    }
    for n in 0..10 {
        sl(n).gidx = if playing(n) { n as i32 } else { 10 };
    }
    tmp_release(m);
}

/// The start animation (4.G.2.9), each frame the screen is dirty and L is the host.
#[inline(never)]
unsafe fn start_anim(l: &mut Layer) {
    let s = st();
    let tk = tick();
    gray(l, t!("SYNCHING"), true);
    let ready = all_ready();
    let synced = s.synced != 0;
    if s.bs_index > 0 && s.start_clock < tk {
        if s.bs_index < 8 {
            s.bs_index += 1;
            gui::w().changed = 1;
            l.dirty = 1;
        }
        s.start_clock += 4;
        if s.bs_index == 4 {
            play(t!("PANEL"));
        }
    }
    if s.bs_index != 0 && s.bs_index < 8 {
        s.dirty = 1;
    }
    if ready {
        s.dirty = 1;
        if s.bs_index == 0 {
            s.bs_index = 1;
            s.start_clock = tk;
            play(t!("OPTIONS"));
        }
        if let Some(g) = by(l, t!("battlestart")) {
            g.attribs &= !1;
        }
        let light = tk & 31;
        if light != s.last_light {
            s.last_light = light;
            gui::w().changed = 1;
            l.dirty = 1;
        }
        if let Some(g) = by(l, t!("START")) {
            g.flash = light;
        }
    }
    gray(l, t!("START"), !ready);
    set_active(l, t!("START"), synced);
    set_active(l, t!("SYNCHING"), !synced);
    if let Some(g) = by(l, t!("battlestart")) {
        g.frame_base = s.bs_index;
    }
}

/// 4.G.2.5 step 4: the screen is dirty.
#[inline(never)]
unsafe fn room_dirty(l: &mut Layer) {
    let s = st();
    if s.built == 0 {
        build_slots(l);
    } else {
        compact();
    }
    if !is_host() && host_exists() {
        if gui::top_is(t!("LOUNGE2.GUI")) {
            let h = hg();
            let mut o = [0u8; 256];
            put(&mut o, cstr(&h.map));
            map_load(cstr(&o));
            bind_sliders(l, h.metal * 100, h.energy * 100, h.max_units);
        } else if gui::top_is(t!("VIEWMAP.GUI")) && cur_name() != cstr(&hg().map) {
            let mut o = [0u8; 256];
            put(&mut o, cstr(&hg().map));
            map_load(cstr(&o));
            if let Some(v) = gui::top() {
                map_texts(v);
                v.dirty = 1;
            }
        }
    }
    s.dirty = 0;
    if gui::top_is(t!("LOUNGE2.GUI")) && is_host() {
        start_anim(l);
    }
    refresh(l);
}

/// The frame of the room (4.G.2.5), after the frame's copy of the layers and the update.
#[inline(never)]
unsafe fn room_tail() {
    let s = st();
    if s.fatal != 0 {
        if !gui::top_is(t!("MSGBOX.GUI")) {
            // the game ends with the message once it is read
            s.fatal = 0;
            blank();
            fe().quit = 1;
        }
        return;
    }
    let l = match room_layer() {
        Some(l) => l,
        None => return,
    };
    // the selector was closed by the skirmish rules (fe.rs gives `SELMAP.GUI` to fe_skirm: notes/needs_fe_save.md, point 1): its cleanup
    // runs here, and the map is put back as `Cancel` does
    if s.mp_sel != 0 && gui::find_layer(t!("SELMAP.GUI")).is_none() {
        selector_closed();
    }
    // 1.
    if !crc_match() {
        s.dirty = 1;
    }
    // 2.
    if s.reject != 0 {
        leave_room();
        return;
    }
    // 3. the light row of `PLAYER0`
    if gui::top_is(t!("LOUNGE2.GUI")) && s.built != 0 {
        let g = sg(l, K_PLAYER, 0);
        if g.kind == gui::K_LABEL {
            g.colorf = 24;
        } else {
            g.flash = 24;
        }
    }
    // 4.
    if s.dirty != 0 {
        room_dirty(l);
    }
    // 5.
    if gui::top_is(t!("LOUNGE2.GUI")) && s.built != 0 {
        draw_versions(l);
    }
}

/// The frame of a stage of this module.
#[inline(never)]
pub unsafe fn stage(st_: i32) -> bool {
    if st_ == ST_ROOM {
        body();
        let f = fe();
        if f.mode == MODE_MENUS && f.stage == ST_ROOM {
            room_tail();
            restrict_tail();
        }
        return true;
    }
    false
}

/// The room's `PREVMENU` and the host's rejection (4.G.2.8, 4.G.2.5 step 2): the frontend goes to the connection screens.
#[inline(never)]
unsafe fn leave_room() {
    // every local slot leaves the game (network: out of scope)
    st().reject = 0;
    if let Some(i) = gui::find_layer(t!("LOUNGE2.GUI")) {
        // the room and every layer above it (a message box, the allies, the restrictions, the map selector)
        while gui::count() > i {
            gui::close_top();
        }
    }
    left_game();
}

/// The frontend goes to the connection screens (chapter 4.E, "From the battle room, leaving a game goes back to the game list stage
/// when the provider is not a modem and not a serial one, to the provider stage when it is"): the multiplayer menus' part. fe_mp.rs
/// has no function for it yet (notes/needs_fe_save.md, point 2): until the call of it is added here the main menu opens again.
unsafe fn left_game() {
    crate::fe_mp::leave_room();
}

/// The start's checks (4.G.2.9): the message box that stops it, or None.
#[inline(never)]
unsafe fn start_check() -> Option<&'static [u8]> {
    let (mut humans, mut cds) = (0, 0);
    for n in 0..10 {
        if local_human(n) || remote_human(n) {
            humans += 1;
            if sl(n).has_cd != 0 {
                cds += 1;
            }
        }
    }
    let need = if humans > 6 {
        3
    } else if humans > 3 {
        2
    } else {
        1
    };
    if cds < need {
        return Some(t!("There are not enough game CDs present to play"));
    }
    let np = nplayers();
    for a in 0..5 {
        if team_size(a, false) == np {
            return Some(t!("Can not start game with all players on the same team."));
        }
    }
    None
}

/// The click on `START` (4.G.2.8, 4.G.2.9): true when the match starts.
#[inline(never)]
unsafe fn start_click() -> bool {
    play(t!("BIGBUTTON"));
    if let Some(m) = start_check() {
        msg(m, 200);
        return false;
    }
    if st().cur_ok == 0 {
        play(t!("MULTI"));
        open_selector();
        return false;
    }
    let s = st();
    // 4.G.2.10: the settings are set from L's record and saved; the difficulty is 2
    {
        let k = &mut crate::fe_skirm::sk().st;
        k.los = s.gm.los;
        k.los_type = s.gm.los_type;
        k.commander_death = s.gm.commander;
        k.fixed = s.gm.fixedloc;
        k.mapping = s.gm.mapping;
        k.diff = 2;
    }
    fe().difficulty = 2;
    s.started = 1;
    fe().pend = P_START_ROOM;
    true
}

/// The frame of the click on `START` after the update: `StartMatch` with the record of 4.G.2.10, then the loading frames (4.A.6).
#[inline(never)]
unsafe fn start_frame_room() {
    let s = st();
    let rec = s.rec.as_mut_ptr() as usize;
    zero(rec, 320);
    wi32(rec, 3);
    put(&mut s.map_buf, cur_name());
    wi32(rec + 8, s.map_buf.as_ptr() as i32);
    wi32(rec + 12, 2);
    wi32(rec + 16, s.gm.commander);
    wi32(rec + 20, s.gm.mapping);
    wi32(rec + 24, s.gm.los);
    wi32(rec + 28, s.gm.los_type);
    wi32(rec + 32, if s.gm.fixedloc == 1 { 0 } else { 1 });
    wi32(rec + 36, 10);
    wi32(rec + 40, s.local);
    let m = tmp_mark();
    let sd = tdf::load_tmp(t!("gamedata/sidedata.tdf"));
    for i in 0..10 {
        let x = lc_i(i);
        let p = rec + 44 + i * 24;
        let ctl = if x.ty == 1 || (x.ty == 3 && x.kind == 1) {
            2
        } else if x.ty == 2 || (x.ty == 3 && x.kind == 2) {
            1
        } else {
            0
        };
        wi32(p, ctl);
        let mut nm: &[u8] = b"";
        if let Some(tf) = &sd {
            let mut nb = Sb::new();
            nb.s(t!("SIDE")).i(x.side);
            let sec = tf.sec(0, nb.bytes());
            if sec != 0 {
                nm = tf.get(sec, t!("name")).unwrap_or(b"");
            }
        }
        put(&mut s.sides[i], nm);
        wi32(p + 4, s.sides[i].as_ptr() as i32);
        wi32(p + 8, x.team);
        wi32(p + 12, if x.color == 255 { -1 } else { x.color });
        wi32(p + 16, hg().metal * 100);
        wi32(p + 20, hg().energy * 100);
    }
    tmp_release(m);
    {
        let gg = g();
        gg.side = lc_i(lloc()).side;
        gg.difficulty = 2;
        gg.map = [0; 256];
        let nm = cur_name();
        gg.map[..nm.len().min(255)].copy_from_slice(&nm[..nm.len().min(255)]);
        gg.map_file = gg.map;
        gg.file_kept = 2;
    }
    set_game_palette();
    start_match(rec);
    blank();
    begin_loading(true);
}

// ---------------------------------------------------------------------------------------------------------------------
// The room's controls (4.G.2.8).

/// The lowest colour 0 to 9 that no playing slot has (colours 9 and above count as 9); 0 when none is free (4.G.2.8, `PLAYER<i>`).
#[inline(never)]
unsafe fn lowest_color() -> i32 {
    let mut used = [false; 10];
    for n in 0..10 {
        if playing(n) {
            used[(sl(n).color.max(0) as usize).min(9)] = true;
        }
    }
    for c in 0..10 {
        if !used[c] {
            return c as i32;
        }
    }
    0
}

/// `PLAYER<i>`, i not L (4.G.2.8).
#[inline(never)]
unsafe fn click_player(l: &mut Layer, i: usize) {
    play(t!("MULTI"));
    let s = st();
    let host = is_host();
    let x = sl(i);
    if x.ty == 0 && host {
        // (a) blocked
        x.ty = 4;
    } else if x.ty == 2 && x.active != 0 && tick() - x.join_time > 30 {
        // (b) the computer player is removed
        x.ty = 0;
        x.active = 0;
        x.gidx = 10;
    } else if x.ty == 3 && x.active != 0 && host {
        // (c) the reject question
        open_reject(i);
        return;
    } else if x.ty == 4 || (x.ty == 0 && !host) {
        // (d) a blocked slot becomes open; a computer player may take it
        x.ty = 0;
        if hg().closed != 0 {
            msg(t!("Can't add another player when game is closed."), 500);
            s.dirty = 1;
            return;
        }
        if hg().commander != 2 && !(0..10).any(|n| local_ai(n)) {
            let c = lowest_color();
            let x = sl(i);
            x.ty = 2;
            x.active = 1;
            x.gidx = i as i32;
            x.kind = 2;
            x.color = c;
            x.join_time = tick();
            x.team = 5;
            x.ready = sl(lloc()).ready;
            // a computer slot is named `AI:` and L's name, 16 characters at most (4.G.2.1)
            let mut nb = Sb::new();
            nb.s(t!("AI:")).s(cstr(&sl(lloc()).name));
            let nm = nb.bytes();
            let n = nm.len().min(16);
            x.name = [0; 32];
            x.name[..n].copy_from_slice(&nm[..n]);
        }
    }
    let _ = l;
    s.dirty = 1;
}

/// `SIDE<i>` (4.G.2.8).
#[inline(never)]
unsafe fn click_side(l: &mut Layer, i: usize, gi: usize) {
    play(t!("MULTI"));
    let s = st();
    let x = sl(i);
    if x.active != 0 && x.watcher != 0 {
        x.watcher = 0;
        x.side = 0;
    } else {
        x.side += 1;
        if x.side >= sides_count() {
            x.side = 0;
            if hg().watching == 1 && x.active != 0 && x.ty == 1 {
                x.watcher = 1;
            } else {
                gad(l, gi).stage = 0;
                gui::draw_button(l, gi);
            }
        }
    }
    s.dirty = 1;
}

/// The number of sides of `gamedata/sidedata.tdf`.
#[inline(never)]
unsafe fn sides_count() -> i32 {
    let m = tmp_mark();
    let mut n = 0;
    if let Some(tf) = tdf::load_tmp(t!("gamedata/sidedata.tdf")) {
        loop {
            let mut nb = Sb::new();
            nb.s(t!("SIDE")).i(n);
            if tf.sec(0, nb.bytes()) == 0 {
                break;
            }
            n += 1;
        }
    }
    tmp_release(m);
    n.max(1)
}

/// `ALLY<i>` (4.G.2.8).
#[inline(never)]
unsafe fn click_ally(i: usize) {
    let s = st();
    let loc = lloc();
    let lo = sl(loc);
    lo.allied[i] ^= 1;
    play(if lo.allied[i] == 1 { t!("ALLY") } else { t!("MULTI") });
    if lo.team == sl(i).team && lo.team != 5 {
        for k in 0..10 {
            if k != i && sl(k).team == lo.team {
                lo.allied[k] = 0;
            }
        }
        lo.team = 5;
    }
    s.dirty = 1;
}

/// `TEAMICONS<i>` (4.G.2.7, "Cycling a team"): the allies of the old team are cleared, the team goes on by one.
#[inline(never)]
unsafe fn click_team(i: usize) {
    play(t!("ALLY"));
    let x = sl(i);
    for k in 0..10 {
        if k != i && playing(k) && sl(k).team == x.team {
            x.allied[k] = 0;
            x.allied_by[k] = 0;
        }
    }
    x.victory = 0;
    x.team = (x.team + 1) % 6;
    st().dirty = 1;
}

/// `READY<i>`, localHuman(i) (4.G.2.8).
#[inline(never)]
unsafe fn click_ready(l: &mut Layer, i: usize, gi: usize) {
    play(t!("MULTI"));
    let s = st();
    if crc_match() {
        let v = gad(l, gi).status;
        sl(i).ready = v;
        if is_host() {
            if let Some(si) = gui::find_exact(l, t!("START")) {
                l.enter_g = si as i32;
                l.cur = si as i32;
            }
        }
        let rl = sl(lloc()).ready;
        for n in 0..10 {
            if local(n) {
                sl(n).ready = rl;
            }
        }
        s.dirty = 1;
    } else {
        gad(l, gi).status = 0;
    }
}

/// A click on a slot gadget: `k` the template and `p` the slot.
#[inline(never)]
unsafe fn slot_click(l: &mut Layer, gi: usize, k: usize, p: usize) {
    let loc = lloc();
    match k {
        K_LOGO => {
            if local(p) {
                play(t!("MULTI"));
                let c = sl(p).color + 1;
                sl(loc).color = if c > 9 { 0 } else { c };
                st().dirty = 1;
            }
        }
        K_PLAYER => {
            if p != loc {
                click_player(l, p);
            }
        }
        K_SIDE => click_side(l, p, gi),
        K_ALLY => click_ally(p),
        K_TEAM => click_team(p),
        K_RES => {
            if local_human(p) {
                // the display size goes to the next of this machine's modes: the interface gives none (G-Gap 6), so no mode equals
                // the current size and nothing changes
                play(t!("MULTI"));
                st().dirty = 1;
            }
        }
        K_READY => {
            if local_human(p) {
                click_ready(l, p, gi);
            }
        }
        _ => {}
    }
    if nplayers() != 10 {
        st().dirty = 1;
    }
}

/// The option buttons and the other named gadgets of the room (4.G.2.8). True when the layer stays.
#[inline(never)]
unsafe fn named_click(l: &mut Layer, gi: usize, name: &[u8]) {
    let s = st();
    let g = &mut s.gm;
    if name == t!("COMMANDER") {
        play(t!("MULTI"));
        g.commander = (g.commander + 1) % 3;
        s.dirty = 1;
    } else if name == t!("LOSTYPE") {
        play(t!("MULTI"));
        if g.los == 0 {
            g.los = 1;
            g.los_type = 1;
        } else if g.los_type == 1 {
            g.los_type = 0;
        } else {
            g.los = 0;
        }
        s.dirty = 1;
    } else if name == t!("WATCHING") {
        play(t!("MULTI"));
        g.watching = (g.watching == 0) as i32;
        let me = lc_i(lloc());
        if g.watching == 0 && me.active != 0 && me.watcher != 0 {
            me.watcher = 0;
        }
        s.dirty = 1;
    } else if name == t!("CHEATING") {
        play(t!("MULTI"));
        g.cheating = (g.cheating == 0) as i32;
        s.dirty = 1;
    } else if name == t!("FIXEDLOC") {
        play(t!("MULTI"));
        g.fixedloc = (g.fixedloc == 0) as i32;
        s.dirty = 1;
    } else if name == t!("MAPPING") {
        play(t!("MULTI"));
        g.mapping = (gad(l, gi).stage == 0) as i32;
        s.dirty = 1;
    } else if name == t!("GAMEOPEN") {
        play(t!("MULTI"));
        g.closed = (gad(l, gi).stage == 0) as i32;
        s.dirty = 1;
    } else if name == t!("RESTRICTIONS") {
        play(t!("OPTIONS"));
        open_restrictions();
    } else if name == t!("MAP") {
        play(t!("MULTI"));
        if is_host() {
            open_selector();
        } else {
            open_viewer();
        }
    } else if name == t!("MESSAGE") {
        // the text is sent as a chat line (network: out of scope) unless it is `+syncerr`; the input is emptied and takes the focus again
        let g = gad(l, gi);
        if g.tlen != 0 {
            g.text = [0; 128];
            g.tlen = 0;
            g.caret = 0;
            s.dirty = 1;
        }
        gui::w().focus = gi as i32;
    }
}

/// The selected gadget of the room's layer: true when the layer stays (4.G.2.8).
#[inline(never)]
unsafe fn room_selected(l: &mut Layer, gi: usize) -> bool {
    let s = st();
    let name = gad(l, gi).name();
    if name == t!("PREVMENU") {
        play(t!("PREVIOUS"));
        fe().pend = P_LEAVE;
        return false;
    }
    if name == t!("START") {
        if start_click() {
            return true;
        }
    } else {
        let base = s.base as usize;
        if s.built != 0 && gi >= base && gi < base + 100 {
            let rel = gi - base;
            slot_click(l, gi, rel % 10, rel / 10);
        } else {
            named_click(l, gi, name);
        }
    }
    gui::w().hot = -1;
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// The unit restrictions (4.G.6).

/// The rows of the restrictions, from `units\*.fbi` (4.G.6.1): one for each definition whose `norestrict` is not set, sorted by the bytes of
/// the whole text. Returns the number of definitions.
#[inline(never)]
unsafe fn rows_build() {
    let s = st();
    let m = tmp_mark();
    let (arr, n) = crate::fs::list(t!("units/*.fbi"));
    let mut c = 0usize;
    s.n_defs = n as i32;
    for i in 0..n {
        if c >= ROW_MAX {
            break;
        }
        let fname = crate::fs::list_name(arr, i);
        let m2 = tmp_mark();
        let mut pth = Sb::new();
        pth.s(t!("units/")).s(fname);
        if let Some((p, len)) = crate::fs::read_tmp(pth.bytes()) {
            let crc = chk_bytes(bytes(p, len));
            let tf = tdf::parse(p, len, false);
            let ui = tf.sec(0, t!("unitinfo"));
            if tf.int(ui, t!("norestrict")) == 0 {
                let r = row(c);
                zero(r as *mut Row as usize, core::mem::size_of::<Row>());
                let nm = tf.get(ui, t!("name")).unwrap_or(b"");
                let mut b = Sb::new();
                b.s(&nm[..nm.len().min(31)]).c(13);
                b.s(tf.get(ui, t!("side")).unwrap_or(b"")).c(b' ');
                b.i(tf.int(ui, t!("buildcostmetal"))).s(t!("M  "));
                b.i(tf.int(ui, t!("buildcostenergy"))).c(b'E');
                put(&mut r.text, b.bytes());
                put(&mut r.uname, tf.get(ui, t!("unitname")).unwrap_or(base_of(fname)));
                r.idx = i as i32 + 1;
                r.max = 101;
                r.old = 101;
                r.peer = 1;
                r.wacky = (tf.int(ui, t!("wacky")) != 0) as i32;
                r.crc = crc;
                c += 1;
            }
        }
        tmp_release(m2);
    }
    // the rows are sorted by the bytes of their text (a stable insertion sort)
    let sz = core::mem::size_of::<Row>();
    let v = tmp_alloc(sz);
    for i in 1..c {
        copy(v, row(i) as *mut Row as usize, sz);
        let key = cstr_at(v);
        let mut j = i;
        while j > 0 && cstr(&row(j - 1).text) > key {
            copy(row(j) as *mut Row as usize, row(j - 1) as *mut Row as usize, sz);
            j -= 1;
        }
        copy(row(j) as *mut Row as usize, v, sz);
    }
    tmp_release(m);
    s.n_rows = c as i32;
}

/// The change rule of `SLIDER<n>` (4.G.6.4): above 100 the text is `No Limit` and the row's limit -1, else the decimal text and the limit;
/// `COUNT<n>` gets the text; the row's flag byte.
#[inline(never)]
unsafe fn slider_rule(l: &Layer, gi: usize, n: usize) {
    let s = st();
    let v = sl_value(&*gad(l, gi));
    let tx: &[u8] = if v > 100 { t!("No Limit") } else { dec(v) };
    let nm = name_n(t!("COUNT"), n);
    set_txt(l, nm.bytes(), tx);
    let first = by(l, t!("DESCLIST")).map(|g| g.first_row).unwrap_or(0);
    let r = first + n as i32;
    if r < s.n_rows {
        let x = row(r as usize);
        x.max = if v > 100 { -1 } else { v };
        x.flags = (x.peer == 0) as i32 + if x.max == 0 { 2 } else { 0 };
    }
}

/// The twelve sliders follow the list (4.G.6.3).
#[inline(never)]
unsafe fn set_twelve(l: &Layer) {
    let s = st();
    let first = by(l, t!("DESCLIST")).map(|g| g.first_row).unwrap_or(0);
    let host = is_host();
    for i in 0..12usize {
        let r = first + i as i32;
        let (max, peer) = if r < s.n_rows { (row(r as usize).max, row(r as usize).peer) } else { (0, 0) };
        let v = if max == -1 { 101 } else { max };
        let nm = name_n(t!("SLIDER"), i);
        if let Some(gi) = gui::find_exact(l, nm.bytes()) {
            sl_set(gad(l, gi), v, 101);
            gray_idx(l, gi, !host || peer == 0);
            slider_rule(l, gi, i);
        }
    }
}

/// The lists' look (4.G.6.4, "Row flags are drawn"): drawn after the kit's redraw of the layer; the draw starts with the copy of the list's
/// rectangle from the backing picture, so it can be made again.
#[inline(never)]
unsafe fn restrict_draw(l: &Layer) {
    let m = tmp_mark();
    display::Target(gui::tname(l));
    if let Some(i) = gui::find_exact(l, t!("DESCLIST")) {
        draw_desc(l, i);
    }
    if let Some(i) = gui::find_exact(l, t!("PICLIST")) {
        draw_pics(l, i);
    }
    tmp_release(m);
}

unsafe fn list_copy(l: &Layer, g: &Gadget) {
    display::Copy(cs(cstr_at(l.backdrop.as_ptr() as usize)), g.x, g.y, g.x + g.w - 1, g.y + g.h - 1, g.x, g.y);
}

#[inline(never)]
unsafe fn draw_desc(l: &Layer, gi: usize) {
    let g = &*gad(l, gi);
    let font = match gui::font(false) {
        Some(f) => f,
        None => return,
    };
    list_copy(l, g);
    let lh = font.lh();
    let step = g.itemh.max(1);
    let mut n = 0;
    loop {
        let r = g.first_row + n;
        if r >= g.nrows || g.h - 2 - n * step < lh {
            break;
        }
        let x = row(r as usize);
        let top = g.y + 2 + n * step;
        gui::draw_wrapped(&font, g.x + 2, top, g.w, step, cstr(&x.text), 0);
        if x.flags == 1 {
            for lv in [-19, -20, -21, -22] {
                display::Fade(g.x + 2, top, g.x + g.w + 1, top + step + 1, lv);
            }
        }
        n += 1;
    }
}

#[inline(never)]
unsafe fn draw_pics(l: &Layer, gi: usize) {
    let g = &*gad(l, gi);
    list_copy(l, g);
    let a = tmp_alloc(64);
    let mut k = g.first_row;
    loop {
        let yy = g.y + 2 + 32 * (k - g.first_row);
        if k >= g.nrows || yy >= g.y + g.h {
            break;
        }
        let x = row(k as usize);
        let (x0, y0, x1, y1) = (g.x + 2, yy, g.x + g.w - 1, yy + 31);
        if x.pw > 0 {
            let mut nb = Sb::new();
            nb.s(t!("@unitpics\\")).s(cstr(&x.uname)).s(t!(".PCX:")).i(x.pw).c(b'x').i(x.ph).c(b':').hex(x.phash, 16);
            let cv = [x0, y0, x1, y0, x1, y1, x0, y1];
            let sv = [1, 1, x.pw - 1, 1, x.pw - 1, x.ph - 1, 1, x.ph - 1];
            for q in 0..8 {
                wi32(a + q * 4, cv[q]);
                wi32(a + 32 + q * 4, sv[q]);
            }
            display::Quad(nb.ptr(), a as i32, (a + 32) as i32);
        }
        if x.flags & 1 != 0 {
            display::Fade(x0, y0, x1 + 1, y1 + 1, -20);
        } else if x.flags & 2 != 0 {
            let c = gui::c(12);
            display::Line(x0 + 1, y1 - 1, x1 - 2, y0 + 1, c);
            display::Line(x0 + 2, y1 - 1, x1 - 1, y0 + 1, c);
            display::Line(x0 + 1, y0 + 2, x1 - 1, y1 - 2, c);
            display::Line(x0 + 2, y0 + 2, x1 - 2, y1 - 2, c);
        }
        k += 1;
    }
}

/// One portrait (4.G.6.5): `unitpics/<unitname>.PCX`; a missing file is no error (a row with no pixels).
#[inline(never)]
unsafe fn load_portrait(r: usize) {
    let x = row(r);
    let m = tmp_mark();
    let mut p = Sb::new();
    p.s(t!("unitpics/")).s(cstr(&x.uname)).s(t!(".PCX"));
    let dst = tmp_alloc(PIX);
    if let Some((w, h)) = pcx_read(p.bytes(), dst, PIX, 0) {
        let hash = hb(bytes(dst, (w * h) as usize));
        let mut nb = Sb::new();
        nb.s(t!("@unitpics\\")).s(cstr(&x.uname)).s(t!(".PCX:")).i(w).c(b'x').i(h).c(b':').hex(hash, 16);
        display::Picture(nb.ptr(), w, h, 0, 0, 0, dst as i32);
        x.pw = w;
        x.ph = h;
        x.phash = hash;
    }
    tmp_release(m);
}

/// The frame of the restrictions (4.G.6.5): one portrait each time the menu tick is above the portrait clock; the lists' look after the
/// kit's redraw.
#[inline(never)]
unsafe fn restrict_tail() {
    let s = st();
    if s.rs_open == 0 || !gui::top_is(t!("RESTRICT2.GUI")) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    let tk = tick();
    if tk > s.pr_clock && s.pr_next < s.n_rows {
        s.pr_clock = tk + 2;
        load_portrait(s.pr_next as usize);
        s.pr_next += 1;
        gui::w().changed = 1;
    }
    if l.dirty != 0 {
        restrict_draw(l);
    }
}

/// Opens the unit restrictions (4.G.6.2).
#[inline(never)]
unsafe fn open_restrictions() {
    let s = st();
    if !gui::open(t!("RESTRICT2.GUI"), gui::M_DIM | gui::M_NOBG, gui::LK_FE) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    backing_target(l, t!("UnitRestrict5x.PCX"));
    s.rs_open = 1;
    s.pr_clock = 0;
    s.pr_next = 0;
    rows_build();
    let n = s.n_rows;
    // 2. the lists: the grayed bit, the row step 32; `PICLIST` has picture rows. The kit's lists are inactive: this module draws both
    // (restrict_draw), the kit follows their first row and their bar.
    for (nm, bits) in [(t!("DESCLIST"), 0x10), (t!("PICLIST"), 0x80)] {
        if let Some(i) = gui::find_exact(l, nm) {
            let g = gad(l, i);
            g.attribs |= bits;
            g.itemh = 32;
            g.rows = 0;
            g.nrows = n;
            g.first_row = 0;
            g.sel = 0;
            gray_idx(l, i, true);
        }
    }
    // 3. the sliders
    for i in 0..12usize {
        let nm = name_n(t!("SLIDER"), i);
        if let Some(g) = by(l, nm.bytes()) {
            g.top = 101;
        }
    }
    if let Some(g) = by(l, t!("SCROLLSLIDER")) {
        sl_set(g, 0, 210);
    }
    // 4. the lists get their rows: the bar of their group follows
    if let Some(i) = gui::find_exact(l, t!("DESCLIST")) {
        gui::bar_from_list(l, i);
    }
    // 5.
    set_twelve(l);
    // 7.
    if !is_host() {
        for nm in [t!("Load"), t!("Save"), t!("Reset")] {
            gray(l, nm, true);
        }
    }
    // 8.
    for nm in [t!("DESCLIST"), t!("PICLIST")] {
        set_active(l, nm, false);
    }
    open_done(l);
    restrict_draw(l);
}

/// The controls of the restrictions (4.G.6.6). True when the layer stays.
#[inline(never)]
unsafe fn restrict_selected(l: &mut Layer, gi: usize) -> bool {
    let s = st();
    let name = gad(l, gi).name();
    if name == t!("OK") {
        play(t!("OPTIONS"));
        return false;
    }
    if name == t!("Cancel") {
        // the unit sync gets each limit as it was when the dialog opened (network: out of scope); the close's pass uses the edited values
        play(t!("PREVIOUS"));
        return false;
    }
    if name == t!("Reset") {
        play(t!("OPTIONS"));
        for r in 0..s.n_rows {
            let x = row(r as usize);
            x.max = if x.wacky != 0 { 0 } else { 100 };
        }
        set_twelve(l);
        gui::w().changed = 1;
    } else if name == t!("Load") {
        play(t!("OPTIONS"));
        open_limit_list(false);
    } else if name == t!("Save") {
        play(t!("OPTIONS"));
        open_limit_list(true);
    }
    gui::w().hot = -1;
    true
}

/// The cleanup of the restrictions (4.G.6.6): the portraits, the rows and the lists are freed.
unsafe fn restrict_closed() {
    let s = st();
    s.rs_open = 0;
    s.n_rows = 0;
}

// ---------------------------------------------------------------------------------------------------------------------
// The limit lists: the save and load dialogs (4.G.7) and the saved game screens (4.G.8).

/// The rows of the file lists: 32 bytes each, after the entries.
const ROWS_L: usize = R_FE + 0x2D_0000;

/// The listing of a pattern (4.G Words, "Reading files"): the entries (name, write time) sorted by the write time, newest first, ties in
/// the listing's order; the rows are the names with the text from the last `.` cut off. Returns the number of entries.
#[inline(never)]
unsafe fn files_list(pattern: &[u8]) -> usize {
    let m = tmp_mark();
    let mut pb = Sb::new();
    for &c in pattern {
        pb.c(if c == b'/' { b'\\' } else { c });
    }
    let fd = tmp_alloc(288);
    zero(fd, 288);
    let h = files::FindFirst(pb.ptr(), fd as i32, -1, 1);
    let mut n = 0usize;
    if h >= 0 {
        loop {
            let name = cstr_at(fd + 20);
            if name != t!(".") && name != t!("..") && n < FILE_MAX && name.len() < 256 {
                let e = FILES + n * FILE_ENT;
                zero(e, FILE_ENT);
                copy(e, name.as_ptr() as usize, name.len().min(255));
                w32(e + 256, r32(fd + 12));
                n += 1;
            }
            if files::FindNext(h, fd as i32) != 0 {
                break;
            }
        }
        files::FindClose(h);
    }
    tmp_release(m);
    sort_rows(FILES, FILE_ENT, n, newer_first);
    for i in 0..n {
        let nm = cstr_at(FILES + i * FILE_ENT);
        let b = base_of(nm);
        zero(ROWS_L + i * 32, 32);
        copy(ROWS_L + i * 32, b.as_ptr() as usize, b.len().min(31));
    }
    st().n_files = n as i32;
    n
}

/// The list `GAMES` gets the rows (the rows are the file's names), or none.
#[inline(never)]
unsafe fn games_fill(l: &mut Layer, n: usize) {
    if let Some(i) = gui::find_exact(l, t!("GAMES")) {
        let g = gad(l, i);
        g.rows = if n == 0 { 0 } else { ROWS_L as u32 };
        g.nrows = n as i32;
        g.first_row = 0;
        g.sel = 0;
        g.attribs |= 0x10;
        gui::bar_from_list(l, i);
    }
}

/// The change rule of `GAMES` (4.G.7.1): the selected row's text is copied to `GAMENAME` (empty when none).
#[inline(never)]
unsafe fn games_rule(l: &Layer) {
    let s = st();
    let sel = by(l, t!("GAMES")).map(|g| g.sel).unwrap_or(-1);
    s.list_seen = sel;
    if let Some(i) = gui::find_exact(l, t!("GAMENAME")) {
        let tx: &[u8] = if sel >= 0 && sel < s.n_files { cstr_at(ROWS_L + sel as usize * 32) } else { b"" };
        gui::set_text(l, i, tx, false);
        gad(l, i).caret = gad(l, i).tlen;
    }
}

/// The text input takes the keyboard focus (4.G.7.1): a text longer than its maximum is emptied (E-Q1).
#[inline(never)]
unsafe fn focus_input(l: &mut Layer, name: &[u8]) {
    if let Some(i) = gui::find_exact(l, name) {
        let g = gad(l, i);
        if g.tlen > g.maxchars {
            g.text = [0; 128];
            g.tlen = 0;
        }
        g.caret = g.tlen;
        gui::w().focus = i as i32;
        l.cur = i as i32;
        crate::ui::keys_clear();
    }
}

/// The save (`save`) or load dialog of the limit lists (4.G.7.1, 4.G.7.2).
#[inline(never)]
unsafe fn open_limit_list(save: bool) {
    let s = st();
    let ok = if save {
        gui::open(t!("SAVELIST.GUI"), gui::M_DIM | gui::M_NOBG, gui::LK_FE)
    } else {
        gui::open(t!("LOADLIST.GUI"), gui::M_DIM | gui::M_CENTRED | gui::M_NOBG, gui::LK_FE)
    };
    if !ok {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    backing_target(l, if save { t!("DSaveList.PCX") } else { t!("DLoadList.PCX") });
    let n = files_list(t!("SAVEGAME/*.LST"));
    if !save && n == 0 {
        // the layer just opened is closed; the message box opens
        gui::close_top();
        msg(t!("There are no saved lists to choose from"), 320);
        return;
    }
    s.list_open = 1;
    games_fill(l, n);
    if save {
        if n == 0 {
            set_active(l, t!("DELETE"), false);
        }
        games_rule(l);
        if let Some(g) = by(l, t!("GAMENAME")) {
            g.attribs |= 2;
        }
        focus_input(l, t!("GAMENAME"));
    } else {
        set_active(l, t!("DELETE"), false);
        set_active(l, t!("GAMENAME"), false);
        games_rule(l);
        set_active(l, t!("SaveGame"), false);
    }
    for i in 1..l.ngad as usize {
        let g = gad(l, i);
        if g.kind == gui::K_LABEL {
            g.attribs |= 8;
        }
    }
    if save {
        set_active(l, t!("LoadGame"), false);
    }
    gui::w().key_commands = 1;
    open_done(l);
}

/// Reads a limit list file (4.G.7.3): the count, then pairs (checksum, value); the row of the definition with that checksum (the lowest
/// index) takes the value; what matches nothing, and what is past the end, changes nothing.
#[inline(never)]
unsafe fn apply_list_file(name: &[u8]) {
    let s = st();
    let m = tmp_mark();
    let mut pb = Sb::new();
    pb.s(t!("SAVEGAME/")).s(name);
    if let Some((p, len)) = crate::fs::read_tmp(pb.bytes()) {
        if len >= 4 {
            // a list holds at most a pair for each row
            let c = (r32(p) as usize).min(ROW_MAX);
            for k in 0..c {
                let off = 4 + k * 8;
                if off + 8 > len {
                    break;
                }
                let (crc, v) = (r32(p + off), ri32(p + off + 4));
                let mut best: Option<usize> = None;
                for r in 0..s.n_rows as usize {
                    if row(r).crc == crc && best.map_or(true, |b| row(r).idx < row(b).idx) {
                        best = Some(r);
                    }
                }
                if let Some(b) = best {
                    row(b).max = v;
                }
            }
        }
    }
    tmp_release(m);
}

/// The selected gadget of the save (`save`) or load dialog of the limit lists (4.G.7.1, 4.G.7.2). True when the layer stays.
#[inline(never)]
unsafe fn limit_selected(l: &mut Layer, gi: usize, save: bool) -> bool {
    let s = st();
    let name = gad(l, gi).name();
    if name == t!("CANCEL") {
        play(t!("PREVIOUS"));
        return false;
    }
    if save {
        if name == t!("GAMES") || name == t!("LOAD") || name == t!("GAMENAME") {
            // the limit list is not written (the files service has no write call, G-Gap 4)
            play(t!("OPTIONS"));
            return false;
        }
        if name == t!("DELETE") {
            // no file is deleted (G-Gap 4): the list is refilled from the listing, `GAMENAME` takes the first row's text
            play(t!("SMLBUTTON"));
            let n = files_list(t!("SAVEGAME/*.LST"));
            games_fill(l, n);
            games_rule(l);
        }
    } else if name == t!("GAMES") || name == t!("LOAD") {
        play(t!("OPTIONS"));
        let sel = by(l, t!("GAMES")).map(|g| g.sel).unwrap_or(-1);
        if sel >= 0 && sel < s.n_files {
            apply_list_file(cstr_at(FILES + sel as usize * FILE_ENT));
        }
        // the rows' sliders of the restrictions dialog are set again (4.G.6.3)
        if let Some(i) = gui::find_layer(t!("RESTRICT2.GUI")) {
            set_twelve(gui::layer(i));
        }
        return false;
    }
    gui::w().hot = -1;
    true
}

/// The saved game screens (4.G.8): `LOADGAME.GUI` as the load (`save` false) or the save screen. The module reads no summary and
/// has no list (G-Gap 4): a load opens the message box and closes the layer; a save shows an empty list.
#[inline(never)]
unsafe fn open_game_screen(save: bool) {
    let s = st();
    let ok = if save {
        gui::open(t!("LOADGAME.GUI"), gui::M_DIM | gui::M_NOBG, gui::LK_FE)
    } else {
        gui::open(t!("LOADGAME.GUI"), gui::M_DIM | gui::M_CENTRED | gui::M_NOBG, gui::LK_FE)
    };
    if !ok {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    backing_target(l, if save { t!("DSAVEGAME2.PCX") } else { t!("DLOADGAME2.PCX") });
    s.load_flag = !save as i32;
    games_fill(l, 0);
    for nm in [t!("GAMENAME"), t!("SIDE"), t!("DIFF"), t!("MISSION"), t!("GAMETYPE"), t!("TIME")] {
        if let Some(i) = gui::find_exact(l, nm) {
            gui::set_text(l, i, b"", false);
        }
    }
    if save {
        set_active(l, t!("DELETE"), false);
        if let Some(g) = by(l, t!("GAMENAME")) {
            g.attribs |= 2;
        }
        focus_input(l, t!("GAMENAME"));
        gui::w().key_commands = 1;
        open_done(l);
    } else {
        set_active(l, t!("SaveGame"), false);
        set_active(l, t!("DELETE"), false);
        set_active(l, t!("GAMENAME"), false);
        // no saved game is left in the list: the layer is closed and the message box opens
        gui::close_top();
        msg(t!("There are no saved games to choose from"), 320);
    }
}

/// The load screen (4.G.8): the single player menu's `Load Game`, the end mission screen's `Load Game`, the F2 menu's `LOADGAME`.
pub unsafe fn open_load() {
    open_game_screen(false);
}

/// The save screen (4.G.8): the end mission screen's `Save Game`, the F2 menu's `SAVEGAME`.
pub unsafe fn open_save() {
    open_game_screen(true);
}

/// The selected gadget of `LOADGAME.GUI` (4.G.8). True when the layer stays.
#[inline(never)]
unsafe fn game_selected(l: &mut Layer, gi: usize) -> bool {
    let s = st();
    let name = gad(l, gi).name();
    if name == t!("CANCEL") {
        play(t!("PREVIOUS"));
        return false;
    }
    if s.load_flag != 0 {
        if name == t!("LOAD") || name == t!("GAMES") {
            // the file cannot be opened (no list): the message box opens and the layer stays
            msg(t!("Invalid savegame file"), 320);
        }
    } else if name == t!("GAMES") || name == t!("LOAD") || name == t!("GAMENAME") {
        // no game is written (G-Gaps 4 and 6)
        play(t!("SMLBUTTON"));
        return false;
    } else if name == t!("DELETE") {
        play(t!("SMALLBUTTON"));
    }
    gui::w().hot = -1;
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// The dialogs' controls and the hooks.

/// The number after a prefix in a gadget's name (`LIVEPLYR3`): the slot.
#[inline(never)]
fn after(name: &[u8], prefix: &[u8]) -> Option<usize> {
    if name.len() == prefix.len() + 1 && &name[..prefix.len()] == prefix && name[prefix.len()].is_ascii_digit() {
        Some((name[prefix.len()] - b'0') as usize)
    } else {
        None
    }
}

/// The control dialog's controls (4.G.4.2). True when the layer stays.
#[inline(never)]
unsafe fn control_selected(l: &mut Layer, gi: usize) -> bool {
    let name = gad(l, gi).name();
    if let Some(n) = after(name, t!("LIVEPLYR")) {
        // the reject question opens for slot n and the control dialog closes: the dialog closes first, the question is the top layer
        gui::close_top();
        open_reject(n);
        gui::w().hot = -1;
        return true;
    }
    if name == t!("WATCHING") {
        play(t!("OPTIONS"));
        let g = &mut st().gm;
        g.watching = (g.watching == 0) as i32;
        let v = crate::mem::g().view;
        if v != 0 && crate::dlg::game_type() == 3 {
            // over a battle: the view's flag of the controller gives the value sent, which the button shows at once (4.G.4.2)
            let c = (r8(v + crate::view::V_CONTROLLER) as usize).min(9);
            let w = r8(v + crate::view::V_PLAYERS + c * crate::view::P_SIZE + crate::view::P_WATCHING) == 0;
            g.watching = w as i32;
            crate::send::set_watching(c as i32, w as i32);
        }
        gad(l, gi).stage = g.watching;
    } else if name == t!("OK") {
        // the game info is updated; the watchers are removed when `watching` is 0 (network: out of scope)
        play(t!("OPTIONS"));
        return false;
    }
    gui::w().hot = -1;
    true
}

/// The allies dialog's controls (4.G.5.3). True when the layer stays.
#[inline(never)]
unsafe fn allies_selected(l: &mut Layer, gi: usize) -> bool {
    let name = gad(l, gi).name();
    if let Some(n) = after(&name[..name.len().min(9)], t!("LIVEALLY")) {
        if playing(n) {
            play(t!("OPTIONS"));
            let lo = lc_i(lloc());
            lo.allied[n] ^= 1;
            ally_stages(l);
            gui::draw_button(l, gi);
        }
    } else if name == t!("VICTORY") {
        play(t!("OPTIONS"));
    } else if name == t!("OK") {
        play(t!("OPTIONS"));
        let v = by(l, t!("VICTORY")).map(|g| g.stage).unwrap_or(0);
        lc_i(lloc()).victory = v;
        return false;
    }
    gui::w().hot = -1;
    true
}

/// Whether the layer `SELMAP.GUI` that is open is the multiplayer selector's (fe.rs gives its selected gadgets and its close to this
/// module then: notes/needs_fe_save.md, point 1).
pub unsafe fn mp_selector() -> bool {
    st().mp_sel != 0
}

/// A gadget of a layer of this module was selected (fe.rs, `selected`): `Some(true)` when the layer stays, `Some(false)` when it closes.
#[inline(never)]
pub unsafe fn selected(l: &mut Layer, gi: usize, _btn: i32) -> Option<bool> {
    if l.is(t!("LOUNGE2.GUI")) {
        return Some(room_selected(l, gi));
    }
    if l.is(t!("SELMAP.GUI")) {
        if st().mp_sel != 0 {
            return Some(sel_selected(l, gi));
        }
        return None;
    }
    if l.is(t!("VIEWMAP.GUI")) {
        if gad(l, gi).name() == t!("OK") {
            play(t!("MULTI"));
            return Some(false);
        }
        gui::w().hot = -1;
        return Some(true);
    }
    if l.is(t!("YESORNO.GUI")) {
        let n = gad(l, gi).name();
        if n == t!("CHOICE1") || n == t!("CHOICE2") {
            // `CHOICE1`: slot i is rejected (network: out of scope); `CHOICE2`: nothing; no sound
            return Some(false);
        }
        gui::w().hot = -1;
        return Some(true);
    }
    if l.is(t!("CONTROL.GUI")) {
        return Some(control_selected(l, gi));
    }
    if l.is(t!("ALLIES.GUI")) {
        return Some(allies_selected(l, gi));
    }
    if l.is(t!("RESTRICT2.GUI")) {
        return Some(restrict_selected(l, gi));
    }
    if l.is(t!("SAVELIST.GUI")) {
        return Some(limit_selected(l, gi, true));
    }
    if l.is(t!("LOADLIST.GUI")) {
        return Some(limit_selected(l, gi, false));
    }
    if l.is(t!("LOADGAME.GUI")) {
        return Some(game_selected(l, gi));
    }
    None
}

/// The room's cleanup (4.G.2.8, `PREVMENU`): the slot-built state is cleared and the mutual alliances are synced.
#[inline(never)]
unsafe fn room_closed() {
    let s = st();
    s.built = 0;
    s.base = 0;
    s.bs_index = 0;
    mutual_alliances();
}

/// The owner's close rule of a layer of this module; true when the layer is this module's.
#[inline(never)]
pub unsafe fn on_close(l: &mut Layer) -> bool {
    let mine = l.is(t!("LOUNGE2.GUI"))
        || l.is(t!("SELMAP.GUI")) && st().mp_sel != 0
        || l.is(t!("VIEWMAP.GUI"))
        || l.is(t!("YESORNO.GUI"))
        || l.is(t!("CONTROL.GUI"))
        || l.is(t!("ALLIES.GUI"))
        || l.is(t!("RESTRICT2.GUI"))
        || l.is(t!("SAVELIST.GUI"))
        || l.is(t!("LOADLIST.GUI"))
        || l.is(t!("LOADGAME.GUI"));
    if !mine {
        return false;
    }
    if l.is(t!("LOUNGE2.GUI")) {
        room_closed();
    } else if l.is(t!("SELMAP.GUI")) {
        selector_closed();
    } else if l.is(t!("VIEWMAP.GUI")) {
        map_free();
    } else if l.is(t!("ALLIES.GUI")) {
        st().allies_open = 0;
    } else if l.is(t!("RESTRICT2.GUI")) {
        restrict_closed();
    } else if l.is(t!("SAVELIST.GUI")) || l.is(t!("LOADLIST.GUI")) {
        st().list_open = 0;
    }
    free_backing(l);
    true
}

/// Before a selected gadget of the top layer is handled (the update's step 9): a key may have changed the selected row of a list.
#[inline(never)]
pub unsafe fn hook_select(l: &mut Layer) {
    if l.is(t!("SELMAP.GUI")) {
        sel_check(l);
    } else if l.is(t!("SAVELIST.GUI")) || l.is(t!("LOADLIST.GUI")) {
        list_check(l);
    }
}

/// The selected row of `GAMES` changed (4.G.7.1): the change rule.
#[inline(never)]
unsafe fn list_check(l: &Layer) {
    let sel = by(l, t!("GAMES")).map(|g| g.sel).unwrap_or(-1);
    if sel != st().list_seen {
        games_rule(l);
    }
}

/// A click changed the selection of a list.
pub unsafe fn list_changed(l: &mut Layer, _gi: usize) {
    hook_select(l);
}

/// A slider's knob moved (a drag, a step, an end button): the change rules of the sliders (4.G.2.2 step 12, 4.G.6.3, 4.G.6.4).
#[inline(never)]
pub unsafe fn slider_changed(l: &mut Layer, gi: usize) {
    let name = gad(l, gi).name();
    if l.is(t!("LOUNGE2.GUI")) {
        room_slider_rule(l, gi);
    } else if l.is(t!("RESTRICT2.GUI")) {
        if name == t!("SCROLLSLIDER") {
            set_twelve(l);
        } else if name.len() > 6 && &name[..6] == t!("SLIDER") {
            let n = if name.len() == 7 { (name[6] - b'0') as usize } else { 10 + (name[7] - b'0') as usize };
            slider_rule(l, gi, n);
        }
    } else if l.is(t!("SELMAP.GUI")) && st().mp_sel != 0 && name == t!("SLIDER") {
        // the list's selection follows its first row when the slider moves (4.G.3.1, step 4)
        if let Some(g) = by(l, t!("MAPNAMES")) {
            g.sel = g.first_row;
        }
        sel_check(l);
    }
}

/// An action that a handler asked for runs after the update (`fe.pend`); true when the action is this module's.
#[inline(never)]
pub unsafe fn pend(p: i32) -> bool {
    if p == P_LEAVE {
        left_game();
        true
    } else if p == P_START_ROOM {
        start_frame_room();
        true
    } else {
        false
    }
}
