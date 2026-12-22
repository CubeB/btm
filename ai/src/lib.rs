#![no_std]
//! The `ai` subsystem: computer player records, squad managers and their timers.

use core::ptr::{copy_nonoverlapping, read_unaligned, read_volatile, write_bytes, write_unaligned};

#[link(wasm_import_module = "orders")]
extern "C" {
    #[link_name = "GetOrderType"]
    fn get_order_type(mode: i32, unit: u32, target: u32, pos: *const i32) -> i32;
}
#[link(wasm_import_module = "mission")]
extern "C" {
    #[link_name = "GetGameType"]
    fn get_game_type() -> i32;
    #[link_name = "GetNameSlot"]
    fn get_name_slot(slot: i32) -> u32;
    #[link_name = "GetMissionParams"]
    fn get_mission_params(out: *mut i32);
}
#[link(wasm_import_module = "los_radar")]
extern "C" {
    #[link_name = "GetMapCell"]
    fn get_map_cell(a: i32, y: i32) -> u32;
    #[link_name = "IsPointVisible"]
    fn is_point_visible(player: u32, pos: *const i32) -> i32;
    #[link_name = "GetSeenUnitsInRadius"]
    fn get_seen_units(player: i32, pos: *const i32, radius: i32, out: *mut u32, cap: i32) -> i32;
}
#[link(wasm_import_module = "weapons")]
extern "C" {
    #[link_name = "FindTargetableProjectile"]
    fn find_projectile(unit: u32, slot: i32) -> u32;
    #[link_name = "WeaponCanReachPos"]
    fn weapon_can_reach(unit: u32, from: *const i32, to: *const i32, a: i32) -> i32;
}
#[link(wasm_import_module = "economy")]
extern "C" {
    #[link_name = "GetEnergyUse"]
    fn get_energy_use(t: i32) -> f64;
}
#[link(wasm_import_module = "targeting")]
extern "C" {
    #[link_name = "GetWeaponTargetUnit"]
    fn get_weapon_target(unit: u32, slot: i32) -> u32;
    #[link_name = "FindWeaponTarget"]
    fn find_weapon_target(unit: u32, slot: i32, a: i32) -> u32;
}
#[link(wasm_import_module = "map")]
extern "C" {
    #[link_name = "CanBuildAt"]
    fn can_build_at(def: u32, cell: *const i16, a: i32, b: u32) -> i32;
    #[link_name = "CanPlaceUnitFootprint"]
    fn can_place(def: u32, a: i32, cell: *const i16, b: i32) -> i32;
}
#[link(wasm_import_module = "services")]
extern "C" {
    #[link_name = "RandomInt"]
    fn random_int(range: i32) -> i32;
    #[link_name = "SimAlloc"]
    fn sim_alloc(size: i32) -> u32;
    #[link_name = "SimAllocTagged"]
    fn sim_alloc_tagged(tag: *const u8, size: i32) -> u32;
    #[link_name = "SimFree"]
    fn sim_free(p: u32);
    #[link_name = "Emit"]
    fn emit(effect: *const i32, size: i32);
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: i32, flags: i32, args: *const u32, count: i32);
}
extern "C" {
    fn sqrt(x: f64) -> f64;
}

#[no_mangle]
pub static mut g_game: u32 = 0;
#[no_mangle]
pub static mut g_simGlobals: u32 = 0;
#[no_mangle]
pub static mut g_extTdf: u32 = 0;
#[no_mangle]
pub static mut g_blockBase: u32 = 0;

/// Work area for the placement heap, the squad rebalance and large seen-unit lists; zero again at the end of every call.
static mut BUF: [u32; 3584] = [0; 3584];
const BUF_WORDS: usize = 3584;

/// A work buffer in the module's own memory (never `SimAlloc`): `BUF`, with the room it offers for a request.
/// A request over `BUF_WORDS` words gets `BUF_WORDS` (a limit the spec leaves open, section "Sizes of the work areas").
struct Work {
    p: *mut u32,
    cap: usize,
}

impl Work {
    fn new(want: usize) -> Work {
        Work { p: (&raw mut BUF) as *mut u32, cap: if want < BUF_WORDS { want } else { BUF_WORDS } }
    }

    /// Zeroes the `used` words the call wrote (never more than the room) and gives the buffer back.
    fn end(self, used: usize) {
        unsafe { write_bytes(self.p, 0, if used < self.cap { used } else { self.cap }) };
    }
}

static SINE: [i16; 512] = [0,101,201,302,402,502,603,703,803,903,1003,1102,1202,1301,1401,1499,1598,1697,1795,1893,1990,2088,2185,2282,2378,2474,2570,2665,2760,2854,2948,3042,3135,3228,3320,3411,3503,3593,3683,3773,3862,3950,4038,4125,4212,4297,4383,4467,4551,4634,4717,4799,4880,4960,5040,5119,5197,5274,5351,5427,5501,5575,5649,5721,5793,5863,5933,6002,6070,6137,6203,6268,6333,6396,6458,6519,6580,6639,6698,6755,6811,6867,6921,6974,7027,7078,7128,7177,7225,7272,7317,7362,7405,7448,7489,7529,7568,7606,7643,7679,7713,7746,7779,7809,7839,7868,7895,7921,7946,7970,7993,8014,8035,8054,8071,8088,8103,8117,8130,8142,8153,8162,8170,8177,8182,8186,8190,8191,8192,8191,8190,8186,8182,8177,8170,8162,8153,8142,8130,8117,8103,8088,8071,8054,8035,8014,7993,7970,7946,7921,7895,7868,7839,7809,7779,7746,7713,7679,7643,7606,7568,7529,7489,7448,7405,7362,7317,7272,7225,7177,7128,7078,7027,6974,6921,6867,6811,6755,6698,6639,6580,6519,6458,6396,6333,6268,6203,6137,6070,6002,5933,5863,5793,5721,5649,5575,5501,5427,5351,5274,5197,5119,5040,4960,4880,4799,4717,4634,4551,4467,4383,4297,4212,4125,4038,3950,3862,3773,3683,3593,3503,3411,3320,3228,3135,3042,2948,2854,2760,2665,2570,2474,2378,2282,2185,2088,1990,1893,1795,1697,1598,1499,1401,1301,1202,1102,1003,903,803,703,603,502,402,302,201,101,0,-101,-201,-302,-402,-502,-603,-703,-803,-903,-1003,-1102,-1202,-1301,-1401,-1499,-1598,-1697,-1795,-1893,-1990,-2088,-2185,-2282,-2378,-2474,-2570,-2665,-2760,-2854,-2948,-3042,-3135,-3228,-3320,-3411,-3503,-3593,-3683,-3773,-3862,-3950,-4038,-4125,-4212,-4297,-4383,-4467,-4551,-4634,-4717,-4799,-4880,-4960,-5040,-5119,-5197,-5274,-5351,-5427,-5501,-5575,-5649,-5721,-5793,-5863,-5933,-6002,-6070,-6137,-6203,-6268,-6333,-6396,-6458,-6519,-6580,-6639,-6698,-6755,-6811,-6867,-6921,-6974,-7027,-7078,-7128,-7177,-7225,-7272,-7317,-7362,-7405,-7448,-7489,-7529,-7568,-7606,-7643,-7679,-7713,-7746,-7779,-7809,-7839,-7868,-7895,-7921,-7946,-7970,-7993,-8014,-8035,-8054,-8071,-8088,-8103,-8117,-8130,-8142,-8153,-8162,-8170,-8177,-8182,-8186,-8190,-8191,-8192,-8191,-8190,-8186,-8182,-8177,-8170,-8162,-8153,-8142,-8130,-8117,-8103,-8088,-8071,-8054,-8035,-8014,-7993,-7970,-7946,-7921,-7895,-7868,-7839,-7809,-7779,-7746,-7713,-7679,-7643,-7606,-7568,-7529,-7489,-7448,-7405,-7362,-7317,-7272,-7225,-7177,-7128,-7078,-7027,-6974,-6921,-6867,-6811,-6755,-6698,-6639,-6580,-6519,-6458,-6396,-6333,-6268,-6203,-6137,-6070,-6002,-5933,-5863,-5793,-5721,-5649,-5575,-5501,-5427,-5351,-5274,-5197,-5119,-5040,-4960,-4880,-4799,-4717,-4634,-4551,-4467,-4383,-4297,-4212,-4125,-4038,-3950,-3862,-3773,-3683,-3593,-3503,-3411,-3320,-3228,-3135,-3042,-2948,-2854,-2760,-2665,-2570,-2474,-2378,-2282,-2185,-2088,-1990,-1893,-1795,-1697,-1598,-1499,-1401,-1301,-1202,-1102,-1003,-903,-803,-703,-603,-502,-402,-302,-201,-101];
static SQUADS_TAG: [u8; 7] = *b"SQUADS\0";

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

// ---------------------------------------------------------------------------------------------
// Layout of the block (layout.json)

const G_PLAYERS: u32 = 7011;
const G_BASEX: u32 = 82467;
const G_BASEY: u32 = 82471;
const G_MAPW: u32 = 82475;
const G_MAPH: u32 = 82479;
const G_WIDTH: u32 = 82483;
const G_HEIGHT: u32 = 82487;
const G_WINDMAX: u32 = 82527;
const G_FEATURES: u32 = 82543;
const G_MAPFLAGS: u32 = 82561;
const G_UPP: u32 = 82767;
const G_UNITS: u32 = 82775;
const G_UNITSEND: u32 = 82779;
const G_UDCOUNT: u32 = 82831;
const G_DEFS: u32 = 82843;
const G_WINDDEN: u32 = 229064;
const G_MAXUNITS: u32 = 229094;
const G_DIFF: u32 = 229102;
const G_TICKS: u32 = 232007;

const S_ENABLED: u32 = 0;
const S_PLAYERAI: u32 = 12;
const S_PLACESUM: u32 = 48148;

