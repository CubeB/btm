#![no_std]
#![allow(non_snake_case, non_upper_case_globals, static_mut_refs)]

mod load;

use core::ptr::{read_unaligned, read_volatile, write_unaligned};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[link(wasm_import_module = "los_radar")]
extern "C" {
    #[link_name = "GetMapCell"]
    fn get_map_cell(x: i32, z: i32) -> u32;
    #[link_name = "SoundHeardMask"]
    fn sound_heard_mask(at: u32) -> i32;
}
#[link(wasm_import_module = "map")]
extern "C" {
    #[link_name = "GetCellMeanHeight"]
    fn get_cell_mean_height(pos: u32) -> i32;
    #[link_name = "GetGroundHeight"]
    fn get_ground_height(pos: u32) -> i32;
}
#[link(wasm_import_module = "mission")]
extern "C" {
    #[link_name = "GetGameType"]
    fn get_game_type() -> i32;
}
#[link(wasm_import_module = "mission")]
extern "C" {
    #[link_name = "CountMissionFeatures"]
    fn count_mission_features() -> i32;
    #[link_name = "GetMissionFeature"]
    fn get_mission_feature(i: i32, rec: *mut i32) -> i32;
}
#[link(wasm_import_module = "weapons")]
extern "C" {
    #[link_name = "FindWeaponByName"]
    fn find_weapon_by_name(name: u32) -> u32;
}
#[link(wasm_import_module = "files")]
extern "C" {
    #[link_name = "LengthByName"]
    fn length_by_name(name: u32) -> i32;
    #[link_name = "ReadAt"]
    fn read_at(name: u32, buf: u32, pos: i32, size: i32) -> u32;
    #[link_name = "FindFirst"]
    fn find_first(path: u32, fd: u32, state: i32, recursive: i32) -> i32;
    #[link_name = "FindNext"]
    fn find_next(h: i32, fd: u32) -> i32;
    #[link_name = "FindClose"]
    fn find_close(h: i32) -> i32;
}
#[link(wasm_import_module = "network")]
extern "C" {
    #[link_name = "SendFeatureHit"]
    fn send_feature_hit(w: u32, x: i32, z: i32);
    #[link_name = "SendFeatureKilled"]
    fn send_feature_killed(x: i32, z: i32);
    #[link_name = "SendFeatureBurning"]
    fn send_feature_burning(x: i32, z: i32);
    #[link_name = "SendFeatureReclaimed"]
    fn send_feature_reclaimed(u: u32, x: i32, z: i32);
}
#[link(wasm_import_module = "scripts")]
extern "C" {
    #[link_name = "ObjectStateSize"]
    fn object_state_size(obj: u32) -> i32;
}
#[link(wasm_import_module = "services")]
extern "C" {
    #[link_name = "GameRand"]
    fn game_rand(stream: i32) -> i32;
    #[link_name = "RandomInt"]
    fn random_int(n: i32) -> i32;
    #[link_name = "SimRealloc"]
    fn sim_realloc(p: u32, size: i32) -> u32;
    #[link_name = "LoadAlloc"]
    fn load_alloc(size: i32) -> u32;
    #[link_name = "FatalError"]
    fn fatal_error(msg: u32);
    #[link_name = "SimAllocTagged"]
    fn sim_alloc_tagged(tag: *const u8, size: i32) -> u32;
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: i32, flags: i32, args: *const i32, n: i32);
    #[link_name = "InitGafSequence"]
    fn init_gaf_sequence(cur: u32, anim: u32, idx: i32);
    #[link_name = "StepGafSequence"]
    fn step_gaf_sequence(cur: u32) -> i32;
    #[link_name = "GetGafSequenceFrame"]
    fn get_gaf_sequence_frame(cur: u32) -> u32;
    #[link_name = "Emit"]
    fn emit(p: *const i32, size: i32);
}

#[no_mangle]
pub static mut g_game: u32 = 0;
#[no_mangle]
pub static mut g_simGlobals: u32 = 0;
#[no_mangle]
pub static mut g_extTdf: u32 = 0;
#[no_mangle]
pub static mut g_blockBase: u32 = 0;

