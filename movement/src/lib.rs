#![no_std]

mod math;
mod tables;

use core::ptr::{addr_of, read_unaligned, read_volatile, write_unaligned};
use math::*;

#[link(wasm_import_module = "units")]
extern "C" {
    #[link_name = "UnitRefUnlink"]
    fn unit_ref_unlink(r: u32);
    #[link_name = "UnitRefInit"]
    fn unit_ref_init(r: u32, unit: u32, other: u32);
    #[link_name = "UnitRefSetUnit"]
    fn unit_ref_set_unit(r: u32, unit: u32);
}
#[link(wasm_import_module = "map")]
extern "C" {
    #[link_name = "CanPlaceUnitFootprint"]
    fn can_place(def: u32, id: i32, cell: *const i32, mode: i32) -> i32;
    #[link_name = "GetGroundHeight"]
    fn ground_height(pos: u32) -> i32;
}
#[link(wasm_import_module = "scripts")]
extern "C" {
    #[link_name = "GetPiecePosition"]
    fn piece_position(unit: u32, piece: i32, out: *mut i32);
    #[link_name = "GetPieceAngles"]
    fn piece_angles(unit: u32, piece: i32, out: *mut i16);
}
#[link(wasm_import_module = "pathfinding")]
extern "C" {
    #[link_name = "Submit"]
    fn path_submit(req: *const i32);
    #[link_name = "Cancel"]
    fn path_cancel(requester: u32);
}
#[link(wasm_import_module = "services")]
extern "C" {
    #[link_name = "SimAlloc"]
    fn sim_alloc(size: i32) -> u32;
    #[link_name = "SimFree"]
    fn sim_free(p: u32);
    #[link_name = "Emit"]
    fn emit_raw(p: *const i32, size: i32);
}

#[no_mangle]
pub static mut g_game: u32 = 0;
#[no_mangle]
pub static mut g_simGlobals: u32 = 0;
#[no_mangle]
pub static mut g_extTdf: [u8; 8] = [0; 8];
#[no_mangle]
pub static mut g_blockBase: u32 = 0;

/// Never called by a slot: it only keeps the import `UnitRefSetUnit` the ABI lists, and (through the
/// function-pointer table below, which `#[used]` retains) the table import and element segment.
extern "C" fn keep_unit_ref_set_unit(a: u32) -> i32 {
    unsafe { unit_ref_set_unit(a, a) };
    0
}
#[used]
static KEEP: [extern "C" fn(u32) -> i32; 2] = [UnitTarget, keep_unit_ref_set_unit];

const BLOCK_MAX: u64 = 268435456;
const CLASS_WORDS: u32 = 0x1010_0000;

// ---- memory -----------------------------------------------------------------------------------

#[inline(always)]
fn base() -> u32 {
    unsafe { read_volatile(addr_of!(g_blockBase)) }
}
#[inline(always)]
fn game() -> u32 {
    unsafe { read_volatile(addr_of!(g_game)) }
}
#[inline(always)]
fn r32(a: u32) -> i32 {
    unsafe { read_unaligned(a as *const i32) }
}
#[inline(always)]
fn ru32(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u32) }
}
#[inline(always)]
fn r16(a: u32) -> i32 {
    unsafe { read_unaligned(a as *const i16) as i32 }
}
#[inline(always)]
fn ru16(a: u32) -> i32 {
    unsafe { read_unaligned(a as *const u16) as i32 }
}
#[inline(always)]
fn r8(a: u32) -> i32 {
    unsafe { *(a as *const u8) as i32 }
}
#[inline(always)]
fn w32(a: u32, v: i32) {
    unsafe { write_unaligned(a as *mut i32, v) }
}
#[inline(always)]
fn w16(a: u32, v: i32) {
    unsafe { write_unaligned(a as *mut i16, v as i16) }
}
#[inline(always)]
fn w8(a: u32, v: i32) {
    unsafe { *(a as *mut u8) = v as u8 }
}
/// A block offset stored at `a`, as an address (0 stays 0).
#[inline(always)]
fn rref(a: u32) -> u32 {
    let o = ru32(a);
    if o == 0 {
        0
    } else {
        base().wrapping_add(o)
    }
}
#[inline(always)]
fn wref(a: u32, target: u32) {
    w32(a, off(target) as i32)
}
#[inline(always)]
fn off(a: u32) -> u32 {
    if a == 0 {
        0
    } else {
        a.wrapping_sub(base())
    }
}
fn emit(w: &[i32]) {
    unsafe { emit_raw(w.as_ptr(), (w.len() * 4) as i32) }
}

// ---- record offsets ------------------------------------------------------------------------------

const G_TICKS: u32 = 232007;
const G_SEA: u32 = 82559;
const G_GRAVITY: u32 = 82531;
const G_OVERFLOW: u32 = 82615;
const G_UNITS: u32 = 82775;
const G_UNITS_END: u32 = 82779;

const U_MOTION: u32 = 0;
const U_WEAPON: u32 = 16;
const U_LIST: u32 = 92;
const U_HEADING: u32 = 102;
const U_PITCH: u32 = 104;
const U_POS: u32 = 106;
const U_XW: u32 = 108;
const U_YW: u32 = 112;
const U_ZW: u32 = 116;
const U_CELL: u32 = 118;
const U_FP: u32 = 126;
const U_BUCKET: u32 = 130;
const U_CARRIER: u32 = 134;
const U_DEF: u32 = 146;
const U_PLAYER: u32 = 150;
const U_ID: u32 = 168;
const U_TPIECE: u32 = 249;
const U_FLAGS: u32 = 272;
const UNIT_SIZE: u32 = 280;

const D_MAXV: u32 = 402;
const D_BRAKE: u32 = 410;
const D_ACC: u32 = 414;
const D_BANK: u32 = 418;
const D_PITCH: u32 = 422;
const D_MR1: u32 = 430;
const D_MR2: u32 = 434;
const D_MCLASS: u32 = 438;
const D_TURN: u32 = 442;
const D_ALT: u32 = 540;
const D_DRAFT: u32 = 556;
const D_FLAGS1: u32 = 577;

const M_OBJ: u32 = 0;
const M_CLASS: u32 = 4;
const M_VEL: u32 = 8;
const M_P2: u32 = 20;
const M_SPEED: u32 = 32;
const M_TURN: u32 = 36;
const M_LAST: u32 = 42;
const M_FLAGS: u32 = 46;

const GO_TARGET: u32 = 4;
const GO_OWNER: u32 = 8;
const AI_POINTS: u32 = 12;
const AI_COUNT: u32 = 92;
const AI_CLAIM: u32 = 96;
const AI_FLAGS: u32 = 100;
const PA_COUNT: u32 = 24;
const LG_POS: u32 = 12;
const LG_VEL: u32 = 24;
const LG_HEADING: u32 = 36;
const LG_NET: u32 = 39;

const T_SOURCE: u32 = 4;
const PO_FLAGS: u32 = 8;
const PO_APPROACH: u32 = 10;
const PO_ALT: u32 = 12;
const PO_HEADING: u32 = 14;
const PO_PIECE: u32 = 16;
const PO_UNIT: u32 = 18;
const PO_REF: u32 = 22;
const PO_OWNER: u32 = 26;
const PO_POS: u32 = 38;
const PO_FOLLOW: u32 = 50;
const AM_FLAGS: u32 = 8;
const AM_TARGET: u32 = 10;
const AM_OTHER: u32 = 22;
const AM_HEADING: u32 = 36;
const AM_SELF: u32 = 40;