const PSTRIDE: u32 = 331;
const P_ACTIVE: u32 = 0;
const P_UNITSBEGIN: u32 = 103;
const P_UNITSEND: u32 = 107;
const P_TYPE: u32 = 115;
const P_AI: u32 = 116;
const P_GROUPS: u32 = 120;
const P_EXPLORED: u32 = 124;
const P_EXPLOREDW: u32 = 128;
const P_EXPLOREDH: u32 = 132;
const P_ENERGY: u32 = 140;
const P_EINCOME: u32 = 144;
const P_EUSAGE: u32 = 148;
const P_METAL: u32 = 152;
const P_MINCOME: u32 = 156;
const P_MUSAGE: u32 = 160;
const P_ECAP: u32 = 164;
const P_MCAP: u32 = 168;
const P_ALLIED: u32 = 264;
const P_UNITCOUNT: u32 = 324;
const P_INDEX: u32 = 326;

const USTRIDE: u32 = 280;
const U_MOTION: u32 = 0;
const U_WEAPONS: u32 = 4;
const U_LIST: u32 = 92;
const U_POS: u32 = 106;
const U_DEF: u32 = 146;
const U_PLAYER: u32 = 150;
const U_DEFIDX: u32 = 166;
const U_GROUP: u32 = 172;
const U_PLAYERIDX: u32 = 255;
const U_BUILDLEFT: u32 = 260;
const U_ACTFLAGS: u32 = 270;
const U_FLAGS: u32 = 272;

const F_SELECTABLE: u32 = 1 << 5;
const F_KILLPENDING: u32 = 1 << 14;
const F_BIT15: u32 = 1 << 15;
const F_ALIVE: u32 = 0x1000_0000;
const F_IMMOBILE: u32 = 0x2000_0000;
const F_ARMED: u32 = 0x8000_0000;

const DSTRIDE: u32 = 585;
const D_SIDE: u32 = 160;
const D_ORIGIN: u32 = 330;
const D_COUNT: u32 = 338;
const D_IDS: u32 = 342;
const D_ECOST: u32 = 390;
const D_MCOST: u32 = 394;
const D_MINWATER: u32 = 448;
const D_EMAKE: u32 = 450;
const D_EXTRACTS: u32 = 462;
const D_WIND: u32 = 466;
const D_WEAPONS: u32 = 494;
const D_RADAR: u32 = 516;
const D_SONAR: u32 = 518;
const D_MAKES: u32 = 557;
const D_MOBILE: u32 = 559;
const D_WCATS: u32 = 561;
const D_FLAGS1: u32 = 577;
const D_FLAGS2: u32 = 581;

const W_DAMAGE: u32 = 212;
const W_RANGE: u32 = 220;
const W_INDEX: u32 = 266;
const W_FLAGS: u32 = 273;

const O_FLAGS42: u32 = 66;

// PlayerAI
const A_OWNER: u32 = 0;
const A_INDEX: u32 = 4;
const A_CENTRE: u32 = 53;
const A_CELLS: u32 = 77;
const A_CENTER: u32 = 93;
const A_VEC65: u32 = 101;
const A_BUILDERS: u32 = 117;
const A_COUNTS: u32 = 125;
const A_VEC8D: u32 = 141;
const A_WEIGHTS: u32 = 157;
const A_VECAD: u32 = 173;
const A_VECBD: u32 = 189;
const A_VALUES: u32 = 205;
const A_LOCKED: u32 = 221;
const A_LASTTICK: u32 = 237;
const A_SPACING0: u32 = 241;
const A_OFFSET0: u32 = 245;
const A_MARGIN0: u32 = 249;
const A_SPACING1: u32 = 253;
const A_OFFSET1: u32 = 257;
const A_MARGIN1: u32 = 261;
const A_SEARCH: u32 = 265;

// SquadManager
const M_PLAYER: u32 = 0;
const M_INDEX: u32 = 4;
const M_COUNTDOWN: u32 = 5;
const M_NEXTACTION: u32 = 13;
const M_TIMERS: u32 = 17;
const M_CURSOR: u32 = 57;

// timers
const T_OWNER: u32 = 4;
const T_GROUP: u32 = 8;
const T_NEXT: u32 = 12;
const T_PLAYER: u32 = 16;

// Group (squad)
const Q_ID: u32 = 4;
const Q_ITEMS: u32 = 16;

// ---------------------------------------------------------------------------------------------
// Memory

#[inline(always)]
fn r32(a: u32) -> i32 {
    unsafe { read_unaligned(a as *const i32) }
}
#[inline(always)]
fn ru32(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u32) }
}
#[inline(always)]
fn w32(a: u32, v: i32) {
    unsafe { write_unaligned(a as *mut i32, v) }
}
#[inline(always)]
fn wu32(a: u32, v: u32) {
    unsafe { write_unaligned(a as *mut u32, v) }
}
#[inline(always)]
fn r16(a: u32) -> i32 {
    unsafe { read_unaligned(a as *const i16) as i32 }
}
#[inline(always)]
fn ru16(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u16) as u32 }
}
#[inline(always)]
fn w16(a: u32, v: i32) {
    unsafe { write_unaligned(a as *mut i16, v as i16) }
}
#[inline(always)]
fn ru8(a: u32) -> u32 {
    unsafe { *(a as *const u8) as u32 }
}
#[inline(always)]
fn r8s(a: u32) -> i32 {
    unsafe { *(a as *const i8) as i32 }
}
#[inline(always)]
fn w8(a: u32, v: i32) {
    unsafe { *(a as *mut u8) = v as u8 }
}
#[inline(always)]
fn rf(a: u32) -> f32 {
    f32::from_bits(ru32(a))
}

#[inline(always)]
fn bb() -> u32 {
    unsafe { read_volatile(&raw const g_blockBase) }
}
#[inline(always)]
fn gm() -> u32 {
    unsafe { read_volatile(&raw const g_game) }
}
#[inline(always)]
fn sg() -> u32 {
    unsafe { read_volatile(&raw const g_simGlobals) }
}
/// Block offset to address; 0 stays null.
#[inline(always)]
fn ad(off: u32) -> u32 {
    if off == 0 {
        0
    } else {
        off.wrapping_add(bb())
    }
}
/// Address to block offset; null stays 0.
#[inline(always)]
fn of(a: u32) -> u32 {
    if a == 0 {
        0
    } else {
        a.wrapping_sub(bb())
    }
}
#[inline(always)]
fn ticks() -> u32 {
    ru32(gm() + G_TICKS)
}
#[inline(always)]
fn pla(i: u32) -> u32 {
    gm() + G_PLAYERS + PSTRIDE * i
}
#[inline(always)]
fn defp(t: u32) -> u32 {
    ad(ru32(gm() + G_DEFS)).wrapping_add(DSTRIDE.wrapping_mul(t))
}
#[inline(always)]
fn rnd(n: i32) -> i32 {
    unsafe { random_int(n) }
}
#[inline(always)]
fn alloc(n: u32) -> u32 {
    unsafe { sim_alloc(n as i32) }
}
#[inline(always)]
fn free(a: u32) {
    unsafe { sim_free(a) }
}
/// The player's AI record (an address), null when none.
#[inline(always)]
fn pai(player: u32) -> u32 {
    ad(ru32(sg() + S_PLAYERAI + 4 * player))
}

// ---------------------------------------------------------------------------------------------
// Numbers

/// bx_ftol: truncate toward zero to 64 bits, keep the low 32; 0 for NaN, infinities and 2^63 or more.
#[inline(always)]
fn ftol(x: f64) -> i32 {
    if x > -9.223372036854775808e18 && x < 9.223372036854775808e18 {
        (x as i64) as i32
    } else {
        0
    }
}
#[inline(always)]
fn clamp_d(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}
#[inline(always)]
fn clamp_i(x: i32, lo: i32, hi: i32) -> i32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}
/// Fixed-point product.
#[inline(always)]
fn fmul(a: i32, b: i32) -> i32 {
    ((a as i64 * b as i64) >> 16) as i32
}
/// Fixed-point quotient.
#[inline(always)]
fn fdiv(a: i32, b: i32) -> i32 {
    if b == 0 {
        return 0;
    }
    (((a as i64) << 16) / b as i64) as i32
}
#[inline(always)]
fn len3(v: &[i32; 3]) -> i32 {
    let (a, b, c) = (v[0] as f64, v[1] as f64, v[2] as f64);
    ftol(unsafe { sqrt(a * a + b * b + c * c) })
}
#[inline(always)]
fn sin_s(a: i32, s: i32) -> i32 {
    let a = (a as u32) & 0xffff;
    let e = unsafe { *SINE.get_unchecked((((a + 32) >> 7) & 511) as usize) } as i64;
    ((e * s as i64 + 4096) >> 13) as i32
}
#[inline(always)]
fn cos_s(a: i32, s: i32) -> i32 {
    let a = (a as u32) & 0xffff;
    let e = unsafe { *SINE.get_unchecked((((a + 0x4020) >> 7) & 511) as usize) } as i64;
    ((e * s as i64 + 4096) >> 13) as i32
}
/// A direction of angle `a` and length `s`.
#[inline(always)]
fn dir(a: i32, s: i32) -> [i32; 3] {
    [sin_s(a, s).wrapping_neg(), 0, cos_s(a, s).wrapping_neg()]
}
#[inline(always)]
fn vsub(a: &[i32; 3], b: &[i32; 3]) -> [i32; 3] {
    [a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1]), a[2].wrapping_sub(b[2])]
}
#[inline(always)]
fn vadd(a: &[i32; 3], b: &[i32; 3]) -> [i32; 3] {
    [a[0].wrapping_add(b[0]), a[1].wrapping_add(b[1]), a[2].wrapping_add(b[2])]
}
#[inline(always)]
fn upos(u: u32) -> [i32; 3] {
    [r32(u + U_POS), r32(u + U_POS + 4), r32(u + U_POS + 8)]
}