// Game offsets
const G_PLAYERS: u32 = 7011;
const G_PLAYER_INDEX: u32 = 10819;
const G_WEAPONS: u32 = 11507;
const G_POOL: u32 = 82443;
const G_WIDTH: u32 = 82483;
const G_HEIGHT: u32 = 82487;
const G_FEATURE_COUNT: u32 = 82515;
const G_SCAN: u32 = 82519;
const G_GRAVITY: u32 = 82531;
const G_FEATURES: u32 = 82543;
const G_SEA: u32 = 82559;
const G_CELLS: u32 = 82567;
const G_UNITS: u32 = 82775;
const G_UNITS_END: u32 = 82779;
const G_WIND_X: u32 = 229068;
const G_WIND_Z: u32 = 229076;
const G_UIFLAGS: u32 = 229167;
const G_TICKS: u32 = 232007;

#[inline(always)]
fn r8(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u8) as u32 }
}
#[inline(always)]
fn r16(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u16) as u32 }
}
#[inline(always)]
fn r16s(a: u32) -> i32 {
    unsafe { read_unaligned(a as *const i16) as i32 }
}
#[inline(always)]
fn r32(a: u32) -> i32 {
    unsafe { read_unaligned(a as *const i32) }
}
#[inline(always)]
fn w8(a: u32, v: u32) {
    unsafe { write_unaligned(a as *mut u8, v as u8) }
}
#[inline(always)]
fn w16(a: u32, v: i32) {
    unsafe { write_unaligned(a as *mut u16, v as u16) }
}
#[inline(always)]
fn w32(a: u32, v: i32) {
    unsafe { write_unaligned(a as *mut i32, v) }
}
#[inline(always)]
fn game() -> u32 {
    unsafe { read_volatile(&raw const g_game) }
}
#[inline(always)]
fn base() -> u32 {
    unsafe { read_volatile(&raw const g_blockBase) }
}
#[inline(always)]
fn gi(off: u32) -> i32 {
    r32(game() + off)
}
fn width() -> i32 {
    gi(G_WIDTH)
}
fn height() -> i32 {
    gi(G_HEIGHT)
}
fn cells() -> u32 {
    base().wrapping_add(gi(G_CELLS) as u32)
}
fn features() -> u32 {
    base().wrapping_add(gi(G_FEATURES) as u32)
}
fn ftype(t: u32) -> u32 {
    features().wrapping_add(t.wrapping_mul(256))
}
fn spot(i: i32) -> u32 {
    base()
        .wrapping_add(r32(game() + G_POOL) as u32)
        .wrapping_add((i as u32).wrapping_mul(48))
}
fn pool_head(which: u32) -> u32 {
    game() + G_POOL + 8 + 4 * which
}
fn cell_index(c: u32) -> i32 {
    ((c.wrapping_sub(cells())) / 13) as i32
}
fn cell_at(idx: i32) -> u32 {
    cells().wrapping_add((idx as u32).wrapping_mul(13))
}

// Cell fields
fn c_feature(c: u32) -> u32 {
    r16(c + 8)
}
fn c_flag0(c: u32) -> bool {
    r8(c + 12) & 1 != 0
}
fn set_flag0(c: u32, on: bool) {
    let f = r8(c + 12);
    w8(c + 12, if on { f | 1 } else { f & !1 });
}
// Feature type fields
fn t_flags(t: u32) -> u32 {
    r16(t + 254)
}
fn t_sprite(t: u32) -> bool {
    t_flags(t) & 1 != 0
}
fn t_fx(t: u32) -> i32 {
    r16s(t + 148)
}
fn t_fz(t: u32) -> i32 {
    r16s(t + 150)
}

#[inline(always)]
fn emit_words(p: &[i32]) {
    unsafe { emit(p.as_ptr(), (p.len() * 4) as i32) }
}

fn record(kind: i32, args: &[i32]) {
    unsafe { record_sim_event(kind, 0, args.as_ptr(), args.len() as i32) }
}

// D3: the footprint centre of (cx, cz) for a footprint (fx, fz)
fn centre(fx: i32, fz: i32, cx: i32, cz: i32) -> [i32; 3] {
    let x = fx.wrapping_add(cx.wrapping_mul(2)).wrapping_shl(19);
    let z = fz.wrapping_add(cz.wrapping_mul(2)).wrapping_shl(19);
    let p = [x, 0, z];
    let h = unsafe { get_ground_height(p.as_ptr() as u32) };
    [x, h.wrapping_shl(16), z]
}

