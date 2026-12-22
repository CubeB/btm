//! The run of each order kind, kinds 48 to 67.

use crate::api::*;
use crate::gettype::*;
use crate::kinds_a::*;
use crate::kinds_b::*;
use crate::mem::*;
use crate::ord::*;

fn weapon0_range(u: u32) -> i32 {
    ri32(blk(r32(u + 4 + 12)) + W_RANGE)
}

fn upos_of(v: u32) -> V3 {
    pos3(if v == 0 { base() } else { v } + U_POS)
}

/// Snapping P to the footprint f = (fx, fz): x and z become the centre of their cell.
fn snap(p: V3, fx: i32, fz: i32) -> V3 {
    let cell = cell_of(p, fx, fz);
    let (cx, cz) = centre_of(cell, fx, fz);
    [cx, p[1], cz]
}

pub fn k_vtol_evade(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let w = weapon0_range(u);
    if tgt(o) == 0 || has(c, 0x10008) {
        return 5;
    }
    let side = |o: u32, u: u32| {
        let h = ri16(u + U_HEADING);
        if otick(o) != 0 {
            h.wrapping_sub(0x4000)
        } else {
            h.wrapping_add(0x4000)
        }
    };
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            let s = unsafe { random_int(2) };
            set_ticks(o, s);
            move_goal(r, padd(upos(u), step(side(o, u), w.wrapping_shl(16))), 128);
            set_oflags(o, 0x100e8);
            1
        }
        1 => {
            move_goal(r, padd(upos(u), step(side(o, u), w.wrapping_shl(17))), 128);
            set_oflags(o, 0x100e8);
            1
        }
        2 => 5,
        _ => 7,
    }
}

/// The kind a helper order of VTOL_Follow takes for a ground kind.
fn vtol_kind(k: u32) -> u32 {
    match k {
        35 => 61,
        32 => 58,
        33 => 59,
        23 => 51,
        x => x,
    }
}

pub fn k_vtol_follow(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let t = tgt(o);
    if t == 0 || has(c, 0x48) {
        if r32(o + O_NEXT) == 0 {
            let no = new_order(kid(K_VTOL_SEEKGUARD), t, Some(opos(o)), 0, 0, 0);
            add_tail(u, no);
        }
        return 5;
    }
    if off_map_return(r) {
        return 2;
    }
    set_opos(o, upos_of(t));
    let w = weapon0_range(u);
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            announce(r, 9);
            climb(r);
            let a = unsafe { random_int(0x10000) };
            set_ticks(o, a);
            set_radius(o, a & 1);
            1
        }
        1 => {
            release_w(u, 3);
            1
        }
        2 => {
            let x = lin(r32(t + U_ATTACKER));
            let l = first_order(t);
            let defence = x != 0 && !allied(unit_player(x), player_index(unit_player(u))) && has(c, 0x10) && !def_categories_contain(d, r16(x + U_DEF_INDEX));
            if defence {
                if crate::hooks::can_target(u, 0, x) && attack_order(r, x, true) {
                    set_oflags(o, 0);
                    return 3;
                }
                if has(unit_flags(u), UF_FIRE_ORDER) {
                    free_weapons(u, x, false);
                }
            }
            let mut k = 0;
            if unsafe { can_repair(u, t) } != 0 {
                k = get_order_type(8, u, t, 0);
            }
            if k != 0 {
                release(r);
                let no = new_order(k, t, None, 0, 0, 0);
                insert_front(u, no);
                set_oflags(o, 0);
                return 3;
            }
            // the help test
            let mut help = false;
            if r32(t + U_LIST) != 0 && r8(l + O_KIND) != 0 && has(def_flags1(d), 0x40) && unsafe { can_repair(u, tgt(l)) } != 0 && has(def_flags1(unit_def(t)), 0x40) && has(flags42(l), 0x100000) && tgt(l) != u {
                help = true;
            }
            if help {
                let lk = r8(l + O_KIND);
                let lf = flags42(l);
                let lt = tgt(l);
                let lc = canon(lk);
                let building = lc == 25 || lc == 12 || lc == 54;
                let actionable = (has(lf, 0x200) && lt != 0) || has(lf, 0x400);
                if !building && actionable {
                    release(r);
                    let no = new_order(if vtol_kind(lc) == lc { lk } else { kid(vtol_kind(lc)) }, lt, Some(opos(l)), 0, 0, 0);
                    insert_front(u, no);
                    set_oflags(o, 0);
                    return 3;
                }
                if building && lt != 0 {
                    release(r);
                    let no = new_order(kid(51), lt, Some(opos(l)), 0, 0, 0);
                    insert_front(u, no);
                    set_oflags(o, 0);
                    return 3;
                }
            }
            if has(c, 0xe0) {
                let rr = unsafe { random_int(0x2000) };
                set_ticks(o, otick(o).wrapping_sub(rr).wrapping_sub(0x4000));
            }
            let dist = if has(unit_flags(u), UF_ARMED) { w.wrapping_add(160).wrapping_shl(16) } else { 0x1400000 };
            move_goal(r, padd(upos_of(t), step(otick(o), dist)), 128);
            wake(o, 30);
            gain(o, 0xf8);
            2
        }
        _ => 7,
    }
}

