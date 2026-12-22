#![no_std]

mod math;
#[cfg(feature = "mods")]
mod values;

use core::ptr::{addr_of, read_unaligned, read_volatile, write_unaligned};
use math::TrigCache;

#[link(wasm_import_module = "map")]
extern "C" {
    #[link_name = "GetGroundHeight"]
    fn get_ground_height(pos: *mut i32) -> i32;
    #[link_name = "CanPlaceUnitFootprint"]
    fn can_place_footprint(def: u32, other: u32, cell: *const u16, flags: i32) -> i32;
}

#[link(wasm_import_module = "los_radar")]
extern "C" {
    #[link_name = "IsUnitVisibleToPlayer"]
    fn is_unit_visible(player: u32, unit: u32) -> i32;
}

#[link(wasm_import_module = "files")]
extern "C" {
    #[link_name = "LengthByName"]
    fn length_by_name(name: u32) -> i32;
    #[link_name = "ReadAt"]
    fn read_at(name: u32, buf: u32, offset: i32, size: i32) -> u32;
}

#[cfg(feature = "mods")]
#[link(wasm_import_module = "mission")]
extern "C" {
    #[link_name = "GetMissionParams"]
    fn get_mission_params(out: *mut u32);
}

#[cfg(feature = "mods")]
#[link(wasm_import_module = "hooks")]
extern "C" {
    #[link_name = "Raise"]
    fn hooks_raise(hook: i32, args: u32, count: i32, answers: u32) -> i32;
}

#[link(wasm_import_module = "services")]
extern "C" {
    #[link_name = "SimAlloc"]
    fn sim_alloc(size: u32) -> u32;
    #[link_name = "SimAllocTagged"]
    fn sim_alloc_tagged(tag: *const u8, size: u32) -> u32;
    #[link_name = "SimFree"]
    fn sim_free(p: u32);
    #[link_name = "SimRealloc"]
    fn sim_realloc(p: u32, size: u32) -> u32;
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: u32, flags: u32, args: *const u32, count: u32);
    #[link_name = "RandomInt"]
    fn random_int(n: i32) -> i32;
    #[link_name = "LoadAlloc"]
    fn load_alloc(size: u32) -> u32;
    #[link_name = "Emit"]
    fn emit(effect: *const u32, size: i32);
}

#[no_mangle]
pub static mut g_game: u32 = 0;
#[no_mangle]
pub static mut g_simGlobals: u32 = 0;
#[no_mangle]
pub static mut g_extTdf: u32 = 0;
#[no_mangle]
pub static mut g_blockBase: u32 = 0;
#[cfg(feature = "mods")]
#[no_mangle]
pub static mut g_modRegion: u32 = 0;
#[cfg(feature = "mods")]
#[no_mangle]
pub static mut g_hookWords: u32 = 0;
/// GET_UNIT_VALUE_4's arguments *c* and *d* during its read, for `CobGetValue`; 0 at every other time.
#[cfg(feature = "mods")]
static mut COB_CD: [i32; 2] = [0; 2];

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

// ---------------------------------------------------------------- memory

#[inline(always)]
fn r32(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u32) }
}
#[inline(always)]
fn ri(a: u32) -> i32 {
    r32(a) as i32
}
#[inline(always)]
fn r16(a: u32) -> u16 {
    unsafe { read_unaligned(a as *const u16) }
}
#[inline(always)]
fn rs(a: u32) -> i16 {
    r16(a) as i16
}
#[inline(always)]
fn r8(a: u32) -> u8 {
    unsafe { read_unaligned(a as *const u8) }
}
#[inline(always)]
fn w32(a: u32, v: u32) {
    unsafe { write_unaligned(a as *mut u32, v) }
}
#[inline(always)]
fn wi(a: u32, v: i32) {
    w32(a, v as u32)
}
#[inline(always)]
fn w16(a: u32, v: u16) {
    unsafe { write_unaligned(a as *mut u16, v) }
}
#[inline(always)]
fn blk() -> u32 {
    unsafe { read_volatile(addr_of!(g_blockBase)) }
}
#[inline(always)]
fn game() -> u32 {
    unsafe { read_volatile(addr_of!(g_game)) }
}
/// A `Ref` stored at `a`, as an address (0 for null).
#[inline(always)]
fn rf(a: u32) -> u32 {
    let o = r32(a);
    if o == 0 {
        0
    } else {
        blk().wrapping_add(o)
    }
}
/// The block offset of an address (0 for null).
#[inline(always)]
fn off(a: u32) -> u32 {
    if a == 0 {
        0
    } else {
        a.wrapping_sub(blk())
    }
}
fn copy(dst: u32, src: u32, n: u32) {
    unsafe { core::ptr::copy(src as *const u8, dst as *mut u8, n as usize) }
}
fn zero(dst: u32, n: u32) {
    unsafe { core::ptr::write_bytes(dst as *mut u8, 0, n as usize) }
}

fn streq(a: u32, b: u32) -> bool {
    let mut i = 0;
    loop {
        let (x, y) = (r8(a + i), r8(b + i));
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
        i += 1;
    }
}
fn lower(c: u8) -> u8 {
    if c >= b'A' && c <= b'Z' {
        c + 32
    } else {
        c
    }
}
fn streq_ci(a: u32, b: u32) -> bool {
    let mut i = 0;
    loop {
        let (x, y) = (lower(r8(a + i)), lower(r8(b + i)));
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
        i += 1;
    }
}

// ---------------------------------------------------------------- layout

// Unit
const U_BANK: u32 = 100;
const U_POS: u32 = 106;
const U_CELL: u32 = 118;
const U_CARRIER: u32 = 134;
const U_CARGO: u32 = 138;
const U_CARGO_NEXT: u32 = 142;
const U_DEF: u32 = 146;
const U_SCRIPT: u32 = 154;
const U_STATE: u32 = 158;
const U_ID: u32 = 168;
const U_BUILD_LEFT: u32 = 260;
const U_HEALTH: u32 = 264;
const U_ACTIVATE: u32 = 270;
const U_COB_FLAGS: u32 = 271;
const U_FLAGS: u32 = 272;
const UNIT_SIZE: u32 = 280;
const ALIVE: u32 = 0x1000_0000;
// Game
const G_PLAYERS: u32 = 7011;
const G_PLAYER_SIZE: u32 = 331;
const G_PLAYER_INDEX: u32 = 10819;
const G_FEATURES: u32 = 82543;
const G_UNITS: u32 = 82775;
const FEATURE_SIZE: u32 = 256;
const F_OBJECT: u32 = 152;
const LOAD_DATA: u32 = 0x1010_0000;
const G_SEA_LEVEL: u32 = 82559;
// CobScript
const S_TABLE: u32 = 8;
const S_CHECKSUM: u32 = 12;
const S_STATICS: u32 = 16;
const S_PIECES: u32 = 20;
const S_CHANGED: u32 = 24;
const S_CHANNELS: u32 = 28;
const S_ACTIVE: u32 = 1340;
const S_STATE: u32 = 1344;
const SCRIPT_SIZE: u32 = 1348;
const CHANNEL_SIZE: u32 = 164;
// Channel
const C_PC: u32 = 4;
const C_SP: u32 = 8;
const C_DELAY: u32 = 12;
const C_PIECE: u32 = 16;
const C_AXIS: u32 = 20;
const C_WAITING: u32 = 24;
const C_SIGNAL: u32 = 28;
const C_CALLBACK: u32 = 32;
const C_STACK: u32 = 36;
// Piece (animation record)
const P_SIZE: u32 = 76;
const P_MOVE: u32 = 4;
const P_MOVE_SPEED: u32 = 16;
const P_TURN: u32 = 28;
const P_TURN_SPEED: u32 = 40;
const P_SPIN: u32 = 52;
const P_ACCEL: u32 = 64;
// ModelState
const M_COUNT: u32 = 0;
const M_CACHE_DRAW: u32 = 4;
const M_DIRTY: u32 = 8;
const M_OWNER: u32 = 12;
const M_BITMAP: u32 = 16;
const M_POS: u32 = 24;
const M_ROOT: u32 = 30;
const M_PIECES: u32 = 34;
// ModelPiece
const MP_SIZE: u32 = 54;
const MP_TRANS: u32 = 4;
const MP_ROT: u32 = 16; // short_10, short_12, short_14: axis 0, 1, 2
const MP_OFFSET: u32 = 22;
const MP_POINTS: u32 = 34;
const MP_MODIFIED: u32 = 38;
const MP_FLAGS: u32 = 40;
const MP_SIBLING: u32 = 42;
const MP_CHILD: u32 = 46;
const MP_PARENT: u32 = 50;
const F_VISIBLE: u16 = 1;
const F_COLORED: u16 = 2;
const F_CACHED: u16 = 2;
const F_SHADED: u16 = 4;
// UnitDef
const UD_DATA: u32 = 398;
// Object3do
const O_VERTEX_COUNT: u32 = 4;
const O_BOX: u32 = 16;
const O_NAME: u32 = 28;
const O_VERTICES: u32 = 36;
const O_SIBLING: u32 = 44;
const O_CHILD: u32 = 48;