// D4
fn move_spot(i: i32, target: u32) {
    let s = spot(i);
    let prev = r16s(s);
    let next = r16s(s + 2);
    if next != -1 {
        w16(spot(next), prev);
    }
    if prev != -1 {
        w16(spot(prev) + 2, next);
    }
    for k in 0..3 {
        let h = pool_head(k);
        if r32(h) == i {
            w32(h, prev);
        }
    }
    let th = pool_head(target);
    let old = r32(th);
    w16(s + 2, -1);
    w16(s, old);
    if (old as i16) as i32 != -1 {
        w16(spot(old as i16 as i32) + 2, i);
    }
    w32(th, i);
}

// D5: returns -1 when the pool is full
fn take_spot() -> i32 {
    let i = r32(pool_head(2));
    if i == -1 {
        return -1;
    }
    move_spot(i, 0);
    let s = spot(i);
    w8(s + 47, r8(s + 47) & !1);
    i
}

fn clear_cell(c: u32) {
    w16(c + 8, 0xffff);
    set_flag0(c, false);
}

fn pass_maps(x: i32, z: i32, fx: i32, fz: i32) {
    emit_words(&[50, x, z, fx, fz]);
}

// D8
fn remove(cell: u32, force: bool) -> bool {
    let w = width();
    let idx = cell_index(cell);
    let (o, ox, oz) = if c_feature(cell) == 0xfffe {
        let oy = r8(cell + 10) as i32;
        let ox = r8(cell + 11) as i32;
        (
            cell_at(idx.wrapping_sub(oy.wrapping_mul(w).wrapping_add(ox))),
            idx.wrapping_rem(w).wrapping_sub(ox),
            idx.wrapping_div(w).wrapping_sub(oy),
        )
    } else {
        (cell, idx.wrapping_rem(w), idx.wrapping_div(w))
    };
    let of = c_feature(o);
    if of >= 0xfffb {
        return false;
    }
    let t = ftype(of);
    if !force && t_flags(t) & (1 << 9) != 0 {
        return false;
    }
    let sprite = t_sprite(t);
    let has_spot = c_flag0(o);
    let fx = t_fx(t);
    let fz = t_fz(t);
    if has_spot {
        let i = r16(o + 10) as i32;
        let s = spot(i);
        if !sprite {
            emit_words(&[48, r32(s + 4)]);
            w32(s + 4, 0);
        }
        move_spot(i, 2);
    }
    let oidx = cell_index(o);
    clear_cell(o);
    for r in 0..fz {
        for k in 0..fx {
            let c = cell_at(oidx.wrapping_add(r.wrapping_mul(w)).wrapping_add(k));
            if c_feature(c) == 0xfffe {
                clear_cell(c);
            }
        }
    }
    pass_maps(ox as i16 as i32, oz as i16 as i32, fx, fz);
    true
}

// D9. pos/rot optional. Returns the spot taken or -1.
fn place(c: u32, t: u32, pos: Option<[i32; 3]>, rot: Option<[i32; 3]>, owner: u32) -> i32 {
    if t == 0xffff {
        return -1;
    }
    if t == 0xfffc {
        w16(c + 8, 0xfffc);
        return -1;
    }
    let w = width();
    let idx = cell_index(c);
    let ax = (idx.wrapping_rem(w)) as i16 as i32;
    let az = (idx.wrapping_div(w)) as i16 as i32;
    let ty = ftype(t);
    let fx = t_fx(ty);
    let fz = t_fz(ty);
    if ax + fx > w || az + fz > height() {
        return -1;
    }
    for r in 0..fz {
        for k in 0..fx {
            let cc = c.wrapping_add(((r.wrapping_mul(w)).wrapping_add(k) as u32).wrapping_mul(13));
            if c_feature(cc) != 0xffff && !remove(cc, false) {
                return -1;
            }
        }
    }
    let sprite = t_sprite(ty);
    let mut spot_i = -1;
    if !sprite {
        if r32(pool_head(2)) == -1 {
            return -1;
        }
        let p = match pos {
            Some(p) => p,
            None => centre(fx, fz, ax, az),
        };
        let sz = unsafe { object_state_size(r32(ty + 152) as u32) };
        let st = unsafe { sim_alloc_tagged(b"Object State\0".as_ptr(), sz) };
        let off = st.wrapping_sub(base()) as i32;
        let i = take_spot();
        spot_i = i;
        let s = spot(i);
        w16(s + 44, t as i32);
        w16(s + 38, 0);
        w16(s + 40, ax);
        w16(s + 42, az);
        w32(s + 8, p[0]);
        w32(s + 12, p[1]);
        w32(s + 16, p[2]);
        let rr = rot.unwrap_or([0, 0, 0]);
        w16(s + 32, rr[0]);
        w16(s + 34, rr[1]);
        w16(s + 36, rr[2]);
        w32(s + 4, off);
        emit_words(&[49, off, t as i32]);
        w16(c + 8, t as i32);
        w16(c + 10, i);
        set_flag0(c, true);
    } else {
        w16(c + 8, t as i32);
        w16(c + 10, 0);
        set_flag0(c, false);
    }
    let f = r8(c + 12);
    w8(c + 12, (f & !0x78) | ((owner & 15) << 3));
    for r in 0..fz {
        for k in 0..fx {
            if r == 0 && k == 0 {
                continue;
            }
            let cc = c.wrapping_add(((r.wrapping_mul(w)).wrapping_add(k) as u32).wrapping_mul(13));
            w16(cc + 8, 0xfffe);
            w8(cc + 11, k as u32);
            w8(cc + 10, r as u32);
            set_flag0(cc, false);
        }
    }
    if t_flags(ty) & (1 << 5) != 0 {
        let p = match pos {
            Some(p) => p,
            None => centre(fx, fz, ax, az),
        };
        record(10, &[p[0], p[1], p[2], 4]);
    }
    pass_maps(ax, az, fx, fz);
    spot_i
}