pub fn k_vtol_get_repaired(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    if tgt(o) == 0 {
        speech(u, 7, 23);
        return 8;
    }
    match state(o) {
        0 => {
            if repaired(u) {
                1
            } else {
                wake(o, 0x1e);
                gain(o, 8);
                2
            }
        }
        1 => {
            speech(u, 10, 40);
            5
        }
        _ => 7,
    }
}

/// The air build pass (d).
fn air_build_pass(r: &Run, dres: u32) -> u32 {
    let (u, o, d) = (r.u, r.o, r.d);
    let t = tgt(o);
    if t == 0 {
        // Unspecified (VTOL_MobileBuild, states 3 and 4); end the order as state 2 does.
        return 8;
    }
    if tick() % 150 == 0 {
        let a = head(upos(u), upos_of(t)).wrapping_add(0xdb6e);
        let p = psub(upos_of(t), step(a, (r16(d + D_BUILDRANGE) as i32).wrapping_shl(16)));
        let tt = path_target(r, p);
        m_heading(u, tt, a as i16 as i32);
        attach(r, tt);
    }
    let a2 = (r16(d + D_BUILDRATE) / 30) as f32;
    let ans = unsafe { add_build_progress(u, t, a2) };
    if ans != 0 {
        let pt = nano_point(u);
        let (lo, hi) = model_box(t);
        nano_spray(pt, lo, hi);
    }
    if rf32(t + U_BUILD_LEFT) != 0.0 {
        wake(o, 1);
        gain(o, 0xa);
        2
    } else {
        dres
    }
}

pub fn k_vtol_help_build(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let t = tgt(o);
    if t == 0 || has(c, 8) {
        speech(u, 7, 8);
        dirty_mark(u);
        return 8;
    }
    if has(c, 2) {
        dirty_mark(u);
        return 5;
    }
    match state(o) {
        0 => {
            if has_motion(u) && flying(d) {
                if r32(d + D_IDS) == 0 {
                    return 7;
                }
                announce(r, 2);
                climb(r);
                1
            } else {
                7
            }
        }
        1 => {
            set_progress(o, 0);
            move_goal(r, upos_of(t), r16(d + D_BUILDRANGE) as i32);
            set_oflags(o, 0xe0);
            1
        }
        2 => {
            if has(c, 0x40) {
                return 8;
            }
            if rf32(t + U_BUILD_LEFT) == 0.0 {
                return 5;
            }
            let hd = head(upos(u), upos_of(t)) as u32 & 0xffff;
            start_building_script(r, hd);
            dirty_mark(u);
            1
        }
        3 => air_build_pass(r, 5),
        _ => 7,
    }
}

