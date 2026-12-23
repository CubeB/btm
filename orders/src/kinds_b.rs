//! The run of each order kind, kinds 25 to 47.

use crate::api::*;
use crate::gettype::*;
use crate::kinds_a::*;
use crate::mem::*;
use crate::ord::*;

pub fn k_mobile_build(r: &Run) -> u32 {
    let (u, o, c) = (r.u, r.o, r.c);
    let link = o + O_LINK;
    if has(c, 0x8) {
        speech(u, 7, 7);
        dirty_mark(u);
        return 8;
    }
    if has(c, 0x2) {
        dirty_mark(u);
        return 5;
    }
    let ticks = otick(o);
    let e = def_of(ticks as u32 & 0xffff);
    let fx = ri16(e + D_FP_X);
    let fz = ri16(e + D_FP_Z);
    let size: [i16; 2] = [fx as i16, fz as i16];
    match state(o) {
        0 => {
            let cell = cell_of(opos(o), fx, fz);
            marker_goal(r, cell.as_ptr() as u32, size.as_ptr() as u32);
            let (cx, cz) = centre_of(cell, fx, fz);
            wi32(o + O_POS_X, cx);
            wi32(o + O_POS_Z, cz);
            set_progress(o, 0);
            set_oflags(o, 0xe0);
            1
        }
        1 => {
            let cell = cell_of(opos(o), fx, fz);
            if has(c, 0x40) && out_of_build_range(r, opos(o), fx, fz) {
                speech(u, 7, 11);
                return 8;
            }
            let fits = unsafe { can_place_unit_footprint(e, 0, cell.as_ptr() as u32, 1) };
            if fits == 0 {
                let p = progress(o);
                if p == 0 {
                    speech(u, 7, 43);
                } else if p > 10 {
                    speech(u, 7, 31);
                    return 8;
                }
                set_progress(o, p.wrapping_add(1));
                wake(o, 30);
                return 2;
            }
            crate::hooks::claim_for_work(r);
            let q = opos(o);
            unsafe { snap_world_pos_to_footprint(e, addr_of(&q)) };
            let q = unsafe { core::ptr::read_volatile(&q) };
            set_opos(o, q);
            let n = unsafe { create_unit(r8(u + U_PLAYER_INDEX) as i32, (ticks & 0xffff) as i32, o + O_POS, 0, 1, 0) };
            unsafe { unit_ref_set_unit(link, n) };
            if n == 0 {
                speech(u, 7, 36);
                wake(o, 300);
                return 2;
            }
            speech(u, 9, 30);
            dirty_mark(u);
            add_order(n, kid(19), 1, u, None, 0, 0);
            start_building_script(r, build_heading(u, pos3(n + U_POS)));
            1
        }
        2 => stance_wait(r, 10),
        3 => build_step(r),
        4 => {
            speech(u, 8, 3);
            5
        }
        _ => 7,
    }
}

pub fn k_move_ground(r: &Run) -> u32 {
    let (u, o, c) = (r.u, r.o, r.c);
    match state(o) {
        0 => {
            if r32(u + U_CARRIER) != 0 {
                return 7;
            }
            announce(r, 0);
            approach_goal(r, opos(o), otick(o).wrapping_add(4));
            set_oflags(o, 0xe0);
            1
        }
        1 => {
            if has(c, 0x20) {
                speech(u, 6, 0);
                5
            } else {
                9
            }
        }
        _ => 7,
    }
}

pub fn k_paralyze(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    let t = otick(o);
    if t == 0 {
        set_state_bits(u, 0x10, 0);
        return 5;
    }
    claim(u, 3);
    t_clear(u, 0);
    t_clear(u, 1);
    t_clear(u, 2);
    release(r);
    set_state_bits(u, 0x10, 1);
    let m = if t < 1800 { t } else { 1800 };
    wake(o, m);
    set_ticks(o, 0);
    1
}