// ---------------------------------------------------------------------------------------------
// Vectors (BlockVector: a pad word, then begin, end and capacity as block offsets)

#[inline(always)]
fn vbeg(v: u32) -> u32 {
    ad(ru32(v + 4))
}
#[inline(always)]
fn vlen(v: u32, es: u32) -> u32 {
    ru32(v + 8).wrapping_sub(ru32(v + 4)) / es
}
fn vpush(v: u32, es: u32, src: *const u8) {
    let b = ru32(v + 4);
    let e = ru32(v + 8);
    let c = ru32(v + 12);
    let mut e2 = e;
    if e == c {
        let n = (e - b) / es;
        let nn = n + if n > 1 { n } else { 1 };
        let na = alloc(es * nn);
        if b != 0 {
            unsafe { copy_nonoverlapping(ad(b) as *const u8, na as *mut u8, (e - b) as usize) };
            free(ad(b));
        }
        let nb = of(na);
        e2 = nb + (e - b);
        wu32(v + 4, nb);
        wu32(v + 12, nb + es * nn);
    }
    unsafe { copy_nonoverlapping(src, ad(e2) as *mut u8, es as usize) };
    wu32(v + 8, e2 + es);
}
/// Allocates `n` zeroed elements as a vector's storage.
fn vresize(v: u32, es: u32, n: u32) {
    let a = alloc(es * n);
    let b = of(a);
    wu32(v + 4, b);
    wu32(v + 8, b + es * n);
    wu32(v + 12, b + es * n);
}
fn vpush_u32(v: u32, x: u32) {
    vpush(v, 4, &x as *const u32 as *const u8);
}
/// Removes a unit by letting the last entry take its place.
fn vremove(v: u32, x: u32) {
    let b = ad(ru32(v + 4));
    let e = ru32(v + 8);
    if b == 0 {
        return;
    }
    let n = (e - ru32(v + 4)) / 4;
    let mut i = 0;
    while i < n {
        if ru32(b + 4 * i) == x {
            let last = ru32(b + 4 * (n - 1));
            wu32(b + 4 * i, last);
            wu32(v + 8, e - 4);
            return;
        }
        i += 1;
    }
}

// ---------------------------------------------------------------------------------------------
// Effects

#[inline(always)]
fn publish(p: &[i32]) {
    unsafe { emit(p.as_ptr(), (p.len() * 4) as i32) }
}
fn eff_set_states(unit: u32, movement: i32, firing: i32) {
    publish(&[246, of(unit) as i32, movement, firing]);
}
fn eff_clear(unit: u32, slot: i32) {
    publish(&[98, of(unit) as i32, slot]);
}
fn eff_add_order(unit: u32, kind: i32, queue: i32, target: u32, pos: Option<&[i32; 3]>, p0: i32, p1: i32) {
    let (has, p) = match pos {
        Some(p) => (1, *p),
        None => (0, [0; 3]),
    };
    publish(&[240, of(unit) as i32, kind, queue, of(target) as i32, has, p[0], p[1], p[2], p0, p1]);
}

// ---------------------------------------------------------------------------------------------
// Squads

/// Moves a unit between the squads of its player, as the squad move does.
fn squad_move(unit: u32, squad: i32) {
    let pl = ad(ru32(unit + U_PLAYER));
    let groups = ad(ru32(pl + P_GROUPS));
    let g = r32(unit + U_GROUP);
    if g != -1 && groups != 0 && (g as u32) < 10 {
        vremove(groups + 32 * g as u32 + Q_ITEMS, of(unit));
    }
    if squad != -1 && groups != 0 {
        vpush_u32(groups + 32 * squad as u32 + Q_ITEMS, of(unit));
    }
    w32(unit + U_GROUP, squad);
}

#[inline(always)]
fn squad_item(sq: u32, i: u32) -> u32 {
    ad(ru32(vbeg(sq + Q_ITEMS) + 4 * i))
}
#[inline(always)]
fn squad_len(sq: u32) -> u32 {
    vlen(sq + Q_ITEMS, 4)
}
/// The average position of a squad's units, none for an empty squad.
fn avg_pos(sq: u32) -> Option<[i32; 3]> {
    let n = squad_len(sq);
    if n == 0 {
        return None;
    }
    let mut s = [0i32; 3];
    let mut i = 0;
    while i < n {
        let u = squad_item(sq, i);
        let mut k = 0;
        while k < 3 {
            s[k] = s[k].wrapping_add(r32(u + U_POS + 4 * k as u32) >> 16);
            k += 1;
        }
        i += 1;
    }
    let n = n as i32;
    Some([(s[0] / n).wrapping_shl(16), (s[1] / n).wrapping_shl(16), (s[2] / n).wrapping_shl(16)])
}

/// The nearest enemy unit to a position, as an address; 0 for none.
fn nearest_enemy(pl: u32, pos: &[i32; 3]) -> u32 {
    let mut best: i64 = 0;
    let mut found = 0u32;
    let mut slot = 0u32;
    while slot < 10 {
        let p = pla(slot);
        let ty = ru8(p + P_TYPE);
        if r32(p + P_ACTIVE) != 0 && ty >= 1 && ty <= 3 && ru8(p + P_INDEX) != 10 && ru8(pl + P_ALLIED + slot) == 0 {
            let mut u = ad(ru32(p + P_UNITSBEGIN));
            let end = ad(ru32(p + P_UNITSEND));
            if u != 0 {
                while u <= end {
                    let f = ru32(u + U_FLAGS);
                    if f & F_ALIVE != 0 && f & 3 != 2 && f & F_BIT15 == 0 && ru8(u + U_ACTFLAGS) & 4 == 0 {
                        let dx = pos[0].wrapping_sub(r32(u + U_POS)) as i64;
                        let dz = pos[2].wrapping_sub(r32(u + U_POS + 8)) as i64;
                        let d = ((dx * dx) >> 32) + ((dz * dz) >> 32);
                        if found == 0 || d < best {
                            best = d;
                            found = u;
                        }
                    }
                    if u == end {
                        break;
                    }
                    u += USTRIDE;
                }
            }
        }
        slot += 1;
    }
    found
}

/// Gives each unit of a squad (by `Unit.group`, over the player's range) an order.
fn give(pl: u32, sq: u32, mode: i32, queue: i32, target: u32, pos: Option<&[i32; 3]>, p0: i32, p1: i32) {
    let id = r32(sq + Q_ID);
    let pp = match pos {
        Some(p) => p.as_ptr(),
        None => core::ptr::null(),
    };
    let mut u = ad(ru32(pl + P_UNITSBEGIN));
    let end = ad(ru32(pl + P_UNITSEND));
    if u == 0 {
        return;
    }
    while u <= end {
        if ru16(u + U_DEFIDX) != 0 && r32(u + U_GROUP) == id {
            let kind = unsafe { get_order_type(mode, u, target, pp) };
            eff_add_order(u, kind, queue, target, pos, p0, p1);
        }
        if u == end {
            break;
        }
        u += USTRIDE;
    }
}

/// One unit's order: the kind comes from `GetOrderType`.
fn order1(unit: u32, mode: i32, queue: i32, pos: &[i32; 3], p0: i32, p1: i32) {
    let kind = unsafe { get_order_type(mode, unit, 0, pos.as_ptr()) };
    eff_add_order(unit, kind, queue, 0, Some(pos), p0, p1);
}

// ---------------------------------------------------------------------------------------------
// Unit tables

fn unit_table_reset(a: u32) {
    let n = r32(gm() + G_UDCOUNT);
    let weights = vbeg(a + A_WEIGHTS);
    let counts = vbeg(a + A_COUNTS);
    let vad = vbeg(a + A_VECAD);
    let vbd = vbeg(a + A_VECBD);
    let values = vbeg(a + A_VALUES);
    let locked = vbeg(a + A_LOCKED);
    let mut t = 0u32;
    while (t as i32) < n {
        let d = defp(t);
        let mut w = 0;
        if ru8(d + D_MOBILE) == 0 {
            w += 40;
        }
        if ru32(d + D_IDS) != 0 {
            w += 20;
        }
        w8(weights + t, w);
        w16(counts + 2 * t, 0);
        w8(vad + t, 100);
        w32(vbd + 4 * t, 0);
        w32(values + 4 * t, -1);
        w32(locked + 4 * t, 0);
        t += 1;
    }
}

fn weapon_rating(d: u32) -> i32 {
    let mut r = if ru32(d + D_FLAGS2) & 0x10 != 0 { 11 } else { 1 };
    let mut k = 0;
    while k < 3 {
        let w = ad(ru32(d + D_WEAPONS + 4 * k));
        if w != 0 && ru8(w + W_INDEX) != 0 {
            r += (ru16(w + W_DAMAGE) as i32) / 40 + r32(w + W_RANGE) / 100 + 5;
        }
        k += 1;
    }
    if r > 100 {
        100
    } else if r < -100 {
        -100
    } else {
        r
    }
}