// class word table indices
const CW_AI: u32 = 0;
const CW_AIR: u32 = 1;
const CW_DISC: u32 = 2;
const CW_LITE: u32 = 18;
const CW_PACKED: u32 = 20;
const CW_PATHORDER: u32 = 21;
const CW_PATROL: u32 = 23;
const CW_MARKER: u32 = 26;
const CW_RING: u32 = 27;

fn cw(i: u32) -> u32 {
    ru32(CLASS_WORDS + 4 * i)
}

// goal classes
const GK_NONE: i32 = 0;
const GK_AI: i32 = 1;
const GK_LITE: i32 = 2;
const GK_PACKED: i32 = 3;
const GK_PATROL: i32 = 4;

fn goal_kind(g: u32) -> i32 {
    let w = ru32(g);
    if w == cw(CW_AI) {
        GK_AI
    } else if w == cw(CW_LITE) {
        GK_LITE
    } else if w == cw(CW_PACKED) {
        GK_PACKED
    } else if w == cw(CW_PATROL) {
        GK_PATROL
    } else {
        GK_NONE
    }
}

// target kinds are the numbers TargetType gives
fn target_kind(t: u32) -> i32 {
    let w = ru32(t);
    if w == cw(CW_PATHORDER) {
        2
    } else if w == cw(CW_AIR) {
        3
    } else if w == cw(CW_DISC) {
        4
    } else if w == cw(CW_RING) {
        5
    } else if w == cw(CW_MARKER) {
        6
    } else {
        0
    }
}

fn target_size(kind: i32) -> u32 {
    match kind {
        2 => 54,
        3 => 44,
        4 => 20,
        5 => 28,
        6 => 24,
        _ => 0,
    }
}

/// A target offset that is not 0, whose record lies inside the block and whose class word is a target kind's.
fn valid_target(o: u32) -> bool {
    if o == 0 || (o as u64) + 4 > BLOCK_MAX {
        return false;
    }
    let k = target_kind(base().wrapping_add(o));
    k != 0 && (o as u64) + target_size(k) as u64 <= BLOCK_MAX
}

fn valid_unit(o: u32) -> bool {
    if o == 0 {
        return false;
    }
    let g = game();
    let first = ru32(g + G_UNITS);
    let end = ru32(g + G_UNITS_END);
    o >= first && o < end && (o - first) % UNIT_SIZE == 0
}

fn seed_target(size: i32, class: u32, order: u32) -> u32 {
    let t = unsafe { sim_alloc(size) };
    w32(t, cw(class) as i32);
    w32(t + T_SOURCE, order as i32);
    t
}

// ---- small helpers -------------------------------------------------------------------------------

fn ticks() -> i32 {
    r32(game() + G_TICKS)
}
fn sea_level() -> i32 {
    r8(game() + G_SEA)
}
fn uheading(u: u32) -> i32 {
    r16(u + U_HEADING)
}
fn upos(u: u32) -> [i32; 3] {
    [r32(u + U_POS), r32(u + U_POS + 4), r32(u + U_POS + 8)]
}
fn udef(u: u32) -> u32 {
    rref(u + U_DEF)
}
fn head(px: i32, pz: i32, qx: i32, qz: i32) -> i32 {
    angle_of_vector(px.wrapping_sub(qx), pz.wrapping_sub(qz)) as i16 as i32
}
fn mulsh(a: i32, b: i32, k: u32) -> i32 {
    (((a as i64) * (b as i64)) >> k) as i32
}
fn hi_sq(x: i32) -> i32 {
    (((x as i64) * (x as i64)) >> 32) as i32
}
fn hyp_i(x: i32, z: i32) -> f64 {
    hypot(x as f64, z as f64)
}
/// (a << 16) / b in 64 bits, low 32 bits; 0 for a zero divisor.
fn div16(a: i32, b: i64) -> i32 {
    if b == 0 {
        0
    } else {
        (((a as i64) << 16) / b) as i32
    }
}

fn cruise(u: u32) -> i32 {
    let d = udef(u);
    let alt = r16(d + D_ALT);
    let flags1 = ru32(d + D_FLAGS1);
    if flags1 & (1 << 22) != 0 {
        alt.wrapping_add(sea_level()).wrapping_shl(16)
    } else {
        let bucket = rref(u + U_BUCKET);
        alt.wrapping_add(r8(bucket + 1)).wrapping_shl(16)
    }
}


fn centre(cx: i32, cy: i32, fx: i32, fy: i32) -> (i32, i32) {
    (
        cx.wrapping_mul(2).wrapping_add(fx).wrapping_shl(19),
        cy.wrapping_mul(2).wrapping_add(fy).wrapping_shl(19),
    )
}

fn cell_of(px: i32, pz: i32, fx: i32, fy: i32) -> (i32, i32) {
    (
        (px.wrapping_sub(fx.wrapping_mul(0x80000)).wrapping_add(0x80000) >> 20) as i16 as i32,
        (pz.wrapping_sub(fy.wrapping_mul(0x80000)).wrapping_add(0x80000) >> 20) as i16 as i32,
    )
}

/// The footprint of the unit of the target's source order.
fn source_unit(t: u32) -> u32 {
    let order = rref(t + T_SOURCE);
    rref(order + 14)
}

// ---- reporting -------------------------------------------------------------------------------------

fn report(t: u32, flags: i32) {
    let src = rref(t + T_SOURCE);
    if src == 0 {
        return;
    }
    emit(&[336, r32(src + 14), off(src) as i32, flags]);
}

// ---- targets ---------------------------------------------------------------------------------------

