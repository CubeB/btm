//! Raw access to the shared memory: the block, the game record, the units and the orders.

use core::ptr::{read_unaligned, read_volatile, write_unaligned};

#[no_mangle]
pub static mut g_game: u32 = 0;
#[no_mangle]
pub static mut g_simGlobals: u32 = 0;
// Exported for the manifest; nothing reads it.
#[no_mangle]
pub static mut g_extTdf: u32 = 0;
#[no_mangle]
pub static mut g_blockBase: u32 = 0;

#[inline(always)]
pub fn base() -> u32 {
    unsafe { read_volatile(core::ptr::addr_of!(g_blockBase)) }
}
#[inline(always)]
pub fn game() -> u32 {
    unsafe { read_volatile(core::ptr::addr_of!(g_game)) }
}
#[inline(always)]
pub fn sim() -> u32 {
    unsafe { read_volatile(core::ptr::addr_of!(g_simGlobals)) }
}

#[inline(always)]
pub fn r8(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u8) as u32 }
}
#[inline(always)]
pub fn r16(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u16) as u32 }
}
#[inline(always)]
pub fn ri16(a: u32) -> i32 {
    unsafe { read_unaligned(a as *const i16) as i32 }
}
#[inline(always)]
pub fn r32(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u32) }
}
#[inline(always)]
pub fn ri32(a: u32) -> i32 {
    unsafe { read_unaligned(a as *const i32) }
}
#[inline(always)]
pub fn rf32(a: u32) -> f32 {
    unsafe { read_unaligned(a as *const f32) }
}
#[inline(always)]
pub fn w8(a: u32, v: u32) {
    unsafe { write_unaligned(a as *mut u8, v as u8) }
}
#[inline(always)]
pub fn w16(a: u32, v: u32) {
    unsafe { write_unaligned(a as *mut u16, v as u16) }
}
#[inline(always)]
pub fn w32(a: u32, v: u32) {
    unsafe { write_unaligned(a as *mut u32, v) }
}
#[inline(always)]
pub fn wi32(a: u32, v: i32) {
    unsafe { write_unaligned(a as *mut i32, v) }
}

/// A block offset to a linear address (0 stays 0).
#[inline(always)]
pub fn lin(off: u32) -> u32 {
    if off == 0 {
        0
    } else {
        base().wrapping_add(off)
    }
}
/// A linear address to a block offset (0 stays 0).
#[inline(always)]
pub fn off(a: u32) -> u32 {
    if a == 0 {
        0
    } else {
        a.wrapping_sub(base())
    }
}

// ---- Game ----
pub const G_TICKS: u32 = 232007;
pub const G_UNITS: u32 = 82775;
pub const G_UNITS_END: u32 = 82779;
pub const G_DEFS: u32 = 82843;
pub const G_FEATURES: u32 = 82543;
pub const G_FEATURE_COUNT: u32 = 82515;
pub const G_CELLS: u32 = 82567;
pub const G_SPOTS: u32 = 82443;
pub const G_WIDTH: u32 = 82483;
pub const G_PLAYERS: u32 = 7011;
pub const G_SEA_LEVEL: u32 = 82559;
pub const G_OVERFLOW_BUCKET: u32 = 82615;
pub const G_MAP_WIDTH: u32 = 82475;
pub const G_MAP_HEIGHT: u32 = 82479;
pub const G_VIS_MASK: u32 = 82547;
pub const G_PLAYER_INDEX: u32 = 10819;
pub const G_LOCAL_PLAYER: u32 = 10818;
pub const G_INTERFACE_TYPE: u32 = 229114;
pub const PLAYER_SIZE: u32 = 331;
pub const UNIT_SIZE: u32 = 280;
pub const DEF_SIZE: u32 = 585;

// ---- SimGlobals ----
pub const S_ORDER_TABLE_FIRST: u32 = 656;
pub const S_ORDER_TABLE_LAST: u32 = 660;
pub const S_ORDER_TABLE_END: u32 = 664;
pub const ENTRY_SIZE: u32 = 25;
pub const E_FLAGS: u32 = 17;
pub const E_NAME: u32 = 21;

