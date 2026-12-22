// The units subsystem as a WebAssembly module, written from specs/units.md and the data kit.
#![no_std]
#![allow(non_snake_case, non_upper_case_globals, static_mut_refs)]

mod atof;
#[cfg(feature = "mods")]
mod ckeys;
mod load;
mod math;
mod sine;

use core::ptr::{read_unaligned, read_volatile, write_unaligned};

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

// ---------------------------------------------------------------- imports

#[link(wasm_import_module = "los_radar")]
extern "C" {
    #[link_name = "GetMapCell"]
    fn los_get_map_cell(x: i32, y: i32) -> u32;
}
#[link(wasm_import_module = "map")]
extern "C" {
    #[link_name = "GetGroundHeight"]
    fn map_get_ground_height(pos: u32) -> i32;
}
#[link(wasm_import_module = "mission")]
extern "C" {
    #[link_name = "GetGameType"]
    fn mission_get_game_type() -> i32;
    #[link_name = "GetMissionParams"]
    fn mission_get_mission_params(p: u32);
}
#[link(wasm_import_module = "network")]
extern "C" {
    #[link_name = "SendNewUnit"]
    fn net_send_new_unit(u: u32);
    #[link_name = "SendBuilderLink"]
    fn net_send_builder_link(b: u32, t: u32);
    #[link_name = "SendUnitKilled"]
    fn net_send_unit_killed(u: u32, v: i32, w: i32, k: i32);
    #[link_name = "SendAttach"]
    fn net_send_attach(u: u32, t: u32, piece: i32, mode: i32);
    #[link_name = "SendOwnershipTransfer"]
    fn net_send_ownership_transfer(u: u32, t: u32);
    #[link_name = "SendActivateFlags"]
    fn net_send_activate_flags(u: u32);
    #[link_name = "SendUnitStates"]
    fn net_send_unit_states(p: u32);
}
#[link(wasm_import_module = "features")]
extern "C" {
    #[link_name = "Place"]
    fn features_place(q: u32) -> i32;
}
#[link(wasm_import_module = "movement")]
extern "C" {
    #[link_name = "UpdateMotion"]
    fn movement_update_motion(u: u32);
}
#[link(wasm_import_module = "orders")]
extern "C" {
    #[link_name = "GetOrderFlags"]
    fn orders_get_order_flags(u: u32) -> i32;
    #[link_name = "RunOrders"]
    fn orders_run_orders(u: u32);
    #[link_name = "RunSecondaryOrders"]
    fn orders_run_secondary_orders(u: u32);
}
#[link(wasm_import_module = "weapons")]
extern "C" {
    #[link_name = "UpdateUnitWeapons"]
    fn weapons_update_unit_weapons(u: u32);
}
#[link(wasm_import_module = "scripts")]
extern "C" {
    #[link_name = "RunScripts"]
    fn scripts_run_scripts(s: u32, n: i32);
    #[link_name = "QueryScript"]
    fn scripts_query_script(s: u32, name: u32, a: u32, b: u32, c: u32, d: u32) -> i32;
    #[link_name = "CreateObjectState"]
    fn scripts_create_object_state(m: u32) -> u32;
    #[link_name = "FreeObjectState"]
    fn scripts_free_object_state(s: u32);
    #[link_name = "NewUnitScript"]
    fn scripts_new_unit_script(u: u32);
    #[link_name = "SetCob"]
    fn scripts_set_cob(s: u32, def: u32);
    #[link_name = "CreatePlayerObjectState"]
    fn scripts_create_player_object_state(m: u32, def: u32, u: u32) -> u32;
    #[link_name = "SetObjectState"]
    fn scripts_set_object_state(s: u32, st: u32);
    #[link_name = "DeleteScript"]
    fn scripts_delete_script(s: u32);
}
#[link(wasm_import_module = "economy")]
extern "C" {
    #[link_name = "UpdateMetalExtraction"]
    fn economy_update_metal_extraction(u: i32);
    #[link_name = "RequestGranted"]
    fn economy_request_granted(u: i32, r: i32) -> i32;
}
#[cfg(feature = "mods")]
#[link(wasm_import_module = "hooks")]
extern "C" {
    #[link_name = "Raise"]
    fn hooks_raise(hook: i32, args: u32, count: i32, answers: u32) -> i32;
}
#[link(wasm_import_module = "services")]
extern "C" {
    #[link_name = "RandomInt"]
    fn svc_random_int(n: i32) -> i32;
    #[link_name = "SimAlloc"]
    fn svc_sim_alloc(n: i32) -> u32;
    #[link_name = "SimFree"]
    fn svc_sim_free(p: u32);
    #[link_name = "SchedPassDeliver"]
    fn svc_sched_pass_deliver(m: i32);
    #[link_name = "RecordSimEvent"]
    fn svc_record_sim_event(kind: i32, flags: i32, args: u32, count: i32);
    #[link_name = "GetSlotDpid"]
    fn svc_get_slot_dpid(s: i32) -> i32;
    #[link_name = "FindSlotByDpid"]
    fn svc_find_slot_by_dpid(d: i32) -> i32;
    #[link_name = "Emit"]
    fn svc_emit(p: u32, size: i32);
}

// ---------------------------------------------------------------- data words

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

// A function pointer in a static keeps the table import and its element segment (ABI 9.1).
extern "C" fn table_anchor() {}
static ANCHOR: [extern "C" fn(); 1] = [table_anchor];

// ---------------------------------------------------------------- raw access