/// Pos(t): fills `out` or fails.
fn target_pos(t: u32, out: &mut [i32; 3]) -> bool {
    match target_kind(t) {
        2 => {
            let f = ru16(t + PO_FLAGS);
            let pos = t + PO_POS;
            if f & 1 != 0 && f & 0x80 == 0 {
                let owner = rref(t + PO_OWNER);
                if owner == 0 || ru32(owner + U_BUCKET) == ru32(game() + G_OVERFLOW) {
                    return false;
                }
                let mut q = [0i32; 3];
                unsafe { piece_position(owner, r16(t + PO_PIECE), q.as_mut_ptr()) };
                if f & 2 != 0 {
                    let mut a = uheading(owner);
                    if f & 0x40 != 0 {
                        a = a.wrapping_add(r16(t + PO_HEADING)) as i16 as i32;
                    }
                    let fo = r32(t + PO_FOLLOW);
                    q[0] = q[0].wrapping_add(scaled_sine(a, fo));
                    q[2] = q[2].wrapping_add(scaled_cosine(a, fo));
                }
                q[1] = q[1].wrapping_add(r16(t + PO_ALT).wrapping_shl(16));
                if q[1] > 0x1ff0000 {
                    q[1] = 0x1ff0000;
                }
                w32(pos, q[0]);
                w32(pos + 4, q[1]);
                w32(pos + 8, q[2]);
                *out = q;
                true
            } else {
                if f & 8 == 0 {
                    w32(pos + 4, cruise(rref(t + PO_UNIT)));
                }
                if r32(pos + 4) > 0x1ff0000 {
                    w32(pos + 4, 0x1ff0000);
                }
                *out = [r32(pos), r32(pos + 4), r32(pos + 8)];
                true
            }
        }
        3 => {
            let tg = t + AM_TARGET;
            let ot = t + AM_OTHER;
            *out = [r32(tg), r32(tg + 4), r32(tg + 8)];
            w32(tg, r32(tg).wrapping_add(r32(ot)));
            w32(tg + 8, r32(tg + 8).wrapping_add(r32(ot + 8)));
            let h = angle_of_vector(r32(ot).wrapping_neg(), r32(ot + 8).wrapping_neg()) & 0xffff;
            let hd = ru16(t + AM_HEADING);
            if ru16(t + AM_FLAGS) & 1 != 0 && h != hd {
                let delta = (hd.wrapping_sub(h)) as i16 as i32;
                let lim = ru16(udef(rref(t + AM_SELF)) + D_TURN) >> 3;
                let delta = if delta > lim {
                    lim
                } else if delta < -lim {
                    -lim
                } else {
                    delta
                };
                let (rx, rz) = rotate_point(delta.wrapping_neg(), r32(ot), r32(ot + 8));
                w32(ot, rx);
                w32(ot + 4, 0);
                w32(ot + 8, rz);
            }
            true
        }
        4 => {
            let u = source_unit(t);
            let (x, z) = centre(r16(t + 8), r16(t + 10), r16(u + U_FP), r16(u + U_FP + 2));
            out[0] = x;
            out[2] = z;
            true
        }
        5 => {
            let u = source_unit(t);
            let (cx, cz) = centre(r16(t + 8), r16(t + 10), r16(u + U_FP), r16(u + U_FP + 2));
            let a = head(r32(u + U_POS), r32(u + U_POS + 8), cx, cz);
            let r = (r32(t + 12).wrapping_add(r32(t + 16)) / 2).wrapping_shl(16);
            out[0] = cx.wrapping_add(scaled_sine(a, r));
            out[2] = cz.wrapping_add(scaled_cosine(a, r));
            true
        }
        6 => {
            let u = source_unit(t);
            let m = (r32(t + 8).wrapping_add(r32(t + 12)) / 2) as i16 as i32;
            let y2 = r32(t + 20) as i16 as i32;
            out[0] = r16(u + U_FP).wrapping_add(m.wrapping_mul(2)).wrapping_shl(19);
            out[2] = r16(u + U_FP + 2).wrapping_add(y2.wrapping_mul(2)).wrapping_shl(19);
            true
        }
        _ => false,
    }
}

fn target_in(t: u32, x: i32, y: i32) -> bool {
    match target_kind(t) {
        4 => {
            let dx = x.wrapping_sub(r16(t + 8));
            let dy = y.wrapping_sub(r16(t + 10));
            let r = r32(t + 12) / 16;
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) <= r.wrapping_mul(r)
        }
        5 => {
            let dx = x.wrapping_sub(r16(t + 8));
            let dy = y.wrapping_sub(r16(t + 10));
            let d = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
            let i = r32(t + 12) / 16;
            let o = r32(t + 16) / 16;
            d >= i.wrapping_mul(i) && d <= o.wrapping_mul(o)
        }
        6 => {
            let (x1, x2, y1, y2) = (r32(t + 8), r32(t + 12), r32(t + 16), r32(t + 20));
            ((x == x1 || x == x2) && y1 <= y && y <= y2) || ((y == y1 || y == y2) && x1 <= x && x <= x2)
        }
        _ => false,
    }
}

fn reached(t: u32, u: u32) -> bool {
    match target_kind(t) {
        4 | 5 | 6 => target_in(t, r16(u + U_CELL), r16(u + U_CELL + 2)),
        2 => {
            let mut at = [0i32; 3];
            if !target_pos(t, &mut at) {
                return false;
            }
            let f = ru16(t + PO_FLAGS);
            let up = upos(u);
            let h = hyp_i(up[0].wrapping_sub(at[0]), up[2].wrapping_sub(at[2]));
            let r = (h as f32) * 0.0000152587890625f32;
            if f & 0x10 != 0 {
                return (r16(t + PO_APPROACH) as f64) > (r as f64);
            }
            if (r as f64) > 0.5 {
                return false;
            }
            let owner = rref(t + PO_OWNER);
            if f & 1 != 0 && owner == 0 {
                return false;
            }
            if f & 4 != 0 && ru16(u + U_HEADING) != ru16(owner + U_HEADING) {
                return false;
            }
            if f & 8 != 0 {
                let dy = up[1].wrapping_sub(at[1]);
                let ady = if dy < 0 { dy.wrapping_neg() } else { dy };
                if ady > 0x10000 {
                    return false;
                }
            }
            true
        }
        3 => {
            let up = upos(u);
            let tg = t + AM_TARGET;
            let h = hyp_i(up[0].wrapping_sub(r32(tg)), up[2].wrapping_sub(r32(tg + 8)));
            let d = (h as f32) / 65536.0f32;
            if d < 48.0f32 {
                return true;
            }
            if ru16(t + AM_FLAGS) & 1 != 0 {
                let a = angle_of_vector(r32(t + AM_OTHER).wrapping_neg(), r32(t + AM_OTHER + 8).wrapping_neg());
                return a == ru16(t + AM_HEADING);
            }
            false
        }
        _ => false,
    }
}

fn keep(t: u32) -> bool {
    target_kind(t) == 2 && ru16(t + PO_FLAGS) & 1 != 0 && rref(t + PO_OWNER) != 0
}

fn want(t: u32) -> Option<i32> {
    match target_kind(t) {
        2 => {
            let f = ru16(t + PO_FLAGS);
            let owner = rref(t + PO_OWNER);
            if f & 0x84 != 0 && owner != 0 {
                if f & 2 != 0 {
                    let up = upos(rref(t + PO_UNIT));
                    let op = upos(owner);
                    Some(head(up[0], up[2], op[0], op[2]))
                } else if f & 0x40 != 0 {
                    Some(r16(t + PO_HEADING))
                } else {
                    Some(uheading(owner))
                }
            } else if f & 0x40 != 0 {
                Some(r16(t + PO_HEADING))
            } else {
                None
            }
        }
        3 => {
            let sp = upos(rref(t + AM_SELF));
            Some(head(sp[0], sp[2], r32(t + AM_TARGET), r32(t + AM_TARGET + 8)))
        }
        _ => None,
    }
}

/// Fills the goal area of a path request (words 2 to 9).
fn area(t: u32, req: &mut [i32; 14]) {
    match target_kind(t) {
        4 => {
            req[2] = 1;
            req[3] = r32(t + 8);
            req[4] = r32(t + 12);
        }
        5 => {
            req[2] = 2;
            req[3] = r32(t + 8);
            req[4] = r32(t + 12);
            req[5] = r32(t + 16);
        }
        6 => {
            req[2] = 3;
            req[6] = r32(t + 8);
            req[7] = r32(t + 12);
            req[8] = r32(t + 16);
            req[9] = r32(t + 20);
        }
        _ => {}
    }
}

// ---- goals -----------------------------------------------------------------------------------------