pub fn k_park(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    match state(o) {
        0 => {
            if !has_motion(u) {
                return 7;
            }
            if flying(d) {
                set_opos(o, upos(u));
                let vm = kid(55);
                w8(o + O_KIND, vm);
                set42(o, (table_flags(vm) & !0x600) | (flags42(o) & 0x600));
                return 0;
            }
            let mut n = ri16(u + U_FOOTPRINT);
            if ri16(d + D_MIN_WATER) >= 0 {
                n += 3;
            }
            let cx = ri32(u + U_POS_X) as u32 >> 20;
            let cz = ri32(u + U_POS_Z) as u32 >> 20;
            let p: [i16; 2] = [(cx as i32).wrapping_sub(n.wrapping_mul(4)) as i16, (cz as i32).wrapping_sub(n.wrapping_mul(3)) as i16];
            let e: [i16; 2] = [n.wrapping_mul(8) as i16, n.wrapping_mul(6) as i16];
            marker_goal(r, p.as_ptr() as u32, e.as_ptr() as u32);
            set_oflags(o, 0xe0);
            1
        }
        1 => {
            if has(c, 0x20) {
                return 5;
            }
            if r32(o + O_NEXT) != 0 {
                return 5;
            }
            wake(o, 30);
            0
        }
        _ => 7,
    }
}

/// The patrol return order.
pub fn patrol_return(r: &Run) {
    let mut q = first_order(r.u);
    let mut found = false;
    while q != 0 {
        if flags42(q) & 0x8000 != 0 {
            found = true;
            break;
        }
        q = next_of(q);
    }
    if !found {
        let no = new_order(r8(r.o + O_KIND), 0, Some(upos(r.u)), 0, 0, 0);
        add_tail(r.u, no);
    }
    set42(r.o, flags42(r.o) | 0x8000);
}

pub fn k_patrol(r: &Run) -> u32 {
    let (u, o, c) = (r.u, r.o, r.c);
    match state(o) {
        0 => {
            if !has_motion(u) {
                return 7;
            }
            announce(r, 0);
            patrol_return(r);
            wake(o, 1);
            1
        }
        1 => {
            release_w(u, 3);
            approach_goal(r, opos(o), 0);
            wake(o, 15);
            gain(o, 0xe0);
            1
        }
        2 => {
            if has(c, 0xe0) {
                set_state(o, 1);
                return 6;
            }
            let v = unsafe { find_best_target_if_fire_at_will(u) };
            if v != 0 && attack_order(r, v, false) {
                set_oflags(o, 0);
                set_state(o, 1);
                return 3;
            }
            let rr = unsafe { random_int(30) };
            wake(o, rr.wrapping_add(30));
            set_state(o, 1);
            4
        }
        _ => 7,
    }
}

pub fn k_qmove(r: &Run) -> u32 {
    wake(r.o, 60);
    6
}

/// The site cell and size: (answer, cell, size).
fn site(o: u32) -> (i32, [i16; 2], [i16; 2]) {
    let cell = [0i16; 2];
    let size = [0i16; 2];
    let ans = unsafe { find_feature_at_pos(o + O_POS, cell.as_ptr() as u32, size.as_ptr() as u32) };
    let cell = unsafe { core::ptr::read_volatile(&cell) };
    let size = unsafe { core::ptr::read_volatile(&size) };
    (ans, cell, size)
}

fn feature_rec(ans: i32) -> u32 {
    lin(r32(game() + G_FEATURES)).wrapping_add(256u32.wrapping_mul(ans as u32))
}

/// The site point: draw, then the ground height.
fn site_point(f: u32, cell: [i16; 2], size: [i16; 2]) -> V3 {
    let x = (size[0] as i32).wrapping_add(2 * (cell[0] as i32)).wrapping_shl(19);
    let z = (size[1] as i32).wrapping_add(2 * (cell[1] as i32)).wrapping_shl(19);
    let g = unsafe { random_int(r8(f + F_HEIGHT) as i32) };
    let p: V3 = [x, 0, z];
    let h = unsafe { get_ground_height(addr_of(&p)) };
    [x, g.wrapping_add(h).wrapping_shl(16), z]
}

/// The feature box: (lo, hi).
fn feature_box(f: u32, cell: [i16; 2]) -> (V3, V3) {
    let lo0: V3 = [(cell[0] as i32).wrapping_shl(20), 0, (cell[1] as i32).wrapping_shl(20)];
    let h = unsafe { get_ground_height(addr_of(&lo0)) };
    let lo: V3 = [lo0[0], h.wrapping_shl(16), lo0[2]];
    let hi: V3 = [
        lo[0].wrapping_add(ri16(f + F_FP_X).wrapping_shl(20)),
        lo[1].wrapping_add((r8(f + F_HEIGHT) as i32).wrapping_shl(16)),
        lo[2].wrapping_add(ri16(f + F_FP_Z).wrapping_shl(20)),
    ];
    (lo, hi)
}