#[inline(always)]
unsafe fn r8(a: u32) -> u32 {
    read_unaligned(a as *const u8) as u32
}
#[inline(always)]
unsafe fn r16(a: u32) -> u32 {
    read_unaligned(a as *const u16) as u32
}
#[inline(always)]
unsafe fn r16s(a: u32) -> i32 {
    read_unaligned(a as *const i16) as i32
}
#[inline(always)]
unsafe fn r32(a: u32) -> u32 {
    read_unaligned(a as *const u32)
}
#[inline(always)]
unsafe fn rf(a: u32) -> f32 {
    f32::from_bits(read_unaligned(a as *const u32))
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
unsafe fn bb() -> u32 {
    read_volatile(&g_blockBase)
}
#[inline(always)]
unsafe fn game() -> u32 {
    read_volatile(&g_game)
}
#[inline(always)]
unsafe fn sim() -> u32 {
    read_volatile(&g_simGlobals)
}
/// A block offset as an address (0 stays 0).
#[inline(always)]
unsafe fn ad(off: u32) -> u32 {
    if off == 0 {
        0
    } else {
        bb().wrapping_add(off)
    }
}
/// An address as a block offset (0 stays 0).
#[inline(always)]
unsafe fn of(a: u32) -> u32 {
    if a == 0 {
        0
    } else {
        a.wrapping_sub(bb())
    }
}

// Game
const G_TICKS: u32 = 232007;
const G_NETFLAGS: u32 = 10820;
const G_PLAYERS: u32 = 7011;
const PLAYER_SIZE: u32 = 331;
const G_WIDTH: u32 = 82483;
const G_HEIGHT: u32 = 82487;
const G_SEA: u32 = 82559;
const G_MAPFLAGS: u32 = 82561;
const G_PLAYERINDEX: u32 = 10819;
const G_LOCAL: u32 = 10818;
const G_CMDDEATH: u32 = 229110;
const G_WINDDIR: u32 = 229080;
const G_WINDSPEED: u32 = 229082;
const G_WINDENABLED: u32 = 229090;
const G_DEFCOUNT: u32 = 82831;
const G_DEFS: u32 = 82843;
const G_TYPES: u32 = 82807;
const G_CELLS: u32 = 82567;
const G_FEATURES: u32 = 82543;
const G_SIDEDEFS: u32 = 229181;
const SIDEDEF_SIZE: u32 = 562;
const G_UNITS: u32 = 82775;
const G_UNITSEND: u32 = 82779;
const G_F14353: u32 = 82771;
const G_FLAGS37EBE: u32 = 229054;
// Player
const P_ACTIVE: u32 = 0;
const P_ID: u32 = 4;
const P_SYNCTICK: u32 = 24;
const P_INFO: u32 = 39;
const P_UBEGIN: u32 = 103;
const P_UEND: u32 = 107;
const P_TYPE: u32 = 115;
const P_KILLS: u32 = 252;
const P_LOSSES: u32 = 254;
const P_CKILLS: u32 = 260;
const P_CLOSSES: u32 = 262;
const P_ALLIED: u32 = 264;
const P_SHAREVISION: u32 = 297;
const P_UCREATED: u32 = 320;
const P_UCOUNT: u32 = 324;
const P_INDEX: u32 = 326;
const P_RANK: u32 = 328;
const P_FLAGS: u32 = 329;
// Unit
const U_SIZE: u32 = 280;
const U_MOTION: u32 = 0;
const U_WEAPONS: u32 = 4;
const U_BANK: u32 = 100;
const U_HEADING: u32 = 102;
const U_PITCH: u32 = 104;
const U_POS: u32 = 106;
const U_POSY: u32 = 110;
const U_YWHOLE: u32 = 112;
const U_CELL: u32 = 118;
const U_FOOT: u32 = 126;
const U_CARRIER: u32 = 134;
const U_CARGO: u32 = 138;
const U_CARGONEXT: u32 = 142;
const U_DEF: u32 = 146;
const U_PLAYER: u32 = 150;
const U_SCRIPT: u32 = 154;
const U_STATE: u32 = 158;
const U_HEAD: u32 = 162;
const U_DEFINDEX: u32 = 166;
const U_ID: u32 = 168;
const U_HOVER: u32 = 170;
const U_GROUP: u32 = 172;
const U_WORKTIME: u32 = 176;
const U_KILLCOUNT: u32 = 184;
const U_NETDIRTY: u32 = 186;
const U_OWNER: u32 = 236;
const U_ATTACKER: u32 = 240;
const U_LASTSLOT: u32 = 244;
const U_LASTDMG: u32 = 245;
const U_HPCT: u32 = 246;
const U_PREVHPCT: u32 = 247;
const U_TPIECE: u32 = 249;
const U_RECENT: u32 = 250;
const U_HOLDOFF: u32 = 251;
const U_PINDEX: u32 = 255;
const U_UNFIN: u32 = 256;
const U_BUILDLEFT: u32 = 260;
const U_HEALTH: u32 = 264;
const U_SFX: u32 = 266;
const U_ACTIVATE: u32 = 270;
const U_COB: u32 = 271;
const U_FLAGS: u32 = 272;
const U_ZBUF: u32 = 276;
// UnitDef
const D_SIZE: u32 = 585;
const D_NAME: u32 = 32;
const D_ORIGIN: u32 = 330;
const D_IDS: u32 = 342;
const D_MAXTHIS: u32 = 346;
const D_MODELMAXY: u32 = 366;
const D_MODELMAXYHIGH: u32 = 368;
const D_ENERGY: u32 = 390;
const D_METAL: u32 = 394;
const D_DATA: u32 = 398;
const D_MAXVEL: u32 = 402;
const D_CORPSE: u32 = 444;
const D_MAXWATER: u32 = 446;
const D_MINWATER: u32 = 448;
const D_WIND: u32 = 466;
const D_BUILDTIME: u32 = 490;
const D_MAXHEALTH: u32 = 506;
const D_HEALTIME: u32 = 512;
const D_RANGE: u32 = 514;
const D_BUILDANGLE: u32 = 528;
const D_ID: u32 = 542;
const D_CAPACITY: u32 = 554;
const D_TRANSCAP: u32 = 555;
const D_DRAFT: u32 = 556;
const D_PAGES: u32 = 558;
const D_MOBILE: u32 = 559;
const D_FLAGS1: u32 = 577;
const D_FLAGS2: u32 = 581;

// ---------------------------------------------------------------- game access

#[inline(always)]
unsafe fn tick() -> u32 {
    r32(game() + G_TICKS)
}
#[inline(always)]
unsafe fn sea() -> i32 {
    r8(game() + G_SEA) as i32
}
#[inline(always)]
unsafe fn player_at(i: u32) -> u32 {
    game() + G_PLAYERS + i * PLAYER_SIZE
}
#[inline(always)]
unsafe fn defs_base() -> u32 {
    ad(r32(game() + G_DEFS))
}
#[inline(always)]
unsafe fn def_at(i: u32) -> u32 {
    defs_base() + i * D_SIZE
}
#[inline(always)]
unsafe fn units_base() -> u32 {
    ad(r32(game() + G_UNITS))
}
#[inline(always)]
unsafe fn units_end() -> u32 {
    ad(r32(game() + G_UNITSEND))
}
#[inline(always)]
unsafe fn udef(u: u32) -> u32 {
    ad(r32(u + U_DEF))
}
#[inline(always)]
unsafe fn uplayer(u: u32) -> u32 {
    ad(r32(u + U_PLAYER))
}
#[inline(always)]
unsafe fn flags(u: u32) -> u32 {
    r32(u + U_FLAGS)
}
#[inline(always)]
unsafe fn set_flags_bits(u: u32, set: u32) {
    w32(u + U_FLAGS, flags(u) | set)
}
#[inline(always)]
unsafe fn clr_flags_bits(u: u32, clr: u32) {
    w32(u + U_FLAGS, flags(u) & !clr)
}
#[inline(always)]
unsafe fn alive(u: u32) -> bool {
    flags(u) & 0x1000_0000 != 0
}
#[inline(always)]
unsafe fn dying(u: u32) -> bool {
    flags(u) & 0x4000 != 0
}
#[inline(always)]
unsafe fn f1(d: u32) -> u32 {
    r32(d + D_FLAGS1)
}
#[inline(always)]
unsafe fn f2(d: u32) -> u32 {
    r32(d + D_FLAGS2)
}
#[inline(always)]
unsafe fn simulated(u: u32) -> bool {
    let p = uplayer(u);
    r32(p + P_ACTIVE) != 0 && {
        let t = r8(p + P_TYPE);
        t == 1 || t == 2
    }
}
#[inline(always)]
unsafe fn health(u: u32) -> i32 {
    r16s(u + U_HEALTH)
}
#[inline(always)]
unsafe fn build_left(u: u32) -> f32 {
    rf(u + U_BUILDLEFT)
}

// ---------------------------------------------------------------- effects

unsafe fn emit(w: &[u32]) {
    svc_emit(w.as_ptr() as u32, (w.len() * 4) as i32)
}
unsafe fn event(kind: i32, fl: i32, args: &[u32]) {
    svc_record_sim_event(kind, fl, args.as_ptr() as u32, args.len() as i32)
}
unsafe fn speak(u: u32, k: u32, fl: i32) {
    if alive(u) && !dying(u) {
        event(1, fl, &[r16(u + U_ID), k, 0]);
    }
}
unsafe fn econ_reset(u: u32) {
    emit(&[0, r8(u + U_PINDEX), of(u)]);
}
unsafe fn econ_request(b: u32, r: u32, e: f32, m: f32) {
    emit(&[2, r8(b + U_PINDEX), of(b), r, e.to_bits(), m.to_bits()]);
}
unsafe fn econ_income(u: u32, m: f32) {
    emit(&[4, r8(u + U_PINDEX), of(u), 2, 0, m.to_bits()]);
}
unsafe fn damage(src: u32, u: u32, a: i32, k: u32) {
    emit(&[256, of(u), of(src), a as u32, k, 0]);
}
unsafe fn unit_msg(kind: u32, u: u32) {
    emit(&[kind, of(u)]);
}
unsafe fn status(u: u32, order: u32, fl: u32) {
    emit(&[292, of(u), order, fl]);
}
unsafe fn start(u: u32, name: &[u8], update: u32, arg: Option<u32>) {
    let mut w = [0u32; 19];
    w[0] = 416;
    w[1] = of(u);
    w[2] = if arg.is_some() { 1 } else { 0 };
    let mut i = 0;
    while i < name.len() {
        let wi = 4 + i / 4;
        w[wi] |= (name[i] as u32) << ((i % 4) * 8);
        i += 1;
    }
    w[13] = update;
    if let Some(a) = arg {
        w[14] = 1;
        w[15] = a;
    }
    emit(&w);
}

// ---------------------------------------------------------------- Bits, Height, Place, Attach

unsafe fn notify_refs(u: u32, fl: u32) {
    let mut r = r32(u + U_HEAD);
    let mut n = 0;
    while r != 0 && n < 100000 {
        let ra = ad(r);
        let v = r32(ra + 12);
        if v != 0 {
            status(u, v, fl);
        }
        r = r32(ra + 8);
        n += 1;
    }
}

unsafe fn bits(u: u32, m: u32, s: u32) {
    let o = r8(u + U_ACTIVATE);
    let n = if s != 0 { o | (m & 0xff) } else { o & !(m & 0xff) };
    w8(u + U_ACTIVATE, n);
    if n == o {
        return;
    }
    let g = n & !o;
    let l = o & !n;
    if g & 1 != 0 {
        start(u, b"Activate", 0, None);
        speak(u, 3, 0);
    }
    if l & 1 != 0 {
        start(u, b"Deactivate", 0, None);
        speak(u, 4, 0);
    }
    if g & 8 != 0 {
        start(u, b"StartBuilding", 0, None);
    }
    if l & 8 != 0 {
        start(u, b"StopBuilding", 0, None);
    }
    if g & 4 != 0 {
        speak(u, 14, 0);
        notify_refs(u, 0x10000);
    }
    if l & 4 != 0 {
        speak(u, 15, 0);
    }
    event(15, 0, &[r16(u + U_ID)]);
    if simulated(u) {
        net_send_activate_flags(u);
    }
}

unsafe fn bob(u: u32, k: u32) -> i32 {
    let d = udef(u);
    let ticks = tick();
    let p = ((((ticks & 31) + 8 * k).wrapping_mul(2048)).wrapping_add(r16(u + U_HOVER))) & 0xffff;
    let s = (r32(d + D_MAXVEL) as i32) / 2;
    if s == 0 {
        return 0;
    }
    let mo = ad(r32(u + U_MOTION));
    let speed = r32(mo + 32) as i32;
    let q = if speed < s { speed } else { s };
    let w = ((q as i64 * 65536) / s as i64) as i32;
    let m = 2i32.wrapping_sub((((w as i64) * 2) >> 16) as i32);
    let n = {
        let x = ticks.wrapping_sub(r32(mo + 42));
        if x < 60 {
            x
        } else {
            60
        }
    };
    let m = m.wrapping_sub(((m as u32).wrapping_mul(n) / 60) as i32);
    math::scaled_cosine(p, m)
}

unsafe fn align(u: u32) {
    let g = game();
    let m = r32(ad(r32(g + G_TYPES)) + 4 * r16(u + U_DEFINDEX));
    if m == 0 {
        return;
    }
    let first = r32(m + 12) as i32;
    if first < 0 {
        return;
    }
    if first >= r32(m + 8) as i32 {
        return;
    }
    let f = r32(m + 40).wrapping_add((first as u32).wrapping_mul(32));
    if (r32(f + 4) as i32) < 4 {
        return;
    }
    let idx = r32(f + 12);
    let verts = r32(m + 36);
    let width = r32(g + G_WIDTH);
    let height = r32(g + G_HEIGHT);
    let cells = ad(r32(g + G_CELLS));
    let d = udef(u);
    let hover = f1(d) & 0x1000 != 0 && alive(u) && !dying(u);
    let heading = r16(u + U_HEADING);
    let px = r32(u + U_POS) as i32;
    let pz = r32(u + U_POS + 8) as i32;
    let sl = sea();
    let mut hk = [0i32; 4];
    let mut vx = [0i32; 4];
    let mut vz = [0i32; 4];
    // the four corners turn by one heading: its sine and cosine are found once
    let turn = math::Turn::new(heading);
    let mut k = 0u32;
    while k < 4 {
        let v = verts.wrapping_add(r16(idx + 2 * k).wrapping_mul(12));
        let x = r32(v) as i32;
        let z = r32(v + 8) as i32;
        vx[k as usize] = x;
        vz[k as usize] = z;
        let (rx, rz) = turn.apply(x, z);
        let wx = (rx.wrapping_add(px) >> 16) as i16 as i32;
        let wz = (pz.wrapping_sub(rz) >> 16) as i16 as i32;
        let gx = (wx >> 4) as u32;
        let gz = (wz >> 4) as u32;
        let fx = wx & 15;
        let fz = wz & 15;
        if gx >= width.wrapping_sub(1) || gz >= height.wrapping_sub(1) {
            return;
        }
        let hh = |x: u32, y: u32| -> i32 { r8(cells + (y.wrapping_mul(width).wrapping_add(x)).wrapping_mul(13) + 4) as i32 };
        let h00 = hh(gx, gz);
        let h10 = hh(gx + 1, gz);
        let h01 = hh(gx, gz + 1);
        let h11 = hh(gx + 1, gz + 1);
        let a = h00 + ((h10 - h00) * fx) / 16;
        let b = h01 + ((h11 - h01) * fx) / 16;
        let mut h = a + ((b - a) * fz) / 16;
        if hover {
            if h < sl {
                h = sl;
            }
            h = h.wrapping_add(bob(u, k));
        }
        hk[k as usize] = h;
        k += 1;
    }
    let a = (hk[0].wrapping_add(hk[1])) / 2;
    let c = (hk[2].wrapping_add(hk[3])) / 2;
    w16(u + U_YWHOLE, (a.wrapping_add(c) / 2) as u32);
    let dz = (vz[0].wrapping_sub(vz[3])).wrapping_abs() >> 16;
    let dx = (vx[0].wrapping_sub(vx[1])).wrapping_abs() >> 16;
    w16(u + U_PITCH, math::angle_of_vector(c.wrapping_sub(a), dz as i16 as i32) as u32);
    w16(u + U_BANK, math::angle_of_vector(hk[0].wrapping_sub(hk[1]), dx as i16 as i32) as u32);
}

unsafe fn height(u: u32) {
    let d = udef(u);
    let f = f1(d);
    if flags(u) & 0x10000 != 0 || f & 0x1000 != 0 {
        clr_flags_bits(u, 0x10000);
        if r32(u + U_MOTION) != 0 && flags(u) & 3 == 1 {
            let draft = r8(d + D_DRAFT) as i32;
            if f & 0x100000 != 0 && f & 0x1000 != 0 {
                let h = map_get_ground_height(u + U_POS);
                let lim = sea() - draft;
                let h = if h > lim { h } else { lim };
                w32(u + U_POSY, (h as u32) << 16);
            } else if f & 0x100000 != 0 {
                let h = map_get_ground_height(u + U_POS);
                w32(u + U_POSY, (h as u32) << 16);
            } else if f & 0x80000 != 0 {
                w32(u + U_POSY, ((sea() - draft) as u32) << 16);
            } else {
                align(u);
            }
        }
    }
}

#[inline(always)]
unsafe fn cell_of(px: i32, pz: i32, fx: i32, fy: i32) -> (u32, u32) {
    let cx = px.wrapping_sub(fx.wrapping_mul(0x80000)).wrapping_add(0x80000) >> 20;
    let cz = pz.wrapping_sub(fy.wrapping_mul(0x80000)).wrapping_add(0x80000) >> 20;
    (cx as u32 & 0xffff, cz as u32 & 0xffff)
}

unsafe fn place(u: u32, pos: [u32; 3], mode: u32) {
    let (cx, cz) = cell_of(pos[0] as i32, pos[2] as i32, r16s(u + U_FOOT), r16s(u + U_FOOT + 2));
    if cx == r16(u + U_CELL) && cz == r16(u + U_CELL + 2) && mode == (flags(u) & 3) {
        w32(u + U_POS, pos[0]);
        w32(u + U_POS + 4, pos[1]);
        w32(u + U_POS + 8, pos[2]);
    } else {
        unit_msg(161, u);
        w32(u + U_POS, pos[0]);
        w32(u + U_POS + 4, pos[1]);
        w32(u + U_POS + 8, pos[2]);
        w16(u + U_CELL, cx);
        w16(u + U_CELL + 2, cz);
        w32(u + U_FLAGS, (flags(u) & !3) | (mode & 3));
        unit_msg(160, u);
        unit_msg(128, u);
    }
    set_flags_bits(u, 0x10000);
}

unsafe fn attach(u: u32, t: u32, piece: i32, mode: i32) {
    if !(alive(u) && flags(u) & 0x2000_0000 == 0 && r32(u + U_CARGO) == 0) {
        return;
    }
    if t != 0 && !(alive(t) && t != u && r32(t + U_CARRIER) == 0) {
        return;
    }
    net_send_attach(u, t, piece, mode);
    let car = r32(u + U_CARRIER);
    if car != 0 {
        let c = ad(car);
        let uo = of(u);
        let next = r32(u + U_CARGONEXT);
        if r32(c + U_CARGO) == uo {
            w32(c + U_CARGO, next);
        } else {
            let mut x = r32(c + U_CARGO);
            let mut n = 0;
            while x != 0 && n < 100000 {
                let xa = ad(x);
                if r32(xa + U_CARGONEXT) == uo {
                    w32(xa + U_CARGONEXT, next);
                    break;
                }
                x = r32(xa + U_CARGONEXT);
                n += 1;
            }
        }
    } else {
        unit_msg(165, u);
    }
    w8(u + U_TPIECE, piece as u32);
    if t != 0 {
        w32(u + U_CARRIER, of(t));
        w32(u + U_CARGONEXT, r32(t + U_CARGO));
        w32(t + U_CARGO, of(u));
        if piece == -1 {
            set_flags_bits(u, 0x20000);
        } else {
            clr_flags_bits(u, 0x20000);
        }
    } else {
        w32(u + U_CARRIER, 0);
        w32(u + U_CARGONEXT, 0);
        clr_flags_bits(u, 0x20000);
        unit_msg(166, u);
    }
    emit(&[323, of(u), (mode as u32) & 0xff]);
    if simulated(u) && t != 0 && f1(udef(t)) & 0x200 == 0 {
        unit_msg(291, u);
    }
    event(17, 0, &[r16(u + U_ID)]);
}

// ---------------------------------------------------------------- Finish, Build, Repair

unsafe fn finish(b: u32, t: u32) {
    if !(b != 0 && alive(b) && r32(udef(b) + D_IDS) != 0 && alive(t)) {
        return;
    }
    let st = ad(r32(t + U_STATE));
    if st != 0 {
        w32(st + 16, 0);
    }
    w32(t + U_BUILDLEFT, 0);
    set_flags_bits(t, 0x2000);
    if simulated(t) {
        if flags(t) & 0x2000_0000 != 0 {
            event(18, 0, &[0]);
        } else if r32(t + U_CARRIER) != 0 {
            attach(t, 0, -1, 1);
        }
    }
    let td = udef(t);
    if f1(td) & 0x40000 != 0 {
        bits(t, 1, 1);
    }
    event(16, 0, &[r16(b + U_ID)]);
    if f1(td) & 0x100_0000 != 0 {
        w8(t + U_LASTDMG, 7);
        set_flags_bits(t, 0x4000);
    }
    if simulated(t) {
        net_send_builder_link(b, t);
    }
    if flags(b) & 0x10 != 0 || flags(t) & 0x10 != 0 {
        let g = game();
        w16(g + G_FLAGS37EBE, r16(g + G_FLAGS37EBE) | 0x10);
    }
    #[cfg(feature = "mods")]
    tell_unit(12, t, [r8(t + U_PINDEX), unit_number(b)]);
}

#[inline(always)]
fn ftol(v: f64) -> i32 {
    if v.abs() < 9223372036854775808.0 {
        (v as i64) as i32
    } else {
        0
    }
}

unsafe fn build(b: u32, u: u32, x: f32) -> i32 {
    let l = build_left(u);
    if l == 0.0 {
        return 0;
    }
    if x >= 0.0 {
        w16(u + U_NETDIRTY, r16(u + U_NETDIRTY) | 0x8000);
        if x == 0.0 {
            return 0;
        }
    }
    let d = udef(u);
    let t = r32(d + D_BUILDTIME) as i32;
    let dmax = r32(d + D_MAXHEALTH);
    let lq = l as f64 - (x as f64) / (t as f64);
    let lq = if lq < 0.0 { 0.0 } else { lq };
    let lq = if lq > 1.0 { 1.0 } else { lq };
    let n = lq as f32;
    let s = l - n;
    let e = rf(d + D_ENERGY) * s;
    let mc = rf(d + D_METAL) * s;
    let hp = ftol(l as f64 * dmax as f64).wrapping_sub(ftol(n as f64 * dmax as f64));
    if x < 0.0 {
        econ_income(u, -mc);
        let nh = hp.wrapping_add(health(u));
        let nh = if nh < 0 { 0 } else { nh };
        w16(u + U_HEALTH, nh as u32);
        w32(u + U_BUILDLEFT, n.to_bits());
        set_flags_bits(u, 0x2000);
        if n >= 1.0 {
            damage(u, u, 30000, 9);
        }
        if n == 0.0 {
            finish(b, u);
        }
        return 0;
    }
    if economy_request_granted(of(b) as i32, 3) != 0 {
        econ_request(b, 3, e, mc);
        let sum = hp.wrapping_add(health(u)) as u32;
        let nh = if sum > dmax { dmax } else { sum };
        w16(u + U_HEALTH, nh);
        w32(u + U_BUILDLEFT, n.to_bits());
        set_flags_bits(u, 0x2000);
        if n == 0.0 {
            finish(b, u);
        }
        1
    } else {
        econ_request(b, 3, e, mc);
        0
    }
}

unsafe fn repair(b: u32, u: u32, x: f32) -> i32 {
    let d = udef(u);
    let dm = r32(d + D_MAXHEALTH) as i32;
    if health(u) >= dm {
        return 0;
    }
    let t = r32(d + D_BUILDTIME) as i32 as f64;
    let n1 = ftol(((dm as f64 * x as f64) - 1.0) / t + 1.0);
    let n1 = if n1 > 1 { 1 } else { n1 };
    let n2 = ftol(((rf(d + D_ENERGY) as f64 * x as f64) - 1.0) / t + 1.0);
    let n2 = if n2 > 1 { 1 } else { n2 };
    let g = economy_request_granted(of(b) as i32, 1);
    econ_request(b, 1, n2 as f32, 0.0);
    if g != 0 {
        damage(b, u, n1, 10);
        1
    } else {
        0
    }
}

// ---------------------------------------------------------------- Create

unsafe fn create(p: u32, ty: u32, pos: [u32; 3], fin: u32, mode: u32, id: u32) -> u32 {
    let g = game();
    if p > 10 || ty >= r32(g + G_DEFCOUNT) {
        return 0;
    }
    let pl = player_at(p);
    let d = def_at(ty);
    if ty == 0 || f1(d) & 0x80_0000 == 0 {
        return 0;
    }
    let ub = units_base();
    let begin = ad(r32(pl + P_UBEGIN));
    let end = ad(r32(pl + P_UEND));
    if begin == 0 || end < begin {
        return 0;
    }
    let maxthis = r32(d + D_MAXTHIS) as i32;
    if maxthis != -1 {
        let mut n = 0i32;
        let mut x = begin;
        while x <= end {
            if r16(x + U_DEFINDEX) == ty {
                n += 1;
            }
            x += U_SIZE;
        }
        if n >= maxthis {
            return 0;
        }
    }
    let u;
    if id == 0 {
        let mut x = begin;
        loop {
            if x > end {
                return 0;
            }
            if r16(x + U_DEFINDEX) == 0 {
                break;
            }
            x += U_SIZE;
        }
        u = x;
    } else {
        let x = ub.wrapping_add(id * U_SIZE);
        if x < begin || x > end || r16(x + U_DEFINDEX) != 0 {
            return 0;
        }
        u = x;
    }
    let f = r32(d + D_ORIGIN);
    let sc = r32(d + D_DATA);
    let m = r32(ad(r32(g + G_TYPES)) + 4 * ty);
    let f1v = f1(d);
    let mobile = r8(d + D_MOBILE);
    let ba = r16(d + D_BUILDANGLE);
    // stage 1
    w16(u + U_DEFINDEX, ty);
    w32(u + U_DEF, of(d));
    w32(u + U_FOOT, f);
    w32(u + U_POS, pos[0]);
    w32(u + U_POS + 4, pos[1]);
    w32(u + U_POS + 8, pos[2]);
    let (cx, cz) = cell_of(pos[0] as i32, pos[2] as i32, (f & 0xffff) as i16 as i32, (f >> 16) as i16 as i32);
    w16(u + U_CELL, cx);
    w16(u + U_CELL + 2, cz);
    if fin != 0 {
        w32(u + U_BUILDLEFT, 0);
        w16(u + U_HEALTH, r16(d + D_MAXHEALTH));
    } else {
        w32(u + U_BUILDLEFT, 0x3f80_0000);
        w16(u + U_HEALTH, 0);
        w32(u + U_UNFIN, 0);
    }
    w8(u + U_HPCT, 0);
    w8(u + U_PREVHPCT, 0);
    w8(u + U_ACTIVATE, 0);
    w32(u + U_WORKTIME, 0);
    w16(u + U_PITCH, 0);
    w8(u + U_COB, r8(u + U_COB) & 0xf0);
    w32(u + U_ZBUF, (r32(u + U_ZBUF) & !1) | ((f1v >> 7) & 1));
    {
        let mut fl = flags(u);
        fl = (fl & !3) | 1;
        fl |= 0x1000_0000;
        if mobile == 0 {
            fl |= 0x2000_0000;
        } else {
            fl &= !0x2000_0000;
        }
        fl &= !0x4000;
        fl = (fl & !0x8000_0000) | (((f1v >> 16) & 1) << 31);
        fl = (fl & !0x4000_0000) | (((f1v >> 9) & 1) << 30);
        fl &= !(4 | 8 | 0x10 | 0x400 | 0x800 | 0x20000);
        fl |= 0x20 | 0x10000;
        w32(u + U_FLAGS, fl);
    }
    let r1 = svc_random_int(ba as i32) as u32;
    // stage 2
    w16(u + U_HEADING, r1.wrapping_add(0x8000).wrapping_sub(ba / 2));
    w16(u + U_BANK, 0);
    unit_msg(137, u);
    // stage 3
    w8(u + U_RECENT, 0);
    w32(u + U_HOLDOFF, 0);
    if r8(uplayer(u) + P_INDEX) == r8(g + G_PLAYERINDEX) {
        set_flags_bits(u, 0x200);
    } else {
        clr_flags_bits(u, 0x200);
    }
    clr_flags_bits(u, 0x100);
    let mut w = 0;
    while w < 3 {
        emit(&[99, of(u), w]);
        emit(&[259, of(u), w]);
        w += 1;
    }
    // stage 4
    w16(u + U_NETDIRTY, 0);
    w16(u + U_KILLCOUNT, 0);
    w32(u + U_ATTACKER, 0);
    w8(u + U_LASTSLOT, 10);
    {
        let mut fl = flags(u);
        fl = (fl & !(3 << 18)) | ((f1v & 3) << 18);
        fl = (fl & !(3 << 20)) | (((f1v >> 2) & 3) << 20);
        fl = (fl & !0x800) | (((f1v >> 4) & 1) << 11);
        fl &= !(3 << 26);
        fl &= !(3 << 22);
        if r8(d + D_PAGES) > 1 {
            fl |= 3 << 22;
        }
        fl &= !(3 << 24);
        w32(u + U_FLAGS, fl);
    }
    w32(u + U_OWNER, of(player_at(r8(u + U_PINDEX))));
    econ_reset(u);
    // stage 5
    w8(u + U_TPIECE, 255);
    let r2 = svc_random_int(65536) as u32;
    w16(u + U_HOVER, r2);
    emit(&[226, of(u), 0]);
    // stage 6
    if sc != 0 {
        scripts_new_unit_script(u);
        let script = ad(r32(u + U_SCRIPT));
        scripts_set_cob(script, d);
        let st = scripts_create_player_object_state(m, d, u);
        w32(u + U_STATE, of(st));
        scripts_set_object_state(script, st);
        start(u, b"Create", 1, None);
    } else {
        w32(u + U_SCRIPT, 0);
        let st = scripts_create_object_state(m);
        w32(u + U_STATE, of(st));
        if st != 0 {
            w32(st + 12, of(u));
        }
    }
    {
        let st = ad(r32(u + U_STATE));
        if st != 0 {
            w32(st + 16, 0);
        }
    }
    // stage 7
    unit_msg(261, u);
    economy_update_metal_extraction(of(u) as i32);
    if mobile == 1 {
        unit_msg(320, u);
        w16(u + U_HEADING, ba);
    }
    // stage 8
    w32(u + U_FLAGS, (flags(u) & !3) | (mode & 3));
    height(u);
    // stage 9
    unit_msg(160, u);
    net_send_new_unit(u);
    // stage 10
    if fin != 0 {
        if mobile == 0 {
            net_send_builder_link(u, u);
        }
        if f1v & 0x40000 != 0 {
            bits(u, 1, 1);
        }
        if f1v & 0x100_0000 != 0 {
            w8(u + U_LASTDMG, 7);
            set_flags_bits(u, 0x4000);
        }
    }
    // stage 11
    unit_msg(130, u);
    w16(pl + P_UCOUNT, r16(pl + P_UCOUNT) + 1);
    w32(pl + P_UCREATED, r32(pl + P_UCREATED).wrapping_add(1));
    unit_msg(194, u);
    u
}

// ---------------------------------------------------------------- strings

#[inline(always)]
fn lower(c: u8) -> i32 {
    if c >= b'A' && c <= b'Z' {
        (c + 32) as i32
    } else {
        c as i32
    }
}

/// _strcmpi of two NUL-terminated strings, at most `max` bytes each.
unsafe fn strcmpi(a: u32, b: u32, max: u32) -> i32 {
    let mut i = 0;
    while i < max {
        let ca = lower(r8(a + i) as u8);
        let cb = lower(r8(b + i) as u8);
        if ca != cb {
            return if ca < cb { -1 } else { 1 };
        }
        if ca == 0 {
            return 0;
        }
        i += 1;
    }
    0
}

unsafe fn is_commander(u: u32) -> bool {
    let info = ad(r32(uplayer(u) + P_INFO));
    if info == 0 {
        return false;
    }
    let side = r8(info + 149);
    if side >= 5 {
        return false;
    }
    let sd = game() + G_SIDEDEFS + side * SIDEDEF_SIZE;
    strcmpi(sd + 34, udef(u) + D_NAME, 32) == 0
}

// ---------------------------------------------------------------- Death and Kill

unsafe fn game_type() -> i32 {
    mission_get_game_type()
}

unsafe fn kk(x: u32) -> i32 {
    if r32(game() + G_CMDDEATH) as i32 == 2 {
        r16s(x + P_CKILLS)
    } else {
        r16s(x + P_KILLS)
    }
}

unsafe fn rank_pass(l: u32) {
    if !(r32(l + P_ACTIVE) != 0) {
        return;
    }
    let t = r8(l + P_TYPE);
    if !(t == 1 || t == 2 || t == 3) || r8(l + P_INDEX) == 10 {
        return;
    }
    let gt = game_type();
    if gt != 3 {
        let gt2 = game_type();
        if gt2 != 2 {
            return;
        }
    }
    let lr = r8(l + P_RANK);
    if lr == 0 {
        return;
    }
    let kl = kk(l);
    let mut best = lr;
    let mut i = 0;
    while i < 10 {
        let p = player_at(i);
        if r8(p + P_TYPE) != 0 {
            let info = ad(r32(p + P_INFO));
            let bit6 = if info == 0 { 0 } else { (r8(info + 155) >> 6) & 1 };
            if bit6 == 0 && kk(p) < kl {
                let r = r8(p + P_RANK);
                if r < best {
                    best = r;
                }
            }
        }
        i += 1;
    }
    if best < lr {
        let mut i = 0;
        while i < 10 {
            let p = player_at(i);
            let r = r8(p + P_RANK);
            if r >= best && r < lr {
                w8(p + P_RANK, r + 1);
            }
            i += 1;
        }
        w8(l + P_RANK, best);
        if best == 0 {
            event(21, 0, &[r8(l + P_INDEX), kl as u32]);
        }
    }
}

unsafe fn wreck(u: u32, w: i32, smoke: bool) {
    let g = game();
    let d = udef(u);
    let feats = ad(r32(g + G_FEATURES));
    let mut f = r16(d + D_CORPSE);
    let mut i = 1;
    while i < w {
        if f < 0xfffb {
            f = r16(feats + f * 256 + 244);
        }
        i += 1;
    }
    if f >= 0xfffb {
        return;
    }
    let c = los_get_map_cell(r16s(u + U_CELL), r16s(u + U_CELL + 2));
    if c == 0 {
        return;
    }
    let h = map_get_ground_height(u + U_POS);
    let width = r32(g + G_WIDTH);
    let idx = c.wrapping_sub(ad(r32(g + G_CELLS))) / 13;
    let (cx, cz) = if width == 0 { (0, 0) } else { (idx % width, idx / width) };
    let mut q = [0u32; 12];
    q[0] = 32;
    q[1] = cx;
    q[2] = cz;
    q[3] = f;
    q[4] = 3;
    q[5] = r8(u + U_PINDEX);
    q[6] = r32(u + U_POS);
    q[7] = r32(u + U_POS + 4);
    q[8] = r32(u + U_POS + 8);
    q[9] = r16s(u + U_BANK) as u32;
    q[10] = r16(u + U_HEADING);
    q[11] = r16s(u + U_PITCH) as u32;
    let mut do_smoke = smoke;
    if h <= sea() {
        if f1(d) & 0x100_0000 == 0 {
            q[4] |= 4;
        }
        let res = features_place(q.as_ptr() as u32);
        do_smoke = smoke && res == 0;
    } else {
        emit(&q);
    }
    if do_smoke {
        event(27, 0, &[r32(u + U_POS), r32(u + U_POS + 4), r32(u + U_POS + 8), 15, 900, 9]);
    }
}

unsafe fn death(u: u32, k: u32, v: i32, w: i32, e: i32, c: bool) {
    #[cfg(feature = "mods")]
    {
        let a = r32(u + U_ATTACKER);
        tell_unit(13, u, [r8(u + U_PINDEX), if a == 0 { u32::MAX } else { unit_number(ad(a)) }, k]);
    }
    let p = uplayer(u);
    let g = game();
    let (a, held) = (ad(r32(u + U_ATTACKER)), carried(u, k));
    if r8(p + P_INDEX) == r8(g + G_PLAYERINDEX) {
        let d = udef(u);
        emit(&[131, r32(u + U_POS), r32(u + U_POS + 4), r32(u + U_POS + 8), r16s(d + D_RANGE) as u32, r16s(d + D_MODELMAXYHIGH) as u32, 60]);
    }
    let s = svc_find_slot_by_dpid(e) as u32 & 0xff;
    w8(u + U_LASTSLOT, s);
    unit_msg(195, u);
    emit(&[290, of(u), 1]);
    event(32, 0, &[r16(u + U_ID)]);
    emit(&[226, of(u), 0xffff_ffff]);
    unit_msg(262, u);
    if r32(u + U_CARRIER) != 0 {
        attach(u, 0, -1, 1);
    }
    let mut n = 0;
    while r32(u + U_CARGO) != 0 && n < 1000 {
        let cg = ad(r32(u + U_CARGO));
        damage(a, cg, 30000, if k == 3 { 3 } else { 6 });
        let_go(cg);
        n += 1;
    }
    unit_msg(162, u);
    if r16(g + G_MAPFLAGS) & 2 != 0 {
        unit_msg(129, u);
    }
    // the credit
    let pi = r8(u + U_PINDEX);
    let bl0 = build_left(u) == 0.0;
    let credited = if k == 1 || k == 6 {
        true
    } else if k == 5 {
        s != 10 && s != pi
    } else if k == 3 {
        r8(player_at(r8(g + G_LOCAL)) + P_SHAREVISION + r8(p + P_INDEX)) == 0
    } else {
        false
    };
    let l = if s != 10 { player_at(s) } else { 0 };
    if credited {
        w16(p + P_LOSSES, r16(p + P_LOSSES).wrapping_add(1));
        if k == 3 {
            if c {
                w16(p + P_CLOSSES, r16(p + P_CLOSSES).wrapping_add(1));
            }
        } else {
            if s != 10 && bl0 && pi != s {
                w16(l + P_KILLS, r16(l + P_KILLS).wrapping_add(1));
            }
            if c {
                if s != 10 {
                    w16(l + P_CKILLS, r16(l + P_CKILLS).wrapping_add(1));
                }
                w16(p + P_CLOSSES, r16(p + P_CLOSSES).wrapping_add(1));
            }
            if a != 0 && bl0 && pi != s {
                w16(a + U_KILLCOUNT, r16(a + U_KILLCOUNT).wrapping_add(1));
            }
        }
        if k != 3 && s == r8(g + G_LOCAL) {
            event(12, 0, &[5, s, s]);
        }
        if s != 10 {
            rank_pass(l);
            event(14, 0, &[s, r8(p + P_INDEX)]);
        }
    }
    if k == 5 && a != 0 {
        let d = udef(u);
        let rm = ((1.0f64 - build_left(u) as f64) * rf(d + D_METAL) as f64) as f32;
        econ_income(a, rm);
    }
    if v > 0 && build_left(u) == 0.0 {
        detonate(u, if k == 3 { 1 } else { 0 }, held);
    }
    if w > 0 {
        wreck(u, w, k != 7);
    }
    // the references
    let mut n = 0;
    while r32(u + U_HEAD) != 0 && n < 100000 {
        let r = r32(u + U_HEAD);
        let ra = ad(r);
        let val = r32(ra + 12);
        if val != 0 {
            status(u, val, 8);
        }
        if r32(ra + 4) == of(u) {
            // take r out of u's list
            if r32(u + U_HEAD) == r {
                w32(u + U_HEAD, r32(ra + 8));
            } else {
                let mut x = r32(u + U_HEAD);
                let mut m = 0;
                while x != 0 && m < 100000 {
                    let xa = ad(x);
                    if r32(xa + 8) == r {
                        w32(xa + 8, r32(ra + 8));
                        break;
                    }
                    x = r32(xa + 8);
                    m += 1;
                }
            }
            w32(ra + 4, 0);
            w32(ra + 8, 0);
        } else if r32(u + U_HEAD) == r {
            w32(u + U_HEAD, r32(ra + 8));
            w32(ra + 4, 0);
            w32(ra + 8, 0);
        }
        n += 1;
    }
    let sc = r32(u + U_SCRIPT);
    if sc != 0 {
        scripts_delete_script(ad(sc));
        w32(u + U_SCRIPT, 0);
    }
    let st = r32(u + U_STATE);
    if st != 0 {
        scripts_free_object_state(ad(st));
        w32(u + U_STATE, 0);
    }
    if r32(u + U_MOTION) != 0 {
        unit_msg(321, u);
    }
    w16(u + U_DEFINDEX, 0);
    w32(u + U_DEF, of(def_at(0)));
    clr_flags_bits(u, 0x1000_0000 | 0x30);
    let cnt = r16(p + P_UCOUNT).wrapping_sub(1) & 0xffff;
    w16(p + P_UCOUNT, cnt);
    if cnt == 0 {
        if game_type() == 3 {
            event(22, 0, &[r32(p + P_ID)]);
        }
        if game_type() == 2 {
            event(13, 0, &[r8(p + P_INDEX)]);
        }
    }
}

unsafe fn kill(u: u32, k: u32) {
    if u == 0 || !alive(u) {
        return;
    }
    let c = is_commander(u);
    let p = uplayer(u);
    if c {
        w16(p + P_FLAGS, r16(p + P_FLAGS) & !1);
    }
    let mut v: i32;
    let mut w: i32;
    let mut query = false;
    if k == 7 {
        v = 0;
        w = 1;
    } else if k == 4 || k == 5 || k == 9 || health(u) > 0 {
        v = 0;
        w = 0;
    } else {
        let d = udef(u);
        let q = (((health(u).wrapping_mul(-100)) as u32) / (r32(d + D_MAXHEALTH).max(1))) as i32;
        let q = if r32(d + D_MAXHEALTH) == 0 { 0 } else { q };
        let mut x = q.wrapping_add(r8(u + U_PREVHPCT) as i32) / 2;
        if x < 1 {
            x = 1;
        }
        if x > 100 {
            x = 100;
        }
        v = x;
        w = 0;
        query = true;
    }
    if query {
        let mut name = [0u8; 8];
        name[..6].copy_from_slice(b"Killed");
        let mut words = [v as u32, w as u32];
        scripts_query_script(ad(r32(u + U_SCRIPT)), name.as_ptr() as u32, words.as_mut_ptr() as u32, words.as_mut_ptr() as u32 + 4, 0, 0);
        v = words[0] as i32;
        w = words[1] as i32;
    }
    if build_left(u) != 0.0 {
        w = 0;
    }
    let e = svc_get_slot_dpid(r8(u + U_LASTSLOT) as i32);
    if simulated(u) {
        net_send_unit_killed(u, v, w, k as i32);
    }
    death(u, k, v, w, e, c);
    if c && r32(game() + G_CMDDEATH) != 0 && simulated(u) {
        event(20, 0, &[1]);
        emit(&[193, 0, r8(u + U_PINDEX)]);
    }
}

// ---------------------------------------------------------------- the references

/// load_data base (ABI 7.1) and the `PathOrderAttach` index of layout.json `class_words`.
const CLASS_WORD_BASE: u32 = 0x1010_0000;
const CLASS_PATH_ORDER_ATTACH: u32 = 22;

#[cfg(not(test))]
#[inline(always)]
fn memory_bytes() -> u64 {
    (core::arch::wasm32::memory_size(0) as u64) * 65536
}
#[cfg(test)]
fn memory_bytes() -> u64 {
    1 << 32
}

unsafe fn mem_ok(a: u32, len: u32) -> bool {
    a != 0 && (a as u64) + (len as u64) <= memory_bytes()
}

unsafe fn ref_unlink(r: u32) {
    let o = r32(r + 4);
    if o != 0 {
        let oa = ad(o);
        let ro = of(r);
        let next = r32(r + 8);
        if r32(oa + U_HEAD) == ro {
            w32(oa + U_HEAD, next);
        } else {
            let mut x = r32(oa + U_HEAD);
            let mut n = 0;
            while x != 0 && n < 4000000 && mem_ok(ad(x), 12) {
                let xa = ad(x);
                if r32(xa + 8) == ro {
                    w32(xa + 8, next);
                    break;
                }
                x = r32(xa + 8);
                n += 1;
            }
        }
        w32(r + 4, 0);
        w32(r + 8, 0);
    }
}

unsafe fn ref_link(r: u32, x: u32) {
    if x != 0 && r16(x + U_DEFINDEX) != 0 {
        w32(r + 4, of(x));
        w32(r + 8, r32(x + U_HEAD));
        w32(x + U_HEAD, of(r));
    } else {
        w32(r + 4, 0);
        w32(r + 8, 0);
    }
}

// ---------------------------------------------------------------- slots

#[no_mangle]
pub unsafe extern "C" fn UnitRefInit(r: u32, unit: u32, value: u32) {
    if !mem_ok(r, 16) {
        return;
    }
    w32(r, r32(CLASS_WORD_BASE + 4 * CLASS_PATH_ORDER_ATTACH));
    w32(r + 12, of(value));
    ref_link(r, unit);
}
#[no_mangle]
pub unsafe extern "C" fn UnitRefSetUnit(r: u32, unit: u32) {
    if !mem_ok(r, 16) {
        return;
    }
    ref_unlink(r);
    ref_link(r, unit);
}
#[no_mangle]
pub unsafe extern "C" fn UnitRefGet(r: u32) -> u32 {
    if !mem_ok(r, 16) {
        return 0;
    }
    ad(r32(r + 4))
}
#[no_mangle]
pub unsafe extern "C" fn UnitRefSetValue(r: u32, value: u32) {
    if !mem_ok(r, 16) {
        return;
    }
    w32(r + 12, of(value));
}
#[no_mangle]
pub unsafe extern "C" fn UnitRefUnlink(r: u32) {
    if !mem_ok(r, 16) {
        return;
    }
    ref_unlink(r);
}

#[no_mangle]
pub unsafe extern "C" fn FindUnitType(name: u32) -> u32 {
    let i = find_type(name);
    if i == 0 {
        0
    } else {
        def_at(i)
    }
}
#[no_mangle]
pub unsafe extern "C" fn FindUnitTypeId(name: u32) -> u32 {
    let i = find_type(name);
    if i == 0 {
        0
    } else {
        r16(def_at(i) + D_ID)
    }
}
unsafe fn find_type(name: u32) -> u32 {
    let g = game();
    let cnt = r32(g + G_DEFCOUNT) as i32;
    let mut lo: i32 = 1;
    let mut n: i32 = cnt - 1;
    while n > 0 {
        let h = n / 2;
        if strcmpi(def_at((lo + h) as u32) + D_NAME, name, 32) < 0 {
            lo = lo + h + 1;
            n = n - h - 1;
        } else {
            n = h;
        }
    }
    if lo < cnt && lo >= 1 && strcmpi(name, def_at(lo as u32) + D_NAME, 32) == 0 {
        lo as u32
    } else {
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn AddBuildProgress(b: u32, u: u32, x: f32) -> i32 {
    if u == 0 {
        return 0;
    }
    build(b, u, x)
}
#[no_mangle]
pub unsafe extern "C" fn AddRepairProgress(b: u32, u: u32, x: f32) -> i32 {
    if u == 0 {
        return 0;
    }
    repair(b, u, x)
}

#[no_mangle]
pub unsafe extern "C" fn CanLoad(u: u32, t: u32) -> i32 {
    if u == 0 || t == 0 {
        return 0;
    }
    let d = udef(u);
    let e = udef(t);
    if f2(e) & 0x80000 != 0 || f2(d) & 0x100 == 0 {
        return 0;
    }
    let mut cnt = 0u32;
    let mut x = r32(u + U_CARGO);
    let mut n = 0;
    while x != 0 && n < 100000 {
        let xa = ad(x);
        if r32(xa + U_CARRIER) == of(u) {
            cnt += 1;
        }
        x = r32(xa + U_CARGONEXT);
        n += 1;
    }
    if cnt >= r8(d + D_TRANSCAP) {
        return 0;
    }
    if r32(t + U_MOTION) == 0 {
        return 0;
    }
    if r16s(e + D_ORIGIN) > r8(d + D_CAPACITY) as i32 {
        return 0;
    }
    if flags(t) & 3 == 2 {
        return 0;
    }
    if !(f1(d) & 0x800 != 0 || r16s(e + D_MINWATER) < 0) {
        return 0;
    }
    let lim = (sea() as u32).wrapping_shl(16) as i32;
    if !((r32(t + U_POSY) as i32).wrapping_add(r32(e + D_MODELMAXY) as i32) > lim) {
        return 0;
    }
    if build_left(t) != 0.0 {
        return 0;
    }
    1
}
#[no_mangle]
pub unsafe extern "C" fn CanReclaim(u: u32, t: u32) -> i32 {
    if u == 0 || t == 0 {
        return 0;
    }
    let d = udef(u);
    let e = udef(t);
    #[cfg(feature = "mods")]
    if let Some(a) = allow_reclaim(u, t, d, e) {
        return a;
    }
    (f2(d) & 0x400 != 0 && flags(t) & 3 != 2 && f2(e) & 0x1000 == 0) as i32
}

/// The test of specs/hooks.md, section 4.1: the hook-active word, then the subject's bit of the interest bitset.
#[cfg(feature = "mods")]
unsafe fn hook_wanted(hook: u32, subject: i32, range: u32) -> bool {
    let words = read_volatile(&raw const g_hookWords);
    if r32(words + 4 * hook) == 0 {
        return false;
    }
    if subject < 0 || subject as u32 >= range {
        return true;
    }
    let bits = r32(words + 4 * (r32(words) + hook));
    r8(bits + subject as u32 / 8) >> (subject as u32 % 8) & 1 != 0
}

#[cfg(feature = "mods")]
unsafe fn unit_number(u: u32) -> u32 {
    ((u.wrapping_sub(units_base()) as i32) / U_SIZE as i32) as u32
}

/// Raises an Event hook whose fixed words are *u*'s unit number, its type (the subject), then `rest`.
#[cfg(feature = "mods")]
unsafe fn tell_unit<const N: usize>(hook: u32, u: u32, rest: [u32; N]) {
    let ty = r16(u + U_DEFINDEX);
    if hook_wanted(hook, ty as i32, 65536) {
        let mut args = [0u32; 5];
        args[0] = unit_number(u);
        args[1] = ty;
        args[2..2 + N].copy_from_slice(&rest);
        hooks_raise(hook as i32, args.as_ptr() as u32, 1, 0);
    }
}

#[cfg(feature = "mods")]
unsafe fn game_frame() {
    let phase = tick() % 30;
    if hook_wanted(11, phase as i32, 32) {
        let args = [tick(), phase];
        hooks_raise(11, args.as_ptr() as u32, 1, 0);
    }
}

/// The `UnitCreated` raise of a unit `CreateUnit` returns (specs/units.md).
#[cfg(feature = "mods")]
unsafe fn unit_created(u: u32) {
    let ty = r16(u + U_DEFINDEX);
    if hook_wanted(4, ty as i32, 65536) {
        let args = [unit_number(u), ty, r8(u + U_PINDEX)];
        hooks_raise(4, args.as_ptr() as u32, 1, 0);
    }
}

/// `CanReclaim`'s `AllowReclaim` raise (specs/units.md): the answer word `Raise` wrote back, or None when nothing is raised.
#[cfg(feature = "mods")]
unsafe fn allow_reclaim(u: u32, t: u32, d: u32, e: u32) -> Option<i32> {
    let ty = r16(u + U_DEFINDEX);
    if !hook_wanted(5, ty as i32, 65536) {
        return None;
    }
    let engine = if flags(t) & 3 == 2 {
        0
    } else if f2(d) & 0x400 == 0 || f2(e) & 0x1000 != 0 {
        2
    } else {
        1
    };
    let args = [unit_number(u), unit_number(t), ty];
    let mut answer = [engine];
    hooks_raise(5, args.as_ptr() as u32, 1, answer.as_mut_ptr() as u32);
    Some(read_volatile(&answer[0]) as i32)
}
#[no_mangle]
pub unsafe extern "C" fn CanRepair(u: u32, t: u32) -> i32 {
    if u == 0 || t == 0 {
        return 0;
    }
    let d = udef(u);
    let e = udef(t);
    if f2(d) & 0x200 == 0 {
        return 0;
    }
    if (health(t) as u32) == r32(e + D_MAXHEALTH) {
        return 0;
    }
    if flags(t) & 3 == 2 {
        return 0;
    }
    let y = r16s(t + U_YWHOLE) + r16s(e + D_MODELMAXYHIGH);
    if f1(d) & 0x800 != 0 {
        (f1(d) & 0x20_0000 != 0 || y >= sea()) as i32
    } else {
        (y >= sea() - r16s(d + D_MAXWATER)) as i32
    }
}

// the factory index

unsafe fn fi_entry(player: u32) -> u32 {
    let gi = r32(sim() + 48180);
    ad(gi) + player * 24
}
#[no_mangle]
pub unsafe extern "C" fn CreateFactoryIndex(player: u32) {
    if player > 9 {
        return;
    }
    let sg = sim() + 48180;
    if r32(sg) == 0 {
        let i = svc_sim_alloc(240);
        if i == 0 {
            return;
        }
        w32(sg, of(i));
    }
    let e = fi_entry(player);
    w32(e + 16, r32(e + 12));
    w32(e + 4, 0);
    w32(e, 1);
}
#[no_mangle]
pub unsafe extern "C" fn FreeFactoryIndex(player: u32) {
    if player > 9 || r32(sim() + 48180) == 0 {
        return;
    }
    let e = fi_entry(player);
    svc_sim_free(ad(r32(e + 12)));
    w32(e + 8, 0);
    w32(e + 12, 0);
    w32(e + 16, 0);
    w32(e + 20, 0);
    w32(e, 0);
}
#[no_mangle]
pub unsafe extern "C" fn RefreshFactoryIndex(player: u32) {
    if player > 9 || r32(sim() + 48180) == 0 {
        return;
    }
    let e = fi_entry(player);
    if r32(e) == 0 || tick() < r32(e + 4).wrapping_add(30) {
        return;
    }
    w32(e + 16, r32(e + 12));
    let o = player_at(player);
    let oi = r8(o + P_INDEX);
    let mut x = units_base() + U_SIZE;
    let end = units_end();
    while x <= end {
        if alive(x) && !dying(x) {
            let xp = uplayer(x);
            let xi = r8(xp + P_INDEX);
            if xi == oi && r8(o + P_ALLIED + xi) != 0 && build_left(x) == 0.0 {
                let fl = f1(udef(x));
                if fl & 0x40 != 0 && fl & 0x200 != 0 && r8(x + U_ACTIVATE) & 1 != 0 {
                    fi_push(e, of(x));
                }
            }
        }
        x += U_SIZE;
    }
    w32(e + 4, tick());
}
unsafe fn fi_push(e: u32, v: u32) {
    let first = r32(e + 12);
    let last = r32(e + 16);
    let end = r32(e + 20);
    if last == end {
        let n = (last - first) / 4;
        let room = if n == 0 {
            1
        } else if n == 1 {
            2
        } else {
            2 * n
        };
        let ns = svc_sim_alloc((4 * room) as i32);
        if ns == 0 {
            return;
        }
        let nso = of(ns);
        let mut i = 0;
        while i < n {
            w32(ns + 4 * i, r32(ad(first) + 4 * i));
            i += 1;
        }
        svc_sim_free(ad(first));
        w32(e + 12, nso);
        w32(e + 16, nso + 4 * n);
        w32(e + 20, nso + 4 * room);
    }
    let last = r32(e + 16);
    w32(ad(last), v);
    w32(e + 16, last + 4);
}
#[no_mangle]
pub unsafe extern "C" fn GetFactoriesInRadius(player: u32, pos: u32, radius: i32, out: u32, cap: i32) -> i32 {
    if player > 9 || r32(sim() + 48180) == 0 || !mem_ok(pos, 12) {
        return 0;
    }
    let e = fi_entry(player);
    let r2 = radius.wrapping_mul(radius);
    let px = r32(pos) as i32;
    let pz = r32(pos + 8) as i32;
    let mut cnt: i32 = 0;
    let mut p = r32(e + 12);
    let last = r32(e + 16);
    while p != 0 && p < last {
        let x = ad(r32(ad(p)));
        p += 4;
        if x == 0 {
            continue;
        }
        let fl = f1(udef(x));
        if fl & 0x40 != 0 && fl & 0x200 != 0 && r8(x + U_ACTIVATE) & 1 != 0 {
            let dx = (px.wrapping_sub(r32(x + U_POS) as i32)) as i64;
            let dz = (pz.wrapping_sub(r32(x + U_POS + 8) as i32)) as i64;
            let dd = (((dx * dx) >> 32) as i32).wrapping_add(((dz * dz) >> 32) as i32);
            if dd <= r2 {
                if cnt < cap && mem_ok(out.wrapping_add(4 * cnt as u32), 4) {
                    w32(out + 4 * cnt as u32, of(x));
                }
                cnt += 1;
            }
        }
    }
    cnt
}

// the unit pass

#[no_mangle]
pub unsafe extern "C" fn UpdateUnitHead(u: u32) {
    if u == 0 {
        return;
    }
    let g = game();
    w32(g + G_F14353, r32(g + G_F14353).wrapping_add(1));
    let d = udef(u);
    if rf(d + D_WIND) > 0.0 && r32(g + G_WINDENABLED) != 0 {
        start(u, b"SetDirection", 0, Some(r16(g + G_WINDDIR)));
        start(u, b"SetSpeed", 0, Some(r32(g + G_WINDSPEED) << 4));
    }
}

#[no_mangle]
pub unsafe extern "C" fn UpdateUnitBody(u: u32) -> i32 {
    if u == 0 {
        return 0;
    }
    let d = udef(u);
    let rt = r8(u + U_RECENT);
    if rt != 0 {
        w8(u + U_RECENT, rt - 1);
    }
    let ho = r32(u + U_HOLDOFF);
    if ho != 0 {
        w32(u + U_HOLDOFF, ho.wrapping_sub(1));
    }
    if flags(u) & 0x10 != 0 {
        let car = r32(u + U_CARRIER);
        if flags(u) & 0x20 == 0 || build_left(u) != 0.0 || r32(u + U_HOLDOFF) != 0 || (car != 0 && flags(ad(car)) & 0x4000_0000 == 0) {
            clr_flags_bits(u, 0x10);
        }
    }
    let t = tick();
    if t % 30 == 0 {
        w8(u + U_PREVHPCT, r8(u + U_HPCT));
        let dm = r32(d + D_MAXHEALTH);
        let q = if dm == 0 { 0 } else { ((health(u).wrapping_mul(100)) as u32 / dm) as i32 };
        let q = if q < 0 { 0 } else if q > 100 { 100 } else { q };
        w8(u + U_HPCT, q as u32);
    }
    if !simulated(u) {
        return 0;
    }
    let mut mp = [0u32; 31];
    mission_get_mission_params(mp.as_mut_ptr() as u32);
    if mp[7] != 0 && mp[8] != 0 && t % 30 == 0 && r16s(u + U_YWHOLE) <= sea() && f1(d) & 0x1000 == 0 {
        damage(0, u, mp[8] as i32, 11);
    }
    let ht = r16(d + D_HEALTIME);
    if ht != 0 && (health(u) as u32) < r32(d + D_MAXHEALTH) && t & 7 == 0 {
        repair(u, u, ((ht * 8) / 30) as f32);
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn UpdateUnitTail(u: u32, moved: i32) {
    if u == 0 {
        return;
    }
    if moved != 0 {
        height(u);
    }
    if flags(u) & 0x4000 != 0 {
        kill(u, r8(u + U_LASTDMG));
    }
}

#[no_mangle]
pub unsafe extern "C" fn KillUnit(u: u32, cause: i32) {
    kill(u, cause as u32);
}

#[no_mangle]
pub unsafe extern "C" fn CreateUnit(player: u32, ty: u32, pos: u32, fin: i32, mode: i32, id: u32) -> u32 {
    if !mem_ok(pos, 12) {
        return 0;
    }
    #[cfg(not(feature = "mods"))]
    return create(player & 0xff, ty & 0xffff, [r32(pos), r32(pos + 4), r32(pos + 8)], fin as u32, mode as u32, id & 0xffff);
    #[cfg(feature = "mods")]
    {
        let u = create(player & 0xff, ty & 0xffff, [r32(pos), r32(pos + 4), r32(pos + 8)], fin as u32, mode as u32, id & 0xffff);
        if u != 0 {
            unit_created(u);
        }
        u
    }
}

#[no_mangle]
pub unsafe extern "C" fn UpdateAllUnits() {
    #[cfg(feature = "mods")]
    game_frame();
    let g = game();
    w32(g + G_F14353, 0);
    let mut i = 0;
    while i < 10 {
        let pl = player_at(i);
        i += 1;
        let t = r8(pl + P_TYPE);
        if r32(pl + P_ACTIVE) == 0 || !(t == 1 || t == 2 || t == 3) || r8(pl + P_INDEX) == 10 {
            continue;
        }
        let last = ad(r32(pl + P_UEND));
        let mut u = ad(r32(pl + P_UBEGIN));
        while u <= last {
            if r16(u + U_DEFINDEX) != 0 {
                svc_sched_pass_deliver(2);
                UpdateUnitHead(u);
                let up = uplayer(u);
                if r32(up + P_ACTIVE) != 0 && (r8(up + P_TYPE) == 1 || r8(up + P_TYPE) == 2) {
                    svc_sched_pass_deliver(6);
                    weapons_update_unit_weapons(u);
                }
                svc_sched_pass_deliver(2);
                let sc = r32(u + U_SCRIPT);
                if sc != 0 {
                    svc_sched_pass_deliver(13);
                    scripts_run_scripts(ad(sc), 1);
                }
                svc_sched_pass_deliver(2);
                let mut moved = 0;
                if UpdateUnitBody(u) != 0 {
                    svc_sched_pass_deliver(3);
                    orders_run_orders(u);
                    svc_sched_pass_deliver(3);
                    orders_run_secondary_orders(u);
                    if r32(u + U_MOTION) != 0 {
                        svc_sched_pass_deliver(14);
                        movement_update_motion(u);
                        moved = 1;
                    }
                }
                svc_sched_pass_deliver(2);
                UpdateUnitTail(u, moved);
            }
            u += U_SIZE;
        }
        if r8(g + G_NETFLAGS) & 1 != 0 && r32(pl + P_ACTIVE) != 0 && (r8(pl + P_TYPE) == 1 || r8(pl + P_TYPE) == 2) {
            w32(pl + P_SYNCTICK, tick());
            net_send_unit_states(pl);
        }
    }
}

// ---------------------------------------------------------------- Apply

unsafe fn valid_unit(off: u32) -> bool {
    if off == 0 {
        return true;
    }
    let ub = units_base();
    let a = ad(off);
    let e = units_end();
    a >= ub && a <= e && (a - ub) % U_SIZE == 0
}

unsafe fn occupy(u: u32) {
    let d = udef(u);
    let y = r16s(u + U_YWHOLE);
    let s = sea();
    let o = r32(u + U_SFX);
    let m = flags(u) & 3;
    let n: u32 = if m == 1 || m == 2 {
        if y > s {
            4
        } else {
            let mut n = o;
            if y - s > -5 {
                n = 1;
            }
            if r8(d + D_DRAFT) as i32 + y == s {
                n = 2;
            }
            if r16s(d + D_MODELMAXYHIGH) + y < s {
                n = 3;
            }
            n
        }
    } else {
        0
    };
    if n != o {
        start(u, b"setSFXoccupy", 1, Some(n));
        w32(u + U_SFX, n);
    }
}

unsafe fn set_bits_field(u: u32, shift: u32, v: u32) {
    w32(u + U_FLAGS, (flags(u) & !(3 << shift)) | ((v & 3) << shift));
}

#[no_mangle]
pub unsafe extern "C" fn Apply(ev: u32, size: u32) -> i32 {
    let _ = read_volatile(&ANCHOR[0]);
    if ev == 0 || size < 8 {
        return 0;
    }
    if !mem_ok(ev, size.min(64)) {
        return 0;
    }
    let kind = r32(ev);
    let uo = r32(ev + 4);
    let need: u32 = match kind {
        352 | 353 | 354 | 360 | 364 | 386 | 391 | 390 => 16,
        355 | 358 | 359 | 361 | 365 | 384 | 387 | 392 | 393 | 397 => 12,
        356 => 24,
        395 => 28,
        357 | 366 => 20,
        362 | 363 => 24,
        367 => 32,
        394 => 48,
        385 | 388 | 389 | 396 | 398 => 8,
        _ => return 0,
    };
    if size < need {
        return 0;
    }
    let unit_optional = kind == 361 || kind == 395 || kind == 396 || kind == 397;
    if !unit_optional && uo == 0 {
        return 0;
    }
    if kind == 361 {
        let r = r32(ev + 8);
        if r == 0 {
            return 0;
        }
    }
    if (kind == 393 || kind == 394) && (r32(ev + 8) as u32) >= 10 {
        return 0;
    }
    if kind != 361 && !valid_unit(uo) {
        return 0;
    }
    let u = ad(uo);
    // other unit fields must be valid
    match kind {
        357 | 358 | 360 => {
            if !valid_unit(r32(ev + 8)) {
                return 0;
            }
        }
        390 => {
            if !valid_unit(r32(ev + 12)) {
                return 0;
            }
        }
        _ => {}
    }
    match kind {
        352 => {
            bits(u, r32(ev + 8), r32(ev + 12));
            1
        }
        353 => {
            w32(u + U_FLAGS, (flags(u) & !r32(ev + 8)) | r32(ev + 12));
            1
        }
        354 => {
            w16(u + U_NETDIRTY, (r16(u + U_NETDIRTY) & !r32(ev + 8)) | r32(ev + 12));
            1
        }
        355 => {
            w32(u + U_WORKTIME, r32(ev + 8));
            1
        }
        356 => {
            place(u, [r32(ev + 8), r32(ev + 12), r32(ev + 16)], r32(ev + 20));
            1
        }
        357 => {
            let t = ad(r32(ev + 8));
            attach(u, t, r32(ev + 12) as u8 as i8 as i32, r32(ev + 16) as u8 as i8 as i32);
            1
        }
        358 => {
            let b = r32(ev + 8);
            let ba = ad(b);
            // a finishing that would reach a unit without a model state has no defined result
            if ba != 0 && alive(ba) && r32(udef(ba) + D_IDS) != 0 && alive(u) && r32(u + U_STATE) == 0 {
                return 0;
            }
            finish(ba, u);
            1
        }
        359 => {
            let d = udef(u);
            let t = r32(d + D_BUILDTIME);
            let prod = (t as i32).wrapping_mul(r32(ev + 8) as i32);
            let x = -(((prod as f64) / (rf(d + D_ENERGY) as f64)) as f32);
            build(u, u, x);
            1
        }
        360 => {
            let b = ad(r32(ev + 8));
            if b == 0 && (health(u) as i32) < (r32(udef(u) + D_MAXHEALTH) as i32) {
                return 0;
            }
            repair(b, u, rf(ev + 12));
            1
        }
        361 => {
            let ro_ = r32(ev + 8);
            let r = ad(ro_);
            let mem = memory_bytes();
            if (r as u64) + 16 > mem || r == 0 {
                return 0;
            }
            let o = r32(r + 4);
            if o != 0 {
                // the reference must be in its owner's list
                if !valid_unit(o) {
                    return 0;
                }
                let oa = ad(o);
                let ro = of(r);
                let mut x = r32(oa + U_HEAD);
                let mut found = false;
                let mut n = 0;
                while x != 0 && n < 4000000 && mem_ok(ad(x), 12) {
                    if x == ro {
                        found = true;
                        break;
                    }
                    x = r32(ad(x) + 8);
                    n += 1;
                }
                if !found {
                    return 0;
                }
            }
            ref_unlink(r);
            1
        }
        362 => {
            let fields = r32(ev + 8);
            if fields & 1 != 0 {
                set_bits_field(u, 18, r32(ev + 12));
            }
            if fields & 2 != 0 {
                set_bits_field(u, 20, r32(ev + 16));
            }
            if fields & 4 != 0 {
                w32(u + U_GROUP, r32(ev + 20));
            }
            1
        }
        363 => {
            let fields = r32(ev + 8);
            if fields & 1 != 0 {
                w16(u + U_BANK, r32(ev + 12));
            }
            if fields & 2 != 0 {
                w16(u + U_HEADING, r32(ev + 16));
            }
            if fields & 4 != 0 {
                w16(u + U_PITCH, r32(ev + 20));
            }
            1
        }
        364 => {
            w32(u + U_BUILDLEFT, r32(ev + 8));
            w16(u + U_HEALTH, r32(ev + 12));
            1
        }
        365 => {
            w16(u + U_HEADING, r16(u + U_HEADING).wrapping_add(r32(ev + 8)));
            set_flags_bits(u, 0x10000);
            1
        }
        366 => {
            w32(u + U_POS, r32(ev + 8));
            w32(u + U_POS + 4, r32(ev + 12));
            w32(u + U_POS + 8, r32(ev + 16));
            set_flags_bits(u, 0x10000);
            1
        }
        367 => {
            w32(u + U_POS, r32(ev + 8));
            w32(u + U_POS + 4, r32(ev + 12));
            w32(u + U_POS + 8, r32(ev + 16));
            w16(u + U_CELL, r32(ev + 20));
            w16(u + U_CELL + 2, r32(ev + 24));
            w32(u + U_FLAGS, (flags(u) & !3) | (r32(ev + 28) & 3));
            1
        }
        384 => {
            w32(u + U_FLAGS, (flags(u) & !0x10000) | ((r32(ev + 8) & 1) << 16));
            1
        }
        385 => {
            occupy(u);
            1
        }
        386 => {
            let which = r32(ev + 8);
            let val = r32(ev + 12);
            match which {
                1 => bits(u, 1, val),
                5 | 6 | 19 => {
                    let bit = match which {
                        5 => 0,
                        6 => 1,
                        _ => 3,
                    };
                    w8(u + U_COB, (r8(u + U_COB) & !(1 << bit)) | ((val & 1) << bit));
                }
                20 => bits(u, 2, val),
                _ => {}
            }
            w16(u + U_NETDIRTY, r16(u + U_NETDIRTY) | 4);
            1
        }
        387 => {
            notify_refs(u, r32(ev + 8));
            1
        }
        388 => {
            let o = orders_get_order_flags(u) as u32;
            if o & 0x80 == 0 && (r8(u + U_LASTSLOT) != r8(u + U_PINDEX) || r8(u + U_LASTDMG) == 1) {
                speak(u, 2, 1);
            }
            1
        }
        389 => {
            w8(u + U_RECENT, 240);
            1
        }
        390 => {
            w8(u + U_LASTDMG, r32(ev + 8));
            let a = ad(r32(ev + 12));
            if a != 0 {
                w8(u + U_LASTSLOT, r8(a + U_PINDEX));
                w32(u + U_ATTACKER, of(a));
            }
            1
        }
        391 => {
            w16(u + U_HEALTH, r32(ev + 8));
            if r32(ev + 12) == 1 {
                set_flags_bits(u, 0x4000);
            }
            1
        }
        392 => {
            if r32(ev + 8) == 0 {
                damage(u, u, 30000, 3);
            } else {
                detonate(u, 1, carried(u, 0));
                set_flags_bits(u, 0x4000);
                kill(u, 3);
            }
            1
        }
        393 => {
            let tp = player_at(r32(ev + 8));
            clr_flags_bits(u, 0x10);
            w32(u + U_HOLDOFF, 150);
            net_send_ownership_transfer(u, tp);
            damage(0, u, 30000, 4);
            1
        }
        394 => capture(u, ev),
        395 => {
            let p = r32(ev + 8) & 0xff;
            let ty = r32(ev + 12) & 0xffff;
            if p > 10 || ty >= r32(game() + G_DEFCOUNT) {
                return 0;
            }
            let u = create(p, ty, [r32(ev + 16), r32(ev + 20), r32(ev + 24)], 1, 1, 0);
            #[cfg(feature = "mods")]
            if u != 0 {
                unit_created(u);
            }
            (u != 0) as i32
        }
        396 => {
            let mut x = units_base();
            let end = units_end();
            while x <= end {
                if r16(x + U_DEFINDEX) != 0 {
                    kill(x, 8);
                }
                x += U_SIZE;
            }
            1
        }
        397 => {
            let ty = r32(ev + 8) & 0xffff;
            if ty >= r32(game() + G_DEFCOUNT) {
                return 0;
            }
            let tys = ty as u16 as i16;
            if tys != 0 {
                let mut x = units_base();
                let end = units_end();
                while x <= end {
                    if (r16(x + U_DEFINDEX) as u16 as i16) == tys {
                        kill(x, 8);
                    }
                    x += U_SIZE;
                }
            }
            1
        }
        398 => {
            w8(u + U_LASTSLOT, 10);
            w32(u + U_ATTACKER, 0);
            set_flags_bits(u, 0x4000);
            1
        }
        _ => 0,
    }
}

unsafe fn capture(u: u32, ev: u32) -> i32 {
    let tp = player_at(r32(ev + 8));
    let n = create(r8(tp + P_INDEX), r16(u + U_DEFINDEX), [r32(u + U_POS), r32(u + U_POS + 4), r32(u + U_POS + 8)], 1, flags(u) & 3, 0);
    if n == 0 {
        return 0;
    }
    w32(n + U_FLAGS, flags(n) & !(0xf << 18));
    let present = r32(ev + 12);
    let mut st = [0u32; 3];
    if present != 0 {
        w16(n + U_HEALTH, r32(ev + 16));
        w32(n + U_BUILDLEFT, (r32(ev + 20) as i32 as f32).to_bits());
        w16(n + U_BANK, r32(ev + 24));
        w16(n + U_HEADING, r32(ev + 28));
        w16(n + U_PITCH, r32(ev + 32));
        st = [r32(ev + 36) & 0xff, r32(ev + 40) & 0xff, r32(ev + 44) & 0xff];
        emit(&[267, of(n), st[0], st[1], st[2]]);
    } else {
        w16(n + U_HEALTH, r16(u + U_HEALTH));
        w32(n + U_BUILDLEFT, r32(u + U_BUILDLEFT));
        w16(n + U_BANK, r16(u + U_BANK));
        w16(n + U_HEADING, r16(u + U_HEADING));
        w16(n + U_PITCH, r16(u + U_PITCH));
        let mut i = 0;
        while i < 3 {
            st[i] = r8(u + U_WEAPONS + 28 * i as u32 + 26);
            i += 1;
        }
        emit(&[267, of(n), st[0], st[1], st[2]]);
        damage(0, u, 30000, 4);
    }
    let a = r8(u + U_ACTIVATE);
    bits(n, a, 1);
    bits(n, !a, 0);
    #[cfg(feature = "mods")]
    tell_unit(14, n, [r8(n + U_PINDEX), unit_number(u), r8(u + U_PINDEX)]);
    1
}

/// Whether a dying unit counts as carried (specs/units.md, "The `DeathWeapon` hook"). A dying transport lets its cargo go before
/// the cargo dies, so the kill type the transport's death gave, or the mark of `let_go`, stands for the carrier.
#[cfg(feature = "mods")]
unsafe fn carried(u: u32, k: u32) -> bool {
    r32(u + U_CARRIER) != 0 || r8(u + U_TPIECE) == LET_GO || k == 6 || k == 3 && r32(u + U_ATTACKER) != of(u)
}
#[cfg(not(feature = "mods"))]
#[inline(always)]
unsafe fn carried(_u: u32, _k: u32) -> bool {
    false
}

/// The `transportPiece` of a unit that was dying when its dying transport let it go. Only a carried unit's is read as a piece.
#[cfg(feature = "mods")]
const LET_GO: u32 = 254;

/// A dying transport lets one of its cargo go.
#[cfg(feature = "mods")]
unsafe fn let_go(cg: u32) {
    attach(cg, 0, -1, 1);
    if flags(cg) & 0x4000 != 0 {
        w8(cg + U_TPIECE, LET_GO);
    }
}
#[cfg(not(feature = "mods"))]
#[inline(always)]
unsafe fn let_go(cg: u32) {
    attach(cg, 0, -1, 1);
}

/// DETONATE(u, s), the weapon as `DeathWeapon` answers it.
#[cfg(feature = "mods")]
unsafe fn detonate(u: u32, s: u32, held: bool) {
    const DEATH_WEAPON: u32 = 10;
    const G_WEAPONS: u32 = 11507;
    const WEAPON_SIZE: u32 = 277;
    const D_EXPLODEAS: u32 = 544;
    let ty = r16(u + U_DEFINDEX);
    let mut select = s;
    if hook_wanted(DEATH_WEAPON, ty as i32, 65536) {
        let w = r32(udef(u) + D_EXPLODEAS + 4 * s);
        let engine = if w == 0 { -1 } else { (w.wrapping_sub(of(game() + G_WEAPONS)) / WEAPON_SIZE) as i32 };
        let args = [unit_number(u), s, held as u32, ty];
        let mut answer = [engine];
        hooks_raise(DEATH_WEAPON as i32, args.as_ptr() as u32, 1, answer.as_mut_ptr() as u32);
        let got = read_volatile(&answer[0]);
        if got == -1 {
            return;
        }
        if got != engine && (0..256).contains(&got) {
            select = got as u32 + 2;
        }
    }
    emit(&[258, of(u), select]);
}
#[cfg(not(feature = "mods"))]
#[inline(always)]
unsafe fn detonate(u: u32, s: u32, _held: bool) {
    emit(&[258, of(u), s]);
}
