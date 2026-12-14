#![no_std]

use core::ptr::{read_unaligned, read_volatile, write_unaligned};

#[link(wasm_import_module = "mission")]
extern "C" {
    #[link_name = "GetGameType"]
    fn get_game_type() -> i32;
    #[link_name = "GetMissionParams"]
    fn get_mission_params(p: *mut u32);
}
#[link(wasm_import_module = "units")]
extern "C" {
    #[link_name = "CreateUnit"]
    fn create_unit(player: i32, ty: i32, pos: *const u32, a: i32, b: i32, c: i32) -> u32;
    #[link_name = "FindUnitTypeId"]
    fn find_unit_type_id(name: u32) -> i32;
    #[link_name = "CreateFactoryIndex"]
    fn create_factory_index(i: i32);
    #[link_name = "RefreshFactoryIndex"]
    fn refresh_factory_index(p: i32);
}
#[link(wasm_import_module = "map")]
extern "C" {
    #[link_name = "UnitsInRange"]
    fn units_in_range(pos: u32, radius: i32, skip: i32, ids: *mut u16, cap: i32) -> i32;
    #[link_name = "GetCellMeanHeight"]
    fn get_cell_mean_height(pos: *const u32) -> i32;
    #[link_name = "CanPlaceUnitFootprint"]
    fn can_place_unit_footprint(def: u32, a: i32, cell: *const u32, b: i32) -> i32;
}
#[link(wasm_import_module = "features")]
extern "C" {
    #[link_name = "FindFeatureAtPos"]
    fn find_feature_at_pos(pos: *const u32, a: u32, b: u32) -> i32;
}
#[link(wasm_import_module = "network")]
extern "C" {
    #[link_name = "BroadcastPlayerInfo"]
    fn broadcast_player_info();
    #[link_name = "SendShareMetal"]
    fn send_share_metal(from: i32, to: i32, amount: f32);
    #[link_name = "SendShareEnergy"]
    fn send_share_energy(from: i32, to: i32, amount: f32);
    #[link_name = "BroadcastPlayerEconomy"]
    fn broadcast_player_economy(player: u32);
}
#[link(wasm_import_module = "los_radar")]
extern "C" {
    #[link_name = "ClampWorldPosToTerrain"]
    fn clamp_world_pos_to_terrain(x: i32, z: i32, out: u32);
    #[link_name = "UpdateUnitLineOfSight"]
    fn update_unit_line_of_sight(unit: u32);
    #[link_name = "RecordRadarUnits"]
    fn record_radar_units();
    #[link_name = "UpdateSensorRadarAndCloak"]
    fn update_sensor_radar_and_cloak();
    #[link_name = "RecordRadarMapped"]
    fn record_radar_mapped();
    #[link_name = "CreateUnitIndex"]
    fn create_unit_index(i: i32);
    #[link_name = "RefreshUnitIndex"]
    fn refresh_unit_index(p: i32);
}
#[link(wasm_import_module = "pathfinding")]
extern "C" {
    #[link_name = "Step"]
    fn pathfinding_step();
    #[link_name = "Poll"]
    fn pathfinding_poll(ev: *mut u32, evsize: i32, points: *mut u32, npoints: i32) -> i32;
}
#[link(wasm_import_module = "movement")]
extern "C" {
    #[link_name = "ApplyPathEvent"]
    fn apply_path_event(ev: *const u32, size: i32, points: *const u32);
}
#[link(wasm_import_module = "ai")]
extern "C" {
    #[link_name = "CreatePlayerAI"]
    fn create_player_ai(i: i32);
    #[link_name = "CreateSquads"]
    fn create_squads(p: u32);
    #[link_name = "CreateSquadManager"]
    fn create_squad_manager(p: u32);
    #[link_name = "LoadProfiles"]
    fn load_profiles();
    #[link_name = "UpdatePlayerAI"]
    fn update_player_ai(p: i32);
    #[link_name = "UpdateSquads"]
    fn update_squads(p: i32);
}
#[link(wasm_import_module = "economy")]
extern "C" {
    #[link_name = "Spend"]
    fn economy_spend(spend: *const u32) -> i32;
    #[link_name = "UpdatePlayerEconomy"]
    fn update_player_economy(p: i32);
}
#[link(wasm_import_module = "services")]
extern "C" {
    #[link_name = "RandomInt"]
    fn random_int(range: i32) -> i32;
    #[link_name = "LoadAlloc"]
    fn load_alloc(size: i32) -> u32;
    #[link_name = "SimAlloc"]
    fn sim_alloc(size: i32) -> u32;
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: i32, flags: i32, args: *const u32, count: i32);
    #[link_name = "SchedPassDeliver"]
    fn sched_pass_deliver(module: i32);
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
#[no_mangle]
pub static mut g_region: u32 = 0;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