pub fn k_reclaim(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let (ans, cell, size) = site(o);
    if ans as u32 & 0xffff == 0xffff {
        speech(u, 7, 22);
        return 8;
    }
    let f = feature_rec(ans & 0xffff);
    if r8(f + F_FLAGS) & 0x80 == 0 {
        return 8;
    }
    let st = state(o);
    match st {
        0 => {
            if has_motion(u) && has(def_flags2(d), 0x400) {
                marker_goal(r, cell.as_ptr() as u32, size.as_ptr() as u32);
                set_oflags(o, 0xe0);
                1
            } else {
                7
            }
        }
        1 => {
            if has(c, 0x40) {
                return 8;
            }
            let sp = site_point(f, cell, size);
            start_building_script(r, build_heading(u, sp));
            let t = ftol(15.0 + ((rf32(f + F_ENERGY) as f64) + (rf32(f + F_METAL) as f64)) * 0.5);
            set_ticks(o, t);
            1
        }
        2 => stance_wait(r, 0),
        3 | 4 => {
            let t2 = otick(o).wrapping_sub(2);
            if st == 3 {
                speech(u, 11, 0);
            }
            if t2 <= 0 {
                wake(o, 2);
                set_ticks(o, t2);
                return 1;
            }
            busy(u, tick().wrapping_add(300) as i32);
            if t2 > 15 {
                let pt = nano_point(u);
                let (lo, hi) = feature_box(f, cell);
                reverse_spray(lo, hi, pt);
                reverse_spray(lo, hi, pt);
            }
            wake(o, 2);
            set_ticks(o, t2);
            2
        }
        5 => {
            features_reclaim(u, o);
            5
        }
        _ => 7,
    }
}

/// The reclaim pulse (a, b, n).
pub fn reclaim_pulse(a: u32, b: u32, n: i32) -> i32 {
    let da = unit_def(a);
    let db = unit_def(b);
    let mc = rf32(db + D_METAL_COST) as f64;
    let m = if mc > 10.0 { mc } else { 10.0 };
    let factor = crate::hooks::reclaim_factor(a);
    let p = (r16(da + D_BUILDRATE) as i32).wrapping_mul(factor).wrapping_mul(max_health(db) as i32).wrapping_mul(n);
    let q = (p as u32) as f64;
    let dd = q / (m * 300.0);
    let rr = ftol(dd);
    if rr > 1 {
        rr
    } else {
        1
    }
}

fn in_reach(r: &Run, v: u32) -> bool {
    let (u, d) = (r.u, r.d);
    let dx = ri32(u + U_POS_X).wrapping_sub(ri32(v + U_POS_X));
    let dz = ri32(u + U_POS_Z).wrapping_sub(ri32(v + U_POS_Z));
    let q = hi_sq(dx).wrapping_add(hi_sq(dz));
    let l = (r16(d + D_BUILDRANGE) as i32).wrapping_add(ri16(unit_def(v) + D_RADIUS184));
    q <= l.wrapping_mul(l)
}

