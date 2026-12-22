#![no_std]
#![allow(non_snake_case, non_upper_case_globals, clippy::too_many_arguments)]

use core::ptr::{read_unaligned, read_volatile, write_unaligned, write_volatile};

mod atof;
mod kmath;
mod load;
mod sine;
use sine::SIN;

// ---------------------------------------------------------------------------------------------
// Imports (the manifest entry, exactly)
// ---------------------------------------------------------------------------------------------

#[link(wasm_import_module = "features")]
extern "C" {
    #[link_name = "GetFootprintCentre"]
    fn features_footprint_centre(cell: u32, feature: u32, out: u32);
}
#[link(wasm_import_module = "los_radar")]
extern "C" {
    #[link_name = "GetMapCell"]
    fn lr_cell(x: i32, z: i32) -> u32;
    #[link_name = "GetMapCellAtPosition"]
    fn lr_cell_at(pos: u32) -> u32;
    #[link_name = "SoundHeardMask"]
    fn lr_sound_mask(at: u32) -> i32;
}
#[link(wasm_import_module = "map")]
extern "C" {
    #[link_name = "GetCellMeanHeight"]
    fn map_mean_height(pos: u32) -> i32;
    #[link_name = "GetGroundHeight"]
    fn map_ground_height(pos: u32) -> i32;
}
#[link(wasm_import_module = "mission")]
extern "C" {
    #[link_name = "GetMissionParams"]
    fn mission_params(out: u32);
}
#[link(wasm_import_module = "network")]
extern "C" {
    #[link_name = "SendUnitDamage"]
    fn net_unit_damage(source: u32, target: u32, amount: i32, kind: i32, extra: i32);
    #[link_name = "SendWeaponFire"]
    fn net_weapon_fire(unit: u32, slot: u32, target: u32, muzzle: u32, pos: u32);
    #[link_name = "SendWeaponFireAt"]
    fn net_weapon_fire_at(weapon: i32, pos: u32, vel: u32);
    #[link_name = "SendProjectileDetonated"]
    fn net_projectile_detonated(a: u32, b: u32);
    #[link_name = "SendScriptCallByName"]
    fn net_script_call(unit: u32, name: u32, n: i32, a: i32, b: i32, c: i32, d: i32) -> i32;
}
#[link(wasm_import_module = "scripts")]
extern "C" {
    #[link_name = "QueryScript"]
    fn script_query(script: u32, name: u32, a0: u32, a1: u32, a2: u32, a3: u32) -> i32;
    #[link_name = "GetPieceOffset"]
    fn script_piece_offset(unit: u32, piece: i32, out: u32);
    #[link_name = "GetPiecePosition"]
    fn script_piece_position(unit: u32, piece: i32, out: u32);
    #[link_name = "GetAimFromPosition"]
    fn script_aim_from(unit: u32, out: u32, weapon: i32);
}
#[link(wasm_import_module = "targeting")]
extern "C" {
    #[link_name = "GetWeaponTargetUnit"]
    fn tg_target_unit(unit: u32, weapon: i32) -> u32;
    #[link_name = "GetWeaponTargetPos"]
    fn tg_target_pos(unit: u32, out: u32, weapon: i32) -> i32;
}
#[link(wasm_import_module = "economy")]
extern "C" {
    #[link_name = "Spend"]
    fn econ_spend(rec: u32) -> i32;
}
#[link(wasm_import_module = "services")]
extern "C" {
    #[link_name = "RandomInt"]
    fn random_int(range: i32) -> i32;
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: i32, flags: i32, args: u32, count: i32);
    #[link_name = "GetGafFrame"]
    fn gaf_frame(table: u32, index: i32) -> u32;
    #[link_name = "InitGafSequence"]
    fn gaf_init(cursor: u32, anim: u32, index: i32);
    #[link_name = "StepGafSequence"]
    fn gaf_step(cursor: u32) -> i32;
    #[link_name = "Emit"]
    fn emit(effect: u32, size: i32);
}

// The compiler's own correctly rounded maths.
extern "C" {
    fn sqrt(x: f64) -> f64;
    fn atan2(y: f64, x: f64) -> f64;
}

// ---------------------------------------------------------------------------------------------
// Data words and the table anchor
// ---------------------------------------------------------------------------------------------

#[no_mangle]
pub static mut g_game: u32 = 0;
#[no_mangle]
pub static mut g_simGlobals: u32 = 0;
#[no_mangle]
pub static mut g_extTdf: u32 = 0;
#[no_mangle]
pub static mut g_blockBase: u32 = 0;

fn anchor() {}
// Keeps the table import and an element segment at the table base (ABI 9.1).
#[used]
static ANCHOR: [fn(); 1] = [anchor];
#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

// ---------------------------------------------------------------------------------------------
// Layout (layout.json). Offsets are from the start of the record.
// ---------------------------------------------------------------------------------------------

// Game
const G_PLAYERS: u32 = 7011;
const G_LOCAL_PLAYER: u32 = 10818;
const G_NETFLAGS: u32 = 10820;
const G_WEAPONS: u32 = 11507;
const G_PROJ_COUNT: u32 = 82419;
const G_PROJS: u32 = 82423;
const G_SPOTS: u32 = 82443;
const G_WIDTH: u32 = 82483;
const G_HEIGHT: u32 = 82487;
const G_FEATURE_COUNT: u32 = 82515;
const G_GRAVITY: u32 = 82531;
const G_FEATURES: u32 = 82543;
const G_SEA: u32 = 82559;
const G_CELLS: u32 = 82567;
const G_VALUE_142F3: u32 = 82675;
const G_TRACKED: u32 = 82679;
const G_TRACKED_POS: u32 = 82751;
const G_VALUE_1434B: u32 = 82763;
const G_POOL_COUNT: u32 = 82769;
const G_UNITS: u32 = 82775;
const G_SRC1: u32 = 83947;
const G_SRC2: u32 = 83951;
const G_SOURCES: u32 = 83959; // [6]; src3 is sources[0]
const G_DEBRIS_COUNT: u32 = 84251;
const G_DEBRIS: u32 = 84255;
const G_LISTS: u32 = 109455;
const G_SLOTS: u32 = 109471;
const G_WIND: u32 = 229068;
const G_UIFLAGS: u32 = 229167;
const G_TICKS: u32 = 232007;

// SimGlobals
const S_EXPLODED: u32 = 140;
const S_CACHE: u32 = 540;

// Unit
const U_MOTION: u32 = 0;
const U_WEAPONS: u32 = 4;
const U_HEADING: u32 = 102;
const U_PITCH: u32 = 104;
const U_POS: u32 = 106;
const U_DEF: u32 = 146;
const U_PLAYER: u32 = 150;
const U_SCRIPT: u32 = 154;
const U_STATE: u32 = 158;
const U_KILLS: u32 = 184;
const U_PLAYER_INDEX: u32 = 255;
const U_HEALTH: u32 = 264;
const U_ACTIVATE: u32 = 270;
const U_FLAGS: u32 = 272;
const U_SIZE: u32 = 280;

// UnitWeaponSlot (relative to the slot)
const SL_AIMCOB: u32 = 4;
const SL_WEAPON: u32 = 12;
const SL_MUZZLE: u32 = 16;
const SL_RELOAD: u32 = 20;
const SL_HEADING: u32 = 22;
const SL_PITCH: u32 = 24;
const SL_STOCK: u32 = 26;
const SL_FLAGS: u32 = 27;

// UnitDef
const D_NAME: u32 = 32;
const D_MIN_X: u32 = 350;
const D_MIN_Y: u32 = 354;
const D_MAX_X: u32 = 362;
const D_MAX_Y: u32 = 366;
const D_MAX_Y_HIGH: u32 = 368;
const D_DAMAGE_MOD: u32 = 426;
const D_WEAPONS: u32 = 494;
const D_MAX_HEALTH: u32 = 506;
const D_EXPLODE: u32 = 544;
const D_SELFD: u32 = 548;
const D_FLAGS1: u32 = 577;

// Player
const PL_SIZE: u32 = 331;
const PL_ACTIVE: u32 = 0;
const PL_INFO: u32 = 39;
const PL_TYPE: u32 = 115;
const PL_ENERGY: u32 = 140;
const PL_METAL: u32 = 152;
const PI_COLOR: u32 = 150;

// WeaponDef
const W_SIZE: u32 = 277;
const W_FIRE: u32 = 96;
const W_TABLE: u32 = 100;
const W_SPEED: u32 = 104;
const W_START_SPEED: u32 = 108;
const W_ACCEL: u32 = 112;
const W_EXPLOSION: u32 = 120;
const W_SPLASH: u32 = 124;
const W_ENERGY: u32 = 192;
const W_METAL: u32 = 196;
const W_PITCH: u32 = 200;
const W_SHAKE_MAG: u32 = 204;
const W_SHAKE_DUR: u32 = 208;
const W_DAMAGE: u32 = 212;
const W_AOE: u32 = 214;
const W_EDGE: u32 = 216;
const W_RANGE: u32 = 220;
const W_COVERAGE: u32 = 224;
const W_RELOAD: u32 = 228;
const W_LIFETIME: u32 = 230;
const W_TURN: u32 = 232;
const W_BURST: u32 = 234;
const W_BURST_RATE: u32 = 236;
const W_SPREAD: u32 = 238;
const W_DURATION: u32 = 240;
const W_LIFE_RAND: u32 = 242;
const W_SOUND: u32 = 244;
const W_SOUND_HIT: u32 = 246;
const W_SOUND_WATER: u32 = 248;
const W_SMOKE_RATE: u32 = 250;
const W_FLIGHT: u32 = 252;
const W_HOLD: u32 = 254;
const W_ACCURACY: u32 = 260;
const W_TOL: u32 = 262;
const W_PITCH_TOL: u32 = 264;
const W_FLAGS: u32 = 273;

const WF_LOS: u32 = 1 << 0;
const WF_BALLISTIC: u32 = 1 << 1;
const WF_BEAM: u32 = 1 << 3;
const WF_VLAUNCH: u32 = 1 << 4;
const WF_METEOR: u32 = 1 << 5;
const WF_PARALYZER: u32 = 1 << 7;
const WF_DROPPED: u32 = 1 << 8;
const WF_START_SMOKE: u32 = 1 << 9;
const WF_END_SMOKE: u32 = 1 << 10;
const WF_SOUND_TRIGGER: u32 = 1 << 11;
const WF_GUIDANCE: u32 = 1 << 12;
const WF_TRACKS: u32 = 1 << 13;
const WF_UNITS_ONLY: u32 = 1 << 14;
const WF_GROUND_BOUNCE: u32 = 1 << 15;
const WF_WATER: u32 = 1 << 16;
const WF_TO_AIR: u32 = 1 << 17;
const WF_SMOKE_TRAIL: u32 = 1 << 18;
const WF_TURRET: u32 = 1 << 19;
const WF_SELFPROP: u32 = 1 << 20;
const WF_PROPELLER: u32 = 1 << 21;
const WF_NO_EXPLODE: u32 = 1 << 22;
const WF_BURN_BLOW: u32 = 1 << 23;
const WF_TWO_PHASE: u32 = 1 << 24;
const WF_CRUISE: u32 = 1 << 25;
const WF_COMMAND_FIRE: u32 = 1 << 26;
const WF_NO_AUTO_RANGE: u32 = 1 << 27;
const WF_STOCKPILE: u32 = 1 << 28;
const WF_TARGETABLE: u32 = 1 << 29;
const WF_INTERCEPTOR: u32 = 1 << 30;

// Projectile
const P_SIZE: u32 = 107;
const P_TYPE: u32 = 0;
const P_POS: u32 = 4;
const P_START: u32 = 16;
const P_DIR: u32 = 28;
const P_TARGET: u32 = 40;
const P_BANK: u32 = 52;
const P_HEADING: u32 = 54;
const P_PITCH: u32 = 56;
const P_SPEED: u32 = 58;
const P_RANGE: u32 = 62;
const P_SPAWN: u32 = 66;
const P_TIME: u32 = 70;
const P_NEXT_SMOKE: u32 = 74;
const P_TARGET_UNIT: u32 = 78;
const P_ATTACKER: u32 = 82;
const P_INTERCEPT: u32 = 86;
const P_CELL_X: u32 = 90;
const P_CELL_Z: u32 = 92;
const P_RADIUS: u32 = 94;
const P_ACTIVE: u32 = 96;
const P_PIECE: u32 = 98;
const P_SPIN: u32 = 100;
const P_OWNER: u32 = 102;
const P_COMPACT: u32 = 103;
const P_FLAGS: u32 = 105;

// Debris
const DB_SIZE: u32 = 84;
const DB_OBJ: u32 = 0;
const DB_REF1: u32 = 4;
const DB_REF2: u32 = 16;
const DB_POS: u32 = 28;
const DB_SIZEV: u32 = 40;
const DB_VEL: u32 = 52;
const DB_SPIN: u32 = 64;
const DB_ANG: u32 = 76;
const DB_FLAGS: u32 = 82;

// Cell
const C_SIZE: u32 = 13;
const C_UNIT: u32 = 0;
const C_UNIT2: u32 = 2;
const C_HIGH: u32 = 5;
const C_LOW: u32 = 6;
const C_FEATURE: u32 = 8;
const C_SPOT: u32 = 10;
const C_OFF_Y: u32 = 10;
const C_OFF_X: u32 = 11;
const C_FLAGS: u32 = 12;

// Unit flag bits
const UF_ALIVE: u32 = 0x1000_0000;
const UF_KILL_PENDING: u32 = 0x4000;
const UF_IMMOBILE: u32 = 0x2000_0000;

// Effect and event kinds
const E_FEATURE_DAMAGE: i32 = 34;
const E_CLEAR: i32 = 98;
const E_ATTACKED: i32 = 272;
const E_HIT: i32 = 273;
const E_MARK_DAMAGED: i32 = 274;
const E_DAMAGE_RECORD: i32 = 275;
const E_HEALTH: i32 = 276;
const E_PARALYZE: i32 = 277;
const E_START_SCRIPT: i32 = 278;
const E_DETACH_PIECE: i32 = 279;
const E_SHOT_FIRED: i32 = 280;
const E_BUSY: i32 = 281;
const E_COMMAND_SHOT_FIRED: i32 = 282;
const E_OUT_OF_REACH: i32 = 283;