// Game
const PLAYERS: u32 = 7011;
const F1DF2: u32 = 7666;
const NUM_PLAYERS: u32 = 10812;
const LOCAL: u32 = 10818;
const PINDEX: u32 = 10819;
const BASE_X: u32 = 82467;
const BASE_Y: u32 = 82471;
const WIDTH: u32 = 82483;
const HEIGHT: u32 = 82487;
const SEA: u32 = 82559;
const MAP_FLAGS: u32 = 82561;
const UNITS: u32 = 82775;
const DEFS: u32 = 82843;
const CMD_DEATH: u32 = 229110;
const UI_OPT: u32 = 229167;
const SIDEDEFS: u32 = 229181;
const TICKS: u32 = 232007;
const CONDS: u32 = 233965;
const END_FLAGS: u32 = 234043;
const END_VICT: u32 = 234061;
// SimGlobals
const ECON_TICK: u32 = 48140;
const RANK_QUIRK: u32 = 49240;
// Player
const P_ACTIVE: u32 = 0;
const P_REJECT: u32 = 34;
const P_INFO: u32 = 39;
const P_UBEGIN: u32 = 103;
const P_UEND: u32 = 107;
const P_TYPE: u32 = 115;
const P_ENERGY: u32 = 140;
const P_METAL: u32 = 152;
const P_ECON: u32 = 236;
const P_DISPLAY: u32 = 248;
const P_ESB: u32 = 220;
const P_MSB: u32 = 224;
const P_ALLIED: u32 = 264;
const P_ALLIED_BY: u32 = 275;
const P_UCREATED: u32 = 320;
const P_UCOUNT: u32 = 324;
const P_INDEX: u32 = 326;
const P_RANK: u32 = 328;
const P_FLAGS: u32 = 329;
// PlayerInfo
const I_KIND: u32 = 148;
const I_SIDE: u32 = 149;
const I_F97: u32 = 151;
const I_F9B: u32 = 155;
const I_F9D: u32 = 157;
const I_ENERGY: u32 = 161;
const I_METAL: u32 = 163;
// Unit
const U_MOTION: u32 = 0;
const U_CELL: u32 = 118;
const U_CARRIER: u32 = 134;
const U_DEF: u32 = 146;
const U_PLAYER: u32 = 150;
const U_DEFIDX: u32 = 166;
const U_HOLDOFF: u32 = 251;
const U_PIDX: u32 = 255;
const U_BUILD_LEFT: u32 = 260;
const U_FLAGS: u32 = 272;
// Conditions
const C_SAT: u32 = 4;
const C_CEL: u32 = 8;
const MC_VCOUNT: u32 = 64;
const MC_DEFEAT: u32 = 68;
const MC_DCOUNT: u32 = 132;
const MC_ACTIVE: u32 = 136;

const CLASS_TABLE: u32 = 0x1010_0000;

// Classes, by the entry of the class word table.
const K_VKILL_CMDR: u32 = 39;
const K_VDESTROY_ALL: u32 = 34;
const K_VKILL_MOBILE: u32 = 35;
const K_VBUILD: u32 = 31;
const K_VCAPTURE: u32 = 33;
const K_VKILL_OF_TYPE: u32 = 37;
const K_VKILL_TYPE: u32 = 40;
const K_VRADIUS: u32 = 41;
const K_VPASS_X: u32 = 44;
const K_VPASS_Z: u32 = 46;
const K_VTIMER: u32 = 43;
const K_DCMDR: u32 = 14;
const K_DALL_KILLED: u32 = 6;
const K_DALL_OF_TYPE: u32 = 8;
const K_DTYPE: u32 = 16;
const K_DTIMER: u32 = 15;
const K_DPASS_X: u32 = 10;
const K_DPASS_Z: u32 = 12;
const K_NONE: u32 = 0xffff;
const KINDS: [u32; 18] = [
    K_VKILL_CMDR, K_VDESTROY_ALL, K_VKILL_MOBILE, K_VBUILD, K_VCAPTURE, K_VKILL_OF_TYPE, K_VKILL_TYPE,
    K_VRADIUS, K_VPASS_X, K_VPASS_Z, K_VTIMER, K_DCMDR, K_DALL_KILLED, K_DALL_OF_TYPE, K_DTYPE, K_DTIMER,
    K_DPASS_X, K_DPASS_Z,
];

#[inline(always)]
unsafe fn r8(a: u32) -> u32 {
    read_unaligned(a as *const u8) as u32
}
#[inline(always)]
unsafe fn r16(a: u32) -> u32 {
    read_unaligned(a as *const u16) as u32
}
#[inline(always)]
unsafe fn r32(a: u32) -> u32 {
    read_unaligned(a as *const u32)
}
#[inline(always)]
unsafe fn w8(a: u32, v: u32) {
    write_unaligned(a as *mut u8, v as u8)
}
#[inline(always)]
unsafe fn w16(a: u32, v: u32) {
    write_unaligned(a as *mut u16, v as u16)
}
#[inline(always)]
unsafe fn w32(a: u32, v: u32) {
    write_unaligned(a as *mut u32, v)
}
#[inline(always)]
unsafe fn rf(a: u32) -> f32 {
    f32::from_bits(r32(a))
}

#[inline(always)]
unsafe fn game() -> u32 {
    read_volatile(&raw const g_game)
}
#[inline(always)]
unsafe fn sg() -> u32 {
    read_volatile(&raw const g_simGlobals)
}
#[inline(always)]
unsafe fn base() -> u32 {
    read_volatile(&raw const g_blockBase)
}
#[inline(always)]
unsafe fn region() -> u32 {
    read_volatile(&raw const g_region)
}
/// A block offset as an address; null stays null.
#[inline(always)]
unsafe fn rf_ref(off: u32) -> u32 {
    if off == 0 {
        0
    } else {
        base().wrapping_add(off)
    }
}
#[inline(always)]
unsafe fn off_of(addr: u32) -> u32 {
    if addr == 0 {
        0
    } else {
        addr.wrapping_sub(base())
    }
}
#[inline(always)]
unsafe fn gr32(off: u32) -> u32 {
    r32(game() + off)
}
#[inline(always)]
unsafe fn player(p: u32) -> u32 {
    game() + PLAYERS + 331 * p
}
#[inline(always)]
unsafe fn info_of(p: u32) -> u32 {
    rf_ref(r32(player(p) + P_INFO))
}
/// A byte of player p's info; 0 when the info is null.
unsafe fn info8(p: u32, off: u32) -> u32 {
    let i = info_of(p);
    if i == 0 { 0 } else { r8(i + off) }
}
/// Unit slot n of the unit table.
#[inline(always)]
unsafe fn unit_slot(n: u32) -> u32 {
    rf_ref(gr32(UNITS)).wrapping_add(280u32.wrapping_mul(n))
}
#[inline(always)]
unsafe fn plays(p: u32) -> bool {
    let a = player(p);
    let t = r8(a + P_TYPE);
    r32(a + P_ACTIVE) != 0 && (t == 1 || t == 2 || t == 3) && r8(a + P_INDEX) != 10
}
#[inline(always)]
unsafe fn still_in(p: u32) -> bool {
    let a = player(p);
    plays(p) && (r16(a + P_UCOUNT) != 0 || r32(a + P_UCREATED) == 0)
}
#[inline(always)]
unsafe fn info_flag40(p: u32) -> bool {
    info8(p, I_F9B) & 0x40 != 0
}
unsafe fn count_ai() -> u32 {
    let mut n = 0;
    for p in 0..10 {
        if still_in(p) && r8(player(p) + P_TYPE) == 2 {
            n += 1;
        }
    }
    n
}
unsafe fn count_combat() -> u32 {
    let mut n = 0;
    for p in 0..10 {
        if still_in(p) {
            let t = r8(player(p) + P_TYPE);
            if (t == 1 || (t == 3 && info8(p, I_KIND) == 1)) && !info_flag40(p) {
                n += 1;
            }
        }
    }
    n
}
unsafe fn host_slot() -> u32 {
    for p in 0..10 {
        if r8(player(p) + P_TYPE) != 0 && info8(p, I_F97) & 1 != 0 {
            return p;
        }
    }
    10
}