pub fn k_vtol_land_if_can(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    if r32(o + O_NEXT) != 0 {
        return 5;
    }
    if has(c, 0x40) {
        return 5;
    }
    if off_map_return(r) {
        return 2;
    }
    let sea = r8(game() + G_SEA_LEVEL) as i32;
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            let a = unsafe { random_int(0x10000) };
            climb(r);
            if opos(o) == [0, 0, 0] {
                set_opos(o, upos(u));
            }
            set_ticks(o, a);
            set_radius(o, a & 1);
            1
        }
        1 => {
            if unsafe { can_place_footprint_at(u, u + U_POS) } != 0 {
                start_named(r, b"EndTransport", 0, 1, 0, 0, 0);
                let t = path_target(r, upos(u));
                let g1 = unsafe { get_ground_height(u + U_POS) };
                let v;
                if g1 > sea {
                    let g2 = unsafe { get_ground_height(u + U_POS) };
                    if g2 > sea {
                        v = 0;
                    } else {
                        let g3 = unsafe { get_ground_height(u + U_POS) };
                        v = g3.wrapping_sub(sea);
                    }
                } else {
                    let g2 = unsafe { get_ground_height(u + U_POS) };
                    v = g2.wrapping_sub(sea);
                }
                m_altitude(u, t, v);
                attach(r, t);
                set_state_bits(u, 1, 0);
                set_oflags(o, 0xe0);
                return 1;
            }
            let fx = ri16(u + U_FOOTPRINT);
            let fz = ri16(u + U_FOOTPRINT + 2);
            let mut rr = 0x40;
            while rr <= 0xf0 {
                let mut p = upos(u);
                let a = unsafe { random_int(2 * rr + 1) };
                p[0] = p[0].wrapping_add(a.wrapping_sub(rr).wrapping_shl(16));
                let b = unsafe { random_int(2 * rr + 1) };
                p[2] = p[2].wrapping_add(b.wrapping_sub(rr).wrapping_shl(16));
                let p = snap(p, fx, fz);
                let fits = unsafe { can_place_footprint_at(u, addr_of(&p)) } != 0;
                if fits {
                    let t = path_target(r, p);
                    attach(r, t);
                    set_oflags(o, 0xe0);
                    return 2;
                }
                rr += 0x10;
            }
            if c & 0xe0 != 0 {
                set_ticks(o, otick(o).wrapping_sub(0x5555));
            }
            move_goal(r, padd(opos(o), step(otick(o), 0xa00000)), 0x40);
            gain(o, 0xe0);
            2
        }
        2 => {
            if has(c, 0x20) {
                m_flight_mode(u, 1);
                5
            } else {
                8
            }
        }
        _ => 7,
    }
}

pub fn k_vtol_landing(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let h = tgt(o);
    if h == 0 {
        speech(u, 7, 13);
        return 8;
    }
    let w = weapon0_range(u);
    match state(o) {
        0 => {
            if has_motion(u) && flying(d) {
                announce(r, 12);
                climb(r);
                let a = unsafe { random_int(0x10000) };
                set_ticks(o, a);
                1
            } else {
                7
            }
        }
        1 => {
            let inner = landing_pad_search(h, -1);
            let p = landing_pad_search(h, inner);
            if p != -1 {
                set_state(o, 2);
                2
            } else {
                let tt = path_target(r, padd(upos_of(h), step(otick(o), w.wrapping_shl(16))));
                set_ticks(o, otick(o).wrapping_add(0x4000));
                m_approach_radius(u, tt, 0x80);
                attach(r, tt);
                set_oflags(o, 0xe8);
                set_state(o, 1);
                2
            }
        }
        2 => {
            let t = unsafe { new_path_order_to_unit_at_angle(off(o) as i32, h, -1) as u32 };
            m_approach_radius(u, t, 0xa0);
            attach(r, t);
            set_oflags(o, 0xe8);
            1
        }
        3 => {
            let p = landing_pad_search(h, -1);
            set_ticks(o, p);
            if p == -1 {
                speech(u, 7, 16);
                return 0;
            }
            let t = unsafe { new_path_order_to_unit_at_angle(off(o) as i32, h, p) as u32 };
            m_approach_radius(u, t, 0x30);
            attach(r, t);
            set_oflags(o, 0xe8);
            1
        }
        4 => 1,
        5 => {
            if has(c, 0x20) {
                return 1;
            }
            let p = landing_pad_search(h, otick(o));
            set_ticks(o, p);
            if p == -1 {
                speech(u, 7, 14);
                return 0;
            }
            let t = unsafe { new_path_order_to_unit_at_angle(off(o) as i32, h, p) as u32 };
            let cg = lin(r32(u + U_CARGO));
            let alt = if cg != 0 { ri16(unit_def(cg) + D_MAX_Y_HIGH) } else { 0 };
            m_altitude(u, t, alt);
            start_named(r, b"EndTransport", 0, 1, 0, 0, 0);
            attach(r, t);
            wake(o, 15);
            set_state(o, 5);
            gain(o, 0xe8);
            2
        }
        6 => {
            if has(c, 0x40) {
                return 8;
            }
            let free = unsafe { is_pad_slot_free(h, otick(o)) };
            if free == 0 {
                speech(u, 7, 15);
                return 0;
            }
            let cg = lin(r32(u + U_CARGO));
            if cg != 0 {
                start_named(r, b"EndTransport", 0, 0, 0, 0, 0);
                attach_to_piece(cg, h, otick(o), 0);
            } else {
                attach_to_piece(u, h, otick(o), 0);
                let hd = unit_def(h);
                if health_below(u, max_health(d)) && has(def_flags1(hd), 0x200) && has(def_flags1(hd), 0x40) && build_left_zero(h) {
                    release(r);
                    let no = new_order(kid(40), h, None, 0, 0, 0);
                    insert_front(u, no);
                }
            }
            5
        }
        _ => 7,
    }
}