const SE_WEAPON_SMOKE: i32 = 9;
const SE_SCREEN_SHAKE: i32 = 11;
const SE_CD_ACTIVITY: i32 = 12;
const SE_BUILD_MENU_UPDATE: i32 = 16;
const SE_SMOKE: i32 = 27;
const SE_WHITE_SMOKE: i32 = 28;
const SE_SOUND_AT: i32 = 30;

type V3 = [i32; 3];

// ---------------------------------------------------------------------------------------------
// Memory access
// ---------------------------------------------------------------------------------------------

#[inline(always)]
fn gg() -> u32 {
    unsafe { read_volatile(&raw const g_game) }
}
#[inline(always)]
fn gs() -> u32 {
    unsafe { read_volatile(&raw const g_simGlobals) }
}
#[inline(always)]
fn gb() -> u32 {
    unsafe { read_volatile(&raw const g_blockBase) }
}
/// The class word table, at the load data base (ABI 7.1); `WeaponAimCobCb` is entry 48 of `layout.json`.
const CLASS_WORDS: u32 = 0x1010_0000;
const CLASS_AIM_CB: u32 = 48;
const MEM_LIMIT: u32 = 421_134_336 + 268_435_456;
#[inline(always)]
fn r32(a: u32) -> i32 {
    if a > MEM_LIMIT - 4 {
        return 0;
    }
    unsafe { read_unaligned(a as *const i32) }
}
#[inline(always)]
fn ru32(a: u32) -> u32 {
    r32(a) as u32
}
#[inline(always)]
fn r16(a: u32) -> i32 {
    if a > MEM_LIMIT - 2 {
        return 0;
    }
    unsafe { read_unaligned(a as *const i16) as i32 }
}
#[inline(always)]
fn r16u(a: u32) -> i32 {
    r16(a) & 0xffff
}
#[inline(always)]
fn r8(a: u32) -> i32 {
    if a > MEM_LIMIT - 1 {
        return 0;
    }
    unsafe { *(a as *const u8) as i32 }
}
#[inline(always)]
fn rf32(a: u32) -> f32 {
    f32::from_bits(r32(a) as u32)
}
/// A write may land in the state block (up to its ceiling, where the load data starts) or in the
/// module's own window (ABI 2.2), nowhere else.
#[inline(always)]
fn wok(a: u32, n: u32) -> bool {
    let end = a.wrapping_add(n);
    end >= a && ((a >= gb() && end <= CLASS_WORDS) || (a >= WIN_BASE && end <= WIN_BASE + WIN_SIZE))
}
const WIN_BASE: u32 = 360448;
const WIN_SIZE: u32 = 32768;
#[inline(always)]
fn w32(a: u32, v: i32) {
    if wok(a, 4) {
        unsafe { write_unaligned(a as *mut i32, v) }
    }
}
#[inline(always)]
fn w16(a: u32, v: i32) {
    if wok(a, 2) {
        unsafe { write_unaligned(a as *mut u16, v as u16) }
    }
}
#[inline(always)]
fn w8(a: u32, v: i32) {
    if wok(a, 1) {
        unsafe { *(a as *mut u8) = v as u8 }
    }
}
#[inline(always)]
fn copy(dst: u32, src: u32, n: u32) {
    if n < MEM_LIMIT && wok(dst, n) && src <= MEM_LIMIT - n {
        unsafe { core::ptr::copy(src as *const u8, dst as *mut u8, n as usize) }
    }
}
/// A block offset (a stored pointer) as an address.
#[inline(always)]
fn lin(off: i32) -> u32 {
    if off == 0 {
        0
    } else {
        gb().wrapping_add(off as u32)
    }
}
/// An address inside the block as a block offset.
#[inline(always)]
fn boff(addr: u32) -> i32 {
    if addr == 0 {
        0
    } else {
        addr.wrapping_sub(gb()) as i32
    }
}
#[inline(always)]
fn game(off: u32) -> u32 {
    gg() + off
}
#[inline(always)]
fn ticks() -> i32 {
    r32(game(G_TICKS))
}
#[inline(always)]
fn sea() -> i32 {
    r8(game(G_SEA))
}
#[inline(always)]
fn gravity() -> i32 {
    r32(game(G_GRAVITY))
}
#[inline(always)]
fn units_base() -> u32 {
    lin(r32(game(G_UNITS)))
}
#[inline(always)]
fn weapons_base() -> u32 {
    game(G_WEAPONS)
}
#[inline(always)]
fn proj_base() -> u32 {
    lin(r32(game(G_PROJS)))
}
#[inline(always)]
fn proj_at(i: i32) -> u32 {
    proj_base() + (i as u32).wrapping_mul(P_SIZE)
}
#[inline(always)]
fn debris_at(i: i32) -> u32 {
    game(G_DEBRIS) + (i as u32) * DB_SIZE
}
#[inline(always)]
fn whole(v: i32) -> i32 {
    v >> 16
}
#[inline(always)]
fn slot_of(u: u32, w: u32) -> u32 {
    u + U_WEAPONS + 28 * w
}
#[inline(always)]
fn unit_def(u: u32) -> u32 {
    lin(r32(u + U_DEF))
}
#[inline(always)]
fn unit_player(u: u32) -> u32 {
    lin(r32(u + U_PLAYER))
}
#[inline(always)]
fn wflags(wd: u32) -> u32 {
    ru32(wd + W_FLAGS)
}
#[inline(always)]
fn player_at(i: i32) -> u32 {
    game(G_PLAYERS) + (i as u32) * PL_SIZE
}
#[inline(always)]
fn netgame() -> bool {
    r8(game(G_NETFLAGS)) & 1 != 0
}
#[inline(always)]
fn udiv(a: u32, b: u32) -> u32 {
    if b == 0 {
        0
    } else {
        a / b
    }
}
#[inline(always)]
fn sdiv(a: i32, b: i32) -> i32 {
    if b == 0 {
        0
    } else {
        a.wrapping_div(b)
    }
}

// ---------------------------------------------------------------------------------------------
// Maths (runtime/vectors, "Rules")
// ---------------------------------------------------------------------------------------------

#[inline(always)]
fn sine(a: i32, s: i32) -> i32 {
    let e = SIN[(((a.wrapping_add(32)) >> 7) & 511) as usize] as i64;
    ((e * s as i64 + 4096) >> 13) as i32
}
#[inline(always)]
fn cosine(a: i32, s: i32) -> i32 {
    let e = SIN[(((a.wrapping_add(0x4020)) >> 7) & 511) as usize] as i64;
    ((e * s as i64 + 4096) >> 13) as i32
}
#[inline(always)]
fn fabs(x: f64) -> f64 {
    if x < 0.0 {
        -x
    } else {
        x
    }
}

/// The angle of the vector (x, z), 32768 to a half turn.
fn heading(x: i32, z: i32) -> i32 {
    if x == 0 && z == 0 {
        return 0;
    }
    let ax = fabs(x as f64);
    let v = unsafe { atan2(ax, z as f64) } * 10430.37835047;
    let r = if v >= 0.0 { (v + 0.5) as i64 } else { -((-v + 0.5) as i64) };
    // rounded to nearest; ties do not occur
    let r = r as i32;
    if x < 0 {
        r.wrapping_neg()
    } else {
        r
    }
}

fn hypot(x: f64, y: f64) -> f64 {
    kmath::hypot(x, y)
}
#[inline(always)]
fn distance(x: i32, y: i32) -> f64 {
    hypot(x as f64, y as f64)
}
fn len3(x: i32, y: i32, z: i32) -> f64 {
    let (x, y, z) = (x as f64, y as f64, z as f64);
    unsafe { sqrt(x * x + y * y + z * z) }
}

/// `truncate(base * scale)` of an int and a single, the product taken exactly.
fn scaled(base: i32, scale: f32) -> i32 {
    let bits = scale.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32;
    let frac = (bits & 0x7f_ffff) as i64;
    let (m, e) = if exp == 0 { (frac, -149) } else { (frac | 0x80_0000, exp - 150) };
    let m = if bits >> 31 != 0 { -m } else { m };
    let neg = (base < 0) != (m < 0);
    let p = (base as i64).unsigned_abs() * m.unsigned_abs();
    let r: u64 = if p == 0 {
        0
    } else if e >= 0 {
        if e >= p.leading_zeros() as i32 { return 0; }
        p << e
    } else if -e >= 64 {
        0
    } else {
        p >> -e
    };
    if r >= 1u64 << 63 { return 0; }
    (if neg { (r as i64).wrapping_neg() } else { r as i64 }) as i32
}

/// A double truncated toward zero to 64 bits, low 32 bits; 0 for NaN, infinity and 2^63 or more.
fn truncate(x: f64) -> i32 {
    if !(fabs(x) < 9.223372036854775807e18) {
        return 0;
    }
    (x as i64) as i32
}

/// The high 32 bits of the square of a 32-bit difference.
#[inline(always)]
fn sq_hi(d: i32) -> i32 {
    sq_hi64(d as i64)
}
#[inline(always)]
fn sq_hi64(d: i64) -> i32 {
    (d.wrapping_mul(d) >> 32) as i32
}
/// The summed high halves of the squared axis differences between the position at `a` and `c`.
fn sq_dist3(a: u32, c: &V3) -> i32 {
    sq_hi(r32(a).wrapping_sub(c[0]))
        .wrapping_add(sq_hi(r32(a + 4).wrapping_sub(c[1])))
        .wrapping_add(sq_hi(r32(a + 8).wrapping_sub(c[2])))
}
fn sq_dist(a: u32, b: u32) -> i32 {
    sq_hi(r32(a).wrapping_sub(r32(b))).wrapping_add(sq_hi(r32(a + 8).wrapping_sub(r32(b + 8))))
}

#[allow(clippy::approx_constant)] const PI: f64 = 3.14159265358979;

/// The launch angle rule: an angle in 1/65536 of a turn, or 0x8000 when there is none.
fn launch_angle(dx: i32, height: i32, dz: i32, speed: i32, angle: f64) -> i32 {
    let g = gravity() as f64;
    let horizontal = distance(dx, dz);
    let square = horizontal * horizontal;
    let gh = g * height as f64;
    let hs = (height as f64) * (height as f64);
    let ss = (speed as f64) * (speed as f64);
    let sum = hs + square;
    let disc = ((ss + 2.0 * gh) * ss + hs * (g * g)) * (square * square) - (square * square) * (g * g) * sum;
    if disc < 0.0 {
        return 0x8000;
    }
    let disc = unsafe { sqrt(disc) };
    let sq2 = (ss + gh) * square;
    let high = (disc + sq2) / (2.0 * sum);
    let low = (sq2 - disc) / (2.0 * sum);
    let sp = speed as f64;
    let hi_sol = if high > 0.0 { kmath::acos(unsafe { sqrt(high) } / sp) } else { PI / 2.0 };
    let lo_sol = if low > 0.0 { kmath::acos(unsafe { sqrt(low) } / sp) } else { PI / 2.0 };
    let used;
    if angle < hi_sol && hi_sol <= PI / 4.0 {
        used = hi_sol;
    } else if lo_sol > angle && lo_sol <= PI / 4.0 {
        used = lo_sol;
    } else {
        return 0x8000;
    }
    (truncate(used * 32768.0 / PI) as i16) as i32
}

// ---------------------------------------------------------------------------------------------
// Effects, sim events, sounds
// ---------------------------------------------------------------------------------------------

#[inline(always)]
fn emit_words<const N: usize>(w: [i32; N]) {
    unsafe { emit(w.as_ptr() as u32, (N * 4) as i32) }
}
#[inline(always)]
fn sim_event<const N: usize>(kind: i32, args: [i32; N]) {
    unsafe { record_sim_event(kind, 0, args.as_ptr() as u32, N as i32) }
}
fn sound_at(snd: i32, pos: &V3) {
    let mask = unsafe { lr_sound_mask(pos.as_ptr() as u32) };
    sim_event(SE_SOUND_AT, [snd, pos[0], pos[1], pos[2], mask]);
}
#[inline(always)]
fn rd3(a: u32) -> V3 {
    [r32(a), r32(a + 4), r32(a + 8)]
}
#[inline(always)]
fn wr3(a: u32, v: &V3) {
    w32(a, v[0]);
    w32(a + 4, v[1]);
    w32(a + 8, v[2]);
}
fn start_script(u: u32, script: i32, cb: i32, with_args: bool, args: &[i32]) {
    let mut e = [0i32; 11];
    e[0] = E_START_SCRIPT;
    e[1] = boff(u);
    e[2] = script;
    e[3] = cb;
    e[4] = 0;
    e[5] = with_args as i32;
    e[6] = args.len() as i32;
    let mut i = 0;
    while i < args.len() {
        e[7 + i] = args[i];
        i += 1;
    }
    emit_words(e);
}
fn mission_flags() -> (i32, i32) {
    let mut p = [0i32; 32];
    unsafe { mission_params(p.as_mut_ptr() as u32) };
    (p[5], p[6])
}

fn min_i(a: i32, b: i32) -> i32 {
    if a < b {
        a
    } else {
        b
    }
}
fn veteran(kills: i32) -> i32 {
    min_i(((kills as u32 & 0xffff) / 5) as i32, 5)
}

// ---------------------------------------------------------------------------------------------
// The weapon piece
// ---------------------------------------------------------------------------------------------

static NAME_QUERY: [&[u8; 15]; 3] = [b"QueryPrimary\0\0\0", b"QuerySecondary\0", b"QueryTertiary\0\0"];
static NAME_AIM: [&[u8; 13]; 3] = [b"AimPrimary\0\0\0", b"AimSecondary\0", b"AimTertiary\0\0"];