fn ask(g: u32) {
    let t = rref(g + GO_TARGET);
    let mut req = [0i32; 14];
    req[0] = r32(g + GO_OWNER);
    req[1] = r32(g + AI_CLAIM).wrapping_add(60);
    area(t, &mut req);
    req[10] = off(g) as i32;
    req[11] = off(t) as i32;
    unsafe { path_submit(req.as_ptr()) };
}

fn give(g: u32, t: u32) {
    let old = rref(g + GO_TARGET);
    match goal_kind(g) {
        GK_AI => {
            let o = rref(g + GO_OWNER);
            unsafe { path_cancel(off(g)) };
            if old != 0 {
                report(old, 0x80);
            }
            wref(g + GO_TARGET, t);
            let mut r = false;
            let mut wnt = false;
            if t != 0 {
                wnt = true;
                let count = r32(g + AI_COUNT);
                let last = AI_POINTS + 4 * ((count - 1).clamp(0, 19) as u32);
                if count >= 3 && target_in(t, r16(g + last) >> 4, r16(g + last + 2) >> 4) {
                    r = true;
                    wnt = false;
                } else {
                    let mut p = [0i32; 3];
                    if target_pos(t, &mut p) {
                        let up = upos(o);
                        if count >= 3 {
                            let a = ftol(hyp_i(r16(g + last).wrapping_shl(16).wrapping_sub(p[0]), r16(g + last + 2).wrapping_shl(16).wrapping_sub(p[2])));
                            let b = ftol(hyp_i(up[0].wrapping_sub(p[0]), up[2].wrapping_sub(p[2])));
                            if a.wrapping_mul(2) < b {
                                r = true;
                            }
                        }
                        let list = rref(o + U_LIST);
                        if !r && list != 0 && ru32(list + 66) & 0x800000 == 0 {
                            w32(g + AI_COUNT, 2);
                            w16(g + AI_POINTS, r16(o + U_XW));
                            w16(g + AI_POINTS + 2, r16(o + U_ZW));
                            w16(g + AI_POINTS + 4, p[0] >> 16);
                            w16(g + AI_POINTS + 6, p[2] >> 16);
                            r = true;
                        }
                    }
                }
            }
            let claim = ru32(g + AI_CLAIM);
            if claim <= (ticks() as u32).wrapping_sub(10) {
                w32(g + AI_CLAIM, 0);
            }
            let f = r8(g + AI_FLAGS);
            w8(g + AI_FLAGS, (f & !3) | (r as i32) | ((wnt as i32) << 1) | 8);
            if wnt {
                ask(g);
            }
        }
        GK_LITE => {
            if old != 0 {
                report(old, 0x80);
            }
            wref(g + GO_TARGET, t);
            w8(g + LG_NET, r8(g + LG_NET) | 1);
        }
        GK_PACKED | GK_PATROL => {
            if old != 0 {
                report(old, 0x80);
            }
            wref(g + GO_TARGET, t);
        }
        _ => {}
    }
}

fn tick_ai(g: u32, m: u32) {
    let o = rref(g + GO_OWNER);
    let t = rref(g + GO_TARGET);
    if t != 0 && reached(t, o) {
        report(t, 0x20);
        if !keep(t) {
            give(g, 0);
        }
    }
    let count = r32(g + AI_COUNT);
    if count >= 2 {
        let dx = r16(o + U_XW).wrapping_sub(r16(g + AI_POINTS + 4));
        let dz = r16(o + U_ZW).wrapping_sub(r16(g + AI_POINTS + 6));
        if dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz)) <= 25 {
            let mut i = 0u32;
            while (i as i32) < count - 1 && i < 19 {
                let s = g + AI_POINTS + 4 * (i + 1);
                let d = g + AI_POINTS + 4 * i;
                w32(d, r32(s));
                i += 1;
            }
            w32(g + AI_COUNT, count - 1);
            if count - 1 < 2 {
                w8(g + AI_FLAGS, r8(g + AI_FLAGS) & !1);
            }
            w8(g + AI_FLAGS, r8(g + AI_FLAGS) | 8);
        }
    }
    if rref(g + GO_TARGET) != 0 && (r8(m + M_FLAGS) & 4 != 0 || r32(g + AI_COUNT) < 2) {
        w8(g + AI_FLAGS, r8(g + AI_FLAGS) | 2);
        ask(g);
    }
}

fn tick_packed(g: u32, m: u32, lite: bool) {
    let o = rref(g + GO_OWNER);
    if lite {
        let mode = r8(m + M_FLAGS) & 3;
        if mode != (r8(g + LG_NET) >> 1) & 3 {
            w8(g + LG_NET, r8(g + LG_NET) | 1);
        }
    }
    let t = rref(g + GO_TARGET);
    if t == 0 {
        return;
    }
    let old = [r32(g + LG_POS), r32(g + LG_POS + 4), r32(g + LG_POS + 8)];
    let mut p = old;
    if target_pos(t, &mut p) {
        w32(g + LG_POS, p[0]);
        w32(g + LG_POS + 4, p[1]);
        w32(g + LG_POS + 8, p[2]);
    }
    let pos = [r32(g + LG_POS), r32(g + LG_POS + 4), r32(g + LG_POS + 8)];
    w32(g + LG_VEL, pos[0].wrapping_sub(old[0]));
    w32(g + LG_VEL + 4, pos[1].wrapping_sub(old[1]));
    w32(g + LG_VEL + 8, pos[2].wrapping_sub(old[2]));
    let op = upos(o);
    let dist = ftol(hyp_i(op[0].wrapping_sub(pos[0]), op[2].wrapping_sub(pos[2])));
    if dist > 0xa00000 {
        w32(g + LG_POS + 4, cruise(o));
    }
    if dist > 0x1400000 {
        w16(g + LG_HEADING, head(op[0], op[2], pos[0], pos[2]));
    } else if let Some(h) = want(t) {
        w16(g + LG_HEADING, h);
    } else if dist > 0x100000 {
        w16(g + LG_HEADING, head(op[0], op[2], pos[0], pos[2]));
    }
    if reached(t, o) {
        report(t, 0x20);
        if !keep(t) {
            give(g, 0);
        }
    }
}

// ---- steering --------------------------------------------------------------------------------------

fn turn_by(m: u32, u: u32, delta: i32, t: i32) {
    if delta == 0 {
        w16(m + M_TURN, 0);
        return;
    }
    let v = if delta >= t {
        t
    } else if delta <= -t {
        -t
    } else {
        delta
    };
    let v = v as i16 as i32;
    w16(m + M_TURN, v);
    emit(&[337, off(u) as i32, v]);
}

fn push(m: u32, u: u32, d: u32, a: i32) {
    let mut speed = r32(m + M_SPEED).wrapping_add(a);
    if speed < 0 {
        speed = 0;
    }
    let i = (r16(u + U_PITCH) >> 11).clamp(-5, 5);
    let f: i32 = match i {
        -5 => 25,
        -4 => 55,
        -3 => 70,
        -2 => 85,
        -1 | 0 => 100,
        1 => 75,
        2 => 50,
        3 => 25,
        4 => 20,
        _ => 15,
    };
    let c1 = (((f as i64) << 16) * (r32(d + D_MAXV) as i64)) >> 16;
    let mut cap = (((c1 as i32 as i64) << 16) / 0x640000) as i32;
    if r16(u + U_YW) < sea_level() && ru32(d + D_FLAGS1) & 0x81000 == 0 {
        cap = (((cap as i64) * 0x8000) >> 16) as i32;
    }
    if speed > cap {
        speed = cap;
    }
    w32(m + M_SPEED, speed);
    let h = uheading(u);
    w32(m + M_VEL, scaled_sine(h, speed).wrapping_neg());
    w32(m + M_VEL + 4, 0);
    w32(m + M_VEL + 8, scaled_cosine(h, speed).wrapping_neg());
}