pub fn k_reclaim_unit(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let link = o + O_LINK;
    let v = unsafe { unit_ref_get(link) };
    if v == 0 || has(c, 0x10008) {
        return 5;
    }
    match state(o) {
        0 => {
            if has_motion(u) && has(def_flags2(d), 0x400) {
                if unsafe { can_reclaim(u, v) } == 0 {
                    speech(u, 7, 33);
                    speech(u, 7, 22);
                    8
                } else {
                    announce(r, 21);
                    crate::hooks::claim_for_work(r);
                    1
                }
            } else {
                speech(u, 7, 22);
                7
            }
        }
        1 => {
            if has(c, 0x20) {
                return 1;
            }
            marker_goal(r, v + U_CELL, v + U_FOOTPRINT);
            gain(o, 0x100e8);
            wake(o, 15);
            set_ticks(o, reclaim_pulse(u, v, 15));
            set_radius(o, 0);
            2
        }
        2 => {
            if has(c, 0x40) {
                return 9;
            }
            start_building_script(r, build_heading(u, pos3(v + U_POS)));
            1
        }
        3 => stance_wait(r, 0x10008),
        4 => {
            speech(u, 11, 0);
            1
        }
        5 => {
            let reach = in_reach(r, v);
            if reach && unsafe { can_reclaim(u, v) } != 0 {
                if radius(o) >= 15 {
                    damage(v, u, otick(o), 5);
                    set_radius(o, 0);
                }
                busy(u, tick().wrapping_add(900) as i32);
                let pt = nano_point(u);
                let v2 = unsafe { unit_ref_get(link) };
                let (lo, hi) = target_box(blk(off(v2)));
                reverse_spray(lo, hi, pt);
                wake(o, 2);
                set_radius(o, radius(o).wrapping_add(2));
                2
            } else {
                stop_script(r);
                wake(o, 15);
                0
            }
        }
        _ => 7,
    }
}

/// The reclaim rows: the first that holds gives a point.
pub fn reclaim_point(p: u32, e: Option<(V3, f32)>, m: Option<(V3, f32)>) -> Option<V3> {
    let en = rf32(p + P_ENERGY) as f64;
    let me = rf32(p + P_METAL) as f64;
    let enc = rf32(p + P_ENERGY_CAP) as f64;
    let mec = rf32(p + P_METAL_CAP) as f64;
    if let Some((pt, _)) = m {
        if me < mec * 0.2 {
            return Some(pt);
        }
    }
    if let Some((pt, _)) = e {
        if en < enc * 0.2 {
            return Some(pt);
        }
    }
    if let Some((pt, a)) = m {
        if me + (a as f64) <= mec {
            return Some(pt);
        }
    }
    if let Some((pt, a)) = e {
        if en + (a as f64) <= enc {
            return Some(pt);
        }
    }
    None
}

/// The out arguments of the reclaim pick, in the module's window: two cells that hold the
/// addresses of two `Vec3` records, and two floats.
#[repr(C)]
struct Pick {
    pos: V3,
    e_cell: u32,
    m_cell: u32,
    e_rec: V3,
    m_rec: V3,
    e_amount: f32,
    m_amount: f32,
}
static mut PICK: Pick = Pick { pos: [0; 3], e_cell: 0, m_cell: 0, e_rec: [0; 3], m_rec: [0; 3], e_amount: 0.0, m_amount: 0.0 };

/// The reclaim pick (U.pos, rad): the energy and the metal it found, each a point and an amount.
pub fn reclaim_pick(u: u32, rad: i32) -> Option<(Option<(V3, f32)>, Option<(V3, f32)>)> {
    let out = reclaim_pick_run(u, rad);
    // Statics are byte-identical between calls (ABI 12).
    unsafe { core::ptr::write_bytes(core::ptr::addr_of_mut!(PICK), 0, 1) };
    out
}

fn reclaim_pick_run(u: u32, rad: i32) -> Option<(Option<(V3, f32)>, Option<(V3, f32)>)> {
    use core::ptr::{addr_of_mut, read_volatile, write_volatile};
    let p = addr_of_mut!(PICK);
    unsafe {
        write_volatile(addr_of_mut!((*p).pos), upos(u));
        write_volatile(addr_of_mut!((*p).e_rec), [0; 3]);
        write_volatile(addr_of_mut!((*p).m_rec), [0; 3]);
        write_volatile(addr_of_mut!((*p).e_cell), addr_of_mut!((*p).e_rec) as u32);
        write_volatile(addr_of_mut!((*p).m_cell), addr_of_mut!((*p).m_rec) as u32);
        write_volatile(addr_of_mut!((*p).e_amount), 0.0);
        write_volatile(addr_of_mut!((*p).m_amount), 0.0);
        let a = pick_random_reclaimable(
            addr_of_mut!((*p).pos) as u32,
            rad,
            addr_of_mut!((*p).e_cell) as u32,
            addr_of_mut!((*p).e_amount) as u32,
            addr_of_mut!((*p).m_cell) as u32,
            addr_of_mut!((*p).m_amount) as u32,
        );
        if a == 0 {
            return None;
        }
        let one = |cell: *mut u32, rec: *mut V3, amount: *mut f32| {
            if read_volatile(cell) == 0 {
                None
            } else {
                let q = read_volatile(rec);
                Some(([q[0], 0, q[2]], read_volatile(amount)))
            }
        };
        let e = one(addr_of_mut!((*p).e_cell), addr_of_mut!((*p).e_rec), addr_of_mut!((*p).e_amount));
        let m = one(addr_of_mut!((*p).m_cell), addr_of_mut!((*p).m_rec), addr_of_mut!((*p).m_amount));
        Some((e, m))
    }
}