pub fn k_vtol_mobile_build(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let link = o + O_LINK;
    if has(c, 0x2) {
        dirty_mark(u);
        return 5;
    }
    if has(c, 0x8) {
        speech(u, 7, 7);
        dirty_mark(u);
        return 8;
    }
    let ticks = otick(o);
    // The def is used only in states 1 and 2 (orders.md, VTOL_MobileBuild).
    let def = || def_of(ticks as u32 & 0xffff);
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            announce(r, 2);
            climb(r);
            1
        }
        1 => {
            let b = def();
            let (fx, fz) = (ri16(b + D_FP_X), ri16(b + D_FP_Z));
            let cell = cell_of(opos(o), fx, fz);
            let (cx, cz) = centre_of(cell, fx, fz);
            wi32(o + O_POS_X, cx);
            wi32(o + O_POS_Z, cz);
            move_goal(r, opos(o), r16(d + D_BUILDRANGE) as i32);
            set_progress(o, 0);
            set_oflags(o, 0xe0);
            1
        }
        2 => {
            if has(c, 0x40) {
                return 8;
            }
            let b = def();
            let (fx, fz) = (ri16(b + D_FP_X), ri16(b + D_FP_Z));
            let cell = cell_of(opos(o), fx, fz);
            let fits = unsafe { can_place_unit_footprint(b, 0, cell.as_ptr() as u32, 1) };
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
            let q = opos(o);
            unsafe { snap_world_pos_to_footprint(b, addr_of(&q)) };
            let q = unsafe { core::ptr::read_volatile(&q) };
            set_opos(o, q);
            let n = unsafe { create_unit(r8(u + U_PLAYER_INDEX) as i32, (ticks & 0xffff) as i32, o + O_POS, 0, 1, 0) };
            unsafe { unit_ref_set_unit(link, n) };
            let t = tgt(o);
            if t == 0 {
                speech(u, 7, 36);
                return 8;
            }
            speech(u, 9, 30);
            add_order(t, kid(19), 1, u, None, 0, 0);
            start_building_script(r, build_heading(u, upos_of(t)));
            dirty_mark(u);
            1
        }
        3 => {
            if r8(u + U_COB_STATE) & 1 == 0 {
                set_oflags(o, 0xe);
            }
            air_build_pass(r, 1)
        }
        4 => air_build_pass(r, 1),
        5 => {
            speech(u, 8, 3);
            5
        }
        _ => 7,
    }
}

pub fn k_vtol_move(r: &Run) -> u32 {
    let (u, o, d) = (r.u, r.o, r.d);
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            climb(r);
            1
        }
        1 => {
            announce(r, 0);
            release_w(u, 3);
            let p = snap(opos(o), ri16(u + U_FOOTPRINT), ri16(u + U_FOOTPRINT + 2));
            wi32(o + O_POS_X, p[0]);
            wi32(o + O_POS_Z, p[2]);
            let t = path_target(r, opos(o));
            attach(r, t);
            set_oflags(o, 0xe0);
            1
        }
        2 => {
            if r32(o + O_NEXT) == 0 {
                speech(u, 6, 0);
            }
            5
        }
        _ => 7,
    }
}

pub fn k_vtol_patrol(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    match state(o) {
        0 => {
            if has_motion(u) && flying(d) {
                patrol_return(r);
                announce(r, 19);
                climb(r);
                release_w(u, 3);
                1
            } else {
                7
            }
        }
        1 => {
            w32(o + O_SUB, r32(o + O_SUB) & !0xe0);
            1
        }
        2 => {
            if has(c, 0xe0) {
                return 6;
            }
            let up = upos(u);
            let op = opos(o);
            move_goal(r, padd(op, step(head(up, op), 0x1400000)), 0x150);
            gain(o, 0xe0);
            if pad_diversion(r) {
                return 0;
            }
            let v = unsafe { find_best_target_if_fire_at_will(u) };
            if v != 0 && attack_order(r, v, false) {
                set_oflags(o, 0);
                return 3;
            }
            wake(o, 0x1e);
            2
        }
        _ => 7,
    }
}