// ---- the match's end and the countdown ----

#[inline(always)]
unsafe fn countdown() -> i32 {
    read_unaligned(region() as *const i16) as i32
}
#[inline(always)]
unsafe fn set_countdown(v: i32) {
    w16(region(), v as u32)
}
unsafe fn end_match(v: u32) {
    let f = r16(game() + END_FLAGS) | 4 | if v != 0 { 0x20 } else { 0x40 };
    w16(game() + END_FLAGS, f);
    w8(game() + END_VICT, v);
}
unsafe fn advance(v: u32) {
    let c = countdown();
    if c < 0 {
        set_countdown(4);
    } else {
        set_countdown(c - 1);
        if c - 1 < 0 {
            end_match(v);
        }
    }
}

// ---- conditions ----

unsafe fn class_of(c: u32) -> u32 {
    let w = r32(c);
    for &k in KINDS.iter() {
        if r32(CLASS_TABLE + 4 * k) == w {
            return k;
        }
    }
    K_NONE
}

unsafe fn celebrate(c: u32) {
    if r32(c + C_CEL) == 0 {
        let args = [0u32, 0u32];
        record_sim_event(2, 0, args.as_ptr(), 2);
        w32(c + C_CEL, 1);
    }
}

unsafe fn lc(b: u32) -> u32 {
    if (b'A' as u32..=b'Z' as u32).contains(&b) {
        b + 32
    } else {
        b
    }
}
unsafe fn names_match(a: u32, b: u32) -> bool {
    if a == 0 || b == 0 {
        return false;
    }
    for i in 0..32 {
        let x = lc(r8(a + i));
        let y = lc(r8(b + i));
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
    }
    true
}

/// Visits the units of a player's slice in table order, each one with a nonzero unitDefIndex, until `f` says stop.
unsafe fn scan<F: FnMut(u32) -> bool>(p: u32, mut f: F) {
    let pl = player(p);
    let b = r32(pl + P_UBEGIN);
    if b == 0 {
        return;
    }
    let e = r32(pl + P_UEND);
    let mut u = b;
    while u <= e && u.wrapping_add(280) > u {
        let ua = rf_ref(u);
        if r16(ua + U_DEFIDX) != 0 && f(ua) {
            break;
        }
        u = u.wrapping_add(280);
    }
}

unsafe fn can_be_counted(u: u32) -> bool {
    if r32(u + U_FLAGS) & 0x20 == 0 {
        return false;
    }
    if rf(u + U_BUILD_LEFT) != 0.0 {
        return false;
    }
    if r32(u + U_HOLDOFF) != 0 {
        return false;
    }
    let c = r32(u + U_CARRIER);
    c == 0 || r32(rf_ref(c) + U_FLAGS) & 0x4000_0000 != 0
}

unsafe fn type_matches(u: u32, name: u32) -> bool {
    r8(name) == 0 || names_match(name, def_name(u))
}

/// The unit's type name, or 0 for a unit with no type.
unsafe fn def_name(u: u32) -> u32 {
    let d = rf_ref(r32(u + U_DEF));
    if d == 0 { 0 } else { d + 32 }
}

/// The commander name of the unit's side, or 0 when the unit has no player, no info or a side past the five.
unsafe fn commander_name(u: u32) -> u32 {
    let pl = rf_ref(r32(u + U_PLAYER));
    if pl == 0 {
        return 0;
    }
    let info = rf_ref(r32(pl + P_INFO));
    if info == 0 {
        return 0;
    }
    let side = r8(info + I_SIDE);
    if side >= 5 {
        return 0;
    }
    game() + SIDEDEFS + 562u32.wrapping_mul(side) + 34
}

unsafe fn near(a: u32, b: u32) -> bool {
    let d = (a as i32).wrapping_sub(b as i32);
    d >= -2 && d <= 2
}