/// The piece the unit's slot `w` fires from.
fn query_piece(u: u32, w: u32) -> i32 {
    let mut piece: i32 = 0;
    unsafe {
        script_query(lin(r32(u + U_SCRIPT)), NAME_QUERY[w.min(2) as usize].as_ptr() as u32, &mut piece as *mut i32 as u32, 0, 0, 0);
    }
    piece
}
/// The weapon piece's position (u, w), the piece given or queried.
fn piece_pos(u: u32, w: u32, piece: Option<i32>) -> V3 {
    let p = match piece {
        Some(p) => p,
        None => query_piece(u, w),
    };
    let mut o: V3 = [0; 3];
    unsafe { script_piece_offset(u, p, o.as_mut_ptr() as u32) };
    let up = rd3(u + U_POS);
    [up[0].wrapping_add(o[0]), up[1].wrapping_add(o[1]), up[2].wrapping_add(o[2])]
}
fn aim_from(u: u32, w: u32) -> V3 {
    let mut a: V3 = [0; 3];
    unsafe { script_aim_from(u, a.as_mut_ptr() as u32, w as i32) };
    a
}
/// The first of the unit's three slots whose weapon is `wd` (3 when none).
fn slot_for(u: u32, wd: u32) -> u32 {
    let off = boff(wd);
    let mut w = 0;
    while w < 3 {
        if r32(slot_of(u, w) + SL_WEAPON) == off {
            return w;
        }
        w += 1;
    }
    3
}

// ---------------------------------------------------------------------------------------------
// The debris cache
// ---------------------------------------------------------------------------------------------

/// Releases the owner of the chunk at `chunk` (an address): the slot word it names, when it points at the body.
fn cache_release(chunk: u32) {
    let owner = r32(chunk);
    if owner != 0 {
        let slot = lin(owner);
        if r32(slot) == boff(chunk) + 8 {
            w32(slot, 0);
        }
    }
}

/// Allocates `need` bytes into the slot word at `slot` (an address). Returns whether it succeeded.
fn cache_alloc(slot: u32, need: i32) -> bool {
    let c = gs() + S_CACHE;
    if need <= 0 {
        w32(slot, 0);
        return false;
    }
    let size = need + 8;
    let held = r32(slot);
    if held != 0 {
        let hdr = lin(held) - 8;
        if r32(hdr + 4) >= size {
            return true;
        }
    }
    let cap = r32(c);
    if size > cap {
        w32(slot, 0);
        return false;
    }
    let first = lin(r32(c + 4));
    let next = lin(r32(c + 8));
    let end = first + cap as u32;
    let start;
    if next + size as u32 > end {
        let mut p = next;
        while p < end {
            cache_release(p);
            let s = r32(p + 4);
            if s <= 0 {
                break;
            }
            p += s as u32;
        }
        start = first;
    } else {
        start = next;
    }
    let mut total = 0i32;
    let mut p = start;
    while total < size {
        cache_release(p);
        let s = r32(p + 4);
        if s <= 0 {
            break;
        }
        total += s;
        p += s as u32;
    }
    let block_size;
    if total - size > 8 {
        let rest = start + size as u32;
        w32(rest, 0);
        w32(rest + 4, total - size);
        w32(c + 8, boff(rest));
        block_size = size;
    } else {
        let mut cur = start + total as u32;
        if cur >= end {
            cur = first;
        }
        w32(c + 8, boff(cur));
        block_size = total;
    }
    w32(start, boff(slot));
    w32(start + 4, block_size);
    w32(slot, boff(start) + 8);
    true
}

// ---------------------------------------------------------------------------------------------
// Explosion effects
// ---------------------------------------------------------------------------------------------

/// An explosion effect: (position, animation, index, flag).
fn explosion_effect(pos: &V3, anim: u32, index: i32, flag: i32) {
    let n = r32(game(G_DEBRIS_COUNT));
    if n >= 300 {
        return;
    }
    let d = debris_at(n);
    w32(game(G_DEBRIS_COUNT), n + 1);
    wr3(d + DB_POS, pos);
    w32(d + DB_OBJ, 0);
    unsafe {
        if anim != 0 {
            gaf_init(d + DB_REF1, anim, 0);
        } else {
            w32(d + DB_REF1 + 8, 0);
        }
        if index >= 0 {
            gaf_init(d + DB_REF2, ru32(game(G_LISTS) + 4 * index as u32), 0);
        } else {
            w32(d + DB_REF2 + 8, 0);
        }
    }
    if flag == 0 && whole(pos[1]) as i16 as i32 > sea() {
        sim_event(SE_SMOKE, [pos[0], pos[1], pos[2], 7, 15, 9]);
    }
}

// ---------------------------------------------------------------------------------------------
// The damage rule
// ---------------------------------------------------------------------------------------------

fn player_active_type(u: u32) -> (bool, i32) {
    let p = unit_player(u);
    (r32(p + PL_ACTIVE) != 0, r8(p + PL_TYPE))
}
fn player_plays(u: u32) -> bool {
    let (a, t) = player_active_type(u);
    a && (t == 1 || t == 2)
}

/// The application, given the amount after armour (as a 16-bit value) and the heading byte.
fn apply_damage(u: u32, att: u32, amt: i32, hb: i32, kind: i32) {
    if u == 0 {
        return;
    }
    let f = ru32(u + U_FLAGS);
    if f & UF_ALIVE == 0 || f & UF_KILL_PENDING != 0 {
        return;
    }
    let uo = boff(u);
    let ao = boff(att);
    let def = unit_def(u);
    let max_health = ru32(def + D_MAX_HEALTH);
    if kind == 10 {
        let sum = r16(u + U_HEALTH).wrapping_add(amt);
        let nh = if (sum as u32) < max_health { sum } else { max_health as i32 };
        emit_words([E_HEALTH, uo, nh, 0]);
        return;
    }
    hooks::damaged(u, att, amt, kind);
    emit_words([E_MARK_DAMAGED, uo]);
    if kind != 11 {
        emit_words([E_ATTACKED, uo, ao, amt]);
    }
    emit_words([E_DAMAGE_RECORD, uo, kind, ao]);
    if att != 0 {
        let lp = r8(game(G_LOCAL_PLAYER));
        let ap = r8(att + U_PLAYER_INDEX);
        let vp = r8(u + U_PLAYER_INDEX);
        if ap == lp || vp == lp {
            sim_event(SE_CD_ACTIVITY, [1, ap, vp]);
        }
    }
    if kind == 2 {
        let f2 = ru32(u + U_FLAGS);
        if f2 & UF_ALIVE != 0 && f2 & UF_KILL_PENDING == 0 && player_plays(u) && ru32(def + D_FLAGS1) & (1 << 26) == 0 {
            emit_words([E_PARALYZE, uo, amt]);
        }
        return;
    }
    let mut nh = (r16(u + U_HEALTH).wrapping_sub(amt)) as i16 as i32;
    if nh <= 0 {
        if player_plays(u) {
            emit_words([E_HEALTH, uo, nh, 1]);
            return;
        }
        nh = 0;
    }
    emit_words([E_HEALTH, uo, nh, 0]);
    if kind == 1 {
        let a = hb << 8;
        start_script(u, 9, 0, true, &[cosine(a, 400), sine(a, 400)]);
        let mut pct = udiv((nh as u32).wrapping_mul(100), max_health);
        if pct > 100 {
            pct = 100;
        }
        start_script(u, 10, 0, true, &[pct as i32]);
    }
}

/// The damage rule: armour, application and announcement.
fn damage_rule(u: u32, att: u32, amount: i32, kind: i32, dir: i32, announce: bool) {
    let mut a = amount;
    if kind != 10 {
        if r8(u + U_ACTIVATE) & 2 != 0 && a < 30000 {
            let m = r32(unit_def(u) + D_DAMAGE_MOD) as i64;
            a = ((m * a as i64) >> 16) as i32;
        }
        let k = hooks::armour_level(u, amount);
        a = (25 - k).wrapping_mul(a).wrapping_mul(4) / 100;
        a = hooks::damage_amount(u, att, amount, a, kind);
    }
    let hb = (dir >> 8) & 0xff;
    apply_damage(u, att, a as u16 as i32, hb, kind);
    if announce && kind != 11 {
        let p = unit_player(u);
        if r32(p + PL_ACTIVE) != 0 && r8(p + PL_TYPE) == 3 {
            unsafe { net_unit_damage(att, u, a, kind, hb) };
        }
    }
}

#[inline(always)]
fn inmem(a: u32, n: u32) -> bool {
    a >= 0x10000 && a < MEM_LIMIT && n < MEM_LIMIT - a
}

/// Case-insensitive comparison of two zero-terminated strings: -1, 0 or 1.
fn cmp_i(a: u32, b: u32, max: u32) -> i32 {
    let mut i = 0;
    while i < max {
        let mut x = r8(a + i);
        let mut y = r8(b + i);
        if x >= 65 && x <= 90 {
            x += 32;
        }
        if y >= 65 && y <= 90 {
            y += 32;
        }
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if x == 0 {
            return 0;
        }
        i += 1;
    }
    0
}

/// A weapon's damage to one unit: computes the amount, applies it by the damage rule, returns the amount
/// before the unit's own armour.
fn weapon_damage(wd: u32, pos: &V3, att: u32, unit: u32, scale: f32) -> i32 {
    let mut base = r16u(wd + W_DAMAGE);
    let table = lin(r32(wd + W_TABLE));
    if table != 0 {
        let first = gb().wrapping_add(ru32(table + 5));
        let last = gb().wrapping_add(ru32(table + 9));
        let mut n = last.wrapping_sub(first) / 8;
        if n > 65536 {
            n = 0;
        }
        let uname = unit_def(unit) + D_NAME;
        let mut i = 0;
        while i < n {
            let e = first + i * 8;
            let c = cmp_i(ru32(e), uname, 4096);
            if c == 0 {
                base = r32(e + 4);
                break;
            }
            if c > 0 {
                break;
            }
            i += 1;
        }
    }
    let mut amt = scaled(base, scale);
    if att != 0 {
        let a = hooks::damage_level(att, amt);
        amt = sdiv((a * 6 + 100).wrapping_mul(amt), 100);
    }
    let ui = r16u(game(G_UIFLAGS));
    if ui & 0x80 != 0 {
        amt = amt.wrapping_mul(2);
    }
    if ui & 0x100 != 0 {
        amt /= 2;
    }
    let kind = if wflags(wd) & WF_PARALYZER != 0 { 2 } else { 1 };
    let dir = heading(pos[0].wrapping_sub(r32(unit + U_POS)), pos[2].wrapping_sub(r32(unit + U_POS + 8)))
        .wrapping_sub(r16(unit + U_HEADING));
    damage_rule(unit, att, amt, kind, dir, true);
    amt
}

fn hit_effect(att: u32, enemy: i32, friendly: i32) {
    emit_words([E_HIT, boff(att), enemy, friendly]);
}

// ---------------------------------------------------------------------------------------------
// Projectiles: tracking, allocation, compaction, creation
// ---------------------------------------------------------------------------------------------

fn untrack(p: u32) {
    if r32(game(G_TRACKED)) == boff(p) {
        wr3(game(G_TRACKED_POS), &rd3(p + P_POS));
        let wd = lin(r32(p + P_TYPE));
        w16(game(G_VALUE_1434B), r16u(wd + W_HOLD));
        w32(game(G_TRACKED), 0);
    }
    w16(p + P_FLAGS, r16u(p + P_FLAGS) | 2);
}

fn is_dead(p: u32) -> bool {
    r16u(p + P_FLAGS) & 2 != 0
}

fn send_fire(u: u32, slot: u32, tu: u32, origin: &V3, pos: &V3) {
    // The points live on the module's stack for the call, which the host reads in place.
    let a: V3 = *origin;
    let b: V3 = *pos;
    unsafe { net_weapon_fire(u, slot, tu, core::ptr::addr_of!(a) as u32, core::ptr::addr_of!(b) as u32) };
    core::hint::black_box((&a, &b));
}

fn alloc_projectile() -> u32 {
    let n = r32(game(G_PROJ_COUNT));
    if n >= 300 {
        return 0;
    }
    let p = proj_at(n);
    w32(game(G_PROJ_COUNT), n + 1);
    w16(p + P_FLAGS, r16u(p + P_FLAGS) & !2);
    w32(p + P_TARGET_UNIT, 0);
    p
}

fn compact() {
    let n = r32(game(G_PROJ_COUNT)).min(300);
    let mut i = 0;
    while i < n {
        w16(proj_at(i) + P_COMPACT, i);
        i += 1;
    }
    let mut j = 0;
    i = 0;
    while i < n {
        let p = proj_at(i);
        if !is_dead(p) {
            if i != j {
                let q = proj_at(j);
                copy(q, p, P_SIZE);
                if r32(game(G_TRACKED)) == boff(p) {
                    w32(game(G_TRACKED), boff(q));
                }
            }
            j += 1;
        }
        i += 1;
    }
    // A moved entry (its compactIndex is no longer its index) that names a target is re-pointed at
    // the entry below the new count whose compactIndex is the target's old index.
    let mut f = 0;
    while f < j {
        let q = proj_at(f);
        let t = r32(q + P_INTERCEPT);
        if r16(q + P_COMPACT) != f && t != 0 {
            let old = (lin(t).wrapping_sub(proj_base()) / P_SIZE) as i32;
            let mut k = 0;
            while k < j {
                if r16(proj_at(k) + P_COMPACT) == old {
                    w32(q + P_INTERCEPT, boff(proj_at(k)));
                    break;
                }
                k += 1;
            }
        }
        f += 1;
    }
    w32(game(G_PROJ_COUNT), j);
}

/// The rule every projectile creation uses.
fn create_projectile(p: u32, wd: u32, pos: &V3, aim: Option<&V3>, tick: i32, unit: u32) {
    w32(p + P_TYPE, boff(wd));
    wr3(p + P_POS, pos);
    wr3(p + P_START, pos);
    if let Some(a) = aim {
        wr3(p + P_TARGET, a);
    }
    w32(p + P_SPAWN, tick);
    w16(p + P_FLAGS, r16u(p + P_FLAGS) & !(1 | 0x10 | 0x20));
    w16(p + P_ACTIVE, 0);
    w32(p + P_NEXT_SMOKE, ticks());
    w32(p + P_INTERCEPT, 0);
    w32(p + P_TARGET_UNIT, 0);
    if unit != 0 {
        w8(p + P_OWNER, r8(unit + U_PLAYER_INDEX));
        w32(p + P_ATTACKER, boff(unit));
        if ru32(unit + U_FLAGS) & UF_IMMOBILE != 0 && r32(game(G_VALUE_142F3)) == boff(unit) {
            w32(game(G_TRACKED), boff(p));
        }
        let w = slot_for(unit, wd);
        let piece = query_piece(unit, w);
        w16(p + P_PIECE, piece);
        emit_words([E_BUSY, boff(unit), ticks().wrapping_add(600)]);
    } else {
        w8(p + P_OWNER, 10);
        w32(p + P_ATTACKER, 0);
    }
    sound_at(r16u(wd + W_SOUND), pos);
}