const ST_RUN: u32 = 0x0100_0000;
const ST_WAIT_CLASS: u32 = 0x0200_0000;
const ST_TURN: u32 = 0x0210_0000;
const ST_MOVE: u32 = 0x0220_0000;
const ST_SLEEP: u32 = 0x0240_0000;
const ST_CHILD: u32 = 0x0280_0000;

// ---------------------------------------------------------------- effects

fn publish(kind: u32, a: u32, b: u32, c: u32, d: u32, size: i32) {
    let e = [kind, a, b, c, d];
    unsafe { emit(e.as_ptr(), size) }
}
fn set_yard(unit: u32, open: i32) {
    if unit != 0 {
        publish(164, off(unit), open as u32, 0, 0, 12);
    }
}
fn aim_done(callback: u32, result: i32) {
    if callback != 0 {
        publish(263, 0, callback, result as u32, 0, 16);
    }
}
fn explode_piece(unit: u32, piece: i32, flags: u32) {
    publish(264, off(unit), piece as u32, flags, 0, 16);
}
fn attach_to_piece(unit: u32, target: u32, piece: i32, mode: i32) {
    publish(357, off(unit), off(target), piece as u32, mode as u32, 20);
}
fn script_value(unit: u32, which: i32, value: i32) {
    publish(386, off(unit), which as u32, value as u32, 0, 16);
}

// ---------------------------------------------------------------- script data

#[inline(always)]
fn t_count(t: u32) -> i32 {
    ri(t + 4)
}
#[inline(always)]
fn t_pieces(t: u32) -> i32 {
    ri(t + 8)
}
#[inline(always)]
fn t_statics(t: u32) -> i32 {
    ri(t + 16)
}
#[inline(always)]
fn t_code(t: u32) -> u32 {
    r32(t + 36)
}
fn t_entry(t: u32, i: i32) -> i32 {
    ri(r32(t + 24) + 4 * i as u32)
}
fn t_name(t: u32, i: i32) -> u32 {
    r32(r32(t + 28) + 4 * i as u32)
}
fn t_piece_name(t: u32, i: i32) -> u32 {
    r32(r32(t + 32) + 4 * i as u32)
}

fn find_script_in(t: u32, name: u32) -> i32 {
    if t == 0 {
        return -1;
    }
    let n = t_count(t);
    let mut i = 0;
    while i < n {
        if streq(t_name(t, i), name) {
            return i;
        }
        i += 1;
    }
    -1
}

// ---------------------------------------------------------------- model pieces

#[inline(always)]
fn mp(state: u32, piece: i32) -> u32 {
    state + M_PIECES + (piece as u32).wrapping_mul(MP_SIZE)
}
#[inline(always)]
fn mflags(m: u32) -> u16 {
    r16(m + MP_FLAGS)
}
#[inline(always)]
fn mobj(m: u32) -> u32 {
    r32(m)
}

/// Sets a translation of a model piece (the setter of section 4).
fn set_translation(state: u32, m: u32, axis: u32, v: i32) {
    let a = m + MP_TRANS + 4 * axis;
    if ri(a) != v {
        wi(a, v);
        w16(m + MP_MODIFIED, 0);
        wi(state + M_DIRTY, 1);
        if mflags(m) & F_CACHED != 0 {
            wi(state + M_CACHE_DRAW, 0);
        }
    }
}
fn set_rotation(state: u32, m: u32, axis: u32, v: i32) {
    let a = m + MP_ROT + 2 * axis;
    if rs(a) != v as i16 {
        w16(a, v as u16);
        w16(m + MP_MODIFIED, 0);
        wi(state + M_DIRTY, 1);
        if mflags(m) & F_CACHED != 0 {
            wi(state + M_CACHE_DRAW, 0);
        }
    }
}
fn set_visible(state: u32, m: u32, on: bool) {
    let f = mflags(m);
    if (f & F_VISIBLE != 0) != on {
        w16(m + MP_FLAGS, if on { f | F_VISIBLE } else { f & !F_VISIBLE });
        w16(m + MP_MODIFIED, 0);
        if f & F_CACHED != 0 {
            wi(state + M_CACHE_DRAW, 0);
        }
    }
}
fn set_flag(m: u32, bit: u16, on: bool) {
    let f = mflags(m);
    w16(m + MP_FLAGS, if on { f | bit } else { f & !bit });
}

/// The piece offset of a piece of a unit's model (section 4).
fn piece_offset(unit: u32, piece: i32, tc: &mut TrigCache) -> [i32; 3] {
    let state = rf(unit + U_STATE);
    if state == 0 || piece < 0 || piece >= ri(state + M_COUNT) {
        return [0; 3];
    }
    let m = mp(state, piece);
    let o = mobj(m);
    let mut p = [
        ri(o + O_BOX).wrapping_add(ri(m + MP_TRANS)),
        ri(o + O_BOX + 4).wrapping_add(ri(m + MP_TRANS + 4)),
        ri(o + O_BOX + 8).wrapping_add(ri(m + MP_TRANS + 8)),
    ];
    let mut q = rf(m + MP_PARENT);
    while q != 0 {
        let up = rf(q + MP_PARENT);
        let (mut bank, mut heading, mut pitch) = (r16(q + MP_ROT + 4), r16(q + MP_ROT + 2), r16(q + MP_ROT));
        if up == 0 {
            bank = bank.wrapping_add(r16(unit + U_BANK));
            heading = heading.wrapping_add(r16(unit + U_BANK + 2));
            pitch = pitch.wrapping_add(r16(unit + U_BANK + 4));
        }
        p = math::rotate3(tc, p, bank, heading, pitch);
        let qo = mobj(q);
        p[0] = p[0].wrapping_add(ri(qo + O_BOX).wrapping_add(ri(q + MP_TRANS)));
        p[1] = p[1].wrapping_add(ri(qo + O_BOX + 4).wrapping_add(ri(q + MP_TRANS + 4)));
        p[2] = p[2].wrapping_add(ri(qo + O_BOX + 8).wrapping_add(ri(q + MP_TRANS + 8)));
        q = up;
    }
    [p[0], p[1], p[2].wrapping_neg()]
}

fn unit_position(unit: u32, piece: i32, tc: &mut TrigCache) -> [i32; 3] {
    let o = piece_offset(unit, piece, tc);
    [
        ri(unit + U_POS).wrapping_add(o[0]),
        ri(unit + U_POS + 4).wrapping_add(o[1]),
        ri(unit + U_POS + 8).wrapping_add(o[2]),
    ]
}

const PAR_TAB: usize = 64;

/// The record `m` descends from: the one whose `child` chain (the child and its siblings) holds it,
/// the first such record in piece order. The pose reads no `parent` field, as the recordings of the
/// pose hold none. `tab` holds the answer for every record, filled once per pose by `par_table`
/// when the model has at most `PAR_TAB` pieces; larger models scan.
fn par(state: u32, n: i32, tab: &[u32; PAR_TAB], m: u32) -> u32 {
    if n as usize <= PAR_TAB {
        let k = m.wrapping_sub(mp(state, 0)) / MP_SIZE;
        return if (k as i32) < n && mp(state, k as i32) == m { tab[k as usize] } else { 0 };
    }
    let mut j = 0;
    while j < n {
        let x = mp(state, j);
        let mut c = rf(x + MP_CHILD);
        while c != 0 {
            if c == m {
                return x;
            }
            c = rf(c + MP_SIBLING);
        }
        j += 1;
    }
    0
}

/// One pass over the child chains: the parent of each record, the first in piece order winning.
fn par_table(state: u32, n: i32) -> [u32; PAR_TAB] {
    let mut tab = [0u32; PAR_TAB];
    if n as usize > PAR_TAB {
        return tab;
    }
    let base = mp(state, 0);
    let mut j = 0;
    while j < n {
        let x = mp(state, j);
        let mut c = rf(x + MP_CHILD);
        while c != 0 {
            let k = c.wrapping_sub(base) / MP_SIZE;
            if (k as i32) < n && mp(state, k as i32) == c && tab[k as usize] == 0 {
                tab[k as usize] = x;
            }
            c = rf(c + MP_SIBLING);
        }
        j += 1;
    }
    tab
}