// D10
fn light(x: i32, z: i32) {
    let c = unsafe { get_map_cell(x, z) };
    if c == 0 {
        return;
    }
    let f = c_feature(c);
    if f >= 0xfffb {
        return;
    }
    let t = ftype(f);
    if r32(t + 180) == 0 || c_flag0(c) || r32(pool_head(2)) == -1 {
        return;
    }
    let i = take_spot();
    let s = spot(i);
    unsafe {
        init_gaf_sequence(s + 4, r32(t + 180) as u32, 0);
    }
    let shad = r32(t + 184);
    if shad != 0 {
        unsafe { init_gaf_sequence(s + 16, shad as u32, 0) };
    }
    let b = (r16(t + 232) >> 1) as i32;
    let d = unsafe { random_int(b) };
    let p = [x.wrapping_shl(20), (r8(c + 4) as i32) << 16, z.wrapping_shl(20)];
    let mask = unsafe { sound_heard_mask(p.as_ptr() as u32) };
    record(31, &[1, p[0], p[1], p[2], mask]);
    unsafe { send_feature_burning(x, z) };
    w16(s + 44, f as i32);
    w16(s + 40, x);
    w16(s + 42, z);
    w8(s + 46, (b.wrapping_add(d)) as u32);
    let mut fl = r8(s + 47) | 1;
    fl &= !(4 | 8);
    if shad != 0 {
        fl |= 4;
    }
    w8(s + 47, fl);
    w16(c + 10, i);
    set_flag0(c, true);
}

// D12
fn replace(x: i32, z: i32, r: i32) {
    let c = unsafe { get_map_cell(x, z) };
    if c == 0 {
        return;
    }
    let f = c_feature(c);
    if f >= 0xfffb {
        return;
    }
    let t = ftype(f);
    let mut v = if r == 1 { r16(t + 248) } else { r16(t + 244) };
    if c_flag0(c) {
        let s = spot(r16(c + 10) as i32);
        if r8(s + 47) & 2 != 0 {
            v = r16(t + 248);
        }
        remove(c, false);
        let pos = [r32(s + 8), r32(s + 12), r32(s + 16)];
        let rot = [r16s(s + 32), r16s(s + 34), r16s(s + 36)];
        place(c, v, Some(pos), Some(rot), 10);
    } else {
        remove(c, false);
        place(c, v, None, None, 10);
    }
}