/// Whether the victory/defeat condition `c` of game type 1 is met.
unsafe fn met(c: u32) -> bool {
    let k = class_of(c);
    match k {
        K_VDESTROY_ALL => {
            let m = r16(game() + F1DF2) == 0;
            if m {
                celebrate(c);
            }
            m
        }
        K_VBUILD => {
            if r32(c + C_SAT) == 0 {
                if r16(c + 48) == 0 {
                    let id = find_unit_type_id(c + 16) as u32 & 0xffff;
                    w16(c + 48, id);
                }
                let id = r16(c + 48);
                scan(0, |u| {
                    if r16(u + U_DEFIDX) == id && rf(u + U_BUILD_LEFT) == 0.0 {
                        w32(c + C_SAT, 1);
                        celebrate(c);
                    }
                    r32(c + C_SAT) != 0
                });
            }
            r32(c + C_SAT) != 0
        }
        K_VRADIUS => {
            if r32(c + 48 + 4) == 0x1234_5678 {
                clamp_world_pos_to_terrain(r32(c + 48) as i32, r32(c + 48 + 8) as i32, c + 48);
            }
            let mut ids = [0u16; 256];
            let mut skip = 0;
            loop {
                let n = units_in_range(c + 48, r32(c + 60) as i32, skip, ids.as_mut_ptr(), 256);
                let cnt = if n < 0 { 0 } else if n > 256 { 256 } else { n as usize };
                for i in 0..cnt {
                    let u = unit_slot(ids[i] as u32);
                    if r8(u + U_PIDX) == 0 && type_matches(u, c + 16) && can_be_counted(u) {
                        w32(c + C_SAT, 1);
                        celebrate(c);
                    }
                }
                if n != 256 {
                    break;
                }
                skip += 256;
            }
            r32(c + C_SAT) != 0
        }
        K_VPASS_X | K_VPASS_Z => {
            if r32(c + C_SAT) == 0 {
                let (co, tg) = (if k == K_VPASS_X { U_CELL } else { U_CELL + 2 }, r32(c + 48));
                scan(0, |u| {
                    if type_matches(u, c + 16) && near(read_unaligned((u + co) as *const i16) as i32 as u32, tg) {
                        w32(c + C_SAT, 1);
                        celebrate(c);
                        return true;
                    }
                    false
                });
            }
            r32(c + C_SAT) != 0
        }
        K_VTIMER | K_DTIMER => r32(game() + TICKS) >= r32(c + 12),
        K_DALL_KILLED => {
            let mut any = false;
            scan(0, |u| {
                if can_be_counted(u) {
                    any = true;
                }
                any
            });
            w32(c + C_SAT, if any { 0 } else { 1 });
            !any
        }
        K_DPASS_X | K_DPASS_Z => {
            if r32(c + C_SAT) == 0 {
                let co = if k == K_DPASS_X { U_CELL } else { U_CELL + 2 };
                let tg = r32(c + 16);
                scan(1, |u| {
                    if near(read_unaligned((u + co) as *const i16) as i32 as u32, tg) {
                        w32(c + C_SAT, 1);
                        return true;
                    }
                    false
                });
            }
            r32(c + C_SAT) != 0
        }
        _ => r32(c + C_SAT) != 0,
    }
}

unsafe fn conds() -> u32 {
    rf_ref(gr32(CONDS))
}

/// A victory check (`victory` true) or a defeat check.
unsafe fn check(victory: bool, l: u32) -> bool {
    let cs = conds();
    if cs == 0 || r32(cs + MC_ACTIVE) == 0 {
        return false;
    }
    let g = get_game_type();
    match g {
        1 => {
            let (list, cnt) = if victory { (cs, cs + MC_VCOUNT) } else { (cs + MC_DEFEAT, cs + MC_DCOUNT) };
            if r32(cnt) == 0 {
                if victory {
                    let a = sim_alloc(12);
                    if a == 0 {
                        return false;
                    }
                    w32(a, r32(CLASS_TABLE + 4 * 34));
                    w32(list, off_of(a));
                } else {
                    let a = sim_alloc(16);
                    if a == 0 {
                        return false;
                    }
                    w32(a, r32(CLASS_TABLE + 4 * 6));
                    w32(a + 12, r32(CLASS_TABLE + 4 * 7));
                    w32(list, off_of(a));
                }
                w32(cnt, 1);
            }
            let n = (r32(cnt) as i32).clamp(0, 16) as u32;
            if victory {
                for i in 0..n {
                    let c = rf_ref(r32(list + 4 * i));
                    if c == 0 || !met(c) {
                        return false;
                    }
                }
                true
            } else {
                for i in 0..n {
                    let c = rf_ref(r32(list + 4 * i));
                    if c != 0 && met(c) {
                        return true;
                    }
                }
                false
            }
        }
        2 | 3 => {
            if !victory {
                return r16(player(l) + P_UCOUNT) == 0;
            }
            if g == 2 {
                let la = player(l);
                for i in 0..10 {
                    if i != l && r8(la + P_ALLIED + i) == 0 && r16(player(i) + P_UCOUNT) != 0 {
                        return false;
                    }
                }
                true
            } else {
                allied_victory(l)
            }
        }
        _ => false,
    }
}

unsafe fn allied_victory(l: u32) -> bool {
    if r32(game() + CMD_DEATH) == 2 {
        return false;
    }
    for i in 0..10 {
        if i == l || !plays(i) || info_flag40(i) {
            continue;
        }
        let pi = player(i);
        if r32(pi + P_UCREATED) == 0 {
            return false;
        }
        if r16(pi + P_UCOUNT) != 0 {
            let la = player(l);
            if info8(i, I_F9D) & 2 == 0
                || info8(l, I_F9D) & 2 == 0
                || r8(la + P_ALLIED + i) == 0
                || r8(la + P_ALLIED_BY + i) == 0
            {
                return false;
            }
            for j in 0..10 {
                if still_in(j) && r8(pi + P_ALLIED + j) == 0 {
                    return false;
                }
            }
        }
    }
    true
}

/// The died (`captured` false) or captured notice of the unit `u` to every condition.
unsafe fn notice(u: u32, captured: bool) {
    let cs = conds();
    let vc = (r32(cs + MC_VCOUNT) as i32).clamp(0, 16) as u32;
    let dc = (r32(cs + MC_DCOUNT) as i32).clamp(0, 16) as u32;
    for i in 0..(vc + dc) {
        let c = if i < vc { rf_ref(r32(cs + 4 * i)) } else { rf_ref(r32(cs + MC_DEFEAT + 4 * (i - vc))) };
        if c != 0 {
            notice_one(c, u, captured);
        }
    }
}