fn waypoint(g: u32, kind: i32, i: i32) -> (i32, i32) {
    let count = if kind == GK_AI { r32(g + AI_COUNT) } else { r32(g + PA_COUNT) };
    let j = i.min(count - 1).clamp(0, 19) as u32;
    let a = g + AI_POINTS + 4 * j;
    (r16(a).wrapping_shl(16), r16(a + 2).wrapping_shl(16))
}

fn steer_ground(u: u32, m: u32, d: u32) {
    let g = rref(m + M_OBJ);
    let kind = goal_kind(g);
    let route = match kind {
        GK_AI => r8(g + AI_FLAGS) & 1 != 0,
        GK_PATROL => r32(g + PA_COUNT) >= 2,
        _ => return,
    };
    let brake = r32(d + D_BRAKE);
    if !route {
        w16(m + M_TURN, 0);
        push(m, u, d, brake.wrapping_neg());
        return;
    }
    let (p0x, p0z) = waypoint(g, kind, 0);
    let (mut p1x, mut p1z) = waypoint(g, kind, 1);
    let (p2x, p2z) = waypoint(g, kind, 2);
    let pp = upos(u);
    let gd = ftol(hyp_i(p1x.wrapping_sub(pp[0]), p1z.wrapping_sub(pp[2])));
    if gd > 5242880 {
        let ex = p1x.wrapping_sub(p0x);
        let ez = p1z.wrapping_sub(p0z);
        let l = ftol(hyp_i(ex, ez));
        if l >= 0x10000 {
            let nx = (((ex as i64) << 16) / (l as i64)) as i32;
            let nz = (((ez as i64) << 16) / (l as i64)) as i32;
            let b = gd.wrapping_sub(5242880).min(l);
            p1x = p1x.wrapping_sub(mulsh(nx, b, 16));
            p1z = p1z.wrapping_sub(mulsh(nz, b, 16));
        }
    }
    let d1 = hi_sq(p1x.wrapping_sub(pp[0])).wrapping_add(hi_sq(p1z.wrapping_sub(pp[2])));
    let d2 = hi_sq(p2x.wrapping_sub(pp[0])).wrapping_add(hi_sq(p2z.wrapping_sub(pp[2])));
    let delta = (head(pp[0], pp[2], p1x, p1z).wrapping_sub(uheading(u))) as i16 as i32;
    let t = ru16(d + D_TURN);
    turn_by(m, u, delta, t);
    let speed = r32(m + M_SPEED);
    let ad = (delta as i64).abs();
    let k = if t == 0 { 0 } else { ((ad * (speed as i64)) / (t as i64)) as i32 };
    let tt = (((speed as i64) * (speed as i64)) >> 16) as i32;
    let q = div16(tt, (brake.wrapping_mul(2)) as i64);
    let r = hi_sq(q);
    let lim = hi_sq(k).wrapping_mul(4);
    if d1 > lim && d2 > r {
        push(m, u, d, r32(d + D_ACC));
    } else {
        push(m, u, d, brake.wrapping_neg());
    }
}

fn tilt(u: u32, m: u32, d: u32, v: [i32; 3]) {
    let mut p2 = [r32(m + M_P2), r32(m + M_P2 + 4), r32(m + M_P2 + 8)];
    for i in 0..3 {
        p2[i] = mulsh(p2[i], 0xf333, 16).wrapping_add(v[i]);
        w32(m + M_P2 + 4 * i as u32, p2[i]);
    }
    let (x, _z) = rotate_point(uheading(u), p2[0], p2[2]);
    let n = (((r32(game() + G_GRAVITY) as i64) << 16) / 0xccd) as i32;
    let bank = angle_of_vector(mulsh(r32(d + D_BANK), x.wrapping_neg(), 16), n) as i16 as i32;
    let pitch = angle_of_vector(mulsh(r32(d + D_PITCH), x.wrapping_neg(), 16), n) as i16 as i32;
    emit(&[338, off(u) as i32, bank, pitch]);
}

fn steer_air(u: u32, m: u32, d: u32) {
    let g = rref(m + M_OBJ);
    let kind = goal_kind(g);
    if kind != GK_LITE && kind != GK_PACKED {
        return;
    }
    if r8(m + M_FLAGS) & 3 != 2 {
        for i in 0..3 {
            w32(m + M_VEL + 4 * i, 0);
        }
        w32(m + M_SPEED, 0);
        w16(m + M_TURN, 0);
        return;
    }
    let a = [r32(g + LG_POS), r32(g + LG_POS + 4), r32(g + LG_POS + 8)];
    let b = [r32(g + LG_VEL), r32(g + LG_VEL + 4), r32(g + LG_VEL + 8)];
    let h = r16(g + LG_HEADING);
    let mut v = [r32(m + M_VEL), r32(m + M_VEL + 4), r32(m + M_VEL + 8)];
    let v0 = v;
    // 1. drag
    let scale = 0x10000i32.wrapping_sub(div16(r32(d + D_ACC), r32(d + D_MAXV) as i64));
    for i in 0..3 {
        v[i] = mulsh(v[i], scale, 16);
    }
    // 2. cap
    const K: f32 = 0.0000152587890625f32;
    let s = (hyp_i(v[0], v[2]) as f32) * K;
    let mm = (r32(d + D_BRAKE) as f32) * K;
    if s > mm {
        let f = ftol(((mm as f64) / (s as f64)) * 65536.0);
        v[0] = mulsh(v[0], f, 16);
        v[2] = mulsh(v[2], f, 16);
        let e = ftol(((s as f64) - (mm as f64)) * 65536.0);
        let uh = uheading(u);
        v[0] = v[0].wrapping_sub(scaled_sine(uh, e));
        v[2] = v[2].wrapping_sub(scaled_cosine(uh, e));
    }
    // 3.
    let pp = upos(u);
    let da = [pp[0].wrapping_sub(a[0]), pp[1].wrapping_sub(a[1]), pp[2].wrapping_sub(a[2])];
    let db = [v[0].wrapping_sub(b[0]), v[1].wrapping_sub(b[1]), v[2].wrapping_sub(b[2])];
    // 4. climb
    if ru32(u + U_BUCKET) != ru32(game() + G_OVERFLOW) {
        let sp = r32(m + M_SPEED);
        let l = if (sp & !3) < 0x40000 { 0x10000 } else { sp >> 2 };
        v[1] = if da[1] <= -l {
            l
        } else if da[1] >= l {
            -l
        } else {
            da[1].wrapping_neg()
        };
    }
    for i in 0..3 {
        w32(m + M_VEL + 4 * i as u32, v[i]);
    }
    // 5. turn
    turn_by(m, u, (h.wrapping_sub(uheading(u))) as i16 as i32, ru16(d + D_TURN));
    // 6. correction
    let big_a = ((r32(d + D_ACC) as f32) * K) as f64;
    let mut hh = hyp_i(da[0], da[2]) * 0.0000152587890625f64;
    if hh < 8.0 {
        hh = 8.0;
    }
    let kappa = -sqrt((2.0 * big_a) / hh);
    let cx = ((da[0] as f64) * kappa) * 0.0000152587890625f64 - (db[0] as f64) * 0.0000152587890625f64;
    let cz = ((da[2] as f64) * kappa) * 0.0000152587890625f64 - (db[2] as f64) * 0.0000152587890625f64;
    let xf = cx as f32;
    let zf = cz as f32;
    let mu = hypot(cx, cz);
    let (xs, zs);
    if mu > big_a {
        xs = (xf as f64) * (big_a / mu);
        zs = (((zf as f64) * (big_a / mu)) as f32) as f64;
    } else {
        xs = xf as f64;
        zs = zf as f64;
    }
    v[0] = v[0].wrapping_add(ftol(xs * 65536.0));
    v[2] = v[2].wrapping_add(ftol(zs * 65536.0));
    // 7. speed
    let (fx, fy, fz) = (v[0] as f64, v[1] as f64, v[2] as f64);
    w32(m + M_SPEED, ftol(sqrt((fx * fx + fy * fy) + fz * fz)));
    for i in 0..3 {
        w32(m + M_VEL + 4 * i as u32, v[i]);
    }
    // 8.
    tilt(u, m, d, [v[0].wrapping_sub(v0[0]), v[1].wrapping_sub(v0[1]), v[2].wrapping_sub(v0[2])]);
}