/// The pose rule of section 4: restores the pieces and applies each piece's own and its
/// ancestors' angles and deltas.
fn pose_model(state: u32, tc: &mut TrigCache) {
    let n = ri(state + M_COUNT);
    let tab = par_table(state, n);
    let mut i = 0;
    while i < n {
        let m = mp(state, i);
        // restored when it or an ancestor (restored in this pass) has `modified` 0
        let mut a = m;
        let mut restore = false;
        loop {
            if rs(a + MP_MODIFIED) == 0 {
                restore = true;
                break;
            }
            a = par(state, n, &tab, a);
            if a == 0 {
                break;
            }
        }
        if restore {
            let o = mobj(m);
            let vc = r32(o + O_VERTEX_COUNT);
            copy(rf(m + MP_POINTS), r32(o + O_VERTICES), vc.wrapping_mul(12));
            zero(m + MP_OFFSET, 12);
            w16(m + MP_MODIFIED, 0);
        }
        i += 1;
    }
    let pos = state + M_POS;
    i = 0;
    while i < n {
        let m = mp(state, i);
        let mut top = m;
        loop {
            let up = par(state, n, &tab, top);
            if up == 0 {
                break;
            }
            top = up;
        }
        if rs(m + MP_MODIFIED) == 0 && top == rf(state + M_ROOT) {
            let vc = r32(mobj(m) + O_VERTEX_COUNT);
            let pts = rf(m + MP_POINTS);
            let mut v = m;
            loop {
                let up = par(state, n, &tab, v);
                let (mut bank, mut heading, mut pitch) = (r16(v + MP_ROT + 4), r16(v + MP_ROT + 2), r16(v + MP_ROT));
                if up == 0 && v == rf(state + M_ROOT) {
                    bank = bank.wrapping_add(r16(pos));
                    heading = heading.wrapping_add(r16(pos + 2));
                    pitch = pitch.wrapping_add(r16(pos + 4));
                }
                let vo = mobj(v);
                let d = [
                    ri(v + MP_TRANS).wrapping_add(ri(vo + O_BOX)),
                    ri(v + MP_TRANS + 4).wrapping_add(ri(vo + O_BOX + 4)),
                    ri(v + MP_TRANS + 8).wrapping_add(ri(vo + O_BOX + 8)),
                ];
                // the piece's every vertex turns by these three angles: their sines and cosines are looked up once
                let rot = math::Rot3::new(tc, bank, heading, pitch);
                let mut k = 0;
                while k <= vc {
                    let a = if k == vc { m + MP_OFFSET } else { pts + 12 * k };
                    let mut p = [ri(a), ri(a + 4), ri(a + 8)];
                    p = rot.apply(p);
                    wi(a, p[0].wrapping_add(d[0]));
                    wi(a + 4, p[1].wrapping_add(d[1]));
                    wi(a + 8, p[2].wrapping_add(d[2]));
                    k += 1;
                }
                if up == 0 {
                    break;
                }
                v = up;
            }
        }
        i += 1;
    }
}

/// `PoseUnitModel` of a model state and the unit's angles.
fn pose_unit_state(unit: u32, state: u32, tc: &mut TrigCache) {
    if state == 0 {
        return;
    }
    copy(state + M_POS, unit + U_BANK, 6);
    wi(state + M_DIRTY, 1);
    let root = rf(state + M_ROOT);
    if root != 0 {
        w16(root + MP_MODIFIED, 0);
    }
    pose_model(state, tc);
    wi(state + M_DIRTY, 0);
}

// ---------------------------------------------------------------- building a piece state

fn node_count(mut node: u32) -> u32 {
    let mut n = 0;
    while node != 0 {
        let c = r32(node + O_CHILD);
        n += if c == 0 { 1 } else { node_count(c) + 1 };
        node = r32(node + O_SIBLING);
    }
    n
}

/// Adds the nodes of a sibling chain (and their subtrees) as records; returns the first record.
fn add_pieces(state: u32, mut node: u32, parent: u32) -> u32 {
    let mut first = 0;
    let mut prev = 0;
    while node != 0 {
        let idx = ri(state + M_COUNT);
        wi(state + M_COUNT, idx + 1);
        let m = mp(state, idx);
        let vc = r32(node + O_VERTEX_COUNT);
        w32(m, node);
        w16(m + MP_MODIFIED, 0);
        w16(m + MP_FLAGS, if vc >= 3 { 3 | 4 } else { 2 | 4 });
        let pts = unsafe { sim_alloc_tagged(b"Point List\0".as_ptr(), vc.wrapping_mul(12)) };
        w32(m + MP_POINTS, off(pts));
        copy(pts, r32(node + O_VERTICES), vc.wrapping_mul(12));
        w32(m + MP_PARENT, off(parent));
        if prev != 0 {
            w32(prev + MP_SIBLING, off(m));
        } else {
            first = m;
        }
        let c = r32(node + O_CHILD);
        if c != 0 {
            let cr = add_pieces(state, c, m);
            w32(m + MP_CHILD, off(cr));
        }
        prev = m;
        node = r32(node + O_SIBLING);
    }
    first
}

fn state_size(model: u32) -> u32 {
    M_PIECES + MP_SIZE * node_count(model)
}

fn build_state(state: u32, model: u32) {
    let root = add_pieces(state, model, 0);
    w32(state + M_ROOT, off(root));
    wi(state + M_DIRTY, 1);
}

fn create_object_state(model: u32) -> u32 {
    let size = state_size(model);
    let state = unsafe { sim_alloc_tagged(b"Object State\0".as_ptr(), size) };
    zero(state, size);
    build_state(state, model);
    state
}

fn free_state(state: u32) {
    let n = ri(state + M_COUNT);
    let mut i = 0;
    while i < n {
        let p = rf(mp(state, i) + MP_POINTS);
        if p != 0 {
            unsafe { sim_free(p) };
        }
        i += 1;
    }
    unsafe { sim_free(state) };
}

// ---------------------------------------------------------------- threads

#[inline(always)]
fn chan(sc: u32, i: u32) -> u32 {
    sc + S_CHANNELS + i * CHANNEL_SIZE
}

/// The thread start by script index: the channel it takes, or -1.
fn thread_start(sc: u32, index: i32) -> i32 {
    let t = r32(sc + S_TABLE);
    if t == 0 || index < 0 || index >= t_count(t) {
        return -1;
    }
    let mut i = 0;
    while i < 8 {
        let c = chan(sc, i);
        if r32(c) == 0 {
            w32(c, ST_RUN);
            wi(c + C_PC, t_entry(t, index));
            wi(c + C_SP, -1);
            w32(c + C_CALLBACK, 0);
            wi(c + C_SIGNAL, 1);
            wi(sc + S_ACTIVE, ri(sc + S_ACTIVE) + 1);
            return i as i32;
        }
        i += 1;
    }
    -1
}

/// The wake rule: the channels that wait for channel `i` become runnable.
fn wake(sc: u32, i: u32) {
    let mut j = 0;
    while j < 8 {
        let c = chan(sc, j);
        if r32(c) & 0xfff0_0000 == ST_CHILD && ri(c + C_WAITING) == i as i32 {
            w32(c, ST_RUN);
        }
        j += 1;
    }
}

fn draw(range: i32) -> i32 {
    unsafe { random_int(range) }
}

fn unit_value(unit: u32, num: i32, a: i32, b: i32, tc: &mut TrigCache) -> i32 {
    match num {
        1 => (r8(unit + U_ACTIVATE) & 1) as i32,
        2 => ((r32(unit + U_FLAGS) >> 18) & 3) as i32,
        3 => ((r32(unit + U_FLAGS) >> 20) & 3) as i32,
        4 => {
            let h = (rs(unit + U_HEALTH) as i32).wrapping_mul(100) as u32;
            let mh = r32(rf(unit + U_DEF) + 506);
            if mh == 0 {
                0
            } else {
                (h / mh) as i32
            }
        }
        5 => (r8(unit + U_COB_FLAGS) & 1) as i32,
        6 => ((r8(unit + U_COB_FLAGS) >> 1) & 1) as i32,
        7 | 8 => {
            let v = unit_position(unit, a, tc);
            if num == 7 {
                ((v[0] as u32 & 0xffff_0000) as i32).wrapping_add(v[2] >> 16)
            } else {
                v[1]
            }
        }
        9 | 10 | 11 => {
            let u = find_unit(a);
            if u == 0 || r32(u + U_FLAGS) & ALIVE == 0 {
                return 0;
            }
            match num {
                9 => (ri(u + U_POS + 8) >> 16).wrapping_add((ri(u + U_POS) as u32 & 0xffff_0000) as i32),
                10 => ri(u + U_POS + 4),
                _ => ri(rf(u + U_DEF) + 366),
            }
        }
        12 | 13 => {
            let mut hi = a as u32 & 0xffff_0000;
            let lo = (a as u32) << 16;
            if (lo as i32) < 0 {
                hi = hi.wrapping_add(0x10000);
            }
            if num == 12 {
                (math::angle_of_vector(hi as i32, lo as i32).wrapping_sub(rs(unit + U_BANK + 2) as i32)) & 0xffff
            } else {
                math::ftol(math::hypot(hi as i32 as f64, lo as i32 as f64))
            }
        }
        14 => math::angle_of_vector(a, b) & 0xffff,
        15 => math::ftol(math::hypot(a as f64, b as f64)),
        16 => {
            let mut v = [(a as u32 & 0xffff_0000) as i32, 0, ((a as u32) << 16) as i32];
            if v[2] < 0 {
                v[0] = v[0].wrapping_add(0x10000);
            }
            unsafe { get_ground_height(v.as_mut_ptr()) }.wrapping_shl(16)
        }
        17 => {
            let bl = f32::from_bits(r32(unit + U_BUILD_LEFT));
            if bl == 0.0 {
                0
            } else {
                1i32.wrapping_sub(math::ftol((bl * -99.0f32) as f64))
            }
        }
        18 => ((r8(unit + U_COB_FLAGS) >> 2) & 1) as i32,
        19 => ((r8(unit + U_COB_FLAGS) >> 3) & 1) as i32,
        20 => ((r8(unit + U_ACTIVATE) >> 1) & 1) as i32,
        #[cfg(feature = "mods")]
        _ => other_value(unit, num, a, b),
        #[cfg(not(feature = "mods"))]
        _ => 0,
    }
}