/// The direction of a projectile from its heading and pitch.
fn set_direction(p: u32, speed: i32) {
    let pitch = r16(p + P_PITCH);
    let hd = r16u(p + P_HEADING);
    let h = cosine(pitch, speed);
    w32(p + P_DIR, sine(hd, h).wrapping_neg());
    w32(p + P_DIR + 4, sine(pitch, speed));
    w32(p + P_DIR + 8, cosine(hd, h).wrapping_neg());
}

// ---------------------------------------------------------------------------------------------
// Detonation and area damage
// ---------------------------------------------------------------------------------------------

fn weapon_index(wd: u32) -> i32 {
    (wd.wrapping_sub(weapons_base()) / W_SIZE) as i32
}

fn detonate(p: u32, hit: u32) {
    detonate_as(p, hit, p);
}

/// `detonate` with `proj` as the record the area damage announces (an event's record for events).
fn detonate_as(p: u32, hit: u32, proj: u32) {
    if let Some((wd, pos, owner, att)) = detonate_pre(p, hit) {
        area_damage(wd, &pos, owner, att, proj);
    }
}

/// A detonation up to its area damage, which it returns for the caller to run.
fn detonate_pre(p: u32, hit: u32) -> Option<(u32, V3, i32, u32)> {
    let wd = lin(r32(p + P_TYPE));
    let fl = wflags(wd);
    let cell = unsafe { lr_cell_at(p + P_POS) };
    let hostile = cell != 0 && r8(cell + C_HIGH) < sea();
    if fl & WF_NO_EXPLODE == 0 {
        untrack(p);
    }
    let (_, nosea) = mission_flags();
    if nosea != 0 && hostile && hit == 0 {
        untrack(p);
        return None;
    }
    let pos = rd3(p + P_POS);
    let mag = r32(wd + W_SHAKE_MAG);
    sim_event(SE_SCREEN_SHAKE, [mag, mag, r32(wd + W_SHAKE_DUR)]);
    if hostile && hit == 0 {
        sound_at(r16u(wd + W_SOUND_WATER), &pos);
        explosion_effect(&pos, ru32(wd + W_SPLASH), 0, 1);
    } else {
        sound_at(r16u(wd + W_SOUND_HIT), &pos);
        if fl & WF_END_SMOKE != 0 {
            sim_event(SE_WHITE_SMOKE, [pos[0], pos[1], pos[2], 9]);
        } else {
            explosion_effect(&pos, ru32(wd + W_EXPLOSION), 0, hostile as i32);
        }
    }
    let owner = r8(p + P_OWNER);
    let po = player_at(owner);
    if r32(po + PL_ACTIVE) != 0 && r8(po + PL_TYPE) == 3 {
        return None;
    }
    let att = lin(r32(p + P_ATTACKER));
    if r16u(wd + W_AOE) <= 16 && hit != 0 {
        let amt = weapon_damage(wd, &pos, att, hit, 1.0);
        if att != 0 {
            let a = amt & 0xffff;
            if owner != r8(hit + U_PLAYER_INDEX) {
                hit_effect(att, a, 0);
            } else {
                hit_effect(att, 0, a);
            }
        }
    } else {
        return Some((wd, pos, owner, att));
    }
    None
}