// ---- moving ----------------------------------------------------------------------------------------

fn do_move(u: u32, m: u32, d: u32) {
    let carrier = rref(u + U_CARRIER);
    let mode = r8(m + M_FLAGS) & 3;
    let uo = off(u) as i32;
    if carrier != 0 {
        let k = r8(u + U_TPIECE) as i8 as i32;
        let mut v = [0i32; 3];
        unsafe { piece_position(carrier, k, v.as_mut_ptr()) };
        if ru32(d + D_FLAGS1) & (1 << 19) != 0 {
            let floor = ((sea_level().wrapping_sub(r8(d + D_DRAFT))) as i16 as i32).wrapping_shl(16);
            if v[1] < floor {
                v[1] = floor;
            }
        }
        emit(&[344, uo, v[0], v[1], v[2], mode]);
        let mut ang = [0i16; 3];
        unsafe { piece_angles(carrier, k, ang.as_mut_ptr()) };
        emit(&[339, uo, ang[0] as i32, ang[1] as u16 as i32, ang[2] as i32]);
        let cm = rref(carrier + U_MOTION);
        for i in 0..3 {
            w32(m + M_VEL + 4 * i, if cm != 0 { r32(cm + M_VEL + 4 * i) } else { 0 });
        }
        w32(m + M_SPEED, if cm != 0 { r32(cm + M_SPEED) } else { 0 });
        emit(&[341, uo, 0]);
        return;
    }
    let up = upos(u);
    let vel = [r32(m + M_VEL), r32(m + M_VEL + 4), r32(m + M_VEL + 8)];
    let mut p = [up[0].wrapping_add(vel[0]), up[1].wrapping_add(vel[1]), up[2].wrapping_add(vel[2])];
    let umode = (ru32(u + U_FLAGS) & 3) as i32;
    if p == up && mode == umode {
        return;
    }
    w32(m + M_LAST, ticks());
    let (fx, fy) = (r16(u + U_FP), r16(u + U_FP + 2));
    let c = cell_of(p[0], p[2], fx, fy);
    let ucell = (r16(u + U_CELL), r16(u + U_CELL + 2));
    if c == ucell && mode == umode {
        emit(&[340, uo, p[0], p[1], p[2]]);
        return;
    }
    let player = rref(u + U_PLAYER);
    if r32(player) != 0 && (r8(player + 115) == 1 || r8(player + 115) == 2) {
        let cc = [c.0 as i16 as u16 as i32 | ((c.1 as i16 as u16 as i32) << 16)];
        let ok = unsafe { can_place(d, ru16(u + U_ID), cc.as_ptr(), mode) };
        let f = r8(m + M_FLAGS);
        w8(m + M_FLAGS, if ok == 0 { f | 4 } else { f & !4 });
    }
    if r8(m + M_FLAGS) & 4 != 0 {
        let (cx, cz) = centre(ucell.0, ucell.1, fx, fy);
        // not `clamp`: the bounds wrap at 32 bits and may cross, which `clamp` makes a panic
        p[0] = p[0].max(cx.wrapping_sub(0x7ffff)).min(cx.wrapping_add(0x7ffff));
        p[2] = p[2].max(cz.wrapping_sub(0x7ffff)).min(cz.wrapping_add(0x7ffff));
        let half = r32(d + D_MAXV) / 2;
        if r32(m + M_SPEED) > half {
            w32(m + M_SPEED, half);
            let h = uheading(u);
            w32(m + M_VEL, scaled_sine(h, half).wrapping_neg());
            w32(m + M_VEL + 4, 0);
            w32(m + M_VEL + 8, scaled_cosine(h, half).wrapping_neg());
        }
        emit(&[340, uo, p[0], p[1], p[2]]);
    } else {
        emit(&[161, uo]);
        emit(&[342, uo, p[0], p[1], p[2], c.0, c.1, mode]);
        emit(&[160, uo]);
        emit(&[341, uo, 1]);
        emit(&[128, uo]);
    }
}

fn move_rate(u: u32, m: u32, d: u32) {
    let speed = r32(m + M_SPEED);
    let turn = r16(m + M_TURN);
    let rate = if r8(m + M_FLAGS) & 4 != 0 || rref(u + U_CARRIER) != 0 || (speed == 0 && turn == 0) {
        0
    } else if speed <= r32(d + D_MR1) {
        1
    } else if speed > r32(d + D_MR2) {
        3
    } else {
        2
    };
    let cur = ((ru32(u + U_FLAGS) >> 2) & 3) as i32;
    if rate == cur {
        return;
    }
    let uo = off(u) as i32;
    if rate == 0 {
        emit(&[347, uo, 1]);
    } else if cur == 0 {
        emit(&[347, uo, 0]);
    }
    if rate != 0 {
        emit(&[347, uo, rate + 1]);
    }
    emit(&[343, uo, rate]);
}

#[no_mangle]
pub extern "C" fn UpdateMotion(u: u32) {
    let m = rref(u + U_MOTION);
    if m == 0 {
        return;
    }
    let d = udef(u);
    let g = rref(m + M_OBJ);
    match goal_kind(g) {
        GK_AI => tick_ai(g, m),
        GK_LITE => tick_packed(g, m, true),
        GK_PACKED => tick_packed(g, m, false),
        _ => {}
    }
    if ru32(d + D_FLAGS1) & (1 << 11) != 0 {
        steer_air(u, m, d);
    } else {
        steer_ground(u, m, d);
    }
    do_move(u, m, d);
    move_rate(u, m, d);
    emit(&[346, off(u) as i32]);
}

// ---- Apply ----------------------------------------------------------------------------------------

fn destroy_target(t: u32) {
    if target_kind(t) == 0 {
        // already freed (and zeroed): a goal's stale target offset
        return;
    }
    if target_kind(t) == 2 {
        unsafe { unit_ref_unlink(t + PO_REF) };
    }
    unsafe { core::ptr::write_bytes(t as *mut u8, 0, target_size(target_kind(t)) as usize) };
    unsafe { sim_free(t) };
}