// D11
fn fell(mut x: i32, mut z: i32, r: i32) {
    let mut c = unsafe { get_map_cell(x, z) };
    if c == 0 {
        return;
    }
    if c_feature(c) == 0xfffe {
        x = x.wrapping_sub(r8(c + 11) as i32);
        z = z.wrapping_sub(r8(c + 10) as i32);
        c = unsafe { get_map_cell(x, z) };
        if c == 0 {
            return;
        }
    }
    let f = c_feature(c);
    if f >= 0xfffb {
        return;
    }
    let t = ftype(f);
    let (anim, shad) = if t_sprite(t) {
        if r == 0 {
            (r32(t + 188), r32(t + 192))
        } else {
            (r32(t + 196), r32(t + 200))
        }
    } else {
        (0, 0)
    };
    if anim != 0 {
        if c_flag0(c) || r32(pool_head(2)) == -1 {
            return;
        }
        let i = take_spot();
        let s = spot(i);
        unsafe { init_gaf_sequence(s + 4, anim as u32, 0) };
        if shad != 0 {
            unsafe { init_gaf_sequence(s + 16, shad as u32, 0) };
        }
        w16(s + 44, f as i32);
        w16(s + 40, x);
        w16(s + 42, z);
        let mut fl = r8(s + 47) & !(1 | 2 | 4 | 16);
        if r != 0 {
            fl |= 2 | 16;
        }
        if shad != 0 {
            fl |= 4;
        }
        w8(s + 47, fl);
        w16(c + 10, i);
        set_flag0(c, true);
    } else {
        replace(x, z, r);
    }
}

// D13
fn burn_out(s: u32) {
    let c = unsafe { get_map_cell(r16s(s + 40), r16s(s + 42)) };
    if c == 0 {
        return;
    }
    remove(c, false);
    let burnt = r16(ftype(r16(s + 44)) + 246);
    if burnt != 0xffff {
        place(c, burnt, None, None, 10);
    }
}

fn spread_test(x: i32, z: i32) {
    let c = unsafe { get_map_cell(x, z) };
    if c != 0 {
        let f = c_feature(c);
        if f < 0xfffb && !c_flag0(c) {
            let t = ftype(f);
            if t_flags(t) & (1 << 4) != 0 {
                let d = unsafe { random_int(100) };
                if d < r8(t + 251) as i32 {
                    light(x, z);
                }
            }
        }
    }
}

// D17
fn spread(t: u32, cx: i32, cz: i32) {
    for z in cz - 3..=cz + 3 {
        for x in cx - 3..=cx + 3 {
            if x == cx && z == cz {
                continue;
            }
            spread_test(x, z);
        }
    }
    let mut px = cx.wrapping_shl(16);
    let mut pz = cz.wrapping_shl(16);
    let (mut lx, mut lz) = (cx, cz);
    let wx = gi(G_WIND_X);
    let wz = gi(G_WIND_Z);
    for _ in 0..5 {
        px = px.wrapping_add(wx.wrapping_mul(2));
        pz = pz.wrapping_add(wz.wrapping_mul(2));
        let x = (px >> 16) as i16 as i32;
        let z = (pz >> 16) as i16 as i32;
        if x != lx || z != lz {
            spread_test(x, z);
            lx = x;
            lz = z;
        }
    }
    let bw = r32(t + 228);
    if bw != 0 {
        let p = centre(t_fx(t), t_fz(t), cx, cz);
        let wnum = bw.wrapping_sub(game().wrapping_sub(base()) as i32 + G_WEAPONS as i32) / 277;
        emit_words(&[51, wnum, p[0], p[1], p[2]]);
    }
}

fn smoke(s: u32, t: u32) {
    let p = centre(t_fx(t), t_fz(t), r16s(s + 40), r16s(s + 42));
    let f = unsafe { get_gaf_sequence_frame(s + 4) };
    let rx = unsafe { game_rand(0) } as u32;
    let ry = unsafe { game_rand(0) } as u32;
    let (w, h, xo, yo) = if f == 0 {
        (0, 0, 0, 0)
    } else {
        (r16(f), r16(f + 2), r16(f + 4) as i32, r16(f + 6) as i32)
    };
    let dx = (rx.wrapping_mul((w >> 1) & 0xffff) >> 15) as i32;
    let dy = (ry.wrapping_mul((h >> 1) & 0xffff) >> 15) as i32;
    let ddx = dx - xo + (w >> 2) as i32;
    let ddy = 2 * (yo - dy) - 2 * (h >> 2) as i32;
    let x = p[0].wrapping_add(ddx.wrapping_shl(16));
    let y = p[1].wrapping_add(ddy.wrapping_shl(16));
    record(28, &[x, y, p[2], 5]);
}