fn base_weights(a: u32, pl: u32) {
    let n = r32(gm() + G_UDCOUNT);
    if vlen(a + A_VEC8D, 1) == 0 {
        vresize(a + A_VEC8D, 1, n as u32);
    }
    if vlen(a + A_VEC65, 3) == 0 {
        vresize(a + A_VEC65, 3, n as u32);
    }
    let v8 = vbeg(a + A_VEC8D);
    let v65 = vbeg(a + A_VEC65);
    let cnt = vbeg(a + A_COUNTS);
    let g = gm();
    let unit_count = ru16(pl + P_UNITCOUNT);
    let half_upp = ru16(g + G_UPP) / 2;
    let mut t = 1u32;
    while (t as i32) < n {
        let d = defp(t);
        let ti = t as i32;
        let eu = unsafe { get_energy_use(ti) };
        unsafe {
            get_energy_use(ti);
            get_energy_use(ti);
            get_energy_use(ti);
        }
        let extracts = rf(d + D_EXTRACTS) != 0.0;
        let makes = ru8(d + D_MAKES) != 0;
        let mcost = rf(d + D_MCOST);
        let ecost = rf(d + D_ECOST);
        // the rating
        let mut r: i32 = 1;
        if extracts {
            r = 11;
        }
        if makes {
            r += 10;
        }
        if eu < 0.0 {
            r += 10;
        }
        r = ftol(r as f64 - (mcost as f64) * (-0.01f32 as f64));
        r = ftol(r as f64 - (ecost as f64) * (-0.002f32 as f64));
        r += weapon_rating(d) as i8 as i32;
        if r > 100 {
            r = 100;
        } else if r < -100 {
            r = -100;
        }
        w8(v8 + t, r);
        // b
        let mut m = (mcost as f64) * -0.02f64;
        if makes {
            m += 25.0;
        }
        m = (m as f32) as f64;
        if extracts {
            m += 100.0;
        }
        let b = ftol(clamp_d(m, 0.0, 100.0));
        // c
        let e32 = ecost * -0.0025f32;
        let e = (e32 as f64) - 5.0 * eu;
        let c = ftol(clamp_d(e, 0.0, 100.0));
        if e > 0.0 && e < 100.0 {
            unsafe {
                get_energy_use(ti);
                get_energy_use(ti);
            }
        }
        // a
        let counts = r16(cnt + 2 * t);
        let f1 = ru32(d + D_FLAGS1);
        let f2 = ru32(d + D_FLAGS2);
        let mut x: i32 = 1;
        if f2 & 0x10 != 0 {
            x = 21;
        }
        if f1 & 0x40 != 0 && counts < 3 {
            x += 30;
        }
        if eu < 0.0 {
            x += 50;
        }
        if extracts {
            x += 50;
        }
        if makes {
            x += 25;
        }
        if f1 & 0x800 != 0 {
            x += 40;
        }
        if r16(d + D_SONAR) != 0 {
            x += 15;
        }
        if r16(d + D_RADAR) != 0 {
            x += 5;
        }
        let em = rf(d + D_EMAKE);
        let em = if em < 0.0 {
            0.0
        } else if em > 30.0 {
            30.0
        } else {
            em
        };
        x = ftol(((x as f32) + em) as f64);
        if counts == 0 {
            x = x.wrapping_mul(4);
        } else if counts == 1 {
            x = x.wrapping_mul(2);
        }
        if r16(d + D_MINWATER) >= 0 {
            x = x.wrapping_mul(3);
        }
        if unit_count > half_upp {
            x = x.wrapping_add(r8s(v8 + t) / 2);
        }
        if f2 & 0x100 != 0
            || f1 & 0x100_0000 != 0
            || (rf(d + D_WIND) != 0.0 && r32(g + G_WINDMAX) < r32(g + G_WINDDEN) / 2)
        {
            x = 0;
        }
        if x > 100 {
            x = 100;
        }
        w8(v65 + 3 * t, x);
        w8(v65 + 3 * t + 1, b);
        w8(v65 + 3 * t + 2, c);
        t += 1;
    }
}

fn refresh_units(a: u32) {
    let g = gm();
    let owner = ad(ru32(a + A_OWNER));
    let n = r32(g + G_UDCOUNT);
    let counts = vbeg(a + A_COUNTS);
    let weights = vbeg(a + A_WEIGHTS);
    w32(a + A_BUILDERS, 0);
    let mut i = 0;
    while i < n as u32 {
        w16(counts + 2 * i, 0);
        i += 1;
    }
    let (mut w, mut x, mut y, mut z) = (0f32, 0f32, 0f32, 0f32);
    let mut u = ad(ru32(g + G_UNITS)).wrapping_add(USTRIDE);
    let end = ad(ru32(g + G_UNITSEND));
    while u <= end {
        let f = ru32(u + U_FLAGS);
        if f & F_ALIVE != 0 && f & F_KILLPENDING == 0 {
            let pidx = ru8(u + U_PLAYERIDX);
            if ru8(owner + P_ALLIED + pidx) != 0 && ad(ru32(u + U_PLAYER)) == owner && rf(u + U_BUILDLEFT) == 0.0 {
                let ty = ru16(u + U_DEFIDX);
                let ca = counts + 2 * ty;
                w16(ca, r16(ca) + 1);
                if ru32(ad(ru32(u + U_DEF)) + D_IDS) != 0 {
                    w32(a + A_BUILDERS, r32(a + A_BUILDERS) + 1);
                }
                let c = r8s(weights + ty) as f64;
                w = (w as f64 + c) as f32;
                x = (x as f64 + (r32(u + U_POS) as f64) * c * (1.0 / 65536.0)) as f32;
                y = (y as f64 + (r32(u + U_POS + 4) as f64) * c * (1.0 / 65536.0)) as f32;
                z = (z as f64 + (r32(u + U_POS + 8) as f64) * c * (1.0 / 65536.0)) as f32;
            }
        }
        if u == end {
            break;
        }
        u += USTRIDE;
    }
    if w != 0.0 {
        x /= w;
        y /= w;
        z /= w;
    }
    w32(a + A_CENTRE, ftol(x as f64 * 65536.0));
    w32(a + A_CENTRE + 4, ftol(y as f64 * 65536.0));
    w32(a + A_CENTRE + 8, ftol(z as f64 * 65536.0));
}

// ---------------------------------------------------------------------------------------------
// Building

fn build_rating(pl: u32, a: u32, ty: i32) -> i32 {
    let energy = rf(pl + P_ENERGY);
    let metal = rf(pl + P_METAL);
    if energy < 50.0 || metal < 25.0 {
        return 0;
    }
    let gt = unsafe { get_game_type() };
    if gt == 1 && ru32(defp(ty as u32) + D_FLAGS1) & 0x20 != 0 {
        return 0;
    }
    let t = ty as u32;
    let counts = r16(vbeg(a + A_COUNTS) + 2 * t);
    let values = r32(vbeg(a + A_VALUES) + 4 * t);
    if values != -1 && counts >= values {
        return 0;
    }
    let ecap = ftol(rf(pl + P_ECAP) as f64);
    let mcap = ftol(rf(pl + P_MCAP) as f64);
    let ecap = if ecap < 1000 { ecap } else { 1000 };
    let mcap = if mcap < 500 { mcap } else { 500 };
    let ev = ((ecap as f32) - energy) * 0.125f32;
    let mut e = if ev > 0.0 { ftol(ev as f64) } else { 0 };
    let mv = ((mcap as f32) - metal) * 0.25f32;
    let mut m = if mv > 0.0 { ftol(mv as f64) } else { 0 };
    let (ei, eu) = (rf(pl + P_EINCOME), rf(pl + P_EUSAGE));
    let (mi, mu) = (rf(pl + P_MINCOME), rf(pl + P_MUSAGE));
    if mi - mu < 1.0 {
        m += 20;
    }
    if ei - eu < 1.0 {
        e += 20;
    }
    if ei < 50.0 {
        e += 100;
    } else if ei < 200.0 {
        e += 10;
    }
    if mi < 3.0 {
        m += 100;
    } else if mi < 5.0 {
        m += 20;
    }
    m = clamp_i(m, 0, 100);
    e = clamp_i(e - m, 0, 100);
    let mut n = 100 - m - e;
    if n < 0 {
        n = 0;
    }
    let w = vbeg(a + A_VEC65) + 3 * t;
    let (wa, wb, wc) = (r8s(w), r8s(w + 1), r8s(w + 2));
    let vad = ru8(vbeg(a + A_VECAD) + t) as i32;
    let s = n.wrapping_mul(wa).wrapping_add(m.wrapping_mul(wb)).wrapping_add(e.wrapping_mul(wc));
    s.wrapping_mul(vad) / 10000
}

/// The unit type the unit's definition would build next, 0 for none.
fn build_choice(pl: u32, a: u32, unit: u32) -> i32 {
    let d = ad(ru32(unit + U_DEF));
    let count = r32(d + D_COUNT);
    let ids = ad(ru32(d + D_IDS));
    let mut chosen = 0i32;
    let mut total = 0i32;
    let mut i = 0;
    while i < count {
        let ty = ru16(ids + 2 * i as u32) as i32;
        let r = build_rating(pl, a, ty);
        if r > 0 {
            total = total.wrapping_add(r);
            if rnd(total) < r {
                chosen = ty;
            }
        }
        i += 1;
    }
    if chosen != 0 {
        let s1 = defp(chosen as u32) + D_SIDE;
        let s2 = d + D_SIDE;
        let mut k = 0;
        while k < 30 {
            let (c1, c2) = (ru8(s1 + k), ru8(s2 + k));
            if c1 != c2 {
                chosen = 0;
                break;
            }
            if c1 == 0 {
                break;
            }
            k += 1;
        }
    }
    chosen
}

#[inline(always)]
fn cell_of(v: i32, o: i32) -> i32 {
    ((v.wrapping_sub(o.wrapping_shl(19))).wrapping_add(0x80000) >> 20) as i16 as i32
}

/// Sifts `val` down from `hole` over `n` entries of the heap in BUF (two words per entry: the cell as a
/// Point16 word, then its key as the bits of a float), then back up.
unsafe fn heap_sift(h: *mut u32, hole: usize, n: usize, val: (u32, u32)) {
    let key = |i: usize| f32::from_bits(*h.add(2 * i + 1));
    let top = hole;
    let mut idx = hole;
    let mut k = 2 * idx + 2;
    while k < n {
        if key(k) < key(k - 1) {
            k -= 1;
        }
        *h.add(2 * idx) = *h.add(2 * k);
        *h.add(2 * idx + 1) = *h.add(2 * k + 1);
        idx = k;
        k = 2 * idx + 2;
    }
    if k == n {
        *h.add(2 * idx) = *h.add(2 * (n - 1));
        *h.add(2 * idx + 1) = *h.add(2 * (n - 1) + 1);
        idx = n - 1;
    }
    let vk = f32::from_bits(val.1);
    while idx > top {
        let p = (idx - 1) / 2;
        if key(p) < vk {
            *h.add(2 * idx) = *h.add(2 * p);
            *h.add(2 * idx + 1) = *h.add(2 * p + 1);
            idx = p;
        } else {
            break;
        }
    }
    *h.add(2 * idx) = val.0;
    *h.add(2 * idx + 1) = val.1;
}