pub fn k_vtol_pickup(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let t = tgt(o);
    if t == 0 || has(c, 0x10048) {
        speech(u, 7, 35);
        return 8;
    }
    let sea = (r8(game() + G_SEA_LEVEL) as i32).wrapping_shl(16);
    if ri32(unit_def(t) + D_MAX_Y).wrapping_add(ri32(t + U_POS_Y)) <= sea {
        speech(u, 7, 35);
        return 8;
    }
    if r32(u + U_CARGO) != 0 {
        return 8;
    }
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            if ri16(t + U_FOOTPRINT) > r8(d + D_CAPACITY) as i32 {
                speech(u, 7, 38);
                return 8;
            }
            announce(r, 17);
            climb(r);
            1
        }
        1 => {
            let tt = unsafe { new_path_order_to_unit(off(o) as i32, t) as u32 };
            m_altitude(u, tt, ri16(d + D_ALTITUDE));
            m_approach_radius(u, tt, 0x30);
            attach(r, tt);
            set_oflags(o, 0x100e8);
            1
        }
        2 => {
            announce(r, 20);
            set_ticks(o, -1);
            unsafe { query_script(r.u_script(), b"QueryTransport\0".as_ptr() as u32, o + O_TICKS, 0, 0, 0) };
            set_oflags(o, 0x100e8);
            1
        }
        3 => {
            let h = ri32(unit_def(t) + D_MAX_Y);
            start_named(r, b"BeginTransport", 1, 1, 1, h as u32, 0);
            unsafe { send_script_call_by_name(u, b"BeginTransport\0".as_ptr() as u32, 1, h, 0, 0, 0) };
            let out: V3 = [0; 3];
            unsafe { get_piece_offset(u, otick(o), addr_of(&out)) };
            let out = unsafe { core::ptr::read_volatile(&out) };
            let tt = unsafe { new_path_order_to_unit_at_angle(off(o) as i32, t, -1) as u32 };
            m_altitude(u, tt, whole(out[1]).wrapping_neg());
            attach(r, tt);
            set_oflags(o, 0x100ea);
            1
        }
        4 => {
            if has(c, 0x42) {
                start_named(r, b"EndTransport", 0, 0, 0, 0, 0);
                return 8;
            }
            attach_to_piece(t, u, otick(o), 0);
            speech(u, 12, 0);
            let tt = path_target(r, upos(u));
            m_altitude(u, tt, ri16(d + D_ALTITUDE));
            gain(o, 0xe0);
            1
        }
        5 => 5,
        _ => 7,
    }
}

pub fn k_vtol_reclaim(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let (ans, cell, _size) = {
        let cell = [0i16; 2];
        let size = [0i16; 2];
        let a = unsafe { find_feature_at_pos(o + O_POS, cell.as_ptr() as u32, size.as_ptr() as u32) };
        (a, unsafe { core::ptr::read_volatile(&cell) }, unsafe { core::ptr::read_volatile(&size) })
    };
    if ans as u32 & 0xffff == 0xffff {
        speech(u, 7, 22);
        return 8;
    }
    let f = lin(r32(game() + G_FEATURES)).wrapping_add(256u32.wrapping_mul(ans as u32 & 0xffff));
    if r8(f + F_FLAGS) & 0x80 == 0 {
        return 8;
    }
    match state(o) {
        0 => {
            if has_motion(u) && flying(d) && has(def_flags2(d), 0x400) {
                announce(r, 21);
                climb(r);
                1
            } else {
                7
            }
        }
        1 => {
            let t = path_target(r, opos(o));
            attach(r, t);
            set_oflags(o, 0xe0);
            1
        }
        2 => {
            if has(c, 0x40) {
                return 8;
            }
            let t = ftol(30.0 + ((rf32(f + F_METAL) as f64) + (rf32(f + F_ENERGY) as f64)) * 0.5);
            set_ticks(o, t);
            speech(u, 11, 0);
            1
        }
        3 => {
            wake(o, 2);
            let t2 = otick(o).wrapping_sub(2);
            set_ticks(o, t2);
            if t2 <= 0 {
                return 1;
            }
            busy(u, tick().wrapping_add(300) as i32);
            if t2 > 30 {
                let pt = nano_point(u);
                let lo0: V3 = [(cell[0] as i32).wrapping_shl(20), 0, (cell[1] as i32).wrapping_shl(20)];
                let h = unsafe { get_ground_height(addr_of(&lo0)) };
                let lo: V3 = [lo0[0], h.wrapping_shl(16), lo0[2]];
                let hi: V3 = [
                    lo[0].wrapping_add(ri16(f + F_FP_X).wrapping_shl(20)),
                    lo[1].wrapping_add((r8(f + F_HEIGHT) as i32).wrapping_shl(16)),
                    lo[2].wrapping_add(ri16(f + F_FP_Z).wrapping_shl(20)),
                ];
                reverse_spray(lo, hi, pt);
                reverse_spray(lo, hi, pt);
            }
            2
        }
        4 => {
            features_reclaim(u, o);
            5
        }
        _ => 7,
    }
}