fn set_state_bits(u: u32, mask: i32, set: i32) {
    emit(&[345, off(u) as i32, mask, set]);
}

fn set_mode(m: u32, mode: i32) {
    w8(m + M_FLAGS, (r8(m + M_FLAGS) & !3) | (mode & 3));
}

#[no_mangle]
pub extern "C" fn Apply(ev: u32, size: u32) -> i32 {
    if size < 8 {
        return 0;
    }
    let kind = r32(ev);
    let need = match kind {
        320 | 321 => 8,
        322 => 48,
        323 | 324 | 326 | 327 | 328 => 12,
        329 | 330 | 331 => 16,
        _ => return 0,
    };
    // 328 and 323 carry a MovementSetMode (12), 324 a SetSpeed (12), 326/327 a Target (12)
    if size < need {
        return 0;
    }
    let uo = ru32(ev + 4);
    let tgt_kind = matches!(kind, 327 | 329 | 330 | 331);
    let u = base().wrapping_add(uo);
    if tgt_kind {
        if !valid_target(ru32(ev + 8)) {
            return 0;
        }
    } else {
        if !valid_unit(uo) {
            return 0;
        }
        if kind != 320 && r32(u + U_MOTION) == 0 {
            return 0;
        }
        if kind == 326 {
            let t = ru32(ev + 8);
            if t != 0 && !valid_target(t) {
                return 0;
            }
        }
        if kind == 323 || kind == 328 {
            let mode = r32(ev + 8);
            if !(0..=3).contains(&mode) {
                return 0;
            }
        }
        if kind == 322 {
            let mode = r32(ev + 40);
            let flag = r32(ev + 44);
            if !(0..=3).contains(&mode) || !(0..=1).contains(&flag) {
                return 0;
            }
        }
    }
    match kind {
        320 => {
            let d = udef(u);
            let motion = unsafe { sim_alloc(47) };
            let player = rref(u + U_PLAYER);
            let air = ru32(d + D_FLAGS1) & (1 << 11) != 0;
            let (size, class) = if r32(player) != 0 && r8(player + 115) == 3 {
                if air {
                    (39, CW_PACKED)
                } else {
                    (28, CW_PATROL)
                }
            } else if air {
                (40, CW_LITE)
            } else {
                (101, CW_AI)
            };
            let goal = unsafe { sim_alloc(size) };
            w32(u + U_MOTION, off(motion) as i32);
            w32(motion + M_OBJ, off(goal) as i32);
            w32(motion + M_CLASS, r32(d + D_MCLASS));
            w8(motion + M_FLAGS, 1);
            w32(goal, cw(class) as i32);
            w32(goal + GO_OWNER, uo as i32);
            if class == CW_AI {
                w8(goal + AI_FLAGS, 8);
            } else if class == CW_LITE || class == CW_PACKED {
                let p = upos(u);
                w32(goal + LG_POS, p[0]);
                w32(goal + LG_POS + 4, p[1]);
                w32(goal + LG_POS + 8, p[2]);
                w16(goal + LG_HEADING, uheading(u));
                if class == CW_LITE {
                    w8(goal + LG_NET, 1);
                }
            }
            1
        }
        321 => {
            let m = rref(u + U_MOTION);
            let g = rref(m + M_OBJ);
            if g != 0 {
                match goal_kind(g) {
                    GK_AI => unsafe { path_cancel(off(g)) },
                    GK_PACKED => {
                        let t = rref(g + GO_TARGET);
                        if t != 0 {
                            destroy_target(t);
                            w32(g + GO_TARGET, 0);
                        }
                    }
                    _ => {}
                }
                unsafe { sim_free(g) };
            }
            unsafe { sim_free(m) };
            w32(u + U_MOTION, 0);
            1
        }
        322 => {
            let m = rref(u + U_MOTION);
            for i in 0..3 {
                w32(m + M_VEL + 4 * i, r32(ev + 8 + 4 * i));
                w32(m + M_P2 + 4 * i, r32(ev + 20 + 4 * i));
            }
            w32(m + M_SPEED, r32(ev + 32));
            w16(m + M_TURN, r32(ev + 36));
            w8(m + M_FLAGS, (r8(m + M_FLAGS) & 0xf8) | (r32(ev + 40) & 3) | ((r32(ev + 44) & 1) << 2));
            1
        }
        323 => {
            set_mode(rref(u + U_MOTION), r32(ev + 8));
            1
        }
        324 => {
            w32(rref(u + U_MOTION) + M_SPEED, r32(ev + 8));
            1
        }
        326 => {
            let m = rref(u + U_MOTION);
            give(rref(m + M_OBJ), rref(ev + 8));
            1
        }
        327 => {
            destroy_target(rref(ev + 8));
            1
        }
        328 => {
            let m = rref(u + U_MOTION);
            let mode = r32(ev + 8);
            if (r8(m + M_FLAGS) & 3) != mode {
                if mode == 1 {
                    w32(m + M_SPEED, 0);
                    for i in 0..3 {
                        w32(m + M_VEL + 4 * i, 0);
                    }
                    tilt(u, m, udef(u), [0, 0, 0]);
                    set_state_bits(u, 1, 0);
                } else {
                    set_state_bits(u, 1, 1);
                }
                set_mode(m, mode);
            }
            1
        }
        329 => {
            let t = rref(ev + 8);
            let value = r32(ev + 12);
            match target_kind(t) {
                2 => {
                    w16(t + PO_FLAGS, ru16(t + PO_FLAGS) | 8);
                    w16(t + PO_ALT, value);
                    if ru16(t + PO_FLAGS) & 0x20 != 0 {
                        let sea = sea_level();
                        let mut gh = unsafe { ground_height(t + PO_POS) };
                        if gh > sea {
                            gh = unsafe { ground_height(t + PO_POS) };
                        } else {
                            gh = sea;
                        }
                        let y = gh.wrapping_add(value).wrapping_shl(16);
                        w32(t + PO_POS + 4, if y > 0x1ff0000 { 0x1ff0000 } else { y });
                    }
                    1
                }
                3 => 1,
                _ => 0,
            }
        }
        330 => {
            let t = rref(ev + 8);
            if target_kind(t) == 2 {
                w16(t + PO_FLAGS, ru16(t + PO_FLAGS) | 0x10);
                w16(t + PO_APPROACH, r32(ev + 12));
                1
            } else {
                0
            }
        }
        331 => {
            let t = rref(ev + 8);
            if target_kind(t) == 2 {
                w16(t + PO_FLAGS, ru16(t + PO_FLAGS) | 0x40);
                w16(t + PO_HEADING, r32(ev + 12));
                1
            } else {
                0
            }
        }
        _ => 0,
    }
}