/// The feature placement search: the cell found for the type near `pos`, within `range`.
fn feature_search(a: u32, def: u32, pos: &[i32; 3], range: i32) -> Option<[i16; 2]> {
    let cells = vbeg(a + A_CELLS);
    let count = vlen(a + A_CELLS, 8);
    if count == 0 {
        return None;
    }
    let fx = r16(def + D_ORIGIN);
    let fz = r16(def + D_ORIGIN + 2);
    let pcx = cell_of(pos[0], fx);
    let pcy = cell_of(pos[2], fz);
    let r2 = range.wrapping_mul(range);
    let w = Work::new(2 * count as usize);
    let h = w.p;
    let mut n = 0usize;
    let mut i = 0;
    while i < count {
        let cx = r16(cells + 8 * i);
        let cy = r16(cells + 8 * i + 2);
        let dx = cx.wrapping_sub(pcx);
        let dy = cy.wrapping_sub(pcy);
        let d = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
        if d <= r2 && 2 * n + 2 <= w.cap {
            unsafe {
                *h.add(2 * n) = ru32(cells + 8 * i);
                *h.add(2 * n + 1) = (-(d as f32)).to_bits();
            }
            n += 1;
        }
        i += 1;
    }
    let mut result = None;
    if n > 0 {
        unsafe {
            // build the heap
            let mut hole = n / 2 + 1;
            while hole > 0 {
                hole -= 1;
                let v = (*h.add(2 * hole), *h.add(2 * hole + 1));
                heap_sift(h, hole, n, v);
            }
            let mut best = 0i32;
            let mut first = 0i32;
            let mut have = false;
            let mut len = n;
            while len > 0 {
                let top = *h;
                // take the first entry; the last sifts down from the first over the rest
                let last = (*h.add(2 * (len - 1)), *h.add(2 * (len - 1) + 1));
                len -= 1;
                if len > 0 {
                    heap_sift(h, 0, len, last);
                }
                let cx = (top & 0xffff) as i16 as i32 - ((fx - 3) / 2);
                let cy = (top >> 16) as i16 as i32 - ((fz - 3) / 2);
                let dx = cx.wrapping_sub(pcx);
                let dy = cy.wrapping_sub(pcy);
                let d = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
                if have && d > first.wrapping_add(160) {
                    break;
                }
                let cell = [cx as i16, cy as i16];
                if can_build_at(def, cell.as_ptr(), 0, 0) != 0 {
                    let sum = r32(sg() + S_PLACESUM);
                    if sum > best {
                        best = sum;
                        result = Some(cell);
                        if !have {
                            have = true;
                            first = d;
                        }
                    }
                }
            }
        }
    }
    w.end(2 * n);
    result
}

/// The random placement search.
fn random_search(a: u32, def: u32, pos: &[i32; 3], range: i32) -> Option<[i16; 2]> {
    let mut params = [0i32; 40];
    unsafe { get_mission_params(params.as_mut_ptr()) };
    let surface = params[0];
    let fx = r16(def + D_ORIGIN);
    let fz = r16(def + D_ORIGIN + 2);
    let land = r16(def + D_MINWATER) < 0;
    let (sp, of_, mg) = if land {
        (a + A_SPACING0, a + A_OFFSET0, r32(a + A_MARGIN0))
    } else {
        (a + A_SPACING1, a + A_OFFSET1, r32(a + A_MARGIN1))
    };
    let (spx, spy) = (r16(sp), r16(sp + 2));
    let (ox, oy) = (r16(of_), r16(of_ + 2));
    let mut att = 0;
    while att < 30 {
        let dist = rnd(range).wrapping_shl(16);
        let ang = rnd(0x10000);
        let d = dir(ang, dist);
        let cand = vadd(pos, &d);
        let mut cx = cell_of(cand[0], fx);
        let mut cy = cell_of(cand[2], fz);
        let rx = rnd(spx - mg - fx);
        cx = ((cx / spx.max(1)) * spx + ox + rx) as i16 as i32;
        let ry = rnd(spy - mg - fz);
        cy = ((cy / spy.max(1)) * spy + oy + ry) as i16 as i32;
        let cell = [cx as i16, cy as i16];
        let ok = unsafe { can_place(def, 0, cell.as_ptr(), 1) };
        if ok != 0 {
            let lim = surface.wrapping_mul(fz).wrapping_mul(fx).wrapping_mul(2);
            if r32(sg() + S_PLACESUM) <= lim {
                return Some(cell);
            }
        }
        att += 1;
    }
    None
}