// D16
fn update_spot(i: i32) -> i32 {
    let s = spot(i);
    let prev = r16s(s);
    let t = ftype(r16(s + 44));
    if !t_sprite(t) {
        if r32(s + 20) == 0 && r32(s + 24) == 0 && r32(s + 28) == 0 {
            move_spot(i, 1);
        } else {
            for k in 0..3 {
                w32(s + 8 + 4 * k, r32(s + 8 + 4 * k).wrapping_add(r32(s + 20 + 4 * k)));
            }
            let hgt = unsafe { get_cell_mean_height(s + 8) };
            let g = hgt.wrapping_shl(16);
            let py = r32(s + 12);
            if py <= g {
                w32(s + 12, g);
                w32(s + 20, 0);
                w32(s + 24, 0);
                w32(s + 28, 0);
            } else if py < ((r8(game() + G_SEA) as i32) << 16) {
                w32(s + 20, 0);
                w32(s + 24, -11468);
                w32(s + 28, 0);
            } else {
                w32(s + 24, r32(s + 24).wrapping_sub(gi(G_GRAVITY)));
            }
        }
    } else if r8(s + 47) & 1 != 0 {
        if (gi(G_TICKS) as u32) % 3 == 0 {
            smoke(s, t);
        }
        unsafe { step_gaf_sequence(s + 4) };
        if r8(s + 47) & 4 != 0 {
            unsafe { step_gaf_sequence(s + 16) };
        }
        if r32(s + 12) == 0 {
            burn_out(s);
        } else {
            let tm = r8(s + 46);
            if tm > 0 && r8(s + 47) & 8 == 0 {
                w8(s + 46, tm - 1);
                if tm - 1 == 0 {
                    spread(t, r16s(s + 40), r16s(s + 42));
                }
            }
        }
    } else {
        unsafe { step_gaf_sequence(s + 4) };
        if r8(s + 47) & 4 != 0 {
            unsafe { step_gaf_sequence(s + 16) };
        }
        if r32(s + 12) == 0 {
            replace(r16s(s + 40), r16s(s + 42), 0);
        }
    }
    prev
}

// D18
fn animate(k: i32) {
    let t = ftype(k as u32);
    if t_flags(t) & 2 != 0 {
        unsafe {
            step_gaf_sequence(t + 204);
            step_gaf_sequence(t + 216);
        }
    }
}

// D19
fn scan() {
    let mut idx = gi(G_SCAN).wrapping_sub(1);
    w32(game() + G_SCAN, idx);
    let w = width();
    let h = height();
    if idx < 0 {
        idx = w.wrapping_mul(h).wrapping_sub(1);
        w32(game() + G_SCAN, idx);
        return;
    }
    let c = cell_at(idx);
    let f = c_feature(c);
    if f >= 0xfffb || c_flag0(c) {
        return;
    }
    let t = ftype(f);
    if unsafe { random_int(100) } >= r8(t + 252) as i32 {
        return;
    }
    let ss = r8(t + 253) as i32;
    let dx = unsafe { random_int(ss) };
    let dz = unsafe { random_int(ss) };
    let x = (if w != 0 { idx.wrapping_rem(w) } else { 0 }).wrapping_add(dx).wrapping_sub(ss / 2);
    let z = (if h != 0 { idx / h } else { 0 }).wrapping_add(dz).wrapping_sub(ss / 2);
    let tc = unsafe { get_map_cell(x, z) };
    if tc != 0 && r16(c) == 0 && c_feature(tc) == 0xffff {
        place(tc, f, None, None, 10);
    }
}

// D14
fn hit(x: i32, z: i32, wpn: i32) -> i32 {
    if r16(game() + G_UIFLAGS) & 8 == 0 {
        return 0;
    }
    let c = cell_at(z.wrapping_mul(width()).wrapping_add(x));
    let f = c_feature(c);
    if f >= 0xfffb {
        return 0;
    }
    let t = ftype(f);
    if t_flags(t) & (1 << 9) != 0 {
        return 0;
    }
    let gt = unsafe { get_game_type() };
    let wd = game() + G_WEAPONS + 277 * wpn as u32;
    if gt == 3 {
        let pl = game() + G_PLAYERS + 331 * r8(game() + G_PLAYER_INDEX);
        let info = base().wrapping_add(r32(pl + 39) as u32);
        if r8(info + 151) & 1 == 0 {
            unsafe { send_feature_hit(wd, x, z) };
            return 0;
        }
    }
    if t_flags(t) & (1 << 4) != 0 && r8(wd + 267) != 0 && !c_flag0(c) {
        light(x, z);
        return 0;
    }
    let wdmg = r16(wd + 212);
    let tdmg = r16(t + 234);
    if c_flag0(c) {
        if t_sprite(t) {
            return 0;
        }
        let s = spot(r16(c + 10) as i32);
        let sx = r16s(s + 40);
        let sz = r16s(s + 42);
        if sx != x || sz != z {
            return 0;
        }
        let sum = (r16(s + 38) + wdmg) & 0xffff;
        w16(s + 38, sum as i32);
        if sum < tdmg {
            return 0;
        }
        fell(sx, sz, 0);
        if gt == 3 {
            unsafe { send_feature_killed(x, z) };
        }
        1
    } else {
        let sum = wdmg + r16(c + 10);
        if sum < tdmg {
            w16(c + 10, sum as i32);
            return 0;
        }
        fell(x, z, 0);
        if gt == 3 {
            unsafe { send_feature_killed(x, z) };
        }
        1
    }
}