// ---- Unit ----
pub const U_MOTION: u32 = 0;
pub const U_LIST: u32 = 92;
pub const U_LIST2: u32 = 96;
pub const U_HEADING: u32 = 102;
pub const U_POS: u32 = 106;
pub const U_POS_X: u32 = 106;
pub const U_POS_Y: u32 = 110;
pub const U_POS_Z: u32 = 114;
pub const U_X_WHOLE: u32 = 108;
pub const U_Z_WHOLE: u32 = 116;
pub const U_CELL: u32 = 118;
pub const U_FOOTPRINT: u32 = 126;
pub const U_SPATIAL: u32 = 130;
pub const U_CARRIER: u32 = 134;
pub const U_CARGO: u32 = 138;
pub const U_DEF: u32 = 146;
pub const U_PLAYER: u32 = 150;
pub const U_SCRIPT: u32 = 154;
pub const U_DEF_INDEX: u32 = 166;
pub const U_ID: u32 = 168;
pub const U_GROUP: u32 = 172;
pub const U_KILL_COUNT: u32 = 184;
pub const U_NET_DIRTY: u32 = 186;
pub const U_ATTACKER: u32 = 240;
pub const U_LAST_ATTACKER_SLOT: u32 = 244;
pub const U_LAST_DAMAGE_TYPE: u32 = 245;
pub const U_POST_TRANSFER: u32 = 251;
pub const U_PLAYER_INDEX: u32 = 255;
pub const U_BUILD_LEFT: u32 = 260;
pub const U_HEALTH: u32 = 264;
pub const U_ACTIVATE: u32 = 270;
pub const U_COB_STATE: u32 = 271;
pub const U_FLAGS: u32 = 272;
/// Weapon slot i of a unit: 4 + 28 i. Its def is at +12, stockpile +26, flags +27.
#[inline(always)]
pub fn u_weapon_def(u: u32, i: u32) -> u32 {
    r32(u + 4 + 28 * i + 12)
}
#[inline(always)]
pub fn u_weapon_flags(u: u32, i: u32) -> u32 {
    r8(u + 4 + 28 * i + 27)
}
#[inline(always)]
pub fn u_weapon_stockpile(u: u32, i: u32) -> u32 {
    r8(u + 4 + 28 * i + 26)
}

// ---- Order ----
pub const O_KIND: u32 = 4;
pub const O_STATE: u32 = 5;
pub const O_FLAGS: u32 = 6;
pub const O_WAKE: u32 = 10;
pub const O_UNIT: u32 = 14;
pub const O_LINK: u32 = 18;
pub const O_TARGET: u32 = 22;
pub const O_POS: u32 = 34;
pub const O_POS_X: u32 = 34;
pub const O_POS_Y: u32 = 38;
pub const O_POS_Z: u32 = 42;
pub const O_START: u32 = 46;
pub const O_CACHED: u32 = 50;
pub const O_TICKS: u32 = 54;
pub const O_RADIUS: u32 = 58;
pub const O_PROGRESS: u32 = 62;
pub const O_FLAGS42: u32 = 66;
pub const O_CREATED: u32 = 70;
pub const O_NEXT: u32 = 74;
pub const O_SUB: u32 = 78;
pub const O_ATTACHED: u32 = 82;
pub const ORDER_SIZE: u32 = 86;

// ---- UnitDef ----
pub const D_MIN_X: u32 = 350;
pub const D_MIN_Y: u32 = 354;
pub const D_MIN_Z: u32 = 358;
pub const D_MAX_X: u32 = 362;
pub const D_MAX_Y: u32 = 366;
pub const D_MAX_Z: u32 = 370;
pub const D_MAX_Y_HIGH: u32 = 368;
pub const D_FP_X: u32 = 330;
pub const D_FP_Z: u32 = 332;
pub const D_IDS: u32 = 342;
pub const D_HEIGHT180: u32 = 384;
pub const D_RADIUS184: u32 = 388;
pub const D_ENERGY_COST: u32 = 390;
pub const D_METAL_COST: u32 = 394;
pub const D_MAXVELOCITY: u32 = 402;
pub const D_MIN_WATER: u32 = 448;
pub const D_BUILDTIME: u32 = 490;
pub const D_WEAPONS: u32 = 494;
pub const D_MAXHEALTH: u32 = 506;
pub const D_BUILDRATE: u32 = 510;
pub const D_RANGE: u32 = 514;
pub const D_BUILDRANGE: u32 = 530;
pub const D_LEASH: u32 = 532;
pub const D_ATTACKRUN: u32 = 534;
pub const D_KAMIKAZE: u32 = 536;
pub const D_ALTITUDE: u32 = 540;
pub const D_CAPACITY: u32 = 554;
pub const D_DEFAULT_MISSION: u32 = 560;
pub const D_WEAPON_CATS: u32 = 561;
pub const D_CATEGORIES: u32 = 573;
pub const D_FLAGS1: u32 = 577;
pub const D_FLAGS2: u32 = 581;
pub const D_SELFDESTRUCT: u32 = 583;