/// The build position search: a world position (x, z) for the type, or none.
fn find_build_pos(a: u32, start: &[i32; 3], ty: i32) -> Option<[i32; 2]> {
    let g = gm();
    let mut r = r32(a + A_SEARCH);
    let bx = r32(g + G_BASEX);
    let by = r32(g + G_BASEY);
    let maximum = if bx > by { bx } else { by };
    if r < maximum {
        r += 160;
        w32(a + A_SEARCH, r);
    }
    // move the start toward the centre by at most r << 16
    let centre = [r32(a + A_CENTRE), r32(a + A_CENTRE + 4), r32(a + A_CENTRE + 8)];
    let m = r.wrapping_shl(16);
    let d = vsub(&centre, start);
    let l = len3(&d);
    let from = if m >= l {
        centre
    } else {
        let s = fdiv(m, l);
        vadd(start, &[fmul(d[0], s), fmul(d[1], s), fmul(d[2], s)])
    };
    let def = defp(ty as u32);
    let mut params = [0i32; 40];
    unsafe { get_mission_params(params.as_mut_ptr()) };
    let surface = params[0];
    let cell = if rf(def + D_EXTRACTS) != 0.0 && surface < rnd(255) {
        feature_search(a, def, &from, r.wrapping_mul(4))
    } else {
        random_search(a, def, &from, r)
    };
    match cell {
        Some(c) => {
            let fx = r16(def + D_ORIGIN);
            let fz = r16(def + D_ORIGIN + 2);
            let x = (fx + 2 * c[0] as i32).wrapping_shl(19);
            let z = (fz + 2 * c[1] as i32).wrapping_shl(19);
            w32(a + A_SEARCH, 0);
            Some([x, z])
        }
        None => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Timers

fn run_build(pl: u32, a: u32, t: u32) {
    w32(t + T_NEXT, ticks().wrapping_add(30) as i32);
    let sq = ad(ru32(t + T_GROUP));
    let n = squad_len(sq);
    let mut i = 0;
    while i < n {
        let u = squad_item(sq, i);
        i += 1;
        if u == 0 {
            continue;
        }
        let f = ru32(u + U_FLAGS);
        if f & F_IMMOBILE == 0 || f & F_ALIVE == 0 || f & F_KILLPENDING != 0 {
            continue;
        }
        let d = ad(ru32(u + U_DEF));
        if ru8(d + D_MAKES) != 0 {
            let metal2 = rf(pl + P_METAL) * 2.0;
            if metal2 < rf(pl + P_ENERGY) {
                if rf(pl + P_EINCOME) - rf(pl + P_EUSAGE) > 0.0 {
                    if rnd(5) != 0 {
                        publish(&[245, of(u) as i32, 1, 1]);
                    }
                }
            } else {
                publish(&[245, of(u) as i32, 1, 0]);
            }
        } else if r32(d + D_COUNT) != 0 && ru32(u + U_LIST) == 0 {
            let ty = build_choice(pl, a, u);
            if ty != 0 {
                publish(&[241, of(u) as i32, ty, 1]);
                // SIM_EVENT_BUILD_QUEUE_SOUND: the unit's player and the change in the build count
                let args = [ru8(u + U_PLAYERIDX), 1];
                unsafe { record_sim_event(23, 0, args.as_ptr(), 2) };
            }
        }
    }
}

fn order_flagged(u: u32) -> bool {
    let o = ad(ru32(u + U_LIST));
    o != 0 && ru32(o + O_FLAGS42) & 0x8 != 0
}

fn run_scout(pl: u32, a: u32, m: u32, t: u32) {
    w32(t + T_NEXT, ticks().wrapping_add(90) as i32);
    let sq = ad(ru32(t + T_GROUP));
    let mut base = [r32(a + A_CENTRE), r32(a + A_CENTRE + 4), r32(a + A_CENTRE + 8)];
    let g = gm();
    let n = squad_len(sq);
    // pass 1: build
    let mut i = 0;
    while i < n {
        let u = squad_item(sq, i);
        i += 1;
        let d = ad(ru32(u + U_DEF));
        if r32(d + D_COUNT) == 0 {
            continue;
        }
        let capture = ru32(d + D_FLAGS2) & 0x1000 != 0;
        if capture && !(r32(a + A_BUILDERS) < 5 && ticks() >= ru32(m + M_NEXTACTION)) {
            continue;
        }
        if order_flagged(u) {
            continue;
        }
        let ty = build_choice(pl, a, u);
        if ty == 0 {
            continue;
        }
        let mut pos = [0i32; 3];
        let start = upos(u);
        let found = find_build_pos(a, &start, ty);
        if let Some(p) = found {
            pos[0] = p[0];
            pos[2] = p[1];
        }
        if capture {
            base[1] = pos[1];
        }
        if found.is_none() {
            continue;
        }
        if capture {
            let bound = ((r32(g + G_MAPW).wrapping_add(r32(g + G_MAPH))) / 3).wrapping_shl(16);
            if len3(&vsub(&pos, &base)) > bound {
                continue;
            }
        }
        order1(u, 14, 0, &pos, ty, 1);
    }
    // pass 2: movement
    let mut i = 0;
    while i < n {
        let u = squad_item(sq, i);
        i += 1;
        let d = ad(ru32(u + U_DEF));
        let capture = ru32(d + D_FLAGS2) & 0x1000 != 0;
        let list = ad(ru32(u + U_LIST));
        let idle = list == 0 || ru32(list + O_FLAGS42) & 0x4000 != 0;
        if !idle || (capture && r32(a + A_BUILDERS) < 5) {
            continue;
        }
        let up = upos(u);
        if capture {
            base[1] = up[1];
            let dv = vsub(&base, &up);
            let target = if len3(&dv) > 0x280_0000 {
                vadd(&base, &dir(rnd(0x10000), 0x280_0000))
            } else {
                vadd(&base, &dv)
            };
            order1(u, 2, 0, &target, 0, 0);
            order1(u, 9, 1, &base, 0, 0);
        } else {
            let mut target = base;
            let mut mv = vsub(&base, &up);
            let l = len3(&mv);
            if l < 0x140_0000 {
                if l < 0x10_0000 {
                    mv = dir(rnd(0x10000), 0x140_0000);
                } else {
                    let s = fdiv(0x140_0000, l);
                    mv = [fmul(mv[0], s), fmul(mv[1], s), fmul(mv[2], s)];
                }
                target = vadd(&up, &mv);
            }
            order1(u, 9, 0, &target, 0, 0);
        }
    }
}

fn run_escort(pl: u32, m: u32, t: u32) {
    w32(t + T_NEXT, ticks().wrapping_add(150) as i32);
    let sq = ad(ru32(t + T_GROUP));
    let other = r32(t + 20) as u32;
    if other >= 10 {
        return;
    }
    let ot = ad(ru32(m + M_TIMERS + 4 * other));
    if ot == 0 {
        return;
    }
    let osq = ad(ru32(ot + T_GROUP));
    if squad_len(sq) > 0 && squad_len(osq) > 0 {
        if let Some(p) = avg_pos(osq) {
            give(pl, sq, 2, 0, 0, Some(&p), 0, 0);
        }
    }
}

fn run_assault(pl: u32, m: u32, t: u32) {
    w32(t + T_NEXT, ticks().wrapping_add(300) as i32);
    let sq = ad(ru32(t + T_GROUP));
    let kind = r32(t + 32);
    let limit = r32(t + 28);
    let myid = r32(sq + Q_ID);
    // rebalance with the other timer
    if (kind as u32) < 10 {
        let ot = ad(ru32(m + M_TIMERS + 4 * kind as u32));
        if ot != 0 && ot != t {
            rebalance(sq, myid, ad(ru32(ot + T_GROUP)), limit);
        }
    }
    let n = squad_len(sq) as i32;
    if n == 0 {
        return;
    }
    if n <= r32(t + 20) || (r32(t + 36) == 0 && n < r32(t + 24)) {
        for slot in [5u32, 1, 4] {
            let ot = ad(ru32(m + M_TIMERS + 4 * slot));
            if ot == 0 {
                continue;
            }
            if let Some(p) = avg_pos(ad(ru32(ot + T_GROUP))) {
                w32(t + 36, 0);
                give(pl, sq, 2, 0, 0, Some(&p), 160, 0);
                return;
            }
        }
    }
    w32(t + 36, 1);
    if let Some(p) = avg_pos(sq) {
        let e = nearest_enemy(pl, &p);
        if e != 0 {
            give(pl, sq, 3, 0, e, None, 0, 0);
        }
    }
}

fn whole(u: u32, k: u32) -> i32 {
    r32(u + U_POS + 4 * k) >> 16
}

fn rebalance(sq: u32, myid: i32, osq: u32, limit: i32) {
    if squad_len(sq) == 0 && squad_len(osq) != 0 {
        let u = squad_item(osq, 0);
        squad_move(u, myid);
    }
    let mut n = squad_len(sq) as i32;
    if n == 0 {
        return;
    }
    let oid = r32(osq + Q_ID);
    let (mut sx, mut sz) = (0i32, 0i32);
    let mut i = 0;
    while i < n as u32 {
        let u = squad_item(sq, i);
        sx = sx.wrapping_add(whole(u, 0));
        sz = sz.wrapping_add(whole(u, 2));
        i += 1;
    }
    let mut cx = sx / n;
    let mut cz = sz / n;
    while n > 1 {
        let mut bi = 0u32;
        let mut bd = 0i32;
        let mut i = 0;
        while i < n as u32 {
            let u = squad_item(sq, i);
            let dx = whole(u, 0).wrapping_sub(cx);
            let dz = whole(u, 2).wrapping_sub(cz);
            let d = dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz));
            if i == 0 || d > bd {
                bd = d;
                bi = i;
            }
            i += 1;
        }
        if bd < limit.wrapping_mul(n) {
            break;
        }
        let u = squad_item(sq, bi);
        squad_move(u, oid);
        // the unit now at the moved unit's place in the vector
        let r = ad(ru32(vbeg(sq + Q_ITEMS) + 4 * bi));
        sx = sx.wrapping_sub(whole(r, 0));
        sz = sz.wrapping_sub(whole(r, 2));
        n = squad_len(sq) as i32;
        cx = sx / n;
        cz = sz / n;
    }
    let thr = limit.wrapping_mul(squad_len(sq) as i32);
    let on = squad_len(osq);
    let w = Work::new(on as usize);
    let buf = w.p;
    let mut cnt = 0usize;
    let mut i = 0;
    while i < on {
        let u = squad_item(osq, i);
        let dx = whole(u, 0).wrapping_sub(cx);
        let dz = whole(u, 2).wrapping_sub(cz);
        let d = dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz));
        if d < thr && cnt < w.cap {
            unsafe { *buf.add(cnt) = u };
            cnt += 1;
        }
        i += 1;
    }
    let mut k = 0;
    while k < cnt {
        let u = unsafe { *buf.add(k) };
        squad_move(u, myid);
        k += 1;
    }
    w.end(cnt);
}

fn run_squad_scout(pl: u32, a: u32, t: u32) {
    let g = gm();
    let nx = rnd(900);
    w32(t + T_NEXT, ticks().wrapping_add(nx as u32).wrapping_add(30) as i32);
    let sq = ad(ru32(t + T_GROUP));
    let base = [r32(a + A_CENTRE), r32(a + A_CENTRE + 4), r32(a + A_CENTRE + 8)];
    let bx = r32(g + G_BASEX);
    let by = r32(g + G_BASEY);
    if squad_len(sq) < 5 {
        if base[0] >> 16 == 0 && base[2] >> 16 == 0 {
            if let Some(p) = avg_pos(sq) {
                let e = nearest_enemy(pl, &p);
                if e == 0 {
                    return;
                }
                let ep = upos(e);
                give(pl, sq, 9, 1, 0, Some(&ep), 0, 0);
            }
            return;
        }
        let n = rnd(2) + 2;
        let w = bx / 8;
        let h = by / 8;
        let mut i = 0;
        while i < n {
            let mut dest = base;
            dest[0] = dest[0].wrapping_add((rnd(w) - w / 2).wrapping_shl(16));
            dest[2] = dest[2].wrapping_add((rnd(h) - h / 2).wrapping_shl(16));
            if i == 0 {
                give(pl, sq, 2, 0, 0, Some(&dest), 0, 0);
            } else {
                give(pl, sq, 9, 1, 0, Some(&dest), 0, 0);
            }
            i += 1;
        }
    } else {
        let mut dest = [0i32; 3];
        if rnd(2) != 0 {
            dest[0] = rnd(bx).wrapping_shl(16);
            dest[2] = if rnd(2) == 0 { (by - 1).wrapping_shl(16) } else { 0 };
        } else {
            dest[0] = if rnd(2) == 0 { (bx - 1).wrapping_shl(16) } else { 0 };
            dest[2] = rnd(by).wrapping_shl(16);
        }
        give(pl, sq, 9, 0, 0, Some(&dest), 0, 0);
    }
}

fn seen_rating(pl_idx: i32, a: u32, pos: &[i32; 3], radius: i32) -> i32 {
    let mut small = [0u32; 64];
    let cnt = unsafe { get_seen_units(pl_idx, pos.as_ptr(), radius, small.as_mut_ptr(), 64) };
    let v8 = vbeg(a + A_VEC8D);
    let mut sum = 0i32;
    if cnt > 64 {
        // a buffer of `cnt` entries: the work area, zeroed again before returning
        let w = Work::new(cnt as usize);
        let big = w.p;
        let want = w.cap as i32;
        let cnt2 = unsafe { get_seen_units(pl_idx, pos.as_ptr(), radius, big, want) };
        let n = if cnt2 < want { cnt2 } else { want };
        let mut i = 0;
        while i < n {
            let u = ad(unsafe { *big.add(i as usize) });
            sum = sum.wrapping_add(r8s(v8 + ru16(u + U_DEFIDX)));
            i += 1;
        }
        w.end(n as usize);
    } else {
        let mut i = 0;
        while i < cnt {
            let u = ad(small[i as usize]);
            sum = sum.wrapping_add(r8s(v8 + ru16(u + U_DEFIDX)));
            i += 1;
        }
    }
    sum
}