pub fn k_vtol_reclaim_unit(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let t = tgt(o);
    if t == 0 || has(c, 0x10008) {
        return 5;
    }
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            if !has(def_flags2(d), 0x400) {
                speech(u, 7, 22);
                return 7;
            }
            if unsafe { can_reclaim(u, t) } == 0 {
                speech(u, 7, 33);
                return 8;
            }
            announce(r, 21);
            climb(r);
            1
        }
        1 => {
            set_ticks(o, reclaim_pulse(u, t, 15));
            set_radius(o, 0);
            let p = snap(opos(o), ri16(u + U_FOOTPRINT), ri16(u + U_FOOTPRINT + 2));
            wi32(o + O_POS_X, p[0]);
            wi32(o + O_POS_Z, p[2]);
            let tt = path_target(r, upos_of(t));
            attach(r, tt);
            gain(o, 0x100e8);
            speech(u, 11, 0);
            1
        }
        2 => {
            if has(c, 0x40) {
                return 9;
            }
            gain(o, 0x10008);
            let dx = ri32(u + U_POS_X).wrapping_sub(ri32(t + U_POS_X));
            let dz = ri32(u + U_POS_Z).wrapping_sub(ri32(t + U_POS_Z));
            let q = hi_sq(dx).wrapping_add(hi_sq(dz));
            let rr = r16(d + D_BUILDRANGE) as i32;
            if q <= rr.wrapping_mul(rr) && unsafe { can_reclaim(u, t) } != 0 {
                if radius(o) >= 15 {
                    damage(t, u, otick(o), 5);
                    set_radius(o, 0);
                }
                let pt = nano_point(u);
                let (lo, hi) = target_box(t);
                reverse_spray(lo, hi, pt);
                wake(o, 2);
                set_radius(o, radius(o).wrapping_add(2));
                2
            } else {
                wake(o, 30);
                0
            }
        }
        _ => 7,
    }
}

pub fn k_vtol_repair_patrol(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    if has(c, 0x48) {
        wake(o, 0x1e);
        return 0;
    }
    match state(o) {
        0 => {
            if has_motion(u) && flying(d) && has(def_flags2(d), 0x200) {
                let t = tgt(o);
                if t != 0 {
                    set_opos(o, upos_of(t));
                }
                patrol_return(r);
                announce(r, 19);
                climb(r);
                1
            } else {
                7
            }
        }
        1 => {
            if has(c, 0xe0) {
                return 6;
            }
            let t = path_target(r, opos(o));
            m_altitude(u, t, ri16(d + D_ALTITUDE));
            attach(r, t);
            wake(o, 0x2d);
            gain(o, 0xe0);
            let p = unit_player(u);
            let en = rf32(p + P_ENERGY) as f64;
            let enc = rf32(p + P_ENERGY_CAP) as f64;
            if pad_diversion(r) {
                return 0;
            }
            let mut v = 0u32;
            let mut a1 = 0;
            let mut a2 = 0;
            if en >= enc * 0.2 {
                let list = scratch_big().cast::<u32>();
                let n = repairable_list(u, ri16(d + D_RANGE).wrapping_shl(16), list);
                if n > 0 {
                    let i = unsafe { random_int(n as i32) } as usize;
                    v = unsafe { list.add(i).read() };
                    a1 = unsafe { can_repair(u, v) };
                    if a1 == 0 || rf32(v + U_BUILD_LEFT) != 0.0 {
                        a2 = unsafe { can_repair(u, v) };
                    }
                }
            }
            if v != 0 && a1 != 0 && rf32(v + U_BUILD_LEFT) == 0.0 {
                return if repair_order(r, v) { 6 } else { 3 };
            }
            if v != 0 && a2 != 0 && rf32(v + U_BUILD_LEFT) != 0.0 {
                release(r);
                let no = new_order(kid(51), v, None, 0, 0, 0);
                insert_front(u, no);
                set_oflags(o, 0);
                return 3;
            }
            if let Some((e, m)) = reclaim_pick(u, 0xf00000) {
                if let Some(x) = reclaim_point(p, e, m) {
                    release(r);
                    let no = new_order(kid(58), 0, Some(x), 0, 0, 0);
                    insert_front(u, no);
                    set_oflags(o, 0);
                    return 3;
                }
            }
            2
        }
        _ => 7,
    }
}