unsafe fn notice_one(c: u32, u: u32, captured: bool) {
    let k = class_of(c);
    let uname = def_name(u);
    let pidx = r8(u + U_PIDX);
    if captured {
        if k == K_VCAPTURE && pidx == 1 && names_match(c + 12, uname) {
            w32(c + C_SAT, 1);
            celebrate(c);
        }
        return;
    }
    match k {
        K_VKILL_CMDR => {
            if pidx == 1 && names_match(uname, commander_name(u)) {
                w32(c + C_SAT, 1);
                celebrate(c);
            }
        }
        K_VKILL_MOBILE => {
            if pidx == 1 && r32(u + U_MOTION) != 0 {
                w32(c + 16, 0);
                scan(1, |v| {
                    if r32(v + U_MOTION) != 0 {
                        w32(c + 16, r32(c + 16).wrapping_add(1));
                    }
                    (r32(c + 16) as i32) > 1
                });
                if (r32(c + 16) as i32) <= 1 {
                    w32(c + C_SAT, 1);
                    celebrate(c);
                }
            }
        }
        K_VKILL_OF_TYPE => {
            if r32(c + C_SAT) == 0 && pidx == 1 && names_match(c + 16, uname) {
                let id = find_unit_type_id(c + 16) as u32 & 0xffff;
                w16(c + 48, id);
                w32(c + 50, 0);
                scan(1, |v| {
                    if r16(v + U_DEFIDX) == id {
                        w32(c + 50, r32(c + 50).wrapping_add(1));
                    }
                    (r32(c + 50) as i32) > 1
                });
                if (r32(c + 50) as i32) <= 1 {
                    w32(c + C_SAT, 1);
                    celebrate(c);
                }
            }
        }
        K_VKILL_TYPE => {
            if (r32(c + 44) as i32) > 0 && pidx == 1 && names_match(c + 12, uname) {
                let n = (r32(c + 44) as i32).wrapping_sub(1);
                w32(c + 44, n as u32);
                if n <= 0 {
                    w32(c + C_SAT, 1);
                    celebrate(c);
                }
            }
        }
        K_DCMDR => {
            if pidx == 0 && names_match(uname, commander_name(u)) {
                w32(c + C_SAT, 1);
            }
        }
        K_DTYPE => {
            if names_match(c + 12, uname) {
                let n = (r32(c + 44) as i32).wrapping_sub(1);
                w32(c + 44, n as u32);
                if n <= 0 {
                    w32(c + C_SAT, 1);
                }
            }
        }
        K_DALL_OF_TYPE => {
            if names_match(c + 16, uname) {
                let id = find_unit_type_id(c + 16) as u32 & 0xffff;
                w16(c + 48, id);
                w32(c + 50, 0);
                for p in 0..2 {
                    scan(p, |v| {
                        if r16(v + U_DEFIDX) == id {
                            w32(c + 50, r32(c + 50).wrapping_add(1));
                        }
                        (r32(c + 50) as i32) > 1
                    });
                }
                if (r32(c + 50) as i32) <= 1 {
                    w32(c + C_SAT, 1);
                }
            }
        }
        _ => {}
    }
}

// ---- effects ----

unsafe fn emit_recalculate() {
    let e = [133u32, 1];
    emit(e.as_ptr(), 8);
}

unsafe fn emit_income(player: u32, unit: u32, resources: u32, energy: f32, metal: f32) {
    let e = [4u32, player, unit, resources, energy.to_bits(), metal.to_bits()];
    emit(e.as_ptr(), 24);
}

// ---- the rank pass ----

unsafe fn counted_for_rank(p: u32) -> bool {
    let a = player(p);
    plays(p) && !(r16(a + P_UCOUNT) == 0 && r32(a + P_UCREATED) != 0) && !info_flag40(p)
}

unsafe fn rank_pass() {
    let n = r16(game() + NUM_PLAYERS);
    for i in 0..n {
        let mut held = false;
        for p in 0..10 {
            if counted_for_rank(p) && r8(player(p) + P_RANK) == i {
                held = true;
                break;
            }
        }
        if !held {
            for p in 0..10 {
                if counted_for_rank(p) {
                    let a = player(p) + P_RANK;
                    let r = r8(a);
                    if r > i {
                        w8(a, r - 1);
                    }
                }
            }
        }
    }
}

// ---- the per-player update ----

unsafe fn watch_mode(l: u32) {
    let g2 = get_game_type();
    let h = host_slot();
    let la = player(l);
    let ai = count_ai();
    let w = g2 == 3 && r8(la + P_REJECT) == 0 && (info8(h, I_F9B) & 0x80 != 0 || ai != 0);
    if w {
        let il = info_of(l);
        if il != 0 {
            w8(il + I_F9B, r8(il + I_F9B) | 0x40);
        }
        w16(game() + MAP_FLAGS, r16(game() + MAP_FLAGS) & !3);
        emit_recalculate();
        broadcast_player_info();
        if ai == 0 {
            let a = [l];
            record_sim_event(25, 0, a.as_ptr(), 1);
        } else if count_combat() != 0 {
            let a = [l];
            record_sim_event(26, 0, a.as_ptr(), 1);
            w8(game() + END_VICT, 0);
        }
    } else {
        let mut f = r16(game() + END_FLAGS) | 4;
        if r8(la + P_REJECT) == 0 {
            f |= 0x40;
        }
        w16(game() + END_FLAGS, f);
        w8(game() + END_VICT, 0);
    }
}