fn clampi(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// One level of an interceptor sweep: the weapon, its centre, the attacker, the damage totals, the
/// next projectile index, the count, the projectile being detonated and the one whose announcement is due.
const FRAME_WORDS: usize = 11;
/// Room for every chain of up to 300 levels (the contract); a `noExplode` chain can be deeper, and is cut here.
const FRAMES: usize = 304;
static mut FRAME: [u32; FRAMES * FRAME_WORDS] = [0; FRAMES * FRAME_WORDS];
/// The frames in use: a sweep started while another runs (re-entered across an import) starts above them.
static mut FRAME_TOP: usize = 0;

/// The area damage of a detonation, and the sweeps of the interceptor projectiles it detonates in
/// turn, depth first: the levels live in `FRAME`, which is all zero again when this returns.
fn area_damage(wd: u32, c: &V3, owner: i32, att: u32, proj: u32) {
    let frame = unsafe { &mut *core::ptr::addr_of_mut!(FRAME) };
    let base = unsafe { read_volatile(core::ptr::addr_of!(FRAME_TOP)) };
    let mut sp = base;
    let mut cur = Some((wd, *c, owner, att, proj));
    loop {
        if let Some((wd, c, owner, att, pj)) = cur.take() {
            let (enemy, friendly) = area_sweep(wd, &c, owner, att);
            if wflags(wd) & WF_INTERCEPTOR != 0 && sp < FRAMES {
                let f = &mut frame[sp * FRAME_WORDS..(sp + 1) * FRAME_WORDS];
                f[0] = wd;
                f[1] = c[0] as u32;
                f[2] = c[1] as u32;
                f[3] = c[2] as u32;
                f[4] = att;
                f[5] = enemy as u32;
                f[6] = friendly as u32;
                f[7] = 0;
                f[8] = r32(game(G_PROJ_COUNT)) as u32;
                f[9] = 0;
                f[10] = pj;
                sp += 1;
                unsafe { write_volatile(core::ptr::addr_of_mut!(FRAME_TOP), sp) };
            } else if att != 0 {
                hit_effect(att, enemy, friendly);
            }
        }
        if sp == base {
            return;
        }
        let f = &mut frame[(sp - 1) * FRAME_WORDS..sp * FRAME_WORDS];
        let (wd, att) = (f[0], f[4]);
        if f[9] != 0 {
            unsafe {
                net_projectile_detonated(att, f[9]);
                net_projectile_detonated(att, f[10]);
            }
            f[9] = 0;
        }
        let c = [f[1] as i32, f[2] as i32, f[3] as i32];
        let r2 = r16u(wd + W_AOE).wrapping_mul(r16u(wd + W_AOE));
        while f[7] < f[8] {
            let q = proj_at(f[7] as i32);
            f[7] += 1;
            if is_dead(q) || q == f[10] {
                continue;
            }
            let s = sq_dist3(q + P_POS, &c);
            if s < r2 {
                f[9] = q;
                cur = detonate_pre(q, 0).map(|(w, p, o, a)| (w, p, o, a, q));
                break;
            }
        }
        if f[9] == 0 {
            if att != 0 {
                hit_effect(att, f[5] as i32, f[6] as i32);
            }
            f.fill(0);
            sp -= 1;
            unsafe { write_volatile(core::ptr::addr_of_mut!(FRAME_TOP), sp) };
        }
    }
}

/// The cell sweep, apart so that its large frame is gone before an interceptor sweep nests.
#[inline(never)]
fn area_sweep(wd: u32, c: &V3, owner: i32, att: u32) -> (i32, i32) {
    let radius = (r16u(wd + W_AOE) as u32 / 2) as i32;
    let r = radius / 16 + 1;
    let width = r32(game(G_WIDTH));
    let height = r32(game(G_HEIGHT));
    let lo_x = (c[0] >> 16) as i16 as i32 / 16 - r;
    let lo_z = (c[2] >> 16) as i16 as i32 / 16 - r;
    let x0 = clampi(lo_x, 0, width);
    let x1 = clampi(lo_x + 2 * r, 0, width);
    let z0 = clampi(lo_z, 0, height);
    let z1 = clampi(lo_z + 2 * r, 0, height);
    let mut units = [0u32; 20];
    let mut nu = 0usize;
    let mut cells = [0u32; 64];
    let mut nc = 0usize;
    let mut enemy = 0i32;
    let mut friendly = 0i32;
    let fl = wflags(wd);
    let edge = rf32(wd + W_EDGE);
    let ub = units_base();
    let mut z = z0;
    while z < z1 {
        let cell0 = unsafe { lr_cell(x0, z) };
        if cell0 != 0 {
            let mut x = x0;
            while x < x1 {
                let cell = cell0 + (x - x0) as u32 * C_SIZE;
                let mut k = 0;
                while k < 2 {
                    let idx = r16u(cell + if k == 0 { C_UNIT } else { C_UNIT2 }) as u32;
                    k += 1;
                    if idx == 0 {
                        continue;
                    }
                    let ua = ub + idx * U_SIZE;
                    if ua == att {
                        continue;
                    }
                    let mut seen = false;
                    let mut i = 0;
                    while i < nu {
                        if units[i] == ua {
                            seen = true;
                            break;
                        }
                        i += 1;
                    }
                    if seen {
                        continue;
                    }
                    if nu < 20 {
                        units[nu] = ua;
                        nu += 1;
                    }
                    let def = unit_def(ua);
                    let up = ua + U_POS;
                    let mut d = [0i32; 3];
                    let mut a = 0;
                    while a < 3 {
                        let lo = r32(up + 4 * a).wrapping_add(r32(def + D_MIN_X + 4 * a));
                        let hi = r32(up + 4 * a).wrapping_add(r32(def + D_MAX_X + 4 * a));
                        d[a as usize] = if c[a as usize] < lo {
                            lo.wrapping_sub(c[a as usize])
                        } else if c[a as usize] > hi {
                            c[a as usize].wrapping_sub(hi)
                        } else {
                            0
                        };
                        a += 1;
                    }
                    let dist = ((truncate(len3(d[0], d[1], d[2])) >> 16) as i16) as i32;
                    if dist < radius {
                        let scale = if dist == 0 {
                            1.0f32
                        } else {
                            let t = dist as f64 / radius as f64 - 1.0;
                            ((1.0 - edge as f64) * (t * t) + edge as f64) as f32
                        };
                        let amt = weapon_damage(wd, c, att, ua, scale);
                        if owner == r8(ua + U_PLAYER_INDEX) {
                            friendly = friendly.wrapping_add(amt);
                        } else {
                            enemy = enemy.wrapping_add(amt);
                        }
                    }
                }
                if fl & WF_UNITS_ONLY == 0 {
                    let mut f = r16u(cell + C_FEATURE);
                    let mut origin = cell;
                    let (mut ox, mut oz) = (x, z);
                    let mut ok = true;
                    if f == 0xfffe {
                        ox = x - r8(cell + C_OFF_X);
                        oz = z - r8(cell + C_OFF_Y);
                        origin = unsafe { lr_cell(ox, oz) };
                        if origin == 0 {
                            ok = false;
                        } else {
                            f = r16u(origin + C_FEATURE);
                        }
                    }
                    if ok && f < 0xfffb && f < r32(game(G_FEATURE_COUNT)) {
                        let feature = lin(r32(game(G_FEATURES))) + f as u32 * 256;
                        let mut fc: V3 = [0; 3];
                        if r8(cell + C_FLAGS) & 1 != 0 {
                            let spot = lin(r32(game(G_SPOTS))) + r16u(cell + C_SPOT) as u32 * 48;
                            fc = rd3(spot + 8);
                        } else {
                            let pt: u32 = (x as u16 as u32) | ((z as u16 as u32) << 16);
                            unsafe { features_footprint_centre(&pt as *const u32 as u32, feature, fc.as_mut_ptr() as u32) };
                        }
                        let dist = ((truncate(len3(c[0].wrapping_sub(fc[0]), c[1].wrapping_sub(fc[1]), c[2].wrapping_sub(fc[2]))) >> 16) as i16) as i32;
                        if dist < radius {
                            let mut seen = false;
                            let mut i = 0;
                            while i < nc {
                                if cells[i] == origin {
                                    seen = true;
                                    break;
                                }
                                i += 1;
                            }
                            if !seen {
                                if nc < 64 {
                                    cells[nc] = origin;
                                    nc += 1;
                                }
                                emit_words([E_FEATURE_DAMAGE, ox, oz, weapon_index(wd)]);
                            }
                        }
                    }
                }
                x += 1;
            }
        }
        z += 1;
    }
    (enemy, friendly)
}

// ---------------------------------------------------------------------------------------------
// UpdateProjectiles
// ---------------------------------------------------------------------------------------------

/// The index of a cell address in the cell table.
fn cell_idx(cell: u32) -> i32 {
    (cell.wrapping_sub(lin(r32(game(G_CELLS)))) / C_SIZE) as i32
}

fn collide_unit(p: u32, ua: u32, lo_check: bool) -> bool {
    let def = unit_def(ua);
    let y = r32(p + P_POS + 4);
    let upy = r32(ua + U_POS + 4);
    let hi = r32(def + D_MAX_Y).wrapping_add(upy);
    let ok = if lo_check { y >= r32(def + D_MIN_Y).wrapping_add(upy) && y <= hi } else { y < hi };
    if r8(ua + U_PLAYER_INDEX) != r8(p + P_OWNER) && ok {
        detonate(p, ua);
        return true;
    }
    false
}

/// The collision rule.
fn collision(p: u32) {
    let wd = lin(r32(p + P_TYPE));
    let cell = unsafe { lr_cell_at(p + P_POS) };
    if cell == 0 {
        untrack(p);
        return;
    }
    let inter = r32(p + P_INTERCEPT);
    if inter != 0 {
        let q = lin(inter) + P_POS;
        let s = sq_dist3(p + P_POS, &[r32(q), r32(q + 4), r32(q + 8)]);
        let aoe = r16u(wd + W_AOE);
        if s < (aoe as i32).wrapping_mul(aoe as i32) {
            detonate(p, 0);
        }
    }
    let high = r8(cell + C_HIGH);
    let low = r8(cell + C_LOW);
    w16(p + P_RADIUS, (high + low) / 2);
    let ub = units_base();
    let u1 = r16u(cell + C_UNIT) as u32;
    if u1 != 0 && collide_unit(p, ub + u1 * U_SIZE, false) {
        return;
    }
    let u2 = r16u(cell + C_UNIT2) as u32;
    if u2 != 0 && collide_unit(p, ub + u2 * U_SIZE, true) {
        return;
    }
    let fl = wflags(wd);
    if fl & WF_UNITS_ONLY != 0 {
        return;
    }
    let ywhole = whole(r32(p + P_POS + 4)) as i16 as i32;
    let cx = (whole(r32(p + P_POS)) / 16) as i16 as i32;
    let cz = (whole(r32(p + P_POS + 8)) / 16) as i16 as i32;
    let mut f = r16u(cell + C_FEATURE);
    if f == 0xfffe {
        let idx = cell_idx(cell);
        let w = r32(game(G_WIDTH));
        let oi = idx - r8(cell + C_OFF_Y) * w - r8(cell + C_OFF_X);
        let o = lin(r32(game(G_CELLS))).wrapping_add((oi as u32).wrapping_mul(C_SIZE));
        f = r16u(o + C_FEATURE);
    }
    let mut feature = 0u32;
    if f < 0xfffb && f < r32(game(G_FEATURE_COUNT)) {
        feature = lin(r32(game(G_FEATURES))) + f as u32 * 256;
    }
    if feature != 0 {
        if r8(feature + 250) + low > ywhole {
            if r16(p + P_CELL_X) == cx && r16(p + P_CELL_Z) == cz {
                feature = 0;
            } else {
                w16(p + P_CELL_X, cx);
                w16(p + P_CELL_Z, cz);
            }
        } else {
            feature = 0;
        }
    }
    if feature != 0 {
        detonate(p, 0);
        return;
    }
    if low > ywhole {
        if fl & WF_GROUND_BOUNCE != 0 {
            let dy = r32(p + P_DIR + 4);
            w32(p + P_DIR + 4, (dy >> 2).wrapping_neg());
        } else {
            detonate(p, 0);
        }
        return;
    }
    if fl & (1 << 16) != 0 || ywhole >= sea() {
        return;
    }
    let (_, nosea) = mission_flags();
    if nosea != 0 {
        return;
    }
    detonate(p, 0);
}

/// A projectile's aim point.
fn aim_point(p: u32, wd: u32) -> V3 {
    if wflags(wd) & WF_CRUISE != 0 {
        let pos = rd3(p + P_POS);
        let t = rd3(p + P_TARGET);
        let len = ((truncate(len3(pos[0].wrapping_sub(t[0]), pos[1].wrapping_sub(t[1]), pos[2].wrapping_sub(t[2]))) >> 16) as i16) as i32;
        let mut s = t;
        if len > 0x400 {
            s[1] = 0x2bc << 16;
        } else {
            let g = unsafe { map_ground_height(p + P_TARGET) };
            let m = if g > sea() { g } else { sea() };
            s[1] = m << 16;
        }
        wr3(p + P_START, &s);
        return s;
    }
    let inter = r32(p + P_INTERCEPT);
    if inter != 0 {
        return rd3(lin(inter) + P_POS);
    }
    let tu = lin(r32(p + P_TARGET_UNIT));
    if tu != 0 && ru32(tu + U_FLAGS) & UF_ALIVE != 0 {
        return rd3(tu + U_POS);
    }
    rd3(p + P_TARGET)
}

/// Turns a projectile toward a point; 0 when the turn fails.
fn turn_toward(p: u32, wd: u32, a: &V3) -> i32 {
    let dx = r32(p + P_POS).wrapping_sub(a[0]);
    let dy = r32(p + P_POS + 4).wrapping_sub(a[1]);
    let dz = r32(p + P_POS + 8).wrapping_sub(a[2]);
    let th = heading(dx, dz);
    let tp = heading((whole(dy)).wrapping_neg(), whole(truncate(distance(dx, dz))) as i16 as i32);
    let rate = r16u(wd + W_TURN);
    let burn = wflags(wd) & WF_BURN_BLOW != 0;
    let cur_h = r16u(p + P_HEADING);
    let dh = (th.wrapping_sub(cur_h)) as i16 as i32;
    if dh.abs() > 27000 && burn {
        return 0;
    }
    let nh = if dh.abs() < rate {
        th
    } else if dh > 0 {
        cur_h + rate
    } else {
        cur_h - rate
    };
    let cur_p = r16(p + P_PITCH);
    let dp = (tp.wrapping_sub(cur_p)) as i16 as i32;
    if dp.abs() > 27000 && burn {
        return 0;
    }
    let np = if dp.abs() < rate {
        tp
    } else if dp > 0 {
        cur_p + rate
    } else {
        cur_p - rate
    };
    w16(p + P_HEADING, nh);
    w16(p + P_PITCH, np);
    1
}

fn add3(a: u32, d: u32) {
    w32(a, r32(a).wrapping_add(r32(d)));
    w32(a + 4, r32(a + 4).wrapping_add(r32(d + 4)));
    w32(a + 8, r32(a + 8).wrapping_add(r32(d + 8)));
}

fn move_ballistic(p: u32) {
    add3(p + P_POS, p + P_DIR);
    add3(p + P_POS, game(G_WIND));
    w32(p + P_DIR + 4, r32(p + P_DIR + 4).wrapping_sub(gravity()));
    collision(p);
}

fn white_smoke(p: u32) {
    sim_event(SE_WHITE_SMOKE, [r32(p + P_POS), r32(p + P_POS + 4), r32(p + P_POS + 8), 9]);
}

#[no_mangle]
pub extern "C" fn UpdateProjectiles() {
    let count = r32(game(G_PROJ_COUNT)).min(300);
    let tick = ticks();
    let mut i = 0;
    while i < count {
        let p = proj_at(i);
        i += 1;
        let wd = lin(r32(p + P_TYPE));
        let fl = wflags(wd);
        let y0 = whole(r32(p + P_POS + 4)) as i16 as i32;
        if r16(p + P_ACTIVE) != 0 {
            let rate = r16u(wd + W_BURST_RATE);
            if tick >= r32(p + P_SPAWN).wrapping_add(rate) {
                let active = r16(p + P_ACTIVE);
                if rate >= 5 || active & 1 != 0 {
                    let att = lin(r32(p + P_ATTACKER));
                    let w = slot_for(att, wd);
                    let np = piece_pos(att, w, Some(r16u(p + P_PIECE)));
                    wr3(p + P_POS, &np);
                }
                w16(p + P_ACTIVE, r16(p + P_ACTIVE).wrapping_sub(1));
                w32(p + P_SPAWN, r32(p + P_SPAWN).wrapping_add(rate));
                let q = alloc_projectile();
                if q != 0 {
                    copy(q, p, P_SIZE);
                    w32(q + P_SPAWN, tick);
                    w16(q + P_ACTIVE, 0);
                    let lifetime = r16u(wd + W_LIFETIME);
                    let mut time = if lifetime != 0 {
                        tick.wrapping_add(lifetime)
                    } else {
                        (udiv(ru32(p + P_RANGE).wrapping_add(0x100000), ru32(p + P_SPEED)) as i32).wrapping_add(tick)
                    };
                    let lr = r16u(wd + W_LIFE_RAND);
                    if lr != 0 {
                        time = time.wrapping_add(unsafe { random_int(lr) } - (lr >> 1));
                    }
                    w32(q + P_TIME, time);
                    if fl & WF_SOUND_TRIGGER != 0 {
                        sound_at(r16u(wd + W_SOUND), &rd3(p + P_POS));
                    }
                    let spread = r16u(wd + W_SPREAD);
                    if spread != 0 {
                        let draw = unsafe { random_int(spread) };
                        let ang = draw + (r16u(p + P_HEADING) - spread / 2);
                        let pitch = r16(p + P_PITCH);
                        let sc = cosine(pitch, r32(p + P_SPEED));
                        w32(p + P_DIR, sine(ang, sc).wrapping_neg());
                        w32(p + P_DIR + 8, cosine(ang, sc).wrapping_neg());
                    }
                }
                if r16(p + P_ACTIVE) == 0 {
                    untrack(p);
                }
            }
            continue;
        }
        if fl & WF_PROPELLER != 0 {
            w16(p + P_SPIN, r16(p + P_SPIN) + 0x400);
        }
        let time = r32(p + P_TIME);
        if fl & WF_SELFPROP != 0 {
            if time > tick {
                if fl & WF_WATER != 0 && whole(r32(p + P_POS + 4)) as i16 as i32 >= sea() && !hooks::leaves_water(p, wd) {
                    w32(p + P_DIR + 4, r32(p + P_DIR + 4).wrapping_sub(gravity()));
                    w16(p + P_PITCH, 0);
                } else {
                    let tspeed = r32(wd + W_SPEED);
                    let mut sp = r32(p + P_SPEED);
                    if sp < tspeed {
                        sp = sp.wrapping_add(r32(wd + W_ACCEL));
                        if sp > tspeed {
                            sp = tspeed;
                        }
                    }
                    w32(p + P_SPEED, sp);
                    let state = (r16u(p + P_FLAGS) >> 4) & 3;
                    let seek = if fl & WF_TWO_PHASE != 0 { state > 0 } else { fl & WF_GUIDANCE != 0 };
                    if seek {
                        let a = aim_point(p, wd);
                        if turn_toward(p, wd, &a) == 0 {
                            detonate(p, 0);
                        } else {
                            set_direction(p, sp);
                        }
                    } else {
                        set_direction(p, sp);
                    }
                }
            } else if fl & WF_BURN_BLOW != 0 {
                detonate(p, 0);
                continue_step(p, wd, fl, y0, tick);
                continue;
            } else {
                w32(p + P_DIR + 4, r32(p + P_DIR + 4).wrapping_sub(gravity()));
                if fl & WF_TWO_PHASE != 0 && (r16u(p + P_FLAGS) >> 4) & 3 == 0 {
                    w32(p + P_TIME, tick.wrapping_add(r16u(wd + W_FLIGHT)));
                    w16(p + P_FLAGS, r16u(p + P_FLAGS).wrapping_add(0x10));
                    if fl & WF_TRACKS == 0 {
                        w32(p + P_INTERCEPT, 0);
                        w32(p + P_TARGET_UNIT, 0);
                    }
                }
            }
            add3(p + P_POS, p + P_DIR);
            collision(p);
        } else if fl & WF_LOS != 0 {
            if time > tick {
                add3(p + P_POS, p + P_DIR);
                if fl & WF_BEAM != 0 {
                    if r16u(p + P_FLAGS) & 1 != 0 {
                        add3(p + P_START, p + P_DIR);
                    }
                    if tick > r32(p + P_SPAWN).wrapping_add(r16u(wd + W_DURATION)) {
                        w16(p + P_FLAGS, r16u(p + P_FLAGS) | 1);
                    }
                }
                collision(p);
            } else {
                untrack(p);
            }
        } else if fl & WF_BALLISTIC != 0 {
            if r16u(wd + W_LIFETIME) != 0 {
                if time > tick {
                    move_ballistic(p);
                } else if fl & WF_BURN_BLOW != 0 {
                    detonate(p, 0);
                } else {
                    white_smoke(p);
                    untrack(p);
                }
            } else {
                move_ballistic(p);
            }
        } else if fl & WF_DROPPED != 0 {
            move_ballistic(p);
        } else if fl & WF_METEOR != 0 {
            add3(p + P_POS, p + P_DIR);
            w16(p + P_BANK, r16(p + P_BANK) + (((r32(p + P_DIR) >> 16) as i16 as i32) << 8));
            w16(p + P_PITCH, r16(p + P_PITCH) + (((r32(p + P_DIR + 8) >> 16) as i16 as i32) << 8));
            collision(p);
        }
        continue_step(p, wd, fl, y0, tick);
    }
    compact();
}

/// What follows the step of an entry that is not dead.
fn continue_step(p: u32, wd: u32, fl: u32, y0: i32, tick: i32) {
    if is_dead(p) {
        return;
    }
    if fl & WF_SMOKE_TRAIL != 0 && r32(p + P_TIME) > tick && r32(p + P_NEXT_SMOKE) < tick {
        white_smoke(p);
        w32(p + P_NEXT_SMOKE, r32(p + P_NEXT_SMOKE).wrapping_add(r16u(wd + W_SMOKE_RATE)));
    }
    let y1 = whole(r32(p + P_POS + 4)) as i16 as i32;
    if y0 > sea() && y1 <= sea() {
        let cell = unsafe { lr_cell_at(p + P_POS) };
        if cell != 0 && r8(cell + C_HIGH) < sea() {
            let (_, nosea) = mission_flags();
            if nosea == 0 {
                explosion_effect(&rd3(p + P_POS), ru32(wd + W_SPLASH), 0, 1);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// UpdateExplosions
// ---------------------------------------------------------------------------------------------

fn lava_source(lava: i32) -> u32 {
    ru32(game(if lava != 0 { G_SRC2 } else { G_SRC1 }))
}

/// An exploded piece's update; 0 when it is finished.
fn update_exploded(ep: u32) -> i32 {
    let t = r32(ep + 32);
    w32(ep + 32, t.wrapping_sub(1));
    if t == 0 {
        return 0;
    }
    let rec = lin(r32(ep + 44));
    let pos = rec + 22;
    let bits = ru32(ep + 40);
    let y = r32(pos + 4);
    if y <= sea() << 16 {
        if bits & 16 != 0 {
            let (lava, nosea) = mission_flags();
            if nosea == 0 {
                explosion_effect(&rd3(pos), lava_source(lava), -1, 1);
            }
        }
        return 0;
    }
    let limit = unsafe { map_mean_height(pos) } << 16;
    let vy = r32(ep + 24);
    if vy.wrapping_add(y) <= limit {
        let nvy = (vy >> 1).wrapping_neg();
        w32(ep + 24, nvy);
        w32(ep + 20, r32(ep + 20) >> 1);
        w32(ep + 28, r32(ep + 28) >> 1);
        if nvy < 0x20000 {
            if bits & 16 != 0 {
                explosion_effect(&rd3(pos), ru32(game(G_SOURCES)), 0, 0);
            }
            return 0;
        }
    }
    w32(pos, r32(pos).wrapping_add(r32(ep + 20)));
    w32(pos + 4, r32(pos + 4).wrapping_add(r32(ep + 24)));
    w32(pos + 8, r32(pos + 8).wrapping_add(r32(ep + 28)));
    // the record's angles (16-bit), at 16, 18 and 20
    w16(rec + 16, r16(rec + 16).wrapping_add(r32(ep + 12)));
    w16(rec + 18, r16(rec + 18).wrapping_add(r32(ep + 16)));
    w16(rec + 20, r16(rec + 20).wrapping_add(r32(ep + 8)));
    if bits & 8 != 0 {
        w32(ep + 24, r32(ep + 24).wrapping_sub(gravity()));
    }
    1
}

fn end_debris_piece(d: u32) {
    w8(lin(r32(d + DB_OBJ)), 0xff);
    w32(d + DB_OBJ, 0);
}

#[no_mangle]
pub extern "C" fn UpdateExplosions() {
    let arr = gs() + S_EXPLODED;
    let mut i = 0;
    while i < 100 {
        let slot = arr + 4 * i;
        let ep = lin(r32(slot));
        if ep != 0 && update_exploded(ep) == 0 {
            w32(slot, 0);
        }
        i += 1;
    }
    let mut i = 0;
    while i < r32(game(G_DEBRIS_COUNT)).min(300) {
        let d = debris_at(i);
        i += 1;
        if r32(d + DB_OBJ) != 0 {
            let old = rd3(d + DB_POS);
            add3(d + DB_POS, d + DB_SIZEV);
            add3(d + DB_POS, d + DB_VEL);
            w32(d + DB_VEL + 4, r32(d + DB_VEL + 4).wrapping_sub(gravity()));
            let mut a = 0;
            while a < 3 {
                w16(d + DB_ANG + 2 * a, r16(d + DB_ANG + 2 * a).wrapping_add(r32(d + DB_SPIN + 4 * a)));
                a += 1;
            }
            let r = unsafe { map_mean_height(d + DB_POS) };
            let py = r32(d + DB_POS + 4);
            let flag = r16u(d + DB_FLAGS) & 1 != 0;
            if py > sea() << 16 || r >= sea() {
                if (py >> 16) as i16 as i32 <= r {
                    wr3(d + DB_POS, &old);
                    let vy = (r32(d + DB_VEL + 4) / 2).wrapping_neg();
                    w32(d + DB_VEL + 4, vy);
                    if (vy >> 16) as i16 as i32 <= 0 {
                        if flag {
                            explosion_effect(&old, ru32(game(G_SOURCES)), 0, 0);
                        }
                        end_debris_piece(d);
                    }
                }
            } else {
                if flag {
                    let (lava, nosea) = mission_flags();
                    if nosea == 0 {
                        explosion_effect(&rd3(d + DB_POS), lava_source(lava), -1, 1);
                    }
                }
                end_debris_piece(d);
            }
        }
        unsafe {
            if r32(d + DB_REF1 + 8) != 0 {
                gaf_step(d + DB_REF1);
            }
            if r32(d + DB_REF2 + 8) != 0 {
                gaf_step(d + DB_REF2);
            }
        }
    }
    // Each empty entry is removed by shifting the tail down, which leaves the old last entry's bytes in
    // place past the new count: the stored state shows them, so this is not a single filter pass.
    loop {
        let n = r32(game(G_DEBRIS_COUNT)).min(300);
        let mut k = 0;
        while k < n {
            let d = debris_at(k);
            if r32(d + DB_OBJ) == 0 && r32(d + DB_REF1 + 8) == 0 && r32(d + DB_REF2 + 8) == 0 {
                break;
            }
            k += 1;
        }
        if k >= n {
            break;
        }
        let d = debris_at(k);
        copy(d, d + DB_SIZE, (n - k - 1) as u32 * DB_SIZE);
        w32(game(G_DEBRIS_COUNT), n - 1);
    }
}

// ---------------------------------------------------------------------------------------------
// Exploded pieces and debris (the explode opcode)
// ---------------------------------------------------------------------------------------------

#[inline(always)]
fn f16(v: i32) -> f32 {
    (v as f64 * 1.5259021893143654e-05) as f32
}

/// Shatters the piece into debris; `ep` is the exploded piece being built.
fn shatter(u: u32, mp: u32, desc: u32, ep: &[i32; 12]) {
    let faces = ru32(desc + 40);
    let mut nfaces = r32(desc + 8);
    if !inmem(desc, 52) || !inmem(faces, 32) || !(0..=1024).contains(&nfaces) {
        nfaces = 0;
    }
    let first = r32(desc + 12);
    let points = lin(r32(mp + 34));
    let color = r8(lin(r32(unit_player(u) + PL_INFO)) + PI_COLOR);
    let upos = rd3(u + U_POS);
    let scale = ep[9];
    let motion = lin(r32(u + U_MOTION));
    let gravity30 = gravity().wrapping_mul(30);
    let mut k = 0;
    while k < nfaces {
        let f = faces + 32 * k as u32;
        let cur = k;
        k += 1;
        if r32(f + 4) != 4 || ru32(f + 28) & 1 != 0 || cur == first {
            continue;
        }
        let n = r32(game(G_DEBRIS_COUNT));
        if n >= 300 {
            break;
        }
        let d = debris_at(n);
        w32(game(G_DEBRIS_COUNT), n + 1);
        let off = mp + 22;
        wr3(d + DB_POS, &[r32(off).wrapping_add(upos[0]), r32(off + 4).wrapping_add(upos[1]), r32(off + 8).wrapping_add(upos[2])]);
        let mut pi = 0u32;
        let slots = game(G_SLOTS);
        while pi < 300 {
            if r8(slots + 52 * pi) as i8 == -1 {
                break;
            }
            pi += 1;
        }
        if pi >= 300 {
            return;
        }
        let pp = slots + 52 * pi;
        w32(d + DB_OBJ, boff(pp));
        w8(pp, 0);
        let fl = r16u(d + DB_FLAGS);
        w16(d + DB_FLAGS, (fl & !1) | ((ep[10] >> 5) & 1));
        if motion != 0 {
            let mut a = 0;
            while a < 3 {
                w32(d + DB_SIZEV + 4 * a, r32(motion + 8 + 4 * a) >> 1);
                a += 1;
            }
        }
        let rx = unsafe { random_int(160) };
        let rz = unsafe { random_int(160) };
        let ry = unsafe { random_int(160) };
        let mut vel = [(0x50 - rx) << 9, ((0x50 - ry) << 9).wrapping_add(gravity30), (0x50 - rz) << 9];
        let sx = unsafe { random_int(0x640) };
        let sy = unsafe { random_int(0x640) };
        let sz = unsafe { random_int(0x640) };
        wr3(d + DB_SPIN, &[800 - sx, 800 - sy, 800 - sz]);
        w16(d + DB_ANG, 0);
        w16(d + DB_ANG + 2, 0);
        w16(d + DB_ANG + 4, 0);
        w32(d + DB_REF1 + 8, 0);
        w32(d + DB_REF2 + 8, 0);
        // the eight vertices
        let verts = lin(r32(pp + 36));
        let vi = ru32(f + 12);
        let mut v = [[0i32; 3]; 8];
        let mut i = 0;
        while i < 4 {
            let idx = if inmem(vi, 8) { r16u(vi + 2 * i) as u32 } else { 0 };
            v[i as usize] = if inmem(points + 12 * idx, 12) { rd3(points + 12 * idx) } else { [0; 3] };
            v[7 - i as usize] = v[i as usize];
            i += 1;
        }
        let fa = [f16(v[0][0]), f16(v[0][1]), f16(v[0][2])];
        let fb = [f16(v[1][0]), f16(v[1][1]), f16(v[1][2])];
        let fc = [f16(v[2][0]), f16(v[2][1]), f16(v[2][2])];
        let uu = [fc[0] - fb[0], fc[1] - fb[1], fc[2] - fb[2]];
        let vv = [fa[0] - fb[0], fa[1] - fb[1], fa[2] - fb[2]];
        let nx = ((uu[1] as f64 * vv[2] as f64) - (uu[2] as f64 * vv[1] as f64)) as f32;
        let ny = ((uu[2] as f64 * vv[0] as f64) - (uu[0] as f64 * vv[2] as f64)) as f32;
        let nz = ((uu[0] as f64 * vv[1] as f64) - (uu[1] as f64 * vv[0] as f64)) as f32;
        let len = unsafe { sqrt(nx as f64 * nx as f64 + ny as f64 * ny as f64 + nz as f64 * nz as f64) };
        let nn = [(nx as f64 / len) as f32, (ny as f64 / len) as f32, (nz as f64 / len) as f32];
        let d1 = unsafe { random_int(200) };
        vel[0] = vel[0].wrapping_add(d1.wrapping_mul(truncate((nn[0] * 512.0) as f64) as i16 as i32));
        let d2 = unsafe { random_int(200) };
        vel[2] = vel[2].wrapping_sub(d2.wrapping_mul(truncate((nn[2] * 512.0) as f64) as i16 as i32));
        wr3(d + DB_VEL, &vel);
        let mut a = 0;
        while a < 3 {
            let s = truncate(nn[a] as f64 * 65535.0).wrapping_mul(scale);
            let mut i = 4;
            while i < 8 {
                v[i][a] = v[i][a].wrapping_sub(s);
                i += 1;
            }
            let mut sum = 0i32;
            i = 0;
            while i < 8 {
                sum = sum.wrapping_add(v[i][a]);
                i += 1;
            }
            let mean = sum / 8;
            i = 0;
            while i < 8 {
                v[i][a] = v[i][a].wrapping_sub(mean);
                i += 1;
            }
            a += 1;
        }
        let mut i = 0;
        while i < 8 {
            wr3(verts + 12 * i as u32, &v[i]);
            i += 1;
        }
        // the six faces
        let pf = lin(r32(pp + 40));
        let mut j = 0;
        while j < 6 {
            let g = pf + 32 * j;
            w32(g, r32(f));
            copy(g + 16, f + 16, 12);
            let mut flags = ru32(f + 28);
            if flags & 1 == 0 && flags & 2 != 0 && flags & 4 != 0 {
                let pic = unsafe { gaf_frame(ru32(g + 24), color) };
                w32(g + 16, pic as i32);
                flags &= !2;
            }
            w32(g + 28, flags as i32);
            j += 1;
        }
    }
}

/// A piece explosion: the piece detaches, then flies or shatters.
fn piece_explosion(u: u32, piece: i32, ep: &mut [i32; 12]) {
    let state = lin(r32(u + U_STATE));
    let mp = state + 34 + 54 * piece as u32;
    emit_words([E_DETACH_PIECE, boff(u), piece, 1]);
    let desc = ru32(mp);
    if ep[10] & 4 != 0 {
        shatter(u, mp, desc, ep);
        return;
    }
    let arr = gs() + S_EXPLODED;
    let mut i = 0;
    while i < 100 {
        if r32(arr + 4 * i) == 0 {
            break;
        }
        i += 1;
    }
    if i >= 100 {
        return;
    }
    let slot = arr + 4 * i;
    let vcount = r32(desc + 4);
    if !cache_alloc(slot, vcount.wrapping_mul(12).wrapping_add(102)) {
        return;
    }
    let body = lin(r32(slot));
    ep[11] = boff(body + 48);
    copy(body, ep.as_ptr() as u32, 48);
    copy(body + 48, mp, 54);
    w32(body + 48 + 34, boff(body + 102));
    let upos = rd3(u + U_POS);
    let pos = body + 48 + 22;
    wr3(pos, &[r32(pos).wrapping_add(upos[0]), r32(pos + 4).wrapping_add(upos[1]), r32(pos + 8).wrapping_add(upos[2])]);
    if (0..=4096).contains(&vcount) {
        copy(body + 102, lin(r32(mp + 34)), (vcount as u32) * 12);
    }
}

fn explode_piece(u: u32, piece: i32, flags: u32) {
    if flags & 0x20 == 0 {
        let az = unsafe { random_int(3000) };
        let ax = unsafe { random_int(3000) };
        let ay = unsafe { random_int(3000) };
        let v4 = unsafe { random_int(40) };
        let v5 = unsafe { random_int(10) };
        let v6 = unsafe { random_int(40) };
        let mut bits = 0u32;
        if flags & 0x10 != 0 {
            bits |= 1;
        }
        if flags & 8 != 0 {
            bits |= 2;
        }
        if flags & 4 != 0 {
            bits |= 8;
        }
        let scale;
        if flags & 1 != 0 {
            bits |= 4;
            if flags & 2 != 0 {
                bits |= 0x20;
            }
            scale = 1;
        } else {
            if flags & 2 != 0 {
                bits |= 0x10;
            }
            scale = 0;
        }
        let mut ep = [0i32; 12];
        ep[0] = boff(u);
        ep[1] = piece;
        ep[2] = az;
        ep[3] = ax;
        ep[4] = ay;
        ep[5] = (20 - v4) << 14;
        ep[6] = v5 << 16;
        ep[7] = (20 - v6) << 14;
        ep[8] = 900;
        ep[9] = scale;
        ep[10] = bits as i32;
        piece_explosion(u, piece, &mut ep);
    }
    if flags & 0x3f00 != 0 {
        let mut pos: V3 = [0; 3];
        unsafe { script_piece_position(u, piece, pos.as_mut_ptr() as u32) };
        let mut b = 0;
        while b < 6 {
            if flags & (0x100 << b) != 0 {
                explosion_effect(&pos, ru32(game(G_SOURCES) + 4 * b), 2, 0);
            }
            b += 1;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// UpdateUnitWeapons
// ---------------------------------------------------------------------------------------------

fn aim_tolerance(u: u32, slot: u32, wd: u32, hd: i32, pt: i32) -> bool {
    let tol = r16u(wd + W_TOL);
    let (ht, pt_tol) = if tol == 0 {
        if ru32(u + U_FLAGS) & 0x0c != 0 {
            (2000, 2000)
        } else {
            (150, 150)
        }
    } else {
        let p = r16u(wd + W_PITCH_TOL);
        (tol, if p != 0 { p } else { tol })
    };
    let dh = ((r16(slot + SL_HEADING)).wrapping_sub(hd)) as i16 as i32;
    let dp = ((r16(slot + SL_PITCH)).wrapping_sub(pt)) as i16 as i32;
    dh.abs() <= ht && dp.abs() <= pt_tol
}

fn rock_and_fire(u: u32, w: u32, wd: u32, muzzle: &V3) {
    start_script(u, 1 + w as i32, 0, false, &[]);
    let diff = r16(slot_of(u, w) + SL_HEADING).wrapping_sub(r16(u + U_HEADING));
    start_script(u, 7, 0, true, &[cosine(diff, 800).wrapping_neg(), sine(diff, 800).wrapping_neg()]);
    if wflags(wd) & WF_START_SMOKE != 0 {
        sim_event(SE_WEAPON_SMOKE, [muzzle[0], muzzle[1], muzzle[2], 9]);
    }
}

fn pick_speed(wd: u32) -> i32 {
    let s = r32(wd + W_START_SPEED);
    if s != 0 {
        s
    } else if r32(wd + W_ACCEL) == 0 {
        r32(wd + W_SPEED)
    } else {
        0
    }
}

fn shot_time(wd: u32, tick: i32) -> i32 {
    let speed = r32(wd + W_SPEED);
    if speed != 0 && wflags(wd) & WF_NO_AUTO_RANGE == 0 {
        (udiv((r32(wd + W_RANGE) as u32) << 16, speed as u32) as i32).wrapping_add(tick)
    } else {
        tick.wrapping_add(r16u(wd + W_LIFETIME))
    }
}

/// The line-of-sight projectile.
fn make_los(u: u32, w: u32, wd: u32, muzzle: &V3, target: &V3, tu: u32) -> bool {
    let p = alloc_projectile();
    if p == 0 {
        return false;
    }
    let tick = ticks();
    create_projectile(p, wd, muzzle, Some(target), tick, u);
    let dx = muzzle[0].wrapping_sub(target[0]);
    let dy = muzzle[1].wrapping_sub(target[1]);
    let dz = muzzle[2].wrapping_sub(target[2]);
    let dist = truncate(distance(dx, dz));
    w32(p + P_RANGE, dist);
    w16(p + P_HEADING, heading(dx, dz));
    w16(p + P_PITCH, heading(whole(dy).wrapping_neg(), whole(dist) as i16 as i32));
    let speed = pick_speed(wd);
    w32(p + P_SPEED, speed);
    set_direction(p, speed);
    w32(p + P_TIME, shot_time(wd, tick));
    w32(p + P_TARGET_UNIT, boff(tu));
    w16(p + P_ACTIVE, r16u(wd + W_BURST));
    rock_and_fire(u, w, wd, muzzle);
    true
}

/// The vertical-launch projectile.
fn make_vlaunch(u: u32, w: u32, wd: u32, muzzle: &V3, target: &V3, tu: u32, inter: u32) -> bool {
    let p = alloc_projectile();
    if p == 0 {
        return false;
    }
    let tick = ticks();
    create_projectile(p, wd, muzzle, Some(target), tick, u);
    w16(p + P_HEADING, 0);
    w16(p + P_PITCH, 0x4000);
    w32(slot_of(u, w) + SL_AIMCOB + 4, 0);
    let speed = pick_speed(wd);
    w32(p + P_SPEED, speed);
    wr3(p + P_DIR, &[0, 0, 0]);
    w32(p + P_TIME, shot_time(wd, tick));
    w32(p + P_TARGET_UNIT, boff(tu));
    w32(p + P_INTERCEPT, boff(inter));
    w16(p + P_ACTIVE, r16u(wd + W_BURST));
    rock_and_fire(u, w, wd, muzzle);
    true
}

/// The ballistic projectile.
fn make_ballistic(u: u32, w: u32, wd: u32, muzzle: &V3, aim: &V3, tu: u32) -> bool {
    let p = alloc_projectile();
    if p == 0 {
        return false;
    }
    let tick = ticks();
    create_projectile(p, wd, muzzle, None, tick, u);
    let slot = slot_of(u, w);
    let hd = r16(slot + SL_HEADING);
    let pt = r16(slot + SL_PITCH);
    w16(p + P_HEADING, hd);
    w16(p + P_PITCH, pt);
    let speed = r32(wd + W_SPEED);
    let drop = (udiv(ru32(slot + SL_MUZZLE), speed as u32) as i32).wrapping_mul(gravity());
    let hs = cosine(pt, speed);
    w32(p + P_DIR + 4, sine(pt, speed).wrapping_sub(drop));
    w32(p + P_DIR, sine(hd, hs).wrapping_neg());
    w32(p + P_DIR + 8, cosine(hd, hs).wrapping_neg());
    let time = if wflags(wd) & WF_BURN_BLOW != 0 {
        truncate(distance(muzzle[0].wrapping_sub(aim[0]), muzzle[2].wrapping_sub(aim[2])) / hs as f64).wrapping_add(tick)
    } else {
        tick.wrapping_add(r16u(wd + W_LIFETIME))
    };
    w32(p + P_TIME, time);
    w32(p + P_TARGET_UNIT, boff(tu));
    w16(p + P_ACTIVE, r16u(wd + W_BURST));
    rock_and_fire(u, w, wd, muzzle);
    true
}

fn pitch_of(dy: i32, dx: i32, dz: i32) -> i32 {
    heading(whole(dy).wrapping_neg(), whole(truncate(distance(dx, dz))) as i16 as i32)
}

/// A turret weapon's handler.
fn handler_turret(u: u32, w: u32, wd: u32, tu: u32, pos: &V3) -> bool {
    let slot = slot_of(u, w);
    if r8(slot + SL_FLAGS) & 1 == 0 || r32(slot + SL_AIMCOB + 4) == 0 {
        return false;
    }
    let fl = wflags(wd);
    let mut aim: V3 = [0; 3];
    let mut have = false;
    let mut hd = 0;
    let mut pt = 0;
    if fl & (WF_BALLISTIC | WF_LOS) != 0 {
        aim = aim_from(u, w);
        let dx = aim[0].wrapping_sub(pos[0]);
        let dy = aim[1].wrapping_sub(pos[1]);
        let dz = aim[2].wrapping_sub(pos[2]);
        hd = heading(dx, dz).wrapping_sub(r16(u + U_HEADING));
        if fl & WF_BALLISTIC != 0 {
            pt = launch_angle(dx, dy, dz, r32(wd + W_SPEED), rf32(wd + W_PITCH) as f64);
            have = pt != 0x8000;
        } else {
            pt = pitch_of(dy, dx, dz);
            have = true;
        }
    }
    if !have {
        w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) & !1);
        emit_words([E_OUT_OF_REACH, boff(u)]);
        return false;
    }
    if !aim_tolerance(u, slot, wd, hd, pt) {
        w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) & !1);
        return false;
    }
    let muzzle = piece_pos(u, w, None);
    let nh = r16(slot + SL_HEADING).wrapping_add(r16(u + U_HEADING));
    w16(slot + SL_HEADING, nh);
    let max_health = ru32(unit_def(u) + D_MAX_HEALTH);
    let sp = (r16(wd + W_ACCURACY)
        .wrapping_sub(udiv(((r16(u + U_HEALTH)) as u32) << 11, max_health) as i32)
        .wrapping_add(0x800)) as i16 as i32;
    let mut spread = sp;
    let v = hooks::accuracy_level(u);
    if v > 1 {
        spread = ((spread as u16 as u32) / v as u32) as i32;
    }
    let range = spread as u16 as i32;
    if range != 0 {
        let d = unsafe { random_int(range) };
        w16(slot + SL_HEADING, r16(slot + SL_HEADING).wrapping_add(d - (range >> 1)));
        let d = unsafe { random_int(range) };
        w16(slot + SL_PITCH, r16(slot + SL_PITCH).wrapping_add(d - (range >> 1)));
    }
    let made = if fl & (WF_LOS | WF_SELFPROP) != 0 {
        make_los(u, w, wd, &muzzle, pos, tu)
    } else if fl & WF_BALLISTIC != 0 {
        make_ballistic(u, w, wd, &muzzle, &aim, tu)
    } else {
        false
    };
    if !made {
        return false;
    }
    w32(slot + SL_AIMCOB + 4, 0);
    w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) & !1);
    if netgame() {
        send_fire(u, slot, tu, &muzzle, pos);
    }
    true
}

fn set_fire_angles(slot: u32, muzzle: &V3, pos: &V3) {
    let dx = muzzle[0].wrapping_sub(pos[0]);
    let dy = muzzle[1].wrapping_sub(pos[1]);
    let dz = muzzle[2].wrapping_sub(pos[2]);
    w16(slot + SL_HEADING, heading(dx, dz));
    w16(slot + SL_PITCH, pitch_of(dy, dx, dz));
}

/// A vertical-launch weapon's handler.
fn handler_vlaunch(u: u32, w: u32, wd: u32, tu: u32, pos: &V3) -> bool {
    let slot = slot_of(u, w);
    if r32(slot + SL_AIMCOB + 4) == 0 {
        return false;
    }
    let muzzle = piece_pos(u, w, None);
    set_fire_angles(slot, &muzzle, pos);
    let mut inter = 0;
    if wflags(wd) & WF_INTERCEPTOR != 0 {
        inter = find_targetable(u, w);
        if inter == 0 {
            return false;
        }
    }
    if make_vlaunch(u, w, wd, &muzzle, pos, tu, inter) {
        if netgame() {
            send_fire(u, slot, tu, &muzzle, pos);
        }
        w32(slot + SL_AIMCOB + 4, 0);
        w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) & !1);
        return true;
    }
    false
}