pub fn k_repair_patrol(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    match state(o) {
        0 => {
            let t = tgt(o);
            if t != 0 {
                set_opos(o, pos3(t + U_POS));
            }
            patrol_return(r);
            1
        }
        1 => {
            if has(c, 0xe0) {
                return 6;
            }
            approach_goal(r, opos(o), 16);
            wake(o, 60);
            gain(o, 0xe0);
            let p = unit_player(u);
            let en = rf32(p + P_ENERGY) as f64;
            let me = rf32(p + P_METAL) as f64;
            let enc = rf32(p + P_ENERGY_CAP) as f64;
            let mec = rf32(p + P_METAL_CAP) as f64;
            let low = en < enc * 0.2 || me < mec * 0.2;
            let mut found = 0u32;
            if en >= enc * 0.2 {
                let list = scratch_big().cast::<u32>();
                let n = repairable_list(u, ri16(d + D_RANGE).wrapping_shl(16), list);
                if n > 0 {
                    let i = unsafe { random_int(n as i32) } as usize;
                    let v = unsafe { list.add(i).read() };
                    if allied(p, player_index(unit_player(v))) {
                        let k = get_order_type(8, u, v, 0);
                        if k != 0 {
                            found = v;
                        }
                    }
                }
            }
            if found != 0 {
                return if repair_order(r, found) { 6 } else { 3 };
            }
            if low {
                if let Some((e, m)) = reclaim_pick(u, ri16(d + D_RANGE).wrapping_shl(16)) {
                    if let Some(x) = reclaim_point(p, e, m) {
                        release(r);
                        let no = new_order(kid(32), 0, Some(x), 0, 0, 0);
                        insert_front(u, no);
                        release(r);
                        set_oflags(o, 0);
                        return 3;
                    }
                }
            }
            2
        }
        _ => 7,
    }
}

pub fn k_repair_unit(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let t = tgt(o);
    if t == 0 {
        speech(u, 7, 26);
        return 5;
    }
    if leash(r) {
        return 5;
    }
    if unit_flags(t) & 3 != 1 {
        speech(u, 7, 26);
        return 5;
    }
    match state(o) {
        0 => {
            if has_motion(u) && has(def_flags1(d), 0x40) && build_left_zero(t) {
                announce(r, 24);
                1
            } else {
                7
            }
        }
        1 => {
            if has(c, 0x40) {
                return 8;
            }
            let tp = pos3(t + U_POS);
            if out_of_build_range(r, tp, ri16(t + U_FOOTPRINT), ri16(t + U_FOOTPRINT + 2)) {
                marker_goal(r, t + U_CELL, t + U_FOOTPRINT);
                let rr = unsafe { random_int(30) };
                wake(o, rr.wrapping_add(30));
                gain(o, 0xe8);
                2
            } else {
                crate::hooks::claim_for_work(r);
                start_building_script(r, build_heading(u, tp));
                1
            }
        }
        2 => stance_wait(r, 8),
        3 => {
            if repaired(t) {
                return 1;
            }
            if has(unit_flags(t), 0xc) {
                stop_script(r);
                wake(o, 15);
                return 0;
            }
            busy(u, tick().wrapping_add(150) as i32);
            let f = (r16(d + D_BUILDRATE) / 30) as f32;
            let ans = unsafe { add_repair_progress(u, t, f) };
            if ans != 0 {
                let pt = nano_point(u);
                let (lo, hi) = target_box(t);
                nano_spray(pt, lo, hi);
            }
            wake(o, 1);
            gain(o, 0x8);
            2
        }
        4 => {
            speech(u, 10, 40);
            5
        }
        _ => 7,
    }
}