/// A unit value outside 1 to 20: a value set's answer, or else the answer of `CobGetValue` (0 without a handler).
#[cfg(feature = "mods")]
fn other_value(unit: u32, num: i32, a: i32, b: i32) -> i32 {
    if let Some(v) = values::value(&mut Shared, unit, num, a, b) {
        return v;
    }
    if !hook_wanted(2, num, 65536) {
        return 0;
    }
    let [c, d] = unsafe { read_volatile(addr_of!(COB_CD)) };
    let args = [unit_number(unit) as i32, num, a, b, c, d];
    let mut answer = [0i32];
    unsafe { hooks_raise(2, args.as_ptr() as u32, 1, answer.as_mut_ptr() as u32) };
    unsafe { read_volatile(&answer[0]) }
}

/// The test of specs/hooks.md, section 4.1: the hook-active word, then the subject's bit of the interest bitset.
#[cfg(feature = "mods")]
fn hook_wanted(hook: u32, subject: i32, range: u32) -> bool {
    let words = unsafe { read_volatile(addr_of!(g_hookWords)) };
    if r32(words + 4 * hook) == 0 {
        return false;
    }
    if subject < 0 || subject as u32 >= range {
        return true;
    }
    let bits = r32(words + 4 * (r32(words) + hook));
    (r8(bits + subject as u32 / 8) >> (subject as u32 % 8)) & 1 != 0
}

/// A unit's number (specs/hooks.md, section 1), -1 for no unit.
#[cfg(feature = "mods")]
fn unit_number(unit: u32) -> u32 {
    if unit == 0 {
        return u32::MAX;
    }
    ((unit.wrapping_sub(rf(game() + G_UNITS)) as i32) / UNIT_SIZE as i32) as u32
}

/// `CobSetValue` for a SET_UNIT_VALUE of a number outside 1 to 20, after the effects the set publishes.
#[cfg(feature = "mods")]
fn cob_set_value(unit: u32, which: i32, value: i32) {
    if (1..=20).contains(&which) || !hook_wanted(3, which, 65536) {
        return;
    }
    let args = [unit_number(unit) as i32, which, value];
    unsafe { hooks_raise(3, args.as_ptr() as u32, 1, 0) };
}

#[cfg(feature = "mods")]
struct Shared;

#[cfg(feature = "mods")]
impl values::World for Shared {
    fn r8(&self, a: u32) -> u8 {
        r8(a)
    }
    fn r16(&self, a: u32) -> u16 {
        r16(a)
    }
    fn r32(&self, a: u32) -> u32 {
        r32(a)
    }
    fn block_base(&self) -> u32 {
        blk()
    }
    fn game(&self) -> u32 {
        game()
    }
    fn mod_region(&self) -> u32 {
        unsafe { read_volatile(addr_of!(g_modRegion)) }
    }
    fn mission_params(&mut self, out: &mut [u32; 31]) {
        unsafe { get_mission_params(out.as_mut_ptr()) }
    }
}

/// The unit at index `id` of the unit table, or 0 for index 0 (no unit).
fn find_unit(id: i32) -> u32 {
    if id as u32 & 0xffff == 0 {
        return 0;
    }
    rf(game() + G_UNITS) + (id as u32 & 0xffff) * UNIT_SIZE
}

/// The update rule of section 4 for the unit record acting as the view.
fn update_state(unit: u32, tc: &mut TrigCache) {
    let state = rf(unit + U_STATE);
    if state == 0 {
        return;
    }
    let mut k = 0;
    let mut far = false;
    while k < 6 {
        let d = (r16(unit + U_BANK + k) as i16).wrapping_sub(r16(state + M_POS + k) as i16) as i32;
        if d >= 8 || d <= -8 {
            far = true;
        }
        k += 2;
    }
    if far {
        copy(state + M_POS, unit + U_BANK, 6);
        wi(state + M_DIRTY, 1);
        let root = rf(state + M_ROOT);
        if root == 0 {
            return;
        }
        w16(root + MP_MODIFIED, 0);
        if r16(root + MP_FLAGS) & F_COLORED != 0 {
            wi(state + M_CACHE_DRAW, 0);
        }
    }
    if ri(state + M_DIRTY) != 0 {
        pose_model(state, tc);
        wi(state + M_DIRTY, 0);
    }
}

fn sim_event(kind: u32, args: &[u32]) {
    unsafe { record_sim_event(kind, 0, args.as_ptr(), args.len() as u32) }
}

/// The effect command of a piece and an effect number.
fn effect_command(unit: u32, piece: i32, effect: i32, tc: &mut TrigCache) {
    let g = game();
    let player = g + G_PLAYERS + G_PLAYER_SIZE * r8(g + G_PLAYER_INDEX) as u32;
    if unsafe { is_unit_visible(player, unit) } == 0 {
        return;
    }
    update_state(unit, tc);
    let state = rf(unit + U_STATE);
    if state == 0 || piece < 0 || piece >= ri(state + M_COUNT) {
        return;
    }
    let m = mp(state, piece);
    let up = [ri(unit + U_POS), ri(unit + U_POS + 4), ri(unit + U_POS + 8)];
    let (v1, v2);
    if effect & 0x100 != 0 {
        v1 = [
            up[0].wrapping_add(ri(m + MP_OFFSET)),
            up[1].wrapping_add(ri(m + MP_OFFSET + 4)),
            up[2].wrapping_sub(ri(m + MP_OFFSET + 8)),
        ];
        v2 = v1;
    } else {
        let pts = rf(m + MP_POINTS);
        v1 = [
            up[0].wrapping_add(ri(pts)),
            up[1].wrapping_add(ri(pts + 4)),
            up[2].wrapping_sub(ri(pts + 8)),
        ];
        v2 = [
            up[0].wrapping_add(ri(pts + 12)),
            up[1].wrapping_add(ri(pts + 16)),
            up[2].wrapping_sub(ri(pts + 20)),
        ];
    }
    let (a, b) = (v1.map(|x| x as u32), v2.map(|x| x as u32));
    match effect {
        0 | 1 => sim_event(6, &[a[0], a[1], a[2], b[0], b[1], b[2], 1, if effect == 0 { 6 } else { 7 }, 7]),
        2 | 3 => sim_event(7, &[a[0], a[1], a[2], b[0], b[1], b[2], if effect == 2 { 16 } else { 8 }, 2]),
        4 | 5 => sim_event(7, &[b[0], b[1], b[2], a[0], a[1], a[2], if effect == 4 { 16 } else { 8 }, 2]),
        0x101 => sim_event(28, &[a[0], a[1], a[2], 9]),
        0x102 => sim_event(29, &[a[0], a[1], a[2], 9]),
        0x103 => {
            let sea = (r8(g + G_SEA_LEVEL) as u32) << 16;
            sim_event(8, &[a[0], a[1], a[2], a[0], sea, a[2], 8, 7]);
        }
        _ => {}
    }
}

#[inline(always)]
fn pc_rec(sc: u32, piece: i32) -> u32 {
    rf(sc + S_PIECES) + (piece as u32).wrapping_mul(P_SIZE)
}