pub fn k_vtol_repair_unit(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let t = tgt(o);
    if t == 0 {
        speech(u, 7, 26);
        return 8;
    }
    if leash(r) {
        return 5;
    }
    if unit_flags(t) & 3 != 1 {
        speech(u, 7, 26);
        return 5;
    }
    set_opos(o, upos_of(t));
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            if unsafe { can_repair(u, t) } == 0 {
                speech(u, 7, 25);
                return 8;
            }
            announce(r, 24);
            climb(r);
            1
        }
        1 => {
            let tt = path_target(r, opos(o));
            m_altitude(u, tt, ri16(d + D_ALTITUDE));
            attach(r, tt);
            set_oflags(o, 0xe8);
            1
        }
        2 => {
            if has(c, 0x40) {
                return 8;
            }
            if unit_flags(t) & 3 != 1 {
                return 8;
            }
            if has(unit_flags(t), 0xc) {
                wake(o, 15);
                return 0;
            }
            if repaired(t) {
                return 1;
            }
            repair(t, u, (r16(d + D_BUILDRATE) / 30) as f32);
            let pt = nano_point(lin(r32(o + O_UNIT)));
            let (lo, hi) = target_box(t);
            nano_spray(pt, lo, hi);
            wake(o, 1);
            gain(o, 8);
            2
        }
        3 => {
            speech(u, 10, 40);
            5
        }
        _ => 7,
    }
}

pub fn k_vtol_seek_attack(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    if has(c, 0x40) {
        return 5;
    }
    if off_map_return(r) {
        return 2;
    }
    let w = weapon0_range(u);
    match state(o) {
        0 => {
            if !(has_motion(u) && flying(d)) {
                return 7;
            }
            let t = tgt(o);
            if t != 0 {
                if attack_order(r, t, false) {
                    set_oflags(o, 0);
                    return 0;
                }
                return 1;
            }
            if opos(o) == [0, 0, 0] {
                set_opos(o, upos(u));
            }
            let a = unsafe { random_int(0x10000) };
            set_ticks(o, a);
            set_radius(o, a & 1);
            climb(r);
            1
        }
        1 => {
            release_w(u, 3);
            if pad_diversion(r) {
                return 0;
            }
            let v = unsafe { find_best_target_if_fire_at_will(u) };
            if v != 0 && attack_order(r, v, false) {
                return 5;
            }
            if has(c, 0xe0) {
                let q = unsafe { random_int(0x2000) };
                set_ticks(o, otick(o).wrapping_sub(q).wrapping_sub(0x5555));
            }
            move_goal(r, padd(opos(o), step(otick(o), w.wrapping_add(160).wrapping_shl(16))), 128);
            let rr = unsafe { random_int(30) };
            wake(o, rr.wrapping_add(30));
            gain(o, 0xe0);
            2
        }
        _ => 7,
    }
}

pub fn k_vtol_seek_guard(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    if has(c, 0x40) {
        return 5;
    }
    if off_map_return(r) {
        return 2;
    }
    let w = weapon0_range(u);
    match state(o) {
        0 => {
            if has_motion(u) && flying(d) {
                if opos(o) == [0, 0, 0] {
                    set_opos(o, upos(u));
                }
                let a = unsafe { random_int(0x10000) };
                set_ticks(o, a);
                set_radius(o, a & 1);
                1
            } else {
                7
            }
        }
        1 => {
            if pad_diversion(r) {
                return 0;
            }
            let list = scratch_big().cast::<u32>();
            let n = ground_allies(u, ri16(d + D_RANGE).wrapping_shl(16), list);
            if n >= 1 {
                let a = unsafe { list.read() };
                release(r);
                let k = get_order_type(7, u, a, 0);
                let no = new_order(k, a, None, 0, 0, 0);
                insert_front(u, no);
                set_oflags(o, 0);
                return 3;
            }
            if has(c, 0xe0) {
                let q = unsafe { random_int(0x2000) };
                set_ticks(o, otick(o).wrapping_sub(q).wrapping_sub(0x4000));
            }
            move_goal(r, padd(opos(o), step(otick(o), w.wrapping_add(160).wrapping_shl(16))), 128);
            wake(o, 30);
            gain(o, 0xf8);
            2
        }
        _ => 7,
    }
}