// ---- Player ----
pub const P_ACTIVE: u32 = 0;
pub const P_TYPE: u32 = 115;
pub const P_EXPLORED_W: u32 = 128;
pub const P_EXPLORED_H: u32 = 132;
pub const P_ENERGY: u32 = 140;
pub const P_METAL: u32 = 152;
pub const P_ENERGY_CAP: u32 = 164;
pub const P_METAL_CAP: u32 = 168;
pub const P_ALLIED: u32 = 264;
pub const P_INDEX: u32 = 326;

// ---- WeaponDef ----
pub const W_ENERGY_PER_SHOT: u32 = 192;
pub const W_METAL_PER_SHOT: u32 = 196;
pub const W_RANGE: u32 = 220;
pub const W_RELOAD: u32 = 228;
pub const W_FLAGS: u32 = 273;

// ---- Feature ----
pub const F_NAME: u32 = 0;
pub const F_FP_X: u32 = 148;
pub const F_FP_Z: u32 = 150;
pub const F_ENERGY: u32 = 236;
pub const F_METAL: u32 = 240;
pub const F_HEIGHT: u32 = 250;
pub const F_FLAGS: u32 = 254;

// ---- accessors on the game record ----
#[inline(always)]
pub fn tick() -> u32 {
    r32(game() + G_TICKS)
}
#[inline(always)]
pub fn g_units() -> u32 {
    lin(r32(game() + G_UNITS))
}
#[inline(always)]
pub fn g_units_end() -> u32 {
    lin(r32(game() + G_UNITS_END))
}

/// The class word of an `Order` (class word table entry 19).
#[inline(always)]
pub fn order_class_word() -> u32 {
    r32(0x1010_0000 + 4 * 19)
}

#[inline(always)]
pub fn table_first() -> u32 {
    lin(r32(sim() + S_ORDER_TABLE_FIRST))
}
#[inline(always)]
pub fn table_count() -> u32 {
    let f = r32(sim() + S_ORDER_TABLE_FIRST);
    let l = r32(sim() + S_ORDER_TABLE_LAST);
    l.wrapping_sub(f) / ENTRY_SIZE
}
#[inline(always)]
pub fn table_flags(k: u32) -> u32 {
    r32(table_first() + ENTRY_SIZE * k + E_FLAGS)
}

// ---- small helpers ----
#[inline(always)]
pub fn unit_def(u: u32) -> u32 {
    lin(r32(u + U_DEF))
}
#[inline(always)]
pub fn unit_player(u: u32) -> u32 {
    lin(r32(u + U_PLAYER))
}
#[inline(always)]
pub fn unit_flags(u: u32) -> u32 {
    r32(u + U_FLAGS)
}
#[inline(always)]
pub fn tgt(o: u32) -> u32 {
    lin(r32(o + O_TARGET))
}
#[inline(always)]
pub fn first_order(u: u32) -> u32 {
    lin(r32(u + U_LIST))
}
/// The unit id word recorded in sim events.
#[inline(always)]
pub fn uid(u: u32) -> u32 {
    r16(u + U_ID)
}
#[inline(always)]
pub fn def_flags1(d: u32) -> u32 {
    r32(d + D_FLAGS1)
}
#[inline(always)]
pub fn def_flags2(d: u32) -> u32 {
    r32(d + D_FLAGS2)
}
/// The `UnitDef` of an unsigned 16-bit type number, entry `t` of `Game.defs`.
#[inline(always)]
pub fn def_of(t: u32) -> u32 {
    lin(r32(game() + G_DEFS)).wrapping_add(DEF_SIZE.wrapping_mul(t))
}
/// A flag test: AND not 0.
#[inline(always)]
pub fn has(v: u32, m: u32) -> bool {
    v & m != 0
}
/// `Unit.buildLeft` equal to 0.0 (either sign).
#[inline(always)]
pub fn build_left_zero(u: u32) -> bool {
    rf32(u + U_BUILD_LEFT) == 0.0
}