// D15
fn reclaim(u: u32, px: i32, pz: i32) -> i32 {
    let x = px / (1 << 20);
    let z = pz / (1 << 20);
    let c = unsafe { get_map_cell(x, z) };
    let d = unsafe { get_map_cell(x, z) };
    if d == 0 {
        return 0;
    }
    let df = c_feature(d);
    let of;
    if df < 0xfffb {
        if df as i32 >= gi(G_FEATURE_COUNT) {
            return 0;
        }
        of = df;
    } else if df == 0xfffe {
        let idx = cell_index(d);
        let o = cell_at(idx.wrapping_sub((r8(d + 10) as i32).wrapping_mul(width()).wrapping_add(r8(d + 11) as i32)));
        of = c_feature(o);
        if of >= 0xfffb {
            return 0;
        }
    } else {
        return 0;
    }
    let t = ftype(of);
    if c != 0 && c_flag0(c) && t_sprite(t) {
        return 0;
    }
    let player = r8(u + 255) as i32;
    let uoff = u.wrapping_sub(base()) as i32;
    emit_words(&[4, player, uoff, 1, r32(t + 236), 0]);
    emit_words(&[4, player, uoff, 2, 0, r32(t + 240)]);
    fell(x, z, 1);
    if unsafe { get_game_type() } == 3 {
        unsafe { send_feature_reclaimed(u, x, z) };
    }
    1
}

#[no_mangle]
pub extern "C" fn UpdateFeatures() {
    let n = gi(G_FEATURE_COUNT);
    for k in 0..n {
        animate(k);
    }
    scan();
    let mut i = r32(pool_head(0));
    while i != -1 {
        i = update_spot(i);
    }
}

#[no_mangle]
pub extern "C" fn GetCellFeature(cell: u32) -> i32 {
    if cell == 0 {
        return 0xffff;
    }
    let f = c_feature(cell);
    if f < 0xfffb {
        f as i32
    } else if f == 0xfffe {
        let idx = cell_index(cell);
        let o = cell_at(idx.wrapping_sub((r8(cell + 10) as i32).wrapping_mul(width()).wrapping_add(r8(cell + 11) as i32)));
        c_feature(o) as i32
    } else {
        0xffff
    }
}

#[no_mangle]
pub extern "C" fn GetFootprintCentre(cell: u32, def: u32, out: u32) {
    if cell == 0 || def == 0 || out == 0 {
        return;
    }
    let p = centre(t_fx(def), t_fz(def), r16s(cell), r16s(cell + 2));
    w32(out, p[0]);
    w32(out + 4, p[1]);
    w32(out + 8, p[2]);
}

fn do_place(e: u32) -> i32 {
    let x = r32(e + 4);
    let z = r32(e + 8);
    let feat = r32(e + 12);
    let flags = r32(e + 16);
    let owner = r32(e + 20);
    if x < 0 || x >= width() || z < 0 || z >= height() {
        return 0;
    }
    if !((feat >= 0 && feat < gi(G_FEATURE_COUNT)) || feat == 0xffff || feat == 0xfffc) {
        return 0;
    }
    if !(0..=10).contains(&owner) {
        return 0;
    }
    let pos = if flags & 1 != 0 {
        Some([r32(e + 24), r32(e + 28), r32(e + 32)])
    } else {
        None
    };
    let rot = if flags & 2 != 0 {
        Some([r32(e + 36) as i16 as i32, r32(e + 40) as i16 as i32, r32(e + 44) as i16 as i32])
    } else {
        None
    };
    let c = cell_at(z.wrapping_mul(width()).wrapping_add(x));
    let i = place(c, (feat & 0xffff) as u32, pos, rot, owner as u32);
    if i == -1 {
        return 0;
    }
    if flags & 4 != 0 {
        let s = spot(i);
        w32(s + 24, -11468);
        w32(s + 28, 0);
    }
    1
}