/// Runs one channel (the thread run of section 4).
fn run_channel(sc: u32, i: u32, elapsed: i32, tc: &mut TrigCache) {
    let c = chan(sc, i);
    let st = r32(c);
    if st & 0xff00_0000 == 0 {
        return;
    }
    if st & 0xff00_0000 == ST_WAIT_CLASS {
        match st & 0x00f0_0000 {
            0x0010_0000 | 0x0020_0000 => {
                let rec = pc_rec(sc, ri(c + C_PIECE));
                let fld = if st & 0x00f0_0000 == 0x0010_0000 { P_TURN_SPEED } else { P_MOVE_SPEED };
                if ri(rec + fld + 4 * ri(c + C_AXIS) as u32) == 0 {
                    w32(c, ST_RUN);
                }
            }
            0x0040_0000 => {
                let d = ri(c + C_DELAY).wrapping_sub(elapsed);
                wi(c + C_DELAY, d);
                if d <= 0 {
                    w32(c, ST_RUN);
                }
            }
            _ => {}
        }
    }
    if r32(c) & 0xff00_0000 != ST_RUN {
        return;
    }
    let t = r32(sc + S_TABLE);
    let code = t_code(t);
    let state = rf(sc + S_STATE);
    let unit = if state != 0 { rf(state + M_OWNER) } else { 0 };
    let statics = rf(sc + S_STATICS);
    let stack = c + C_STACK;
    let mut pc = ri(c + C_PC);
    let mut sp = ri(c + C_SP);
    macro_rules! flush {
        () => {
            wi(c + C_PC, pc);
            wi(c + C_SP, sp);
        };
    }
    macro_rules! push {
        ($v:expr) => {{
            let v: i32 = $v;
            sp = sp.wrapping_add(1);
            wi(stack.wrapping_add((sp as u32).wrapping_mul(4)), v);
        }};
    }
    macro_rules! pop {
        () => {{
            let v = ri(stack.wrapping_add((sp as u32).wrapping_mul(4)));
            sp = sp.wrapping_sub(1);
            v
        }};
    }
    loop {
        let opcode = ri(code + 4 * pc as u32) as u32;
        let op1 = ri(code + 4 * pc as u32 + 4);
        let op2 = ri(code + 4 * pc as u32 + 8);
        match opcode & 0x100f_f000 {
            0x1000_1000 => {
                // MOVE
                let a = pop!();
                let b = pop!();
                if state != 0 {
                    let rec = pc_rec(sc, op1);
                    let ax = 4 * op2 as u32;
                    wi(rec + P_MOVE + ax, a);
                    let mut sp_ = b / 30;
                    let m = mp(state, op1);
                    if a < ri(m + MP_TRANS + ax) {
                        sp_ = sp_.wrapping_neg();
                    }
                    wi(rec + P_MOVE_SPEED + ax, sp_);
                    wi(rec, 1);
                    wi(sc + S_CHANGED, 1);
                }
                pc += 3;
            }
            0x1000_2000 => {
                // TURN
                let a = pop!();
                let b = pop!();
                if state != 0 {
                    let rec = pc_rec(sc, op1);
                    let ax = 4 * op2 as u32;
                    let want = a & 0xffff;
                    wi(rec + P_TURN + ax, want);
                    wi(rec + P_ACCEL + ax, 0);
                    let mut ts = b / 30;
                    let delta = want.wrapping_sub(r16(mp(state, op1) + MP_ROT + 2 * op2 as u32) as i32);
                    if delta == 0 {
                        ts = 0;
                    } else if (delta.wrapping_abs() > 0x8000) != (delta < 0) {
                        ts = ts.wrapping_neg();
                    }
                    wi(rec + P_TURN_SPEED + ax, ts);
                    wi(rec, 1);
                    wi(sc + S_CHANGED, 1);
                }
                pc += 3;
            }
            0x1000_3000 => {
                // SPIN
                let a = pop!();
                let b = pop!();
                if state != 0 {
                    let rec = pc_rec(sc, op1);
                    let ax = 4 * op2 as u32;
                    wi(rec + P_TURN + ax, -1);
                    wi(rec + P_SPIN + ax, a / 30);
                    wi(rec + P_ACCEL + ax, b / 30);
                    if b / 30 == 0 {
                        wi(rec + P_TURN_SPEED + ax, a / 30);
                    }
                    wi(rec, 1);
                    wi(sc + S_CHANGED, 1);
                }
                pc += 3;
            }
            0x1000_4000 => {
                // STOP_SPIN
                let a = pop!();
                if state != 0 {
                    let rec = pc_rec(sc, op1);
                    let ax = 4 * op2 as u32;
                    wi(rec + P_SPIN + ax, 0);
                    let acc = (a / 30).wrapping_neg();
                    wi(rec + P_ACCEL + ax, acc);
                    if acc == 0 {
                        wi(rec + P_TURN_SPEED + ax, 0);
                    }
                }
                pc += 3;
            }
            0x1000_5000 | 0x1000_6000 => {
                if state != 0 {
                    set_visible(state, mp(state, op1), opcode & 0x100f_f000 == 0x1000_5000);
                }
                pc += 2;
            }
            0x1000_7000 | 0x1000_8000 => {
                if state != 0 {
                    set_flag(mp(state, op1), F_CACHED, opcode & 0xf000 == 0x7000);
                    w32(state + M_BITMAP, 0);
                }
                pc += 2;
            }
            0x1000_9000 => {
                pop!();
                pop!();
                pc += 2;
            }
            0x1000_a000 => pc += 2,
            0x1000_b000 => {
                let a = pop!();
                if state != 0 {
                    let rec = pc_rec(sc, op1);
                    let ax = 4 * op2 as u32;
                    wi(rec + P_MOVE + ax, a);
                    wi(rec + P_MOVE_SPEED + ax, 0);
                    set_translation(state, mp(state, op1), op2 as u32, a);
                }
                pc += 3;
            }
            0x1000_c000 => {
                let a = pop!();
                if state != 0 {
                    let rec = pc_rec(sc, op1);
                    let ax = 4 * op2 as u32;
                    wi(rec + P_TURN + ax, a & 0xffff);
                    wi(rec + P_ACCEL + ax, 0);
                    wi(rec + P_TURN_SPEED + ax, 0);
                    set_rotation(state, mp(state, op1), op2 as u32, a & 0xffff);
                }
                pc += 3;
            }
            0x1000_d000 | 0x1000_e000 => {
                if state != 0 {
                    set_flag(mp(state, op1), F_SHADED, opcode & 0xf000 == 0xd000);
                    w32(state + M_BITMAP, 0);
                }
                pc += 2;
            }
            0x1000_f000 => {
                let a = pop!();
                pc += 2;
                if unit != 0 {
                    effect_command(unit, op1, a, tc);
                }
            }
            0x1001_1000 | 0x1001_2000 => {
                w32(c, if opcode & 0xf000 == 0x1000 { ST_TURN } else { ST_MOVE });
                wi(c + C_AXIS, op2);
                wi(c + C_PIECE, op1);
                pc += 3;
                flush!();
                return;
            }
            0x1001_3000 => {
                let a = pop!();
                w32(c, ST_SLEEP);
                wi(c + C_DELAY, a.wrapping_mul(30) / 1000);
                pc += 1;
                flush!();
                return;
            }
            0x1002_1000 => {
                let v = match opcode & 7 {
                    1 => op1,
                    2 => ri(stack.wrapping_add((op1 as u32).wrapping_mul(4))),
                    4 => ri(statics.wrapping_add((op1 as u32).wrapping_mul(4))),
                    _ => 0,
                };
                push!(v);
                pc += 2;
            }
            0x1002_2000 => {
                sp = sp.wrapping_add(1);
                pc += 1;
            }
            0x1002_3000 => {
                match opcode & 7 {
                    2 => {
                        let a = pop!();
                        wi(stack.wrapping_add((op1 as u32).wrapping_mul(4)), a);
                    }
                    4 => {
                        let a = pop!();
                        wi(statics.wrapping_add((op1 as u32).wrapping_mul(4)), a);
                    }
                    _ => {}
                }
                pc += 2;
            }
            0x1002_4000 => {
                sp = sp.wrapping_sub(1);
                pc += 1;
            }
            0x1003_1000..=0x1003_7000 => {
                let a = pop!();
                let b = pop!();
                let r = match opcode & 0xf000 {
                    0x1000 => b.wrapping_add(a),
                    0x2000 => b.wrapping_sub(a),
                    0x3000 => b.wrapping_mul(a),
                    0x4000 => math::cob_div(b, a),
                    0x5000 => b & a,
                    0x6000 => b | a,
                    _ => b ^ a,
                };
                push!(r);
                pc += 1;
            }
            0x1003_8000 => {
                let a = pop!();
                push!(!a);
                pc += 1;
            }
            0x1004_1000 => {
                let a = pop!();
                let b = pop!();
                push!(draw(a.wrapping_sub(b).wrapping_add(1)).wrapping_add(b));
                pc += 1;
            }
            0x1004_2000 => {
                let a = pop!();
                flush!();
                let v = unit_value(unit, a, 0, 0, tc);
                push!(v);
                pc += 1;
            }
            0x1004_3000 => {
                let a = pop!();
                let b = pop!();
                let d = pop!();
                let e = pop!();
                let f = pop!();
                flush!();
                #[cfg(feature = "mods")]
                unsafe {
                    COB_CD = [b, a];
                }
                let v = unit_value(unit, f, e, d, tc);
                #[cfg(feature = "mods")]
                unsafe {
                    COB_CD = [0; 2];
                }
                let _ = (a, b);
                push!(v);
                pc += 1;
            }
            0x1004_4000 => {
                let a = pop!();
                let mut u = rf(unit + U_CARGO);
                let mut r = 0;
                while u != 0 {
                    if r16(u + U_ID) as i32 == a {
                        r = 1;
                        break;
                    }
                    u = rf(u + U_CARGO_NEXT);
                }
                push!(r);
                pc += 1;
            }
            0x1004_5000 => {
                let cr = rf(unit + U_CARRIER);
                push!(if cr == 0 { 0 } else { r16(cr + U_ID) as i32 });
                pc += 1;
            }
            0x1005_1000..=0x1005_8000 => {
                let a = pop!();
                let b = pop!();
                let r = match opcode & 0xf000 {
                    0x1000 => b < a,
                    0x2000 => b <= a,
                    0x3000 => b > a,
                    0x4000 => b >= a,
                    0x5000 => b == a,
                    0x6000 => b != a,
                    0x7000 => b != 0 && a != 0,
                    _ => b != 0 || a != 0,
                };
                push!(r as i32);
                pc += 1;
            }
            0x1005_9000 => {
                let a = pop!();
                let b = pop!();
                push!(a ^ b);
                pc += 1;
            }
            0x1005_a000 => {
                let a = pop!();
                push!((a == 0) as i32);
                pc += 1;
            }
            0x1006_1000 | 0x1006_2000 => {
                let ch = thread_start(sc, op1);
                if ch >= 0 {
                    let cc = chan(sc, ch as u32);
                    let mut k = op2 - 1;
                    while k >= 0 {
                        let v = pop!();
                        wi(cc + C_STACK + 4 * k as u32, v);
                        k -= 1;
                    }
                    wi(cc + C_SIGNAL, ri(c + C_SIGNAL));
                }
                pc += 3;
                if opcode & 0xf000 == 0x2000 {
                    wi(c + C_WAITING, ch);
                    w32(c, ST_CHILD);
                    flush!();
                    return;
                }
            }
            0x1006_3000 => {
                let mut k = 0;
                while k < op2 {
                    pop!();
                    k += 1;
                }
                pc += 3;
            }
            0x1006_4000 => pc = op1,
            0x1006_5000 => {
                let cb = r32(c + C_CALLBACK);
                if cb != 0 {
                    let a = pop!();
                    flush!();
                    aim_done(cb, a);
                }
                w32(c, 0);
                wi(sc + S_ACTIVE, ri(sc + S_ACTIVE) - 1);
                flush!();
                wake(sc, i);
                return;
            }
            0x1006_6000 => {
                let a = pop!();
                if a == 0 {
                    pc = op1;
                } else {
                    pc += 2;
                }
            }
            0x1006_7000 => {
                let mask = pop!();
                let mut stop = false;
                let mut j = 0;
                while j < 8 {
                    let cj = chan(sc, j);
                    if r32(cj) != 0 && ri(cj + C_SIGNAL) & mask != 0 {
                        w32(cj, 0);
                        wi(sc + S_ACTIVE, ri(sc + S_ACTIVE) - 1);
                        wake(sc, j);
                        if j == i {
                            stop = true;
                        }
                    }
                    j += 1;
                }
                pc += 1;
                if stop {
                    flush!();
                    return;
                }
            }
            0x1006_8000 => {
                let a = pop!();
                wi(c + C_SIGNAL, a);
                pc += 1;
            }
            0x1007_1000 => {
                let a = pop!();
                pc += 2;
                flush!();
                if unit != 0 && state != 0 && op1 >= 0 && op1 < ri(state + M_COUNT) {
                    explode_piece(unit, op1, a as u32);
                }
            }
            0x1008_2000 => {
                let a = pop!();
                let b = pop!();
                pc += 1;
                flush!();
                if unit != 0 {
                    if b == 18 {
                        set_yard(unit, a);
                    }
                    script_value(unit, b, a);
                }
                #[cfg(feature = "mods")]
                cob_set_value(unit, b, a);
            }
            0x1008_3000 => {
                let a = pop!();
                let b = pop!();
                let d = pop!();
                pc += 1;
                flush!();
                let u = find_unit(d);
                if unit != 0 && u != 0 && r32(u + U_FLAGS) & ALIVE != 0 {
                    let cr = rf(u + U_CARRIER);
                    if cr == 0 || cr == unit {
                        attach_to_piece(u, unit, b, a);
                    }
                }
            }
            0x1008_4000 => {
                let a = pop!();
                pc += 1;
                flush!();
                let u = find_unit(a);
                if unit != 0 && u != 0 && r32(u + U_FLAGS) & ALIVE != 0 && rf(u + U_CARRIER) == unit {
                    let cell = [r16(u + U_CELL), r16(u + U_CELL + 2)];
                    let fits = unsafe { can_place_footprint(rf(u + U_DEF), r16(u + U_ID) as u32, cell.as_ptr(), 1) };
                    if fits != 0 {
                        attach_to_piece(u, 0, -1, 1);
                    }
                }
            }
            _ => {
                w32(c, 0);
                wi(sc + S_ACTIVE, ri(sc + S_ACTIVE) - 1);
                flush!();
                return;
            }
        }
    }
}