/// A line-of-sight or self-propelled weapon's handler.
fn handler_los(u: u32, w: u32, wd: u32, tu: u32, pos: &V3) -> bool {
    let slot = slot_of(u, w);
    let muzzle = piece_pos(u, w, None);
    set_fire_angles(slot, &muzzle, pos);
    if aim_tolerance(u, slot, wd, r16(u + U_HEADING), r16(u + U_PITCH)) && make_los(u, w, wd, &muzzle, pos, tu) {
        if netgame() {
            send_fire(u, slot, tu, &rd3(u + U_POS), pos);
        }
        return true;
    }
    false
}

/// A dropped weapon's handler.
fn handler_dropped(u: u32, w: u32, wd: u32, tu: u32, pos: &V3) -> bool {
    let slot = slot_of(u, w);
    let muzzle = piece_pos(u, w, None);
    let p = alloc_projectile();
    if p == 0 {
        return false;
    }
    create_projectile(p, wd, &muzzle, None, ticks(), u);
    let hd = r16(u + U_HEADING);
    w16(p + P_HEADING, hd);
    w32(p + P_SPEED, 0);
    w32(p + P_DIR + 4, 0);
    let range = r32(lin(r32(u + U_MOTION)) + 32);
    w32(p + P_DIR, sine(hd, range).wrapping_neg());
    w32(p + P_DIR + 8, cosine(hd, range).wrapping_neg());
    if netgame() {
        send_fire(u, slot, tu, &muzzle, pos);
    }
    true
}