unsafe fn respawn(l: u32) {
    let h = host_slot();
    let hinfo = info_of(h);
    let s = info8(l, I_SIDE);
    // K10 (open): a side of 5 or more has no commander name, as in `commander_name`, so nothing is respawned.
    if s >= 5 {
        return;
    }
    let t = find_unit_type_id(game() + SIDEDEFS + 562u32.wrapping_mul(s) + 34) as u32 & 0xffff;
    let d = rf_ref(gr32(DEFS)).wrapping_add(585u32.wrapping_mul(t));
    let bx = gr32(BASE_X) as i32;
    let by = gr32(BASE_Y) as i32;
    let cx = bx / 10;
    let cz = by / 10;
    let hh = gr32(HEIGHT).wrapping_mul(65536);
    let hw = gr32(WIDTH).wrapping_mul(65536);
    let sea = r8(game() + SEA) as i32;
    let mut pos = [0u32; 3];
    let mut tries = 0;
    while tries < 9999 {
        tries += 1;
        let a = random_int(bx.wrapping_sub(cx.wrapping_mul(2)));
        let b = random_int(by.wrapping_sub(cz.wrapping_mul(2)));
        pos[0] = (a.wrapping_add(cx) as u32).wrapping_mul(65536);
        pos[1] = 0;
        pos[2] = (b.wrapping_add(cz) as u32).wrapping_mul(65536);
        let mut ok = 0;
        let mut z = pos[2].wrapping_sub(hh);
        for _ in 0..3 {
            let mut x = pos[0].wrapping_sub(hw);
            for _ in 0..3 {
                let cell = [((x >> 20) & 0xffff) | (((z >> 20) & 0xffff) << 16)];
                if can_place_unit_footprint(d, 0, cell.as_ptr(), 1) != 0 {
                    ok += 1;
                }
                x = x.wrapping_add(hw);
            }
            z = z.wrapping_add(hh);
        }
        if ok == 9 && (find_feature_at_pos(pos.as_ptr(), 0, 0) as u32 & 0xffff) == 0xffff {
            let mut mp = [0u32; 31];
            get_mission_params(mp.as_mut_ptr());
            if mp[5] == 0 || get_cell_mean_height(pos.as_ptr()) > sea {
                break;
            }
        }
    }
    let u = create_unit(l as i32, t as i32, pos.as_ptr(), 1, 1, 0);
    let la = player(l);
    w16(la + P_FLAGS, r16(la + P_FLAGS) | 1);
    let he = if hinfo == 0 { 0 } else { r16(hinfo + I_ENERGY) } as i32;
    let hm = if hinfo == 0 { 0 } else { r16(hinfo + I_METAL) } as i32;
    let eb = (he * 100).max(200);
    let mb = (hm * 100).max(200);
    w32(la + P_ESB, (eb as f32).to_bits());
    w32(la + P_MSB, (mb as f32).to_bits());
    if u != 0 {
        let pi = r8(u + U_PIDX);
        let uo = off_of(u);
        emit_income(pi, uo, 1, (he as f32) * 100.0, 0.0);
        emit_income(pi, uo, 2, 0.0, (hm as f32) * 100.0);
        emit_recalculate();
        let a = [1u32];
        record_sim_event(19, 0, a.as_ptr(), 1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn UpdatePlayerHead(pl: i32) -> i32 {
    let p = pl as u32 & 0xff;
    (p < 10 && plays(p)) as i32
}

#[no_mangle]
pub unsafe extern "C" fn UpdatePlayerBody(pl: i32, _stream: i32) -> i32 {
    let p = pl as u32 & 0xff;
    if p > 9 {
        return 0;
    }
    let clk = region() + 4 + 4 * p;
    if r32(clk) > r32(game() + TICKS) {
        return 0;
    }
    w32(clk, r32(clk).wrapping_add(30));
    let l = r8(game() + LOCAL);
    if p == l {
        let g = get_game_type();
        if g == 1 {
            if check(true, l) {
                advance(1);
            } else if check(false, l) {
                advance(0);
            }
        } else if r32(player(l) + P_ACTIVE) != 0 && info_flag40(l) {
            if check(true, l) {
                advance(1);
            }
        } else if !check(false, l) {
            if check(true, l) {
                advance(1);
            }
        } else {
            let c = countdown();
            if c < 0 {
                set_countdown(4);
            } else if c >= 1 {
                set_countdown(c - 1);
            } else {
                set_countdown(-1);
                if r32(game() + CMD_DEATH) == 2 {
                    respawn(l);
                } else {
                    watch_mode(l);
                }
            }
        }
    }
    if still_in(p) && matches!(r8(player(p) + P_TYPE), 1 | 2) && r16(game() + END_FLAGS) & 4 == 0 && countdown() < 0 {
        2
    } else {
        1
    }
}

#[no_mangle]
pub unsafe extern "C" fn UpdatePlayerTail(pl: i32) {
    let p = pl as u32 & 0xff;
    if p == r8(game() + PINDEX) && get_game_type() == 3 {
        let a = sg() + ECON_TICK;
        let v = r32(a).wrapping_add(1);
        w32(a, v);
        if v & 3 == 0 {
            broadcast_player_economy(player(p));
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn UpdatePlayersFinish() {
    if r32(sg() + RANK_QUIRK) != 0 {
        rank_pass();
    }
    if get_game_type() == 3 && r32(game() + CMD_DEATH) != 2 && count_combat() == 0 {
        advance(0);
    }
}

#[no_mangle]
pub unsafe extern "C" fn DeactivateConditions(conditions: u32) {
    if conditions != 0 {
        w32(conditions + MC_ACTIVE, 0);
    }
}

#[no_mangle]
pub unsafe extern "C" fn InitPlayers() {
    for p in 0..10u32 {
        let a = player(p);
        if r8(a + P_TYPE) == 0 {
            continue;
        }
        let t = gr32(TICKS);
        w32(region() + 4 + 4 * p, t);
        w32(region() + 44 + 4 * p, t);
        w32(a + P_DISPLAY, t);
        if r32(a + P_ECON) == 0 {
            let e = sim_alloc(52);
            w32(a + P_ECON, off_of(e));
        }
        let ev = [0u32, p, 0];
        emit(ev.as_ptr(), 12);
        let w = (gr32(WIDTH) as i32) / 2;
        let h = (gr32(HEIGHT) as i32) / 2;
        let n = (h.wrapping_mul(w).wrapping_add(7) & !7) as u32;
        w32(a + 128, w as u32);
        w32(a + 132, h as u32);
        w32(a + 136, n);
        if n != 0 {
            let x = sim_alloc(n as i32);
            w32(a + 124, off_of(x));
        } else {
            w32(a + 124, 0);
        }
        for o in [140u32, 144, 148, 152, 156, 160, 164, 168, 228, 232] {
            w32(a + o, 0);
        }
        for o in [172u32, 180, 188, 196, 204, 212] {
            w32(a + o, 0);
            w32(a + o + 4, 0);
        }
        w16(a + P_FLAGS, r16(a + P_FLAGS) & !1);
        w16(a + 252, 0);
        w16(a + 254, 0);
        w16(a + 260, 0);
        w16(a + 262, 0);
        w16(a + 256, 0xffff);
        w16(a + 258, 0xffff);
        create_squads(a);
        if r32(a + P_ACTIVE) == 0 || r8(a + P_TYPE) != 3 {
            let i = r8(a + P_INDEX) as i32;
            create_squad_manager(a);
            create_player_ai(i);
            create_unit_index(i);
            create_factory_index(i);
        }
    }
    load_profiles();
}

#[no_mangle]
pub unsafe extern "C" fn RegionSize(_info: u32) -> i32 {
    84
}

#[no_mangle]
pub unsafe extern "C" fn Init(_info: u32, region: u32, _size: i32) {
    w16(region, 0xffff);
}

#[no_mangle]
pub unsafe extern "C" fn Shutdown() -> u32 {
    // Not a spec behaviour: a volatile read of a function pointer keeps the table import and the element segment of ABI 9.1.
    let f = read_volatile(&raw const KEEP_TABLE);
    let _ = f;
    // Likewise for the import of `LoadAlloc`, which the entry lists and no slot calls.
    let g = read_volatile(&raw const KEEP_LOAD);
    let _ = g;
    region()
}

static KEEP_LOAD: [unsafe extern "C" fn(i32) -> u32; 1] = [load_alloc];
static KEEP_TABLE: [unsafe extern "C" fn(); 1] = [UpdatePlayers];

// ---- the pass ----

unsafe fn pass(stream: i32) {
    pathfinding_step();
    let mut pts = core::mem::MaybeUninit::<[u32; 64]>::uninit();
    let pts = pts.as_mut_ptr() as *mut u32;
    loop {
        let mut ev = [0u32; 7];
        let n = pathfinding_poll(ev.as_mut_ptr(), 28, pts, 64);
        if n < 20 {
            break;
        }
        apply_path_event(ev.as_ptr(), if n > 28 { 28 } else { n }, pts as *const u32);
    }
    for p in 0..10u32 {
        sched_pass_deliver(4);
        if UpdatePlayerHead(p as i32) == 0 {
            continue;
        }
        sched_pass_deliver(10);
        update_squads(p as i32);
        sched_pass_deliver(11);
        refresh_unit_index(p as i32);
        sched_pass_deliver(2);
        refresh_factory_index(p as i32);
        sched_pass_deliver(10);
        update_player_ai(p as i32);
        let b = r32(player(p) + P_UBEGIN);
        if b != 0 {
            let mut u = b;
            while u <= r32(player(p) + P_UEND) && u.wrapping_add(280) > u {
                let ua = rf_ref(u);
                if r32(ua + U_FLAGS) & 0x1000_0000 != 0 {
                    sched_pass_deliver(11);
                    update_unit_line_of_sight(ua);
                }
                u = u.wrapping_add(280);
            }
        }
        if p == r8(game() + PINDEX) {
            sched_pass_deliver(11);
            record_radar_units();
        }
        sched_pass_deliver(4);
        let bd = UpdatePlayerBody(p as i32, stream);
        if bd == 0 {
            continue;
        }
        if bd == 2 {
            sched_pass_deliver(1);
            update_player_economy(p as i32);
        }
        if p == r8(game() + PINDEX) {
            sched_pass_deliver(11);
            update_sensor_radar_and_cloak();
            sched_pass_deliver(11);
            record_radar_mapped();
        }
        sched_pass_deliver(4);
        UpdatePlayerTail(p as i32);
    }
    sched_pass_deliver(4);
    UpdatePlayersFinish();
}

#[no_mangle]
pub unsafe extern "C" fn UpdatePlayers() {
    pass(0);
}

#[no_mangle]
pub unsafe extern "C" fn UpdatePlayersOnStream(stream: i32) {
    pass(stream);
}

// ---- Apply ----

fn event_size(kind: u32) -> u32 {
    match kind {
        192 => 48,
        193 => 12,
        196 => 28,
        197 => 24,
        198 => 16,
        199 => 12,
        201 => 16,
        203 | 204 => 12,
        206 => 16,
        208 | 209 => 12,
        210 => 48,
        _ => 8,
    }
}

#[no_mangle]
pub unsafe extern "C" fn Apply(event: u32, size: i32) -> i32 {
    let size = size as u32;
    if size < 8 || size > 0x7fff_ffff {
        return 0;
    }
    let kind = r32(event);
    if size < event_size(kind) {
        return 0;
    }
    let u = rf_ref(r32(event + 4));
    let cs = conds();
    match kind {
        192 => {
            let r = r32(event + 8);
            if u == 0 || r > 9 || cs == 0 {
                return 0;
            }
            give_unit(event, u, r)
        }
        193 => {
            let k = r32(event + 8);
            if k > 10 {
                return 0;
            }
            kill_units(k);
            1
        }
        194 => (u != 0 && cs != 0) as i32,
        195 => {
            if u == 0 || cs == 0 {
                return 0;
            }
            notice(u, false);
            1
        }
        196 => transfer(event),
        197 => {
            let p = r32(event + 8);
            let res = r32(event + 12);
            if p > 9 || res > 1 {
                return 0;
            }
            let a = player(p) + if res == 0 { P_ENERGY } else { P_METAL };
            let amount = rf(event + 20);
            if r32(event + 16) == 0 {
                w32(a, amount.to_bits());
            } else {
                w32(a, (rf(a) + amount).to_bits());
            }
            1
        }
        198 => {
            let p = r32(event + 8);
            if p > 9 {
                return 0;
            }
            let t = r32(event + 12);
            w8(player(p) + P_TYPE, t);
            if t != 3 {
                let ip = info_of(p);
                if ip != 0 {
                    w8(ip + I_KIND, t);
                }
            }
            1
        }
        199 => {
            let v = r32(event + 8);
            if v > 1 {
                return 0;
            }
            end_match(v);
            1
        }
        200 => {
            if cs == 0 {
                return 0;
            }
            w32(cs + MC_ACTIVE, 0);
            1
        }
        201 => {
            let clear = r32(event + 8);
            let set = r32(event + 12);
            if (clear | set) & !0x788 != 0 {
                return 0;
            }
            let a = game() + UI_OPT;
            w16(a, (r16(a) & !clear) | set);
            1
        }
        202 => {
            w16(game() + END_FLAGS, r16(game() + END_FLAGS) | 4);
            1
        }
        203 | 204 => {
            let p = r32(event + 8);
            if p > 9 || !plays(p) {
                return 0;
            }
            if kind == 203 {
                w8(game() + LOCAL, p);
            }
            w8(game() + PINDEX, p);
            1
        }
        205 => {
            if r32(sg() + RANK_QUIRK) != 0 {
                return 0;
            }
            rank_pass();
            1
        }
        206 => {
            let p = r32(event + 8);
            if p > 9 || r32(player(p) + P_ACTIVE) == 0 {
                return 0;
            }
            let ip = info_of(p);
            if ip == 0 {
                return 0;
            }
            let b = r8(ip + I_F9B) & !0x80;
            w8(ip + I_F9B, if r32(event + 12) != 0 { b | 0x80 } else { b });
            broadcast_player_info();
            1
        }
        _ => 0,
    }
}

unsafe fn give_unit(event: u32, u: u32, r: u32) -> i32 {
    let o = rf_ref(r32(u + U_PLAYER));
    let ra = player(r);
    if o == ra {
        return 0;
    }
    let fl = r32(u + U_FLAGS);
    if fl & 0x1000_0000 == 0 || fl & 0x4000 != 0 {
        return 0;
    }
    let o_plays = o != 0 && r32(o + P_ACTIVE) != 0 && matches!(r8(o + P_TYPE), 1 | 2);
    let r_active = r32(ra + P_ACTIVE) != 0;
    let rt = r8(ra + P_TYPE);
    notice(u, true);
    let uo = off_of(u);
    if o_plays && !r_active {
        0
    } else if o_plays && rt == 3 {
        let e = [209u32, uo, r];
        emit(e.as_ptr(), 12);
        1
    } else if !r_active || !(rt == 1 || rt == 2) {
        0
    } else {
        let mut e = [0u32; 12];
        e[0] = 210;
        e[1] = uo;
        e[2] = r;
        for i in 0..9 {
            e[3 + i] = r32(event + 12 + 4 * i as u32);
        }
        emit(e.as_ptr(), 48);
        1
    }
}

unsafe fn kill_units(k: u32) {
    let pa = player(k);
    if r16(pa + P_UCOUNT) == 0 {
        return;
    }
    let b = r32(pa + P_UBEGIN);
    if b == 0 {
        return;
    }
    let e = r32(pa + P_UEND);
    let mut u = b;
    while u <= e && u.wrapping_add(280) > u {
        let ua = rf_ref(u);
        let fl = r32(ua + U_FLAGS);
        if fl & 0x1000_0000 != 0 && fl & 0x4000 == 0 {
            let up = rf_ref(r32(ua + U_PLAYER));
            let self_destruct = if up != 0 && r32(up + P_ACTIVE) != 0 && matches!(r8(up + P_TYPE), 1 | 2) { 0 } else { 1 };
            let ev = [208u32, u, self_destruct];
            emit(ev.as_ptr(), 12);
        }
        u = u.wrapping_add(280);
    }
}

unsafe fn transfer(event: u32) -> i32 {
    let f = r32(event + 8);
    let t = r32(event + 12);
    let res = r32(event + 16);
    let mut a = rf(event + 20);
    let n = r32(event + 24);
    if f > 10 || t > 10 || res > 1 {
        return 0;
    }
    if f == 10 || t == 10 {
        return 0;
    }
    let (resources, e, m);
    if n != 0 {
        let store = rf(player(f) + if res == 0 { P_ENERGY } else { P_METAL });
        if a > store {
            a = store;
        }
        if a == 0.0 {
            return 0;
        }
    } else if a == 0.0 {
        return 0;
    }
    if res == 0 {
        resources = 1;
        e = a;
        m = 0.0;
    } else {
        resources = 2;
        e = 0.0;
        m = a;
    }
    if n != 0 {
        let sp = [3u32, f, 0, resources, e.to_bits(), m.to_bits()];
        economy_spend(sp.as_ptr());
        emit_income(t, 0, resources, e, m);
        if res == 0 {
            send_share_metal(f as i32, t as i32, a);
        } else {
            send_share_energy(f as i32, t as i32, a);
        }
    } else {
        emit_income(t, 0, resources, e, m);
    }
    1
}