fn run_spatial(pl: u32, pl_idx: u32, a: u32, t: u32) {
    let nx = rnd(150);
    w32(t + T_NEXT, ticks().wrapping_add(nx as u32).wrapping_add(30) as i32);
    let sq = ad(ru32(t + T_GROUP));
    if squad_len(sq) == 0 {
        return;
    }
    let ld = |o: u32| [r32(t + o), r32(t + o + 4), r32(t + o + 8)];
    let st = |o: u32, v: &[i32; 3]| {
        w32(t + o, v[0]);
        w32(t + o + 4, v[1]);
        w32(t + o + 8, v[2]);
    };
    if rnd(10) == 0 {
        let best = ld(20);
        st(32, &best);
        let s = dir(rnd(0x10000), 0x140_0000);
        st(44, &s);
    }
    let probe = vadd(&ld(32), &ld(44));
    st(32, &probe);
    let g = gm();
    let visible = if ru16(g + G_MAPFLAGS) & 2 != 0 {
        let col = (probe[0] >> 16) / 32;
        let row = ((probe[2] >> 16).wrapping_sub((probe[1] >> 16) / 2)) / 32;
        let w = r32(pl + P_EXPLOREDW);
        let h = r32(pl + P_EXPLOREDH);
        if (col as u32) < (w as u32) && (row as u32) < (h as u32) {
            let ex = ad(ru32(pl + P_EXPLORED));
            ex != 0 && ru8(ex.wrapping_add((row.wrapping_mul(w)).wrapping_add(col) as u32)) != 0
        } else {
            false
        }
    } else {
        unsafe { is_point_visible(pl, probe.as_ptr()) != 0 }
    };
    if visible {
        let r = seen_rating(pl_idx as i32, a, &probe, 0xa0);
        let x = rnd(r);
        let y = rnd(r32(t + 56));
        if x > y {
            w32(t + 56, r);
            st(20, &probe);
        }
    }
    let best = ld(20);
    let n = squad_len(sq);
    let mut i = 0;
    while i < n {
        let u = squad_item(sq, i);
        i += 1;
        let d = ad(ru32(u + U_DEF));
        if ru32(d + D_FLAGS2) & 0x10 == 0 {
            continue;
        }
        if ru32(u + U_MOTION) != 0 || unsafe { weapon_can_reach(u, (u + U_POS) as *const i32, best.as_ptr(), 0) } != 0 {
            let kind = unsafe { get_order_type(3, u, 0, best.as_ptr()) };
            if kind != 0 {
                eff_add_order(u, kind, 0, 0, Some(&best), 0, 0);
            }
        }
    }
}