fn run_channels(sc: u32, elapsed: i32, tc: &mut TrigCache) {
    let mut i = 0;
    while i < 8 {
        run_channel(sc, i, elapsed, tc);
        i += 1;
    }
}

/// The piece animation step of section 4.
fn animate(sc: u32, elapsed: i32) {
    if elapsed == 0 || ri(sc + S_CHANGED) == 0 {
        return;
    }
    wi(sc + S_CHANGED, 0);
    let t = r32(sc + S_TABLE);
    let state = rf(sc + S_STATE);
    if t == 0 || state == 0 {
        return;
    }
    let n = t_pieces(t);
    let mut p = 0;
    while p < n {
        let rec = pc_rec(sc, p);
        if ri(rec) != 0 {
            wi(rec, 0);
            let m = mp(state, p);
            let mut j = 0u32;
            while j < 3 {
                let ax = 4 * j;
                let ms = ri(rec + P_MOVE_SPEED + ax);
                if ms != 0 {
                    let mut v = ri(m + MP_TRANS + ax).wrapping_add(elapsed.wrapping_mul(ms));
                    let target = ri(rec + P_MOVE + ax);
                    if (ms > 0 && v >= target) || (ms < 0 && v <= target) {
                        v = target;
                        wi(rec + P_MOVE_SPEED + ax, 0);
                    } else {
                        wi(rec, 1);
                    }
                    set_translation(state, m, j, v);
                }
                let acc = ri(rec + P_ACCEL + ax);
                if acc != 0 {
                    let ts = ri(rec + P_TURN_SPEED + ax).wrapping_add(acc);
                    wi(rec + P_TURN_SPEED + ax, ts);
                    let spin = ri(rec + P_SPIN + ax);
                    if (acc > 0 && ts >= spin) || (acc < 0 && ts <= spin) {
                        wi(rec + P_TURN_SPEED + ax, spin);
                        wi(rec + P_ACCEL + ax, 0);
                    }
                }
                let ts = ri(rec + P_TURN_SPEED + ax);
                if ts != 0 {
                    let cur = rs(m + MP_ROT + 2 * j) as i32;
                    let step = elapsed.wrapping_mul(ts);
                    let mut r = cur.wrapping_add(step);
                    let want = ri(rec + P_TURN + ax);
                    if want != -1 {
                        let reached = if ts > 0 {
                            want.wrapping_sub(cur).wrapping_add(0x10000) % 0x10000 <= step
                        } else {
                            cur.wrapping_sub(want).wrapping_add(0x10000) % 0x10000 <= step.wrapping_neg()
                        };
                        if reached {
                            r = want;
                            wi(rec + P_TURN_SPEED + ax, 0);
                        } else {
                            wi(rec, 1);
                        }
                    } else {
                        wi(rec, 1);
                    }
                    set_rotation(state, m, j, r & 0xffff);
                }
                j += 1;
            }
            if ri(rec) != 0 {
                wi(sc + S_CHANGED, 1);
            }
        }
        p += 1;
    }
}

fn run_scripts(sc: u32, elapsed: i32, tc: &mut TrigCache) {
    if ri(sc + S_ACTIVE) != 0 {
        run_channels(sc, elapsed, tc);
    }
    animate(sc, elapsed);
}