pub fn k_repair_unit_nomove(r: &Run) -> u32 {
    let (u, o, d) = (r.u, r.o, r.d);
    let link = o + O_LINK;
    let v = unsafe { unit_ref_get(link) };
    if v == 0 {
        speech(u, 7, 26);
        return 5;
    }
    match state(o) {
        0 => {
            if !has(def_flags1(d), 0x40) {
                return 7;
            }
            if build_left_zero(v) && r8(u + U_ACTIVATE) & 1 != 0 {
                crate::hooks::claim_for_work(r);
                1
            } else {
                8
            }
        }
        1 => {
            if repaired(v) {
                return 1;
            }
            if has(unit_flags(v), 0xc) {
                return 1;
            }
            busy(u, tick().wrapping_add(150) as i32);
            let f = (r16(d + D_BUILDRATE) / 30) as f32;
            let ans = unsafe { add_repair_progress(u, v, f) };
            if ans != 0 {
                let pt = nano_point(u);
                let v2 = unsafe { unit_ref_get(link) };
                let (lo, hi) = target_box(blk(off(v2)));
                nano_spray(pt, lo, hi);
            }
            wake(o, 1);
            gain(o, 8);
            2
        }
        2 => {
            speech(u, 10, 40);
            5
        }
        _ => 7,
    }
}

pub fn k_resurrect(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let link = o + O_LINK;
    let st = state(o);
    let mut f = 0u32;
    let mut cell = [0i16; 2];
    let mut size = [0i16; 2];
    if st <= 5 {
        let (ans, ce, sz) = site(o);
        cell = ce;
        size = sz;
        if ans as u32 & 0xffff == 0xffff {
            speech(u, 7, 29);
            return 8;
        }
        f = feature_rec(ans & 0xffff);
        if r8(f + F_FLAGS) & 0x80 == 0 {
            return 8;
        }
    }
    match st {
        0 => {
            if has_motion(u) && has(def_flags2(d), 0x800) {
                marker_goal(r, cell.as_ptr() as u32, size.as_ptr() as u32);
                set_oflags(o, 0xe0);
                1
            } else {
                7
            }
        }
        1 => {
            if has(c, 0x40) {
                return 8;
            }
            let sp = site_point(f, cell, size);
            start_building_script(r, build_heading(u, sp));
            1
        }
        2 => stance_wait(r, 0),
        3 => {
            let mut name = [0u8; 64];
            let mut i = 0;
            while i < 63 {
                let b = r8(f + F_NAME + i as u32) as u8;
                if b == 0 || b == b'_' {
                    break;
                }
                name[i] = b;
                i += 1;
            }
            let ans = unsafe { find_unit_type_id(name.as_ptr() as u32) } as u32 & 0xffff;
            if ans == 0 {
                speech(u, 7, 27);
                set_ticks(o, 0);
                return 8;
            }
            speech(u, 11, 0);
            set_ticks(o, ans as i32);
            let bt = ri32(def_of(ans) + D_BUILDTIME) as f64;
            let b = (r16(d + D_BUILDRATE) / 30) as f64;
            set_radius(o, ftol(bt * 0.3 / b));
            1
        }
        4 => {
            if radius(o) != 0 {
                let pt = nano_point(u);
                let (lo, hi) = feature_box(f, cell);
                nano_spray(pt, lo, hi);
                busy(u, tick().wrapping_add(300) as i32);
                set_radius(o, radius(o).wrapping_sub(1));
                wake(o, 1);
                2
            } else {
                set_radius(o, -1);
                1
            }
        }
        5 => {
            let ticks = otick(o);
            let n = unsafe { create_unit(r8(u + U_PLAYER_INDEX) as i32, (ticks & 0xffff) as i32, o + O_POS, 0, 1, 0) };
            unsafe { unit_ref_set_unit(link, n) };
            if n == 0 {
                speech(u, 7, 36);
                wake(o, 300);
                return 2;
            }
            let ce = unsafe { get_origin_cell_at_position(o + O_POS) };
            let fc = unsafe { get_cell_feature(ce) } as u32;
            if fc >= 0xfffb {
                return 8;
            }
            let g = game();
            // SET_ANGLES: `heading` is unsigned 16-bit ("Value widths"); the spot index is
            // used untested (`Resurrect`, state 5).
            let spot = lin(r32(g + G_SPOTS)).wrapping_add(48u32.wrapping_mul(r16(ce + 10)));
            set_angles(n, ri16(spot + 32), r16(spot + 34), ri16(spot + 36));
            let mc = unsafe { get_map_cell_at_position(o + O_POS) };
            let cells = lin(r32(g + G_CELLS));
            let w = ri32(g + G_WIDTH);
            let k = (mc.wrapping_sub(cells) / 13) as i32;
            features_remove(if w == 0 { 0 } else { k.wrapping_rem(w) }, idiv(k, w), 0);
            if unsafe { get_game_type() } == 3 {
                let kc = (ce.wrapping_sub(cells) / 13) as i32;
                unsafe { send_feature_reclaimed(u, (if w == 0 { 0 } else { kc.wrapping_rem(w) }) as i16 as i32, idiv(kc, w) as i16 as i32) };
            }
            set_build_state(n, 0.0, 1);
            dirty_mark(u);
            1
        }
        6 => {
            speech(u, 8, 28);
            let t = tgt(o);
            let k = get_order_type(8, u, t, 0);
            if k != 0 {
                let no = new_order(k, t, None, 0, 0, 0);
                insert_front(u, no);
            }
            5
        }
        _ => 7,
    }
}