#[no_mangle]
pub extern "C" fn Place(e: u32) -> i32 {
    do_place(e)
}

#[no_mangle]
pub extern "C" fn Apply(e: u32, size: i32) -> i32 {
    if size < 4 {
        return 0;
    }
    let kind = r32(e);
    let (min, onmap) = match kind {
        32 => (48, false),
        33 => (16, true),
        34 => (16, true),
        35 => (20, false),
        36 => (4, false),
        _ => return 0,
    };
    if size < min {
        return 0;
    }
    if onmap {
        let x = r32(e + 4);
        let z = r32(e + 8);
        if x < 0 || x >= width() || z < 0 || z >= height() {
            return 0;
        }
    }
    match kind {
        32 => do_place(e),
        33 => {
            let c = cell_at(r32(e + 8).wrapping_mul(width()).wrapping_add(r32(e + 4)));
            remove(c, r32(e + 12) != 0) as i32
        }
        34 => {
            let wpn = r32(e + 12);
            if !(0..=255).contains(&wpn) {
                return 0;
            }
            hit(r32(e + 4), r32(e + 8), wpn)
        }
        35 => {
            let unit = r32(e + 4);
            let units = gi(G_UNITS);
            if unit == 0 || (unit as u32) < units as u32 || (unit as u32) >= gi(G_UNITS_END) as u32 {
                return 0;
            }
            if (unit as u32 - units as u32) % 280 != 0 {
                return 0;
            }
            reclaim(base().wrapping_add(unit as u32), r32(e + 8), r32(e + 16))
        }
        36 => {
            let n = width().wrapping_mul(height());
            for idx in 0..n {
                let c = cell_at(idx);
                let f = c_feature(c);
                if f < 0xfffb || f == 0xfffe {
                    remove(c, true);
                }
            }
            1
        }
        _ => 0,
    }
}

// Not observable: keeps the table import and element segment ABI 9.1 requires.
static KEEP: [extern "C" fn() -> i32; 1] = [FeatureTypeCount];

#[no_mangle]
pub extern "C" fn FeatureTypeCount() -> i32 {
    if unsafe { read_volatile(&raw const KEEP) }[0] as usize == 0 {
        return 0;
    }
    gi(G_FEATURE_COUNT)
}

#[no_mangle]
pub extern "C" fn AnimateFeatureType(k: i32) {
    if k < 0 || k >= gi(G_FEATURE_COUNT) {
        return;
    }
    animate(k);
}

#[no_mangle]
pub extern "C" fn ScanFeatureCell() {
    scan();
}

#[no_mangle]
pub extern "C" fn FirstFeatureSpot() -> i32 {
    r32(pool_head(0))
}

#[no_mangle]
pub extern "C" fn UpdateFeatureSpot(i: i32) -> i32 {
    if !(0..2048).contains(&i) {
        return -1;
    }
    update_spot(i)
}

#[no_mangle]
pub extern "C" fn FindFeatureAtPos(pos: u32, cell: u32, size: u32) -> i32 {
    if pos == 0 {
        return 0xffff;
    }
    let mut x = (r32(pos) >> 20) as i16 as i32;
    let mut z = (r32(pos + 8) >> 20) as i16 as i32;
    let mut p = unsafe { get_map_cell(x, z) };
    if p == 0 {
        return 0xffff;
    }
    if c_feature(p) == 0xfffe {
        x = x.wrapping_sub(r8(p + 11) as i32) as i16 as i32;
        z = z.wrapping_sub(r8(p + 10) as i32) as i16 as i32;
        p = unsafe { get_map_cell(x, z) };
        if p == 0 {
            return 0xffff;
        }
    }
    let f = c_feature(p);
    if f >= 0xfffb {
        return 0xffff;
    }
    if cell != 0 {
        w16(cell, x);
        w16(cell + 2, z);
    }
    if size != 0 {
        let t = ftype(f);
        w16(size, t_fx(t));
        w16(size + 2, t_fz(t));
    }
    f as i32
}