/// The query run of a named script with four inputs: the four words it leaves, when it started.
fn query_run(sc: u32, name: u32, inp: [i32; 4], tc: &mut TrigCache) -> Option<[i32; 4]> {
    if sc == 0 {
        return None;
    }
    let idx = find_script_in(r32(sc + S_TABLE), name);
    let ch = thread_start(sc, idx);
    if ch < 0 {
        return None;
    }
    let c = chan(sc, ch as u32);
    let mut k = 0;
    while k < 4 {
        wi(c + C_STACK + 4 * k, inp[k as usize]);
        k += 1;
    }
    wi(c + C_SP, 3);
    run_channel(sc, ch as u32, 0, tc);
    Some([ri(c + C_STACK), ri(c + C_STACK + 4), ri(c + C_STACK + 8), ri(c + C_STACK + 12)])
}

fn query1(unit: u32, name: &[u8], input: i32, tc: &mut TrigCache) -> i32 {
    match query_run(rf(unit + U_SCRIPT), name.as_ptr() as u32, [input, 0, 0, 0], tc) {
        Some(r) => r[0],
        None => 0,
    }
}

fn start_with_args(sc: u32, index: i32, callback: u32, update: i32, count: i32, args: [i32; 4], tc: &mut TrigCache) -> i32 {
    let ch = thread_start(sc, index);
    if ch < 0 {
        aim_done(callback, 0);
        return 0;
    }
    let c = chan(sc, ch as u32);
    w32(c + C_CALLBACK, callback);
    let mut k = 0;
    while k < 4 {
        wi(c + C_STACK + 4 * k, args[k as usize]);
        k += 1;
    }
    wi(c + C_SP, count.wrapping_sub(1));
    if update != 0 {
        run_scripts(sc, 0, tc);
    }
    1
}

// ---------------------------------------------------------------- slots

#[no_mangle]
pub extern "C" fn Apply(event: u32, size: u32) -> i32 {
    if size < 8 {
        return 0;
    }
    let kind = ri(event);
    let need = match kind {
        416 => 76,
        417..=419 => 16,
        _ => return 0,
    };
    if size < need {
        return 0;
    }
    let obj = r32(event + 4);
    let mut tc = TrigCache::new();
    match kind {
        416 => {
            let form = ri(event + 8);
            if obj == 0 || form < 0 || form > 2 {
                return 0;
            }
            let unit = blk() + obj;
            let sc = rf(unit + U_SCRIPT);
            if sc == 0 {
                return 0;
            }
            let callback = r32(event + 48);
            let update = ri(event + 52);
            let count = ri(event + 56);
            let args = [ri(event + 60), ri(event + 64), ri(event + 68), ri(event + 72)];
            if form == 2 {
                start_with_args(sc, ri(event + 12), callback, update, count, args, &mut tc);
                return 1;
            }
            // the name: at most 31 bytes of the 32-byte field, then a 0
            let mut name = [0u8; 32];
            let mut k = 0;
            while k < 31 {
                let b = r8(event + 16 + k as u32);
                if b == 0 {
                    break;
                }
                name[k] = b;
                k += 1;
            }
            let idx = find_script_in(r32(sc + S_TABLE), name.as_ptr() as u32);
            if form == 1 {
                start_with_args(sc, idx, callback, update, count, args, &mut tc);
            } else {
                let ch = thread_start(sc, idx);
                if ch >= 0 {
                    w32(chan(sc, ch as u32) + C_CALLBACK, callback);
                    if update != 0 {
                        run_scripts(sc, 0, &mut tc);
                    }
                }
            }
            1
        }
        417 => {
            if obj == 0 {
                return 0;
            }
            let unit = blk() + obj;
            let state = rf(unit + U_STATE);
            if state == 0 {
                return 1;
            }
            if ri(event + 12) == 1 {
                pose_unit_state(unit, state, &mut tc);
            }
            let m = mp(state, ri(event + 8));
            w16(m + MP_FLAGS, mflags(m) & !F_VISIBLE);
            1
        }
        418 => {
            let s = r32(event + 8);
            if s == 0 {
                return 0;
            }
            free_state(blk() + s);
            1
        }
        _ => {
            let s = r32(event + 8);
            if s == 0 {
                return 0;
            }
            let state = blk() + s;
            let model = r32(rf(game() + G_FEATURES) + FEATURE_SIZE * ri(event + 12) as u32 + F_OBJECT);
            if model != 0 {
                zero(state, state_size(model));
                build_state(state, model);
            }
            1
        }
    }
}

#[no_mangle]
pub extern "C" fn StartScriptWithArgsByIndex(script: u32, index: i32, callback: u32, update: i32, count: i32, a: i32, b: i32, c: i32, d: i32) -> i32 {
    let mut tc = TrigCache::new();
    start_with_args(script, index, off(callback), update, count, [a, b, c, d], &mut tc)
}

#[no_mangle]
pub extern "C" fn QueryScript(script: u32, name: u32, a0: u32, a1: u32, a2: u32, a3: u32) -> i32 {
    let mut tc = TrigCache::new();
    let rd = |p: u32| if p == 0 { 0 } else { ri(p) };
    match query_run(script, name, [rd(a0), rd(a1), rd(a2), rd(a3)], &mut tc) {
        None => 0,
        Some(r) => {
            let ptrs = [a0, a1, a2, a3];
            let mut k = 0;
            while k < 4 {
                if ptrs[k] != 0 {
                    wi(ptrs[k], r[k]);
                }
                k += 1;
            }
            1
        }
    }
}

#[no_mangle]
pub extern "C" fn FindScript(script: u32, name: u32) -> i32 {
    find_script_in(r32(script + S_TABLE), name)
}

fn put3(out: u32, v: [i32; 3]) {
    wi(out, v[0]);
    wi(out + 4, v[1]);
    wi(out + 8, v[2]);
}

#[no_mangle]
pub extern "C" fn GetPieceOffset(unit: u32, piece: i32, out: u32) {
    let mut tc = TrigCache::new();
    put3(out, piece_offset(unit, piece, &mut tc));
}

#[no_mangle]
pub extern "C" fn GetPiecePosition(unit: u32, piece: i32, out: u32) {
    let mut tc = TrigCache::new();
    put3(out, unit_position(unit, piece, &mut tc));
}

#[no_mangle]
pub extern "C" fn GetPieceAngles(unit: u32, piece: i32, out: u32) {
    let state = rf(unit + U_STATE);
    let (bank, heading, pitch) = (r16(unit + U_BANK), r16(unit + U_BANK + 2), r16(unit + U_BANK + 4));
    if piece >= 0 {
        let m = mp(state, piece);
        w16(out, bank.wrapping_add(r16(m + MP_ROT + 4)));
        w16(out + 2, heading.wrapping_add(r16(m + MP_ROT + 2)));
        w16(out + 4, pitch.wrapping_add(r16(m + MP_ROT)));
    } else {
        w16(out, bank.wrapping_add(r16(state + M_COUNT)));
        w16(out + 2, heading);
        w16(out + 4, pitch);
    }
}

#[no_mangle]
pub extern "C" fn GetNanoPiecePosition(unit: u32, out: u32) {
    let mut tc = TrigCache::new();
    let piece = query1(unit, b"QueryNanoPiece\0", 0, &mut tc);
    put3(out, unit_position(unit, piece, &mut tc));
}

#[no_mangle]
pub extern "C" fn GetAimFromPosition(unit: u32, out: u32, weapon: i32) {
    let mut tc = TrigCache::new();
    let (aim, query): (&[u8], &[u8]) = match weapon {
        0 => (b"AimFromPrimary\0", b"QueryPrimary\0"),
        1 => (b"AimFromSecondary\0", b"QuerySecondary\0"),
        _ => (b"AimFromTertiary\0", b"QueryTertiary\0"),
    };
    let mut piece = query1(unit, aim, -1, &mut tc);
    if piece == -1 {
        piece = query1(unit, query, 0, &mut tc);
    }
    put3(out, unit_position(unit, piece, &mut tc));
}

#[no_mangle]
pub extern "C" fn GetSweetSpot(unit: u32, out: u32) {
    let mut tc = TrigCache::new();
    let piece = query1(unit, b"SweetSpot\0", 0, &mut tc);
    let state = rf(unit + U_STATE);
    pose_unit_state(unit, state, &mut tc);
    let mut mn = [0i32; 3];
    let mut mx = [0i32; 3];
    if state != 0 && piece >= 0 && piece < ri(state + M_COUNT) {
        let m = mp(state, piece);
        let n = r32(mobj(m) + O_VERTEX_COUNT);
        let pts = rf(m + MP_POINTS);
        let mut k = 0;
        while k < n {
            let mut j = 0;
            while j < 3 {
                let v = ri(pts + 12 * k + 4 * j);
                if v < mn[j as usize] {
                    mn[j as usize] = v;
                }
                if v > mx[j as usize] {
                    mx[j as usize] = v;
                }
                j += 1;
            }
            k += 1;
        }
    }
    put3(
        out,
        [
            (mx[0].wrapping_add(mn[0]) / 2).wrapping_add(ri(unit + U_POS)),
            (mx[1].wrapping_add(mn[1]) / 2).wrapping_add(ri(unit + U_POS + 4)),
            (mx[2].wrapping_add(mn[2]) / 2).wrapping_add(ri(unit + U_POS + 8)),
        ],
    );
}