pub fn k_self_destruct(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let n = ((r8(d + D_SELFDESTRUCT) >> 4) & 7) as i32;
    if radius(o) as u32 & 0xf000_0000 == 0 {
        set_radius(o, n | 0xf000_0000u32 as i32);
    }
    let k = (radius(o) as u32 & 0x0fff_ffff) as i32;
    let slot = |k: i32| (22 - k) as u32;
    if otick(o) != 0 || n == 0 {
        damage(u, u, 30000, 3);
        return 5;
    }
    if has(c, 0x2) {
        if !has(unit_flags(u), UF_KILL_PENDING) {
            speech(u, 23, 0);
        }
        return 5;
    }
    if k > 0 {
        speech(u, slot(k), 0);
        set_radius(o, ((k - 1) as u32 | 0xf000_0000) as i32);
        wake(o, 30);
        gain(o, 2);
        1
    } else {
        speech(u, slot(0), 0);
        let g = unsafe { random_int(15) };
        set_ticks(o, 1);
        wake(o, g);
        gain(o, 2);
        1
    }
}

pub fn k_self_repair(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    let t = tgt(o);
    if t == 0 {
        speech(u, 7, 23);
        return 8;
    }
    match state(o) {
        0 => {
            if !has(def_flags1(unit_def(t)), 0x40) {
                return 7;
            }
            if build_left_zero(t) && r8(u + U_ACTIVATE) & 1 != 0 {
                claim(u, 3);
                1
            } else {
                8
            }
        }
        1 => {
            if repaired(u) {
                return 1;
            }
            busy(u, tick().wrapping_add(150) as i32);
            let rr = (r16(unit_def(t) + D_BUILDRATE) / 30) as f32;
            let ans = unsafe { add_repair_progress(t, u, rr) };
            if ans != 0 {
                let pt = nano_point(t);
                let (lo, hi) = target_box(u);
                nano_spray(pt, lo, hi);
            }
            wake(o, 1);
            gain(o, 8);
            2
        }
        2 => {
            speech(u, 10, 40);
            5
        }
        _ => 7,
    }
}

pub fn k_standby(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    match state(o) {
        0 => {
            if !has_motion(u) {
                return 7;
            }
            release_w(u, 3);
            gain(o, 0x10000);
            wake(o, 1);
            1
        }
        1 => {
            let v = unsafe { find_best_target_if_fire_at_will(u) };
            if v != 0 && attack_order(r, v, false) {
                return 5;
            }
            let rr = unsafe { random_int(30) };
            gain(o, 0x10000);
            wake(o, rr.wrapping_add(30));
            2
        }
        _ => 7,
    }
}