#[no_mangle]
pub extern "C" fn UpdateUnitWeapons(u: u32) {
    let mut w = 0u32;
    while w < 3 {
        let slot = slot_of(u, w);
        let cur = w;
        w += 1;
        let sflags = r8(slot + SL_FLAGS);
        if sflags & 2 == 0 {
            continue;
        }
        let rt = r16u(slot + SL_RELOAD);
        if rt > 0 {
            w16(slot + SL_RELOAD, rt - 1);
        }
        let mut pos: V3 = [0; 3];
        if unsafe { tg_target_pos(u, pos.as_mut_ptr() as u32, cur as i32) } == 0 {
            w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) & !1);
            continue;
        }
        let wd = lin(r32(slot + SL_WEAPON));
        if r32(wd + W_FIRE) == 0 || !hooks::may_act(u, cur, wd, slot, &pos) {
            continue;
        }
        let fl = wflags(wd);
        let stock_flag = fl & WF_STOCKPILE != 0;
        if fl & WF_TURRET != 0 {
            if r8(slot + SL_FLAGS) & 1 == 0 {
                let mut have = false;
                let mut hd = 0;
                let mut pt = 0;
                if fl & (WF_BALLISTIC | WF_LOS) != 0 {
                    let aim = aim_from(u, cur);
                    let dx = aim[0].wrapping_sub(pos[0]);
                    let dy = aim[1].wrapping_sub(pos[1]);
                    let dz = aim[2].wrapping_sub(pos[2]);
                    hd = heading(dx, dz).wrapping_sub(r16(u + U_HEADING));
                    if fl & WF_BALLISTIC != 0 {
                        pt = launch_angle(dx, dy, dz, r32(wd + W_SPEED), rf32(wd + W_PITCH) as f64);
                        have = pt != 0x8000;
                    } else {
                        pt = pitch_of(dy, dx, dz);
                        have = true;
                    }
                }
                if have {
                    w16(slot + SL_PITCH, pt);
                    w16(slot + SL_HEADING, hd);
                    w32(slot + SL_AIMCOB + 4, 0);
                    start_script(u, 4 + cur as i32, boff(slot + SL_AIMCOB), true, &[hd & 0xffff, pt & 0xffff]);
                    unsafe { net_script_call(u, NAME_AIM[cur as usize].as_ptr() as u32, 2, hd & 0xffff, pt & 0xffff, 0, 0) };
                    w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) | 1);
                }
            }
        } else if fl & WF_VLAUNCH != 0 && (!stock_flag || r8(slot + SL_STOCK) != 0) && r8(slot + SL_FLAGS) & 1 == 0 {
            w32(slot + SL_AIMCOB + 4, 0);
            start_script(u, 4 + cur as i32, boff(slot + SL_AIMCOB), true, &[0, 0]);
            unsafe { net_script_call(u, NAME_AIM[cur as usize].as_ptr() as u32, 2, 0, 0, 0, 0) };
            w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) | 1);
        }
        if r16u(slot + SL_RELOAD) > 0 {
            continue;
        }
        if reach_pos(u, u + U_POS, pos.as_ptr() as u32, cur) == 0 {
            emit_words([E_OUT_OF_REACH, boff(u)]);
            continue;
        }
        if stock_flag {
            if r8(slot + SL_STOCK) == 0 {
                continue;
            }
        } else {
            let pl = unit_player(u);
            if !(rf32(pl + PL_ENERGY) >= rf32(wd + W_ENERGY) && rf32(pl + PL_METAL) >= rf32(wd + W_METAL)) {
                continue;
            }
        }
        let tu = unsafe { tg_target_unit(u, cur as i32) };
        let ok = if fl & WF_TURRET != 0 {
            handler_turret(u, cur, wd, tu, &pos)
        } else if fl & WF_VLAUNCH != 0 {
            handler_vlaunch(u, cur, wd, tu, &pos)
        } else if fl & (WF_LOS | WF_SELFPROP) != 0 {
            handler_los(u, cur, wd, tu, &pos)
        } else if fl & WF_DROPPED != 0 {
            handler_dropped(u, cur, wd, tu, &pos)
        } else {
            false
        };
        if !ok {
            continue;
        }
        hooks::fired(u, cur, wd, tu);
        if stock_flag {
            w8(slot + SL_STOCK, r8(slot + SL_STOCK) - 1);
            sim_event(SE_BUILD_MENU_UPDATE, [((u.wrapping_sub(units_base())) / U_SIZE) as i32]);
        } else {
            let max_health = ru32(unit_def(u) + D_MAX_HEALTH);
            let share = udiv((r16(u + U_HEALTH) as u32).wrapping_mul(20), max_health) as i32;
            let pct = 100 - hooks::reload_level(u) * 6;
            let t = (pct.wrapping_mul(r16u(wd + W_RELOAD)) / 100).wrapping_mul(120 - share) / 100;
            w16(slot + SL_RELOAD, t);
        }
        emit_words([if fl & WF_COMMAND_FIRE != 0 { E_COMMAND_SHOT_FIRED } else { E_SHOT_FIRED }, boff(u)]);
        if !stock_flag {
            let rec = [3i32, r8(u + U_PLAYER_INDEX), boff(u), 3, r32(wd + W_ENERGY), r32(wd + W_METAL)];
            unsafe { econ_spend(rec.as_ptr() as u32) };
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------------------------

fn sq_dist_le_range(a: u32, b: u32, range: i32) -> i32 {
    (sq_dist(a, b) <= range.wrapping_mul(range)) as i32
}

#[no_mangle]
pub extern "C" fn FindWeaponByName(name: u32) -> u32 {
    if name == 0 || r8(name) == 0 {
        return 0;
    }
    let base = weapons_base();
    let mut i = 0;
    while i < 256 {
        let wd = base + i * W_SIZE;
        if name_eq_32(wd, name) {
            return wd;
        }
        i += 1;
    }
    0
}

/// `_strcmpi` of a query against the 32-byte `name` field: equal when both end within the field, or the query
/// ends right after the field's 32 bytes.
fn name_eq_32(wd: u32, name: u32) -> bool {
    let mut i = 0;
    while i < 32 {
        let mut x = r8(wd + i);
        let mut y = r8(name + i);
        if x >= 65 && x <= 90 {
            x += 32;
        }
        if y >= 65 && y <= 90 {
            y += 32;
        }
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
        i += 1;
    }
    r8(name + 32) == 0
}

#[no_mangle]
pub extern "C" fn GetWeaponRange(u: u32, w: u32) -> i32 {
    r32(lin(r32(slot_of(u, w & 0xff) + SL_WEAPON)) + W_RANGE)
}

#[no_mangle]
pub extern "C" fn WeaponCanReachUnit(shooter: u32, target: u32, w: u32) -> i32 {
    let wd = lin(r32(slot_of(shooter, w & 0xff) + SL_WEAPON));
    let fl = wflags(wd);
    let range = r32(wd + W_RANGE);
    let tdef = unit_def(target);
    let sdef = unit_def(shooter);
    let ty = whole(r32(target + U_POS + 4)) as i16 as i32;
    let sy = whole(r32(shooter + U_POS + 4)) as i16 as i32;
    if fl & WF_WATER != 0 {
        let f1 = ru32(tdef + D_FLAGS1);
        let above = f1 & (1 << 19) == 0 && ty > sea()
            || f1 & (1 << 12) != 0 && (r16(tdef + D_MAX_Y_HIGH) >> 1) + ty > sea();
        // both tests are the water's, so one yes answers both
        if above && !hooks::reaches_out_of_water(shooter, w & 0xff, wd, target) {
            return 0;
        }
        return sq_dist_le_range(shooter + U_POS, target + U_POS, range);
    }
    if sy + r16(sdef + D_MAX_Y_HIGH) <= sea() {
        return 0;
    }
    if ty + r16(tdef + D_MAX_Y_HIGH) <= sea() {
        return 0;
    }
    if fl & WF_TO_AIR != 0 && ru32(target + U_FLAGS) & 3 != 2 {
        return 0;
    }
    if fl & WF_BALLISTIC != 0 {
        let a = rd3(shooter + U_POS);
        let b = rd3(target + U_POS);
        if launch_angle(a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1]), a[2].wrapping_sub(b[2]), r32(wd + W_SPEED), rf32(wd + W_PITCH) as f64) == 0x8000 {
            return 0;
        }
    }
    sq_dist_le_range(shooter + U_POS, target + U_POS, range)
}