#[no_mangle]
pub extern "C" fn PoseUnitModel(unit: u32) {
    let mut tc = TrigCache::new();
    pose_unit_state(unit, rf(unit + U_STATE), &mut tc);
}

#[no_mangle]
pub extern "C" fn CreateObjectState(model: u32) -> u32 {
    create_object_state(model)
}

#[no_mangle]
pub extern "C" fn FreeObjectState(state: u32) {
    free_state(state);
}

fn table_anchor() {}
// ABI 9.1: a module that uses no function pointer would have no table import; this one keeps it.
static ANCHOR: [fn(); 1] = [table_anchor];

#[no_mangle]
pub extern "C" fn UpdateObjectState(view: u32) {
    // ABI 9.1: a module that uses no function pointer would have no table import; this one keeps it.
    let _ = unsafe { read_volatile(&ANCHOR[0]) };
    let mut tc = TrigCache::new();
    update_state(view, &mut tc);
}

#[no_mangle]
pub extern "C" fn ObjectStateSize(model: u32) -> u32 {
    state_size(model)
}

#[no_mangle]
pub extern "C" fn NewUnitScript(unit: u32) {
    let sc = unsafe { sim_alloc(SCRIPT_SIZE) };
    w32(unit + U_SCRIPT, off(sc));
    // the class word of CobScript (class_words[5]): the engine names the object by it
    w32(sc, r32(LOAD_DATA + 4 * 5));
    wi(sc + 4, 30);
    w32(sc + S_TABLE, 0);
    w32(sc + S_STATICS, 0);
    w32(sc + S_PIECES, 0);
    wi(sc + S_ACTIVE, 0);
    let mut i = 0;
    while i < 8 {
        w32(chan(sc, i), 0);
        i += 1;
    }
}

#[no_mangle]
pub extern "C" fn SetCob(script: u32, ty: u32) {
    let data = r32(ty + UD_DATA);
    let old = r32(script + S_TABLE);
    w32(script + S_TABLE, data);
    if data == 0 {
        return;
    }
    wi(script + S_CHECKSUM, ri(data + 12));
    let psize = (t_pieces(data) as u32).wrapping_mul(P_SIZE);
    let p = unsafe { sim_realloc(rf(script + S_PIECES), psize) };
    w32(script + S_PIECES, off(p));
    let old_statics = rf(script + S_STATICS);
    let size = (t_statics(data) as u32).wrapping_mul(4);
    let s = unsafe { sim_realloc(old_statics, size) };
    w32(script + S_STATICS, off(s));
    if s != 0 {
        let keep = if old_statics != 0 && old != 0 { (t_statics(old) as u32).wrapping_mul(4) } else { 0 };
        if keep < size {
            zero(s + keep, size - keep);
        }
    }
    if p != 0 {
        zero(p, psize);
    }
}

#[no_mangle]
pub extern "C" fn CreatePlayerObjectState(model: u32, ty: u32, owner: u32) -> u32 {
    let data = r32(ty + UD_DATA);
    let state = create_object_state(model);
    w32(state + M_OWNER, off(owner));
    let n = ri(state + M_COUNT);
    let root_obj = if n > 0 { mobj(rf(state + M_ROOT)) } else { 0 };
    let pcount = t_pieces(data);
    let mut i = 0;
    while i < pcount {
        let name = t_piece_name(data, i);
        let mut j = i;
        while j < n {
            if streq_ci(r32(mobj(mp(state, j)) + O_NAME), name) {
                break;
            }
            j += 1;
        }
        if j < n && j != i {
            let (a, b) = (mp(state, i), mp(state, j));
            let mut k = 0;
            while k < MP_SIZE {
                let (x, y) = (r8(a + k), r8(b + k));
                unsafe {
                    core::ptr::write((a + k) as *mut u8, y);
                    core::ptr::write((b + k) as *mut u8, x);
                }
                k += 1;
            }
        }
        i += 1;
    }
    // rebuild the links from the object graph
    i = 0;
    while i < n {
        let m = mp(state, i);
        let o = mobj(m);
        let links = [(MP_SIBLING, O_SIBLING), (MP_CHILD, O_CHILD), (MP_PARENT, 0)];
        let mut l = 0;
        while l < 3 {
            let target = if links[l].1 != 0 { r32(o + links[l].1) } else { object_parent(state, n, o) };
            w32(m + links[l].0, off(record_of(state, n, target)));
            l += 1;
        }
        i += 1;
    }
    if n > 0 {
        w32(state + M_ROOT, off(record_of(state, n, root_obj)));
    }
    state
}

/// The record whose object is `obj`, or 0.
fn record_of(state: u32, n: i32, obj: u32) -> u32 {
    if obj == 0 {
        return 0;
    }
    let mut i = 0;
    while i < n {
        let m = mp(state, i);
        if mobj(m) == obj {
            return m;
        }
        i += 1;
    }
    0
}

/// The parent of an object of the model: the object that has it as a child or as a sibling of a child.
fn object_parent(state: u32, n: i32, obj: u32) -> u32 {
    let mut i = 0;
    while i < n {
        let mut c = r32(mobj(mp(state, i)) + O_CHILD);
        while c != 0 {
            if c == obj {
                return mobj(mp(state, i));
            }
            c = r32(c + O_SIBLING);
        }
        i += 1;
    }
    0
}

#[no_mangle]
pub extern "C" fn SetObjectState(script: u32, state: u32) {
    w32(script + S_STATE, off(state));
}

#[no_mangle]
pub extern "C" fn RunScripts(script: u32, elapsed: i32) {
    let mut tc = TrigCache::new();
    run_scripts(script, elapsed, &mut tc);
}

#[no_mangle]
pub extern "C" fn DeleteScript(script: u32) {
    let p = rf(script + S_PIECES);
    if p != 0 {
        unsafe { sim_free(p) };
    }
    let s = rf(script + S_STATICS);
    if s != 0 {
        unsafe { sim_free(s) };
    }
    unsafe { sim_free(script) };
}

/// The checksum of a script file (section 5).
fn file_checksum(buf: u32, n: u32) -> u32 {
    let (mut a, mut b, mut c, mut d) = (0u8, 0u8, 0u8, 0u8);
    let mut i = 0;
    // four bytes per iteration: the fuel rule charges one per iteration (ABI 11.1)
    while i + 4 <= n {
        let w = r32(buf + i);
        let mut k = 0u32;
        macro_rules! step {
            () => {
                let v = (w >> (8 * k)) as u8;
                let x = (i.wrapping_add(k)) as u8;
                a = a.wrapping_add(v);
                b ^= v;
                c = c.wrapping_add(x ^ v);
                d ^= x.wrapping_add(v);
                k += 1;
            };
        }
        step!();
        step!();
        step!();
        step!();
        let _ = k;
        i += 4;
    }
    while i < n {
        let v = r8(buf + i);
        a = a.wrapping_add(v);
        b ^= v;
        c = c.wrapping_add((i as u8) ^ v);
        d ^= (i as u8).wrapping_add(v);
        i += 1;
    }
    ((d as u32) << 24) | ((c as u32) << 16) | ((b as u32) << 8) | a as u32
}

#[no_mangle]
pub extern "C" fn LoadScript(ty: u32, name: u32) -> i32 {
    let size = unsafe { length_by_name(name) };
    if size <= 0 {
        w32(ty + UD_DATA, 0);
        return 0;
    }
    let buf = unsafe { load_alloc(size as u32) };
    if unsafe { read_at(name, buf, 0, size) } == 0 {
        w32(ty + UD_DATA, 0);
        return 0;
    }
    let n = size as u32;
    let t = unsafe { load_alloc(48) };
    let count = r32(buf + 4);
    let pieces = r32(buf + 8);
    w32(t, r32(buf));
    w32(t + 4, count);
    w32(t + 8, pieces);
    w32(t + 12, file_checksum(buf, n));
    w32(t + 16, r32(buf + 16));
    w32(t + 20, 0);
    w32(t + 24, buf + r32(buf + 24));
    // the name tables hold offsets of the file: make them addresses
    let names = buf + r32(buf + 28);
    let mut i = 0;
    while i < count {
        w32(names + 4 * i, buf + r32(names + 4 * i));
        i += 1;
    }
    w32(t + 28, names);
    let pnames = buf + r32(buf + 32);
    i = 0;
    while i < pieces {
        w32(pnames + 4 * i, buf + r32(pnames + 4 * i));
        i += 1;
    }
    w32(t + 32, pnames);
    w32(t + 36, buf + r32(buf + 36));
    w32(ty + UD_DATA, t);
    1
}