pub fn k_vtol_standby(r: &Run) -> u32 {
    let (u, o, d) = (r.u, r.o, r.d);
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            claim(u, 3);
            set_oflags(o, 0x10000);
            wake(o, 1);
            set_start(o, ri16(u + U_X_WHOLE), ri16(u + U_Z_WHOLE));
            1
        }
        1 => {
            let v = unsafe { find_best_target_if_fire_at_will(u) };
            if v != 0 && attack_order(r, v, false) {
                set_oflags(o, 0);
                set_state(o, 0);
                return 3;
            }
            1
        }
        2 => {
            if flying(d) && unit_flags(u) & 3 == 2 {
                if r32(u + U_CARGO) != 0 {
                    let a = unsafe { random_int(0x10000) };
                    let b = unsafe { random_int(0x20) };
                    let base: V3 = [ri16(o + O_START).wrapping_shl(16), 0, ri16(o + O_START + 2).wrapping_shl(16)];
                    let p = padd(base, step(a, (b.wrapping_add(8)).wrapping_shl(16)));
                    let t = path_target(r, p);
                    m_altitude(u, t, ri16(d + D_ALTITUDE));
                    attach(r, t);
                    let c2 = unsafe { random_int(0xf) };
                    wake(o, c2.wrapping_add(0x1e));
                    set_state(o, 1);
                    return 2;
                }
                let no = new_order(kid(52), 0, Some(opos(o)), 0, 0, 0);
                insert_front(u, no);
                return 5;
            }
            let c2 = unsafe { random_int(0x1e) };
            gain(o, 0x10000);
            wake(o, c2.wrapping_add(0x1e));
            set_state(o, 1);
            2
        }
        _ => 7,
    }
}

pub fn k_vtol_unload(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let link = o + O_LINK;
    if r32(u + U_CARGO) == 0 {
        return 5;
    }
    let fits = |_x: u32| -> i32 {
        let t = blk(r32(o + O_TARGET));
        let e = lin(r32(t + U_DEF));
        let cell = cell_of(opos(o), ri16(t + U_FOOTPRINT), ri16(t + U_FOOTPRINT + 2));
        unsafe { can_place_unit_footprint(e, 0, cell.as_ptr() as u32, 1) }
    };
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            announce(r, 41);
            unsafe { unit_ref_set_unit(link, lin(r32(u + U_CARGO))) };
            let t = path_target(r, opos(o));
            m_altitude(u, t, ri16(d + D_ALTITUDE));
            m_approach_radius(u, t, 0x140);
            attach(r, t);
            set_oflags(o, 0xe8);
            1
        }
        1 => {
            let f = fits(0);
            if f != 0 {
                let t = path_target(r, opos(o));
                let cg = lin(r32(u + U_CARGO));
                m_altitude(u, t, ri16(unit_def(cg) + D_MAX_Y_HIGH));
                attach(r, t);
                set_oflags(o, 0xe8);
                1
            } else {
                speech(u, 7, 37);
                9
            }
        }
        2 => {
            if has(c, 0x40) {
                return 9;
            }
            if fits(0) == 0 {
                speech(u, 7, 37);
                return 9;
            }
            start_named(r, b"EndTransport", 0, 0, 0, 0, 0);
            let cg = lin(r32(u + U_CARGO));
            attach_to_piece(cg, 0, -1, 1);
            let t = path_target(r, upos(u));
            m_altitude(u, t, ri16(d + D_ALTITUDE));
            attach(r, t);
            set_oflags(o, 0xe0);
            1
        }
        3 => {
            speech(u, 13, 0);
            5
        }
        _ => 7,
    }
}

pub fn k_wait(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    if radius(o) != 0 {
        let n = enemy_count(u, u + U_POS, radius(o));
        if n != 0 {
            return 5;
        }
        if otick(o) <= 0 {
            return 5;
        }
        let g = unsafe { random_int(30) };
        let w = g.wrapping_add(150);
        set_ticks(o, otick(o).wrapping_sub(w));
        wake(o, w);
        return 2;
    }
    match state(o) {
        0 => {
            wake(o, otick(o));
            1
        }
        1 => 5,
        _ => 7,
    }
}

pub fn k_wait_for_attack(r: &Run) -> u32 {
    let o = r.o;
    if tgt(o) == 0 {
        return 5;
    }
    match state(o) {
        0 => {
            set_oflags(o, 0x18);
            1
        }
        1 => 5,
        _ => 7,
    }
}