fn run_timer(slot: u32, t: u32, m: u32, pl: u32, a: u32) {
    let pl_idx = ru8(pl + P_INDEX);
    match slot {
        1 => run_build(pl, a, t),
        2 | 6 => run_assault(pl, m, t),
        3 | 7 => run_escort(pl, m, t),
        4 => run_scout(pl, a, m, t),
        8 => run_squad_scout(pl, a, t),
        9 => run_spatial(pl, pl_idx, a, t),
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------
// The cursor and assignment passes

fn assign_pass(pl: u32) {
    let mut u = ad(ru32(pl + P_UNITSBEGIN));
    let end = ad(ru32(pl + P_UNITSEND));
    if u == 0 {
        return;
    }
    while u <= end {
        let f = ru32(u + U_FLAGS);
        if f & F_SELECTABLE != 0 {
            let d = ad(ru32(u + U_DEF));
            let f1 = ru32(d + D_FLAGS1);
            let mv = if ru32(d + D_FLAGS2) & 0x1000 != 0 { 1 } else { 2 };
            eff_set_states(u, mv, 2);
            if r32(u + U_GROUP) == 0 {
                let sq = if f & F_IMMOBILE != 0 {
                    if f & F_ARMED != 0 {
                        5
                    } else {
                        1
                    }
                } else if f1 & 0x40 != 0 {
                    4
                } else if f1 & 0x800 != 0 {
                    8
                } else if r16(d + D_MINWATER) > 0 {
                    7
                } else if f & F_ARMED != 0 {
                    3
                } else {
                    -1
                };
                if sq != -1 {
                    squad_move(u, sq);
                }
            }
        }
        if u == end {
            break;
        }
        u += USTRIDE;
    }
}

fn cursor_pass(m: u32, pl: u32, force: bool) {
    let g = gm();
    let steps = ru16(g + G_MAXUNITS) / 30;
    let mut i = 0;
    while i <= steps {
        i += 1;
        let begin = ru32(pl + P_UNITSBEGIN);
        let end = ru32(pl + P_UNITSEND);
        let mut cur = ru32(m + M_CURSOR);
        if cur != 0 && cur != end {
            cur = cur.wrapping_add(USTRIDE);
        } else {
            cur = begin;
        }
        wu32(m + M_CURSOR, cur);
        if cur == 0 {
            continue;
        }
        let u = ad(cur);
        if ru16(u + U_DEFIDX) == 0 {
            continue;
        }
        let f = ru32(u + U_FLAGS);
        if rf(u + U_BUILDLEFT) != 0.0 || f & F_ARMED == 0 || (f >> 20) & 3 != 2 {
            continue;
        }
        let mut k = 0u32;
        while k < 3 {
            let slot = u + U_WEAPONS + 28 * k;
            let sf = ru8(slot + 27);
            let wd = ad(ru32(slot + 12));
            k += 1;
            let ki = (k - 1) as i32;
            if sf & 0x12 != 0x12 || wd == 0 {
                continue;
            }
            let wf = ru32(wd + W_FLAGS);
            if wf & 0x100 != 0 || (wf & (1 << 26) != 0 && !force) {
                continue;
            }
            let mut target = unsafe { get_weapon_target(u, ki) };
            if target != 0 {
                let own = ad(ru32(u + U_PLAYER));
                let d = ad(ru32(u + U_DEF));
                let set = ad(ru32(d + D_WCATS + 4 * (k - 1)));
                let tt = ru16(target + U_DEFIDX);
                if ru8(own + P_ALLIED + ru8(target + U_PLAYERIDX)) != 0
                    || (set != 0 && tt < 512 && (ru32(set + 4 * (tt / 32)) >> (tt % 32)) & 1 != 0)
                    || (ru8(target + U_ACTFLAGS) & 0x10 != 0 && wf & 0x80 != 0)
                {
                    target = 0;
                }
            }
            if target == 0 {
                if wf & (1 << 30) != 0 {
                    let pr = unsafe { find_projectile(u, ki) };
                    if pr != 0 {
                        publish(&[97, of(u) as i32, ki, r32(pr + 4), r32(pr + 8), r32(pr + 12)]);
                    } else {
                        eff_clear(u, ki);
                    }
                } else if (ru32(u + U_FLAGS) >> 20) & 3 == 2 {
                    let nt = unsafe { find_weapon_target(u, ki, 1) };
                    if nt != 0 {
                        publish(&[96, of(u) as i32, ki, of(nt) as i32]);
                    } else {
                        eff_clear(u, ki);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Slots

#[no_mangle]
pub extern "C" fn Apply(event: u32, size: i32) -> i32 {
    if size < 8 {
        return 0;
    }
    let kind = r32(event);
    let unit = ad(ru32(event + 4));
    match kind {
        224 => {
            if size < 16 || unit == 0 {
                return 0;
            }
            let d = ad(ru32(unit + U_DEF));
            let pl = ad(ru32(unit + U_PLAYER));
            if d != 0 && pl != 0 && ru32(d + D_FLAGS2) & 0x1000 != 0 && r32(pl + P_ACTIVE) != 0 && ru8(pl + P_TYPE) == 2 {
                let m = ad(ru32(pl + P_AI));
                if m != 0 {
                    let v = rnd(300);
                    wu32(m + M_NEXTACTION, (v as u32).wrapping_add(ticks()).wrapping_add(30));
                    publish(&[243, of(unit) as i32, 0]);
                }
            }
            1
        }
        226 => {
            if size < 12 || unit == 0 {
                return 0;
            }
            let sq = r32(event + 8);
            let pl = ad(ru32(unit + U_PLAYER));
            if sq < -1 || sq > 9 || pl == 0 || ru32(pl + P_GROUPS) == 0 {
                return 0;
            }
            squad_move(unit, sq);
            1
        }
        227 => {
            if size < 12 {
                return 0;
            }
            let bits = ru32(event + 8);
            if bits & !0xf != 0 {
                return 0;
            }
            let diff = r32(gm() + G_DIFF);
            let on = bits & 8 != 0
                || (diff == 0 && bits & 1 != 0)
                || (diff == 1 && bits & 2 != 0)
                || (diff == 2 && bits & 4 != 0);
            w32(sg() + S_ENABLED, on as i32);
            1
        }
        228 => {
            if size < 80 || r32(sg() + S_ENABLED) == 0 {
                return 0;
            }
            let scale = f32::from_bits(ru32(event + 8)) as f64;
            let fix = r32(event + 12);
            let n = r32(gm() + G_UDCOUNT);
            let mut p = 0;
            while p < 10 {
                let pp = pla(p);
                let a = pai(p);
                if ru32(pp + P_AI) != 0 && a != 0 {
                    let vad = vbeg(a + A_VECAD);
                    let vbd = vbeg(a + A_VECBD);
                    let mut t = 1;
                    while t < n {
                        if t < 512 && (ru32(event + 16 + 4 * (t as u32 / 32)) >> (t as u32 % 32)) & 1 != 0 {
                            if r32(vbd + 4 * t as u32) == 0 {
                                let v = ru8(vad + t as u32) as f64 * scale;
                                w8(vad + t as u32, clamp_i(ftol(v), 0, 100));
                                if fix != 0 {
                                    w32(vbd + 4 * t as u32, 1);
                                }
                            }
                        }
                        t += 1;
                    }
                }
                p += 1;
            }
            1
        }
        229 => {
            if size < 80 || r32(sg() + S_ENABLED) == 0 {
                return 0;
            }
            let limit = r32(event + 8);
            let fix = r32(event + 12);
            let n = r32(gm() + G_UDCOUNT);
            let mut p = 0;
            while p < 10 {
                let pp = pla(p);
                let a = pai(p);
                if r32(pp + P_ACTIVE) != 0 && ru8(pp + P_TYPE) == 2 && a != 0 {
                    let values = vbeg(a + A_VALUES);
                    let locked = vbeg(a + A_LOCKED);
                    let mut t = 1;
                    while t < n {
                        if t < 512 && (ru32(event + 16 + 4 * (t as u32 / 32)) >> (t as u32 % 32)) & 1 != 0 {
                            if r32(locked + 4 * t as u32) == 0 {
                                w32(values + 4 * t as u32, limit);
                                if fix != 0 {
                                    w32(locked + 4 * t as u32, 1);
                                }
                            }
                        }
                        t += 1;
                    }
                }
                p += 1;
            }
            1
        }
        230 => {
            let mut p = 0;
            while p < 10 {
                let pp = pla(p);
                let a = pai(p);
                if r32(pp + P_ACTIVE) != 0 && ru8(pp + P_TYPE) == 2 && a != 0 {
                    unit_table_reset(a);
                }
                p += 1;
            }
            1
        }
        _ => 0,
    }
}

// The manifest lists mission.GetNameSlot and ABI 9.1 wants every listed import and the table import present,
// though no slot calls it: a table entry that calls it keeps both.
fn names() {
    unsafe {
        read_volatile(&get_name_slot(1));
    }
}
static KEEP: [fn(); 1] = [names];

#[no_mangle]
pub extern "C" fn CreatePlayerAI(player: i32) {
    unsafe { read_volatile(&raw const KEEP) };
    if !(0..10).contains(&player) {
        return;
    }
    let g = gm();
    let a = alloc(269);
    wu32(sg() + S_PLAYERAI + 4 * player as u32, of(a));
    wu32(a + A_OWNER, of(pla(player as u32)));
    w8(a + A_INDEX, player);
    w16(a + A_CENTER, r32(g + G_WIDTH) / 2);
    w16(a + A_CENTER + 2, r32(g + G_HEIGHT) / 2);
    w32(a + A_MARGIN0, 3);
    let sx0 = rnd(10) + 11;
    let sy0 = rnd(3) + 11;
    let ox0 = rnd(sx0) - sx0 / 2;
    let oy0 = rnd(sy0) - sy0 / 2;
    w32(a + A_MARGIN1, 6);
    let sx1 = rnd(20) + 14;
    let sy1 = rnd(3) + 14;
    let ox1 = rnd(sx1) - sx1 / 2;
    let oy1 = rnd(sy1) - sy1 / 2;
    w16(a + A_SPACING0, sx0);
    w16(a + A_SPACING0 + 2, sy0);
    w16(a + A_OFFSET0, ox0);
    w16(a + A_OFFSET0 + 2, oy0);
    w16(a + A_SPACING1, sx1);
    w16(a + A_SPACING1 + 2, sy1);
    w16(a + A_OFFSET1, ox1);
    w16(a + A_OFFSET1 + 2, oy1);
    let n = r32(g + G_UDCOUNT) as u32;
    vresize(a + A_WEIGHTS, 1, n);
    vresize(a + A_COUNTS, 2, n);
    vresize(a + A_VEC65, 3, n);
    vresize(a + A_VECAD, 1, n);
    vresize(a + A_VECBD, 4, n);
    vresize(a + A_VALUES, 4, n);
    vresize(a + A_LOCKED, 4, n);
    unit_table_reset(a);
    base_weights(a, pla(player as u32));
}

#[no_mangle]
pub extern "C" fn DestroyPlayerAI(player: i32) {
    if !(0..10).contains(&player) {
        return;
    }
    let e = sg() + S_PLAYERAI + 4 * player as u32;
    let a = ad(ru32(e));
    if a != 0 {
        // the record's vectors go first, in the order the engine's destructor frees them
        for off in [A_LOCKED, A_VALUES, A_VECBD, A_VECAD, A_WEIGHTS, A_VEC8D, A_COUNTS, A_VEC65, A_CELLS] {
            // an empty vector still gets its SimFree, with a null offset
            free(vbeg(a + off));
        }
        free(a);
        wu32(e, 0);
    }
}

#[no_mangle]
pub extern "C" fn UpdatePlayerAI(player: i32) {
    let a = pai(player as u32);
    if a == 0 {
        return;
    }
    if ticks() >= ru32(a + A_LASTTICK).wrapping_add(30) {
        refresh_units(a);
        wu32(a + A_LASTTICK, ticks());
        if rnd(30) == 0 {
            base_weights(a, pla(player as u32));
        }
    }
}

#[no_mangle]
pub extern "C" fn RebuildFeatureCells(player: i32) {
    let g = gm();
    let a = pai(player as u32);
    if a == 0 {
        return;
    }
    wu32(a + A_CELLS + 8, ru32(a + A_CELLS + 4));
    let w = r32(g + G_WIDTH);
    let h = r32(g + G_HEIGHT);
    let feats = ad(ru32(g + G_FEATURES));
    let mut y = 0;
    while y < h {
        let row = unsafe { get_map_cell(0, y) };
        let mut x = 0;
        while x < w {
            let c = row + 13 * x as u32;
            let f = ru16(c + 8);
            if f < 0xfffb {
                let fp = feats + 256 * f;
                let metal = rf(fp + 240);
                if metal != 0.0 && ru16(fp + 254) & 0x200 != 0 {
                    let cell = [x as i16, y as i16];
                    let mut e = [0u8; 8];
                    e[0..2].copy_from_slice(&cell[0].to_le_bytes());
                    e[2..4].copy_from_slice(&cell[1].to_le_bytes());
                    e[4..8].copy_from_slice(&metal.to_bits().to_le_bytes());
                    vpush(a + A_CELLS, 8, e.as_ptr());
                }
            }
            x += 1;
        }
        y += 1;
    }
}

#[no_mangle]
pub extern "C" fn CreateSquads(player: u32) {
    let s = unsafe { sim_alloc_tagged(SQUADS_TAG.as_ptr(), 320) };
    wu32(player + P_GROUPS, of(s));
    let mut i = 0;
    while i < 10 {
        wu32(s + 32 * i, of(player));
        w32(s + 32 * i + Q_ID, i as i32);
        i += 1;
    }
}

#[no_mangle]
pub extern "C" fn FreeSquads(player: u32) {
    let s = ad(ru32(player + P_GROUPS));
    if s == 0 {
        return;
    }
    let mut i = 0;
    while i < 10 {
        let items = ru32(s + 32 * i + Q_ITEMS + 4);
        if items != 0 {
            free(ad(items));
        }
        i += 1;
    }
    free(s);
    wu32(player + P_GROUPS, 0);
}

#[no_mangle]
pub extern "C" fn UpdateSquads(player: i32) {
    let pl = pla(player as u32);
    let m = ad(ru32(pl + P_AI));
    if m == 0 {
        return;
    }
    if r32(pl + P_ACTIVE) != 0 && ru8(pl + P_TYPE) == 2 {
        let c = r32(m + M_COUNTDOWN) - 1;
        w32(m + M_COUNTDOWN, c);
        if c <= 0 {
            w32(m + M_COUNTDOWN, 30);
            assign_pass(pl);
        }
        let a = pai(player as u32);
        let mut slot = 0;
        while slot < 10 {
            let t = ad(ru32(m + M_TIMERS + 4 * slot));
            if t != 0 && (a != 0 || !matches!(slot, 1 | 4 | 8 | 9)) && ru32(t + T_NEXT) <= ticks() {
                run_timer(slot, t, m, pl, a);
            }
            slot += 1;
        }
        cursor_pass(m, pl, true);
    } else {
        cursor_pass(m, pl, false);
    }
}

#[no_mangle]
pub extern "C" fn CreateSquadManager(player: u32) {
    let g = gm();
    let idx = ru8(player + P_INDEX);
    let mgr = alloc(64);
    wu32(player + P_AI, of(mgr));
    wu32(mgr + M_PLAYER, of(player));
    w8(mgr + M_INDEX, idx as i32);
    w32(mgr + M_COUNTDOWN, 30);
    let groups = ad(ru32(player + P_GROUPS));
    let order: [(u32, u32); 9] = [(1, 20), (4, 20), (5, 20), (2, 40), (3, 24), (6, 40), (7, 24), (8, 20), (9, 60)];
    let mut i = 0;
    while i < 9 {
        let (slot, size) = order[i];
        let t = alloc(size);
        wu32(mgr + M_TIMERS + 4 * slot, of(t));
        // The class word of the timer's class, copied from the table that starts `load_data`.
        let cls: u32 = match slot {
            1 => 4,
            2 | 6 => 3,
            3 | 7 => 17,
            4 => 28,
            5 => 25,
            8 => 30,
            _ => 29,
        };
        wu32(t, ru32(0x1010_0000 + 4 * cls));
        wu32(t + T_OWNER, of(mgr));
        wu32(t + T_GROUP, if groups != 0 { of(groups) + 32 * slot } else { 0 });
        w32(t + T_PLAYER, idx as i32);
        match slot {
            2 | 6 => {
                w32(t + 20, 3);
                w32(t + 24, 6);
                w32(t + 28, if slot == 2 { 20000 } else { 50000 });
                w32(t + 32, if slot == 2 { 3 } else { 7 });
            }
            3 => w32(t + 20, 2),
            7 => w32(t + 20, 6),
            9 => {
                let x = ftol((r32(g + G_BASEX) / 2) as f64 * 65536.0);
                let z = ftol((r32(g + G_BASEY) / 2) as f64 * 65536.0);
                let mut k = 0;
                while k < 3 {
                    w32(t + 20 + 12 * k, x);
                    w32(t + 24 + 12 * k, 0);
                    w32(t + 28 + 12 * k, z);
                    k += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
}

#[no_mangle]
pub extern "C" fn FreeSquadManager(player: u32) {
    let mgr = ad(ru32(player + P_AI));
    if mgr == 0 {
        return;
    }
    let mut i = 0;
    while i < 10 {
        let t = ad(ru32(mgr + M_TIMERS + 4 * i));
        if t != 0 {
            free(t);
        }
        i += 1;
    }
    free(mgr);
    wu32(player + P_AI, 0);
}