fn find_targetable(u: u32, w: u32) -> u32 {
    let slot = slot_of(u, w & 0xff);
    if r8(slot + SL_STOCK) == 0 {
        return 0;
    }
    let wd = lin(r32(slot + SL_WEAPON));
    let radius = r32(wd + W_COVERAGE) << 16;
    let n = r32(game(G_PROJ_COUNT)).min(300);
    let up = rd3(u + U_POS);
    let mut i = 0;
    while i < n {
        let p = proj_at(i);
        i += 1;
        if r8(p + P_OWNER) == r8(u + U_PLAYER_INDEX) {
            continue;
        }
        let pw = lin(r32(p + P_TYPE));
        if wflags(pw) & WF_TARGETABLE == 0 {
            continue;
        }
        let lim = (radius as u32).wrapping_mul(2);
        if (up[0].wrapping_sub(r32(p + P_TARGET)).wrapping_add(radius)) as u32 > lim
            || (up[2].wrapping_sub(r32(p + P_TARGET + 8)).wrapping_add(radius)) as u32 > lim
        {
            continue;
        }
        let mut named = false;
        let mut k = 0;
        while k < n {
            if r32(proj_at(k) + P_INTERCEPT) == boff(p) {
                named = true;
                break;
            }
            k += 1;
        }
        if !named {
            return p;
        }
    }
    0
}

#[no_mangle]
pub extern "C" fn FindTargetableProjectile(u: u32, w: u32) -> u32 {
    find_targetable(u, w)
}

fn reach_pos(u: u32, from: u32, to: u32, w: u32) -> i32 {
    let wd = lin(r32(slot_of(u, w & 0xff) + SL_WEAPON));
    let fl = wflags(wd);
    let range = r32(wd + W_RANGE);
    if sq_dist(from, to) > range.wrapping_mul(range) {
        return 0;
    }
    if fl & WF_WATER != 0 {
        return 1;
    }
    if whole(r32(from + 4)) as i16 as i32 + r16(unit_def(u) + D_MAX_Y_HIGH) <= sea() {
        return 0;
    }
    if fl & WF_BALLISTIC != 0 {
        let a = rd3(from);
        let b = rd3(to);
        if launch_angle(a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1]), a[2].wrapping_sub(b[2]), r32(wd + W_SPEED), rf32(wd + W_PITCH) as f64) == 0x8000 {
            return 0;
        }
    }
    1
}

#[no_mangle]
pub extern "C" fn WeaponCanReachPos(u: u32, from: u32, to: u32, w: i32) -> i32 {
    reach_pos(u, from, to, w as u32)
}

// ---------------------------------------------------------------------------------------------
// Apply
// ---------------------------------------------------------------------------------------------

fn pool_unit(off: u32) -> bool {
    let d = off.wrapping_sub(r32(game(G_UNITS)) as u32);
    d % U_SIZE == 0 && d < (r16u(game(G_POOL_COUNT)) as u32) * U_SIZE
}

fn init_slots(u: u32) {
    let def = unit_def(u);
    let w0 = boff(weapons_base());
    let mut longest = 0i32;
    let mut w = 0u32;
    while w < 3 {
        let slot = slot_of(u, w);
        let dw = r32(def + D_WEAPONS + 4 * w);
        w16(slot + SL_RELOAD, 0);
        let has = dw != 0 && dw != w0;
        let f = (r8(slot + SL_FLAGS) & 0xe0) | ((w as i32) << 2) | 0x10 | if has { 2 } else { 0 };
        w8(slot + SL_FLAGS, f);
        w32(slot + SL_WEAPON, dw);
        w32(slot + SL_AIMCOB, r32(CLASS_WORDS + 4 * CLASS_AIM_CB));
        w8(slot + SL_STOCK, 0);
        let a = piece_pos(u, w, None);
        let b = aim_from(u, w);
        w32(slot + SL_MUZZLE, truncate(a[2].wrapping_sub(b[2]) as f64 * 1.25));
        if dw != 0 {
            let rl = r16u(lin(dw) + W_RELOAD);
            if rl > longest {
                longest = rl;
            }
        }
        w += 1;
    }
    start_script(u, 8, 0, true, &[longest * 1000 / 30]);
}

#[no_mangle]
pub extern "C" fn Apply(ev: u32, size: u32) -> i32 {
    if (size as i32) < 4 {
        return 0;
    }
    let kind = r32(ev);
    let need = match kind {
        256 | 257 => 24,
        258 | 259 | 260 | 269 => 12,
        261 | 262 => 8,
        263 | 264 => 16,
        265 => 24,
        266 => 40,
        267 => 20,
        _ => return 0,
    };
    if (size as i32) < need as i32 {
        return 0;
    }
    let uo = ru32(ev + 4);
    if kind != 266 && kind != 265 && kind != 263 && !pool_unit(uo) {
        return 0;
    }
    let u = lin(uo as i32);
    match kind {
        256 | 257 => {
            let so = r32(ev + 8);
            let att = if pool_unit(so as u32) { lin(so) } else { 0 };
            let amount = r32(ev + 12);
            let dk = r32(ev + 16);
            let dir = r32(ev + 20);
            if kind == 256 {
                damage_rule(u, att, amount, dk, dir, true);
            } else {
                apply_damage(u, att, amount as u16 as i32, (dir >> 8) & 0xff, dk);
            }
            1
        }
        258 => {
            let def = unit_def(u);
            let wd = hooks::death_weapon(def, r32(ev + 8));
            if wd != 0 {
                let mut rec = [0u8; 107];
                let p = rec.as_mut_ptr() as u32;
                w32(p + P_TYPE, boff(wd));
                wr3(p + P_POS, &rd3(u + U_POS));
                w8(p + P_OWNER, r8(u + U_PLAYER_INDEX));
                detonate_as(p, 0, 0);
            }
            1
        }
        259 | 260 => {
            let wsel = r32(ev + 8);
            if !(0..=3).contains(&wsel) {
                return 0;
            }
            let (lo, hi) = if wsel == 3 { (0, 3) } else { (wsel, wsel + 1) };
            let mut w = lo;
            while w < hi {
                let slot = slot_of(u, w as u32);
                let f = r8(slot + SL_FLAGS);
                if f & 2 != 0 {
                    if kind == 259 && f & 0x10 == 0 {
                        w8(slot + SL_FLAGS, f | 0x10);
                        emit_words([E_CLEAR, boff(u), w]);
                    } else if kind == 260 && f & 0x10 != 0 {
                        w8(slot + SL_FLAGS, f & !0x10);
                        emit_words([E_CLEAR, boff(u), w]);
                    }
                }
                w += 1;
            }
            1
        }
        261 => {
            init_slots(u);
            1
        }
        262 => {
            let mut i = 0;
            while i < r32(game(G_PROJ_COUNT)).min(300) {
                let p = proj_at(i);
                if r16(p + P_ACTIVE) != 0 && lin(r32(p + P_ATTACKER)) == u {
                    untrack(p);
                    compact();
                }
                i += 1;
            }
            1
        }
        263 => {
            let cb = ru32(ev + 8);
            let d = cb.wrapping_sub(r32(game(G_UNITS)) as u32);
            let rem = d % U_SIZE;
            let idx = d / U_SIZE;
            if cb == 0 || idx >= r16u(game(G_POOL_COUNT)) as u32 || !(rem == 8 || rem == 36 || rem == 64) {
                return 0;
            }
            if ru32(units_base() + idx * U_SIZE + U_FLAGS) & UF_ALIVE == 0 {
                return 0;
            }
            if r32(ev + 12) != 0 {
                w32(lin(cb as i32) + 4, 1);
            }
            1
        }
        264 => {
            explode_piece(u, r32(ev + 8), ru32(ev + 12));
            1
        }
        265 => {
            let widx = r32(ev + 8);
            if !(0..=255).contains(&widx) {
                return 0;
            }
            let wd = weapons_base() + widx as u32 * W_SIZE;
            area_damage(wd, &rd3(ev + 12), 0, 0, 0);
            1
        }
        266 => {
            let widx = r32(ev + 8);
            if !(0..=255).contains(&widx) {
                return 0;
            }
            let p = alloc_projectile();
            if p == 0 {
                return 0;
            }
            let wd = weapons_base() + widx as u32 * W_SIZE;
            create_projectile(p, wd, &rd3(ev + 12), None, ticks(), 0);
            wr3(p + P_DIR, &rd3(ev + 24));
            if r32(ev + 36) != 0 && netgame() {
                let a: V3 = rd3(p + P_POS);
                let b: V3 = rd3(p + P_DIR);
                unsafe { net_weapon_fire_at(widx, core::ptr::addr_of!(a) as u32, core::ptr::addr_of!(b) as u32) };
                core::hint::black_box((&a, &b));
            }
            1
        }
        267 => {
            let mut w = 0;
            while w < 3 {
                let slot = slot_of(u, w);
                if r8(slot + SL_FLAGS) & 2 != 0 {
                    w8(slot + SL_STOCK, r32(ev + 8 + 4 * w));
                }
                w += 1;
            }
            1
        }
        269 => {
            let w = r32(ev + 8);
            if !(0..=2).contains(&w) {
                return 0;
            }
            let slot = slot_of(u, w as u32);
            w8(slot + SL_STOCK, r8(slot + SL_STOCK) + 1);
            1
        }
        _ => 0,
    }
}

// After the code with bounds checks, whose panic locations the base module holds: added lines above them would move
// those and change the base module's bytes.
#[cfg(feature = "mods")]
mod ckeys;
#[cfg(feature = "mods")]
mod hooks;
#[cfg(not(feature = "mods"))]
#[path = "nohooks.rs"]
mod hooks;
#[cfg(feature = "mods")]
#[no_mangle]
pub static mut g_modRegion: u32 = 0;