pub fn k_standby_mine(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    match state(o) {
        0 => {
            if !has(unit_flags(u), UF_IMMOBILE) {
                return 7;
            }
            release_w(u, 3);
            gain(o, 0x10000);
            wake(o, 1);
            1
        }
        1 => {
            let v = unsafe { find_best_target_if_fire_at_will(u) };
            if v != 0 && unit_flags(v) & 3 == 1 && has(unit_flags(u), UF_FIRE_ORDER) {
                let s = new_order(kid(K_SELFDESTRUCT), 0, None, 1, 0, 0);
                insert_front(u, s);
                return 5;
            }
            let rr = unsafe { random_int(30) };
            gain(o, 0x10000);
            wake(o, rr.wrapping_add(30));
            2
        }
        _ => 7,
    }
}

pub fn k_standing_fire(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    let t = otick(o);
    set_stance(u, 2, 0, t as u32, 0);
    if t == 0 || t == 1 {
        let mut w = 0;
        while w < 3 {
            if u_weapon_flags(u, w) & 0x10 != 0 {
                t_clear(u, w);
            }
            w += 1;
        }
    }
    5
}

pub fn k_standing_move(r: &Run) -> u32 {
    set_stance(r.u, 1, otick(r.o) as u32, 0, 0);
    5
}

pub fn k_stop(r: &Run) -> u32 {
    let u = r.u;
    announce(r, 0);
    t_clear(u, 0);
    t_clear(u, 1);
    t_clear(u, 2);
    if unit_flags(u) & 3 == 2 && flying(r.d) {
        let no = new_order(kid(52), 0, Some(upos(u)), 0, 0, 0);
        insert_front(u, no);
    }
    5
}

pub fn k_suppress(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    if has(c, 0x800) {
        return 5;
    }
    let wb = (otick(o) & 0xff) as i32;
    match state(o) {
        0 => {
            if flying(d) {
                return 8;
            }
            announce(r, 0);
            let rg = unsafe { get_weapon_range(u, wb) };
            set_radius(o, rg);
            1
        }
        1 => {
            if otick(o) == 2 {
                claim(u, 3);
                t_set_pos(u, 2, o);
            } else {
                claim(u, 0);
                claim(u, 1);
                t_set_pos(u, 0, o);
                t_set_pos(u, 1, o);
            }
            set_oflags(o, 0x1c00);
            1
        }
        2 => {
            if has(c, 0x400) {
                release_w(u, 3);
                set_state(o, 1);
                return 6;
            }
            if !has_motion(u) {
                release_w(u, 3);
                return 9;
            }
            if radius(o) <= 0 {
                release_w(u, 3);
                return 9;
            }
            release_w(u, 3);
            approach_goal(r, opos(o), radius(o));
            let rg = unsafe { get_weapon_range(u, wb) };
            let rr = unsafe { random_int(rg / 3) };
            set_oflags(o, 0xe0);
            set_radius(o, radius(o).wrapping_sub(rr));
            set_state(o, 1);
            4
        }
        _ => 7,
    }
}

pub fn k_teleport(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    let e = r.d;
    let up = upos(u);
    let lo: V3 = [up[0].wrapping_add(ri32(e + D_MIN_X)), up[1].wrapping_add(ri32(e + D_MIN_Y)), up[2].wrapping_add(ri32(e + D_MIN_Z))];
    let hi: V3 = [up[0].wrapping_add(ri32(e + D_MAX_X)), up[1].wrapping_add(ri32(e + D_MAX_Y)), up[2].wrapping_add(ri32(e + D_MAX_Z))];
    let op = opos(o);
    let end = g_units_end();
    let mut v = g_units();
    while v <= end {
        if v != u {
            let vp = upos(v);
            let inside = lo[0] <= vp[0] && vp[0] <= hi[0] && lo[1] <= vp[1] && vp[1] <= hi[1] && lo[2] <= vp[2] && vp[2] <= hi[2];
            if inside {
                let dest: V3 = [
                    op[0].wrapping_add(vp[0]).wrapping_sub(up[0]),
                    op[1].wrapping_add(vp[1]).wrapping_sub(up[1]),
                    op[2].wrapping_add(vp[2]).wrapping_sub(up[2]),
                ];
                rec(5, &[vp[0] as u32, vp[1] as u32, vp[2] as u32, dest[0] as u32, dest[1] as u32, dest[2] as u32, 30, 5]);
                set_position(v, dest, 1);
            }
        }
        v = v.wrapping_add(UNIT_SIZE);
    }
    5
}