// ---- path events ------------------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn ApplyPathEvent(ev: u32, size: u32, waypoints: u32) {
    if size < 20 {
        return;
    }
    let kind = r32(ev);
    if !(0..=2).contains(&kind) {
        return;
    }
    let go = ru32(ev + 8);
    if go == 0 || (go as u64) + 101 > BLOCK_MAX {
        return;
    }
    let g = base().wrapping_add(go);
    if goal_kind(g) != GK_AI {
        return;
    }
    match kind {
        0 => {
            if size < 24 {
                return;
            }
            let to = ru32(ev + 12);
            if valid_target(to) {
                w32(g + AI_CLAIM, r32(ev + 16));
                report(base().wrapping_add(to), if r32(ev + 20) == 0 { 0x100 } else { 0x200 });
            }
        }
        2 => {
            if size < 28 {
                return;
            }
            let n = r32(ev + 24);
            if n < 0 {
                return;
            }
            if n == 0 {
                let t = rref(g + GO_TARGET);
                if t != 0 && !reached(t, rref(g + GO_OWNER)) {
                    report(t, 0x40);
                }
                w8(g + AI_FLAGS, r8(g + AI_FLAGS) & !1);
            } else {
                let c = n.min(20);
                w32(g + AI_COUNT, c);
                for i in 0..c as u32 {
                    w32(g + AI_POINTS + 4 * i, r32(waypoints + 4 * i));
                }
                w8(g + AI_FLAGS, r8(g + AI_FLAGS) | 1);
            }
            w8(g + AI_FLAGS, (r8(g + AI_FLAGS) & !2) | 8);
        }
        _ => {}
    }
}

// ---- queries -----------------------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn HasNetState(u: u32) -> i32 {
    let m = rref(u + U_MOTION);
    if m == 0 {
        return 0;
    }
    let g = rref(m + M_OBJ);
    match goal_kind(g) {
        GK_AI => {
            let f = r8(g + AI_FLAGS);
            (f & 8 != 0 || ((r8(m + M_FLAGS) >> 2) & 1) != ((f >> 2) & 1)) as i32
        }
        GK_LITE => r8(g + LG_NET) & 1,
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn TargetType(t: u32) -> i32 {
    if t == 0 {
        return 0;
    }
    let a = base().wrapping_add(t);
    target_kind(a)
}

#[no_mangle]
pub extern "C" fn UnitTarget(u: u32) -> i32 {
    let m = rref(u + U_MOTION);
    if m == 0 {
        return 0;
    }
    let g = rref(m + M_OBJ);
    if g == 0 {
        return 0;
    }
    r32(g + GO_TARGET)
}

// ---- target builders -----------------------------------------------------------------------------------

fn order_unit(order: u32) -> u32 {
    rref(base().wrapping_add(order) + 14)
}

#[no_mangle]
pub extern "C" fn NewPathOrderAt(order: u32, pos: u32) -> u32 {
    let t = seed_target(54, CW_PATHORDER, order);
    unsafe { unit_ref_init(t + PO_REF, 0, 0) };
    w16(t + PO_FLAGS, 0x20);
    w16(t + PO_PIECE, -1);
    wref(t + PO_UNIT, order_unit(order));
    for i in 0..3 {
        w32(t + PO_POS + 4 * i, r32(pos + 4 * i));
    }
    off(t)
}

#[no_mangle]
pub extern "C" fn NewPathOrderToUnit(order: u32, unit: u32) -> u32 {
    let t = seed_target(54, CW_PATHORDER, order);
    unsafe { unit_ref_init(t + PO_REF, unit, 0) };
    w16(t + PO_PIECE, -1);
    let ou = order_unit(order);
    wref(t + PO_UNIT, ou);
    for i in 0..3 {
        w32(t + PO_POS + 4 * i, r32(ou + U_POS + 4 * i));
    }
    let owner = rref(t + PO_OWNER);
    if ru32(udef(owner) + D_FLAGS1) & (1 << 11) != 0 {
        w16(t + PO_FLAGS, 7);
        let wd = rref(ou + U_WEAPON);
        let mut w = if wd != 0 { r32(wd + 220) } else { 0 };
        if w == 0 {
            w = 0x64;
        }
        w32(t + PO_FOLLOW, w.wrapping_shl(16));
    } else {
        w16(t + PO_FLAGS, 1);
    }
    off(t)
}

#[no_mangle]
pub extern "C" fn NewPathOrderToUnitAt(order: u32, unit: u32, pos: u32) -> u32 {
    let t = seed_target(54, CW_PATHORDER, order);
    unsafe { unit_ref_init(t + PO_REF, unit, 0) };
    w16(t + PO_FLAGS, 0xa3);
    w16(t + PO_PIECE, -1);
    wref(t + PO_UNIT, order_unit(order));
    for i in 0..3 {
        w32(t + PO_POS + 4 * i, r32(pos + 4 * i));
    }
    off(t)
}

#[no_mangle]
pub extern "C" fn NewPathOrderToUnitAtAngle(order: u32, unit: u32, angle: i32) -> u32 {
    let t = seed_target(54, CW_PATHORDER, order);
    unsafe { unit_ref_init(t + PO_REF, unit, 0) };
    w16(t + PO_FLAGS, 5);
    w16(t + PO_PIECE, angle);
    let ou = order_unit(order);
    wref(t + PO_UNIT, ou);
    for i in 0..3 {
        w32(t + PO_POS + 4 * i, r32(ou + U_POS + 4 * i));
    }
    off(t)
}

#[no_mangle]
pub extern "C" fn NewAirManeuverOrder(order: u32, from: u32, to: u32) -> u32 {
    let t = seed_target(44, CW_AIR, order);
    wref(t + AM_SELF, order_unit(order));
    for i in 0..3 {
        w32(t + AM_TARGET + 4 * i, r32(from + 4 * i));
        w32(t + AM_OTHER + 4 * i, r32(to + 4 * i));
    }
    off(t)
}

fn disc_cell(order: u32, x: i32, y: i32) -> (i32, i32) {
    let u = order_unit(order);
    cell_of(x, y, r16(u + U_FP), r16(u + U_FP + 2))
}

#[no_mangle]
pub extern "C" fn NewApproachRadius(order: u32, x: i32, y: i32, radius: i32) -> u32 {
    let t = seed_target(20, CW_DISC, order);
    let c = disc_cell(order, x, y);
    w16(t + 8, c.0);
    w16(t + 10, c.1);
    w32(t + 12, radius);
    let r = radius / 16;
    w32(t + 16, r.wrapping_mul(r));
    off(t)
}

#[no_mangle]
pub extern "C" fn NewRingApproach(order: u32, x: i32, y: i32, inner: i32, outer: i32) -> u32 {
    let t = seed_target(28, CW_RING, order);
    let c = disc_cell(order, x, y);
    w16(t + 8, c.0);
    w16(t + 10, c.1);
    w32(t + 12, outer);
    w32(t + 16, inner);
    let i = outer / 16;
    let o = inner / 16;
    w32(t + 20, i.wrapping_mul(i));
    w32(t + 24, o.wrapping_mul(o));
    off(t)
}

#[no_mangle]
pub extern "C" fn NewPointMarker(order: u32, pos: u32, size: u32) -> u32 {
    let t = seed_target(24, CW_MARKER, order);
    let u = order_unit(order);
    let (px, py) = (r16(pos), r16(pos + 2));
    let (sx, sy) = (r16(size), r16(size + 2));
    w32(t + 8, px.wrapping_sub(r16(u + U_FP)));
    w32(t + 16, py.wrapping_sub(r16(u + U_FP + 2)));
    w32(t + 12, sx.wrapping_add(px));
    w32(t + 20, sy.wrapping_add(py));
    off(t)
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
