//! The run of each order kind, kinds 0 to 27.

use crate::api::*;
use crate::gettype::*;
use crate::mem::*;
use crate::ord::*;
use crate::rt;

pub const K_VTOL_SEEKATTACK: u32 = 62;
pub const K_VTOL_SEEKGUARD: u32 = 63;
pub const K_VTOL_EVADE: u32 = 48;
pub const K_SELFDESTRUCT: u32 = 38;

/// A copy of the order's position, to pass by address.
fn seek_attack_tail(r: &Run, t: u32, p: V3) {
    let o = new_order(kid(K_VTOL_SEEKATTACK), t, Some(p), 0, 0, 0);
    add_tail(r.u, o);
}

/// The checks the air attack kinds start with. Returns Some(result) when one answers.
fn air_attack_prelude(r: &Run, mask: u32) -> Option<u32> {
    let t = tgt(r.o);
    if r.c & mask != 0 {
        if r32(r.o + O_NEXT) == 0 && has(unit_flags(r.u), UF_FIRE_ORDER) {
            seek_attack_tail(r, t, opos(r.o));
        }
        return Some(5);
    }
    if t == 0 && has(flags42(r.o), 0x200) {
        if r32(r.o + O_NEXT) == 0 {
            seek_attack_tail(r, 0, upos(r.u));
        }
        return Some(5);
    }
    None
}

pub fn k_ready(_r: &Run) -> u32 {
    5
}

pub fn k_activate(r: &Run) -> u32 {
    if has(def_flags2(r.d), 0x4) {
        set_state_bits(r.u, 1, 1);
    }
    5
}

pub fn k_cloak_off(r: &Run) -> u32 {
    if has(def_flags2(r.d), 0x2000) {
        set_flags(r.u, 0x800, 0);
    }
    5
}

pub fn k_cloak_on(r: &Run) -> u32 {
    if has(def_flags2(r.d), 0x2000) {
        set_flags(r.u, 0, 0x800);
    }
    5
}

pub fn k_deactivate(r: &Run) -> u32 {
    if has(def_flags2(r.d), 0x4) {
        set_state_bits(r.u, 1, 0);
    }
    5
}

pub fn k_air_strike(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    if let Some(x) = air_attack_prelude(r, 0x1000a) {
        return x;
    }
    let t = tgt(o);
    if t != 0 {
        set_opos(o, upos_of(t));
    }
    if leash(r) {
        return 5;
    }
    let up = upos(u);
    let op = opos(o);
    let dist = ftol(rt::hyp(op[0].wrapping_sub(up[0]), op[2].wrapping_sub(up[2])));
    let a = head(up, op);
    match state(o) {
        0 => {
            if has_motion(u) && flying(d) {
                announce(r, 1);
                climb(r);
                1
            } else {
                7
            }
        }
        1 => {
            if dist < 0x1e00000 {
                release_w(u, 3);
                claim(u, 0);
                move_goal(r, padd(up, step(a, 0x8c00000)), 0x3c0);
                gain(o, 0xe2);
            } else {
                release_w(u, 3);
                claim(u, 0);
            }
            1
        }
        2 => {
            let q = unsafe { random_int(0x4000) };
            move_goal(r, padd(up, step(q.wrapping_add(a).wrapping_sub(0x2000), dist / 2)), 0x1e0);
            set_oflags(o, 0x100e8);
            1
        }
        3 => 1,
        4 => {
            if c & 0xe0 != 0 {
                return 1;
            }
            let mut buf = [0u32; 32];
            unsafe { get_mission_params(buf.as_mut_ptr() as u32) };
            let buf = unsafe { core::ptr::read_volatile(&buf) };
            let g = buf[3] as i32;
            if g == 0 {
                return 7;
            }
            let alt = ri16(d + D_ALTITUDE);
            let m = whole(ri32(lin(r32(u + U_MOTION)) + 32));
            let x = rt::sqrt(((2 * alt) as f64) / (g as f64)) * 30.0 * (m as f64);
            let tt = ftol(x).wrapping_add(1).wrapping_add(r16(d + D_ATTACKRUN) as i32);
            let tp = if t != 0 {
                unsafe { new_path_order_to_unit(off(o) as i32, t) as u32 }
            } else {
                path_target(r, opos(o))
            };
            m_approach_radius(u, tp, tt as i16 as i32);
            attach(r, tp);
            wake(o, 1);
            gain(o, 0x100e8);
            2
        }
        5 => {
            claim(u, 0);
            t_set_pos(u, 0, o);
            move_goal(r, padd(up, step(a, ((r16(d + D_ATTACKRUN) as i32).wrapping_add(0x3c0)).wrapping_shl(16))), 0x3c0);
            set_oflags(o, 0xe2);
            1
        }
        6 => {
            t_clear(u, 0);
            move_goal(r, padd(up, step(ri16(u + U_HEADING), 0x5a00000)), 0x80);
            set_oflags(o, 0xe2);
            if !damaged(u) {
                set_state(o, 3);
                2
            } else {
                pad_diversion(r);
                0
            }
        }
        _ => 7,
    }
}

fn upos_of(v: u32) -> V3 {
    pos3(if v == 0 { base() } else { v } + U_POS)
}

pub fn k_air_to_air(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    if let Some(x) = air_attack_prelude(r, 0x10008) {
        return x;
    }
    let t = tgt(o);
    if off_map_return(r) {
        return 2;
    }
    if leash(r) {
        return 5;
    }
    let up = upos(u);
    match state(o) {
        0 => {
            if has_motion(u) && flying(d) {
                announce(r, 1);
                climb(r);
                wake(o, 1);
                set_ticks(o, 0);
                1
            } else {
                7
            }
        }
        1 => {
            let traw = blk(r32(o + O_TARGET));
            let tp = upos_of(traw);
            let heading = ri16(u + U_HEADING);
            let ua = step(head(up, tp), 0x140000);
            let fa = step(heading, 0x140000);
            let sum = whole(ua.0).wrapping_mul(whole(fa.0)).wrapping_add(whole(ua.2).wrapping_mul(whole(fa.2)));
            let ahead = (sum as i16 as i32) > 0;
            release_w(u, 3);
            claim(u, 0);
            t_set_unit(u, 0, t);
            if c & 0xe0 != 0 && ahead {
                let mv = ri32(d + D_MAXVELOCITY);
                let p = padd(up, step(heading, mv.wrapping_mul(30)));
                let v = step(heading, mv);
                let v3: V3 = [v.0, v.1, v.2];
                let tt = unsafe { new_air_maneuver_order(off(o) as i32, addr_of(&p), addr_of(&v3)) as u32 };
                m_altitude(u, tt, ri16(d + D_ALTITUDE));
                attach(r, tt);
                let rr = unsafe { random_int(30) };
                wake(o, rr.wrapping_add(60));
                set_ticks(o, 0);
                2
            } else if c & 0xe0 == 0 && otick(o) < 0x5a {
                set_ticks(o, if ahead { 0 } else { otick(o).wrapping_add(0x2d) });
                let d2 = ftol(rt::hyp(ri32(u + U_POS_X).wrapping_sub(tp[0]), ri32(u + U_POS_Z).wrapping_sub(tp[2])));
                if whole(d2) > 0xa0 {
                    let tm = lin(r32(traw + U_MOTION));
                    let (vx, vy, vz) = (ri32(tm + 8), ri32(tm + 12), ri32(tm + 16));
                    let p: V3 = [tp[0].wrapping_add(vx.wrapping_mul(45)), tp[1], tp[2].wrapping_add(vz.wrapping_mul(45))];
                    let td = lin(r32(traw + U_DEF));
                    let sv = step(ri16(traw + U_HEADING), ri32(td + D_MAXVELOCITY) / 2);
                    let v: V3 = [vx.wrapping_add(sv.0), vy.wrapping_add(sv.1), vz.wrapping_add(sv.2)];
                    let tt = unsafe { new_air_maneuver_order(off(o) as i32, addr_of(&p), addr_of(&v)) as u32 };
                    attach(r, tt);
                }
                wake(o, 0x2d);
                gain(o, 0x100e8);
                2
            } else {
                release(r);
                let e = new_order(kid(K_VTOL_EVADE), t, None, 0, 0, 0);
                insert_front(u, e);
                set_ticks(o, 0);
                set_oflags(o, 0);
                0
            }
        }
        _ => 7,
    }
}

pub fn k_air_to_ground(r: &Run) -> u32 {
    let (u, o, d) = (r.u, r.o, r.d);
    let w = ri32(blk(r32(u + 4 + 12)) + W_RANGE);
    if let Some(x) = air_attack_prelude(r, 0x1000a) {
        return x;
    }
    let t = tgt(o);
    if t != 0 {
        set_opos(o, upos_of(t));
    }
    if r32(u + U_SPATIAL) == r32(game() + G_OVERFLOW_BUCKET) {
        wake(o, 30);
        set_state(o, 2);
    }
    if leash(r) {
        return 5;
    }
    let up = upos(u);
    let op = opos(o);
    let dist = ftol(rt::hyp(op[0].wrapping_sub(up[0]), op[2].wrapping_sub(up[2])));
    let a = head(up, op);
    match state(o) {
        0 => {
            if has_motion(u) && flying(d) {
                announce(r, 1);
                climb(r);
                1
            } else {
                7
            }
        }
        1 => {
            release_w(u, 3);
            let q = unsafe { random_int(0x4000) };
            move_goal(r, padd(up, step(q.wrapping_add(a).wrapping_sub(0x2000), dist / 2)), 0x80);
            set_oflags(o, 0x100e8);
            1
        }
        2 => {
            claim(u, 0);
            if t != 0 {
                t_set_unit(u, 0, t);
            } else {
                t_set_pos(u, 0, o);
            }
            move_goal(r, op, w);
            set_oflags(o, 0x100e8);
            1
        }
        3 => {
            let tp = path_target(r, padd(op, step(a, w.wrapping_mul(0x30000))));
            let rr = unsafe { random_int(0x80) };
            m_approach_radius(u, tp, rr.wrapping_add(0x80));
            attach(r, tp);
            set_oflags(o, 0x100ea);
            1
        }
        4 => {
            if pad_diversion(r) {
                return 0;
            }
            let b = unsafe { random_int(2) };
            let hd = ri16(u + U_HEADING);
            let h = if b != 0 { hd.wrapping_add(0x4000) } else { hd.wrapping_sub(0x4000) };
            move_goal(r, padd(up, step(h, w.wrapping_shl(16))), 0x80);
            set_oflags(o, 0x100ea);
            1
        }
        5 => {
            set_state(o, 2);
            2
        }
        _ => 7,
    }
}

pub fn k_air_to_ground_hover(r: &Run) -> u32 {
    let (u, o, d) = (r.u, r.o, r.d);
    let w = ri32(blk(r32(u + 4 + 12)) + W_RANGE);
    if let Some(x) = air_attack_prelude(r, 0x10008) {
        return x;
    }
    let t = tgt(o);
    if off_map_return(r) {
        return 2;
    }
    if leash(r) {
        return 5;
    }
    let up = upos(u);
    let tp = upos_of(t);
    let dt = ftol(rt::hyp(tp[0].wrapping_sub(up[0]), tp[2].wrapping_sub(up[2])));
    match state(o) {
        0 => {
            if !has_motion(u) || !flying(d) {
                return 7;
            }
            announce(r, 1);
            climb(r);
            1
        }
        1 => {
            release_w(u, 3);
            let rr = unsafe { random_int(0x4000) };
            move_goal(r, padd(up, step(rr.wrapping_add(head(up, tp)).wrapping_sub(0x2000), dt / 2)), 0x80);
            set_oflags(o, 0x100e8);
            1
        }
        2 => {
            claim(u, 0);
            t_set_unit(u, 0, t);
            move_goal(r, tp, w);
            set_oflags(o, 0x100e8);
            set_ticks(o, 0);
            set_radius(o, 0);
            1
        }
        3 => {
            let reach = unsafe { weapon_can_reach_unit(u, t, 0) };
            if reach == 0 {
                set_radius(o, radius(o).wrapping_add(1));
            }
            if radius(o) >= 2 {
                set_radius(o, 0);
                let rr = unsafe { random_int(0x10000) };
                let tt = path_target(r, padd(tp, step(rr, w.wrapping_shl(16))));
                m_approach_radius(u, tt, 0x80);
                gain(o, 0x110e8);
                2
            } else {
                let a = head(up, tp);
                let angle;
                if otick(o) != 0 {
                    angle = a.wrapping_add(0x2000);
                    set_ticks(o, 0);
                } else {
                    angle = a.wrapping_sub(0x2000);
                    set_ticks(o, 1);
                }
                let p = psub(tp, step(angle, ((w.wrapping_mul(2)) / 3).wrapping_shl(16)));
                let tt = unsafe { new_path_order_to_unit_at(off(o) as i32, t, addr_of(&p)) as u32 };
                m_approach_radius(u, tt, 0x10);
                m_altitude(u, tt, ri16(d + D_ALTITUDE));
                attach(r, tt);
                set_oflags(o, 0x100e8);
                if pad_diversion(r) {
                    0
                } else {
                    2
                }
            }
        }
        _ => 7,
    }
}

pub fn k_attack_chase(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let w = otick(o);
    let t = tgt(o);
    if has(c, 0x800) || t == 0 || has(c, 0x10008) || leash(r) {
        return 5;
    }
    let reach = || unsafe { weapon_can_reach_unit(u, t, w) };
    match state(o) {
        0 => {
            if !has_motion(u) || flying(d) || !has(unit_flags(u), UF_ARMED) {
                return 7;
            }
            announce(r, 0);
            if w == 0 {
                let x = unsafe { choose_weapon(u) };
                set_ticks(o, x);
            }
            set_opos(o, upos(u));
            set_radius(o, 0);
            1
        }
        1 => {
            if has(c, 0x3000) {
                release(r);
                return 1;
            }
            release(r);
            if reach() == 0 {
                return 1;
            }
            claim(u, 0);
            claim(u, 2);
            t_set_unit(u, w as u32, t);
            set_oflags(o, 0x13808);
            2
        }
        2 => {
            let rg = unsafe { get_weapon_range(u, w) };
            let tp = upos_of(t);
            let up = upos(u);
            match radius(o) {
                0 => {
                    approach_goal(r, tp, rg);
                    set_radius(o, 1);
                    1
                }
                1..=4 => {
                    if (up[1].wrapping_sub(tp[1])).wrapping_abs() > 0x80000 {
                        approach_goal(r, tp, rg / 2);
                        set_radius(o, 6);
                        1
                    } else {
                        let rr = unsafe { random_int(0x8000) };
                        let a = head(tp, up).wrapping_add(rr).wrapping_sub(0x4000);
                        let dd = rg.wrapping_shl(16);
                        let g: V3 = [tp[0].wrapping_sub(rt::scaled_sin(a, dd)), tp[1], tp[2].wrapping_sub(rt::scaled_cos(a, dd))];
                        approach_goal(r, g, rg / 4);
                        1
                    }
                }
                5 => {
                    approach_goal(r, tp, rg / 2);
                    set_radius(o, 6);
                    1
                }
                6 => {
                    approach_goal(r, tp, 0);
                    set_radius(o, 7);
                    1
                }
                7 => {
                    ring_goal(r, tp, rg, rg / 2);
                    set_radius(o, 8);
                    1
                }
                8 => {
                    ring_goal(r, tp, rg.wrapping_mul(2), rg);
                    set_radius(o, 0);
                    1
                }
                _ => 7,
            }
        }
        3 => {
            if has(c, 0x40e0) {
                set_state(o, 1);
                return 4;
            }
            if reach() != 0 {
                claim(u, 0);
                claim(u, 2);
                t_set_unit(u, w as u32, t);
                set_oflags(o, 0x148e8);
                wake(o, 30);
            } else {
                release_w(u, 3);
                set_oflags(o, 0x100e8);
                wake(o, 30);
            }
            2
        }
        _ => 7,
    }
}

pub fn k_attack_kamikaze(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    if has(c, 0x10008) {
        return 5;
    }
    let t = tgt(o);
    if t != 0 {
        set_opos(o, upos_of(t));
    }
    match state(o) {
        0 => {
            if r32(u + U_CARRIER) != 0 {
                return 7;
            }
            announce(r, 0);
            let mut rd = r16(d + D_KAMIKAZE) as i32;
            if rd < 16 {
                rd = 16;
            }
            approach_goal(r, opos(o), rd);
            wake(o, 60);
            gain(o, 0xe0);
            1
        }
        1 => {
            if has(c, 0x20) {
                speech(u, 6, 0);
                let s = new_order(kid(K_SELFDESTRUCT), 0, None, 1, 0, 0);
                insert_front(u, s);
                5
            } else if has(c, 0x40) {
                8
            } else {
                set_state(o, 0);
                2
            }
        }
        _ => 7,
    }
}

pub fn k_attack_nomove(r: &Run) -> u32 {
    let (u, o, c) = (r.u, r.o, r.c);
    let t = tgt(o);
    if t == 0 || has(c, 0x10808) {
        return 5;
    }
    match state(o) {
        0 => {
            announce(r, 0);
            1
        }
        1 => {
            claim(u, 0);
            t_set_unit(u, 0, t);
            set_oflags(o, 0x11808);
            1
        }
        2 => {
            release_w(u, 3);
            9
        }
        _ => 7,
    }
}

pub fn k_attack_special(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    let t = tgt(o);
    let k = get_order_type(3, u, t, 0) & 0xff;
    w8(o + O_KIND, k);
    let keep = flags42(o) & 0x600;
    set42(o, (table_flags(k) & !0x600) | keep);
    set_ticks(o, 2);
    2
}

pub fn k_attack_utype(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    match state(o) {
        0 => {
            if !has(def_flags2(r.d), 0x10) {
                return 7;
            }
            let n = unsafe { random_int(90) };
            wake(o, n.wrapping_add(1));
            1
        }
        1 => {
            let end = g_units_end();
            let mut best = 0u32;
            let mut best_score = 0x7fff_ffffi32;
            let mut v = g_units().wrapping_add(UNIT_SIZE);
            let ty = otick(o) as u32;
            let up = unit_player(u);
            while v <= end {
                if r16(v + U_DEF_INDEX) == ty && !allied(up, player_index(blk(r32(v + U_PLAYER)))) {
                    let dx = ri32(v + U_POS_X).wrapping_sub(ri32(u + U_POS_X));
                    let dz = ri32(v + U_POS_Z).wrapping_sub(ri32(u + U_POS_Z));
                    let dd = hi_sq(dx).wrapping_add(hi_sq(dz));
                    let rr = unsafe { random_int(dd >> 1) };
                    let score = dd.wrapping_sub(rr);
                    if score <= best_score {
                        best_score = score;
                        best = v;
                    }
                }
                v = v.wrapping_add(UNIT_SIZE);
            }
            if best == 0 {
                return 5;
            }
            let k = get_order_type(3, u, best, 0);
            let no = new_order(k, best, None, 0, 0, 0);
            insert_front(u, no);
            0
        }
        _ => 7,
    }
}

pub fn k_be_carried(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    if r32(u + U_CARRIER) == 0 {
        return 5;
    }
    match state(o) {
        0 => {
            claim(u, 3);
            1
        }
        1 => {
            wake(o, 10);
            2
        }
        _ => 7,
    }
}

pub fn k_building_build(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let link = o + O_LINK;
    let ticks = otick(o);
    if has(c, 0x2) {
        let v = tgt(o);
        if v != 0 {
            let bl = rf32(v + U_BUILD_LEFT) as f64;
            let cost = rf32(unit_def(v) + D_METAL_COST) as f64;
            let f = (ftol((1.0 - bl) * cost) as u32) as f32;
            econ_income(r8(u + U_PLAYER_INDEX), u, 2, 0.0, f);
            finish_construction(v, u);
            damage(v, u, 30000, 9);
        }
        set_state_bits(u, 9, 0);
        menu_update(u);
        return 5;
    }
    if has(c, 0x8) {
        speech(u, 7, 6);
        menu_update(u);
        set_radius(o, radius(o).wrapping_sub(1));
        return 0;
    }
    match state(o) {
        0 => {
            unsafe { unit_ref_set_unit(link, 0) };
            if has(unit_flags(u), UF_IMMOBILE) {
                if radius(o) <= 0 {
                    set_state_bits(u, 1, 0);
                    5
                } else {
                    set_state_bits(u, 1, 1);
                    1
                }
            } else {
                7
            }
        }
        1 => stance_wait(r, 2),
        2 => {
            let e = def_of(ticks as u32 & 0xffff);
            let mut p = [-1i32; 1];
            unsafe { query_script(r.u_script(), b"QueryBuildInfo\0".as_ptr() as u32, p.as_mut_ptr() as u32, 0, 0, 0) };
            let p = unsafe { core::ptr::read_volatile(&p) }[0];
            let out: V3 = [0; 3];
            unsafe { get_piece_position(u, p, addr_of(&out)) };
            let out = unsafe { core::ptr::read_volatile(&out) };
            set_opos(o, out);
            let cell = cell_of(out, ri16(e + D_FP_X), ri16(e + D_FP_Z));
            let fits = unsafe { can_place_unit_footprint(e, 0, cell.as_ptr() as u32, (unit_flags(u) & 3) as i32) };
            if fits == 0 {
                wake(o, 15);
                gain(o, 2);
                return 2;
            }
            let n = unsafe { create_unit(r8(u + U_PLAYER_INDEX) as i32, (ticks & 0xffff) as i32, o + O_POS, 0, 1, 0) };
            unsafe { unit_ref_set_unit(link, n) };
            let v = tgt(o);
            if v == 0 {
                speech(u, 7, 36);
                wake(o, 300);
                gain(o, 2);
                return 2;
            }
            speech(u, 9, 30);
            attach_to_piece(v, u, p, 1);
            set_stance(v, 3, move_order(u), fire_order(u), 0);
            add_order(v, kid(19), 1, u, None, 0, 0);
            set_state_bits(u, 8, 1);
            menu_update(u);
            1
        }
        3 => {
            let v = tgt(o);
            if v == 0 {
                return 7;
            }
            let b = (r16(d + D_BUILDRATE) / 30) as f32;
            let ans = unsafe { add_build_progress(u, v, b) };
            if ans != 0 {
                let pt = nano_point(u);
                let (lo, hi) = target_box(v);
                nano_spray(pt, lo, hi);
            }
            if rf32(v + U_BUILD_LEFT) != 0.0 {
                wake(o, 1);
                gain(o, 0xa);
                2
            } else {
                1
            }
        }
        4 => {
            speech(u, 8, 0);
            set_state_bits(u, 8, 0);
            finish_construction(tgt(o), u);
            unsafe { unit_ref_set_unit(link, 0) };
            menu_update(u);
            set_radius(o, radius(o).wrapping_sub(1));
            0
        }
        _ => 7,
    }
}

/// Cell(P, f) as a Point16 (two 16-bit words).
pub fn cell_of(p: V3, fx: i32, fy: i32) -> [i16; 2] {
    let cx = (p[0].wrapping_sub(fx.wrapping_mul(0x80000)).wrapping_add(0x80000)) >> 20;
    let cz = (p[2].wrapping_sub(fy.wrapping_mul(0x80000)).wrapping_add(0x80000)) >> 20;
    [cx as i16, cz as i16]
}

/// Centre(c, f): x and z.
pub fn centre_of(c: [i16; 2], fx: i32, fy: i32) -> (i32, i32) {
    (
        fx.wrapping_add(2i32.wrapping_mul(c[0] as i32)).wrapping_shl(19),
        fy.wrapping_add(2i32.wrapping_mul(c[1] as i32)).wrapping_shl(19),
    )
}

pub fn k_build_weapon(r: &Run) -> u32 {
    let (u, o) = (r.u, r.o);
    let w = otick(o) as u32 & 3;
    let wd = blk(u_weapon_def(u, w));
    match state(o) {
        0 => {
            if radius(o) <= 0 {
                return 5;
            }
            if u_weapon_stockpile(u, w) >= 200 {
                wake(o, 300);
                return 2;
            }
            set_progress(o, 0);
            1
        }
        1 => {
            let g = unsafe { request_granted(off(u), 3) } != 0;
            let p = progress(o);
            let tr = r16(wd + W_RELOAD) as i32;
            let n = if p.wrapping_add(5) < tr { p.wrapping_add(5) } else { tr };
            let mps = rf32(wd + W_METAL_PER_SHOT) as f64;
            let eps = rf32(wd + W_ENERGY_PER_SHOT) as f64;
            let trf = (tr as f32) as f64;
            let nf = (n as f32) as f64;
            let pf = (p as f32) as f64;
            let me = (ftol(nf * mps / trf).wrapping_sub(ftol(pf * mps / trf))) as f32;
            let en = (ftol(nf * eps / trf).wrapping_sub(ftol(pf * eps / trf))) as f32;
            econ_request(r8(u + U_PLAYER_INDEX), u, 3, en, me);
            if g {
                set_progress(o, n);
                if n >= tr {
                    1
                } else {
                    wake(o, 5);
                    2
                }
            } else {
                wake(o, 10);
                2
            }
        }
        2 => {
            add_stockpile(u, w);
            menu_update(u);
            set_radius(o, radius(o).wrapping_sub(1));
            0
        }
        _ => 7,
    }
}

/// The capture time of V.
fn capture_time(v: u32) -> i32 {
    let e = unit_def(v);
    let en = (rf32(e + D_ENERGY_COST) * 30.0f32) as f64;
    let me = (rf32(e + D_METAL_COST) * 30.0f32) as f64;
    let t0 = ftol(en / 2000.0 + me / 140.0 + 150.0);
    let t1 = if t0 < 1800 { t0 } else { 1800 };
    let mh = max_health(e);
    let h = ri16(v + U_HEALTH) as u32;
    let den = mh.wrapping_mul(2);
    let t2 = if den == 0 { 0 } else { h.wrapping_add(mh).wrapping_mul(t1 as u32) / den };
    let level = crate::hooks::capture_level(v);
    let t3 = ((level + 10).wrapping_mul(t2 as i32).wrapping_mul(10)).wrapping_div(100);
    t3
}

pub fn k_capture(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let v = unsafe { unit_ref_get(o + O_LINK) };
    if v == 0 || has(c, 0x10008) {
        speech(u, 7, 4);
        return 8;
    }
    match state(o) {
        0 => {
            if !has_motion(u) {
                return 7;
            }
            if !has(def_flags2(d), 0x1000) {
                return 7;
            }
            if has(def_flags2(unit_def(v)), 0x1000) {
                speech(u, 7, 32);
                return 8;
            }
            if rf32(v + U_BUILD_LEFT) != 0.0 {
                speech(u, 7, 34);
                return 8;
            }
            announce(r, 5);
            crate::hooks::claim_for_work(r);
            marker_goal(r, v + U_CELL, v + U_FOOTPRINT);
            set_radius(o, capture_time(v));
            set_oflags(o, 0x100e8);
            1
        }
        1 => {
            if has(c, 0x40) {
                return 8;
            }
            let vp = upos_of(v);
            if out_of_build_range(r, vp, ri16(v + U_FOOTPRINT), ri16(v + U_FOOTPRINT + 2)) {
                return 0;
            }
            start_building_script(r, build_heading(u, vp));
            1
        }
        2 => stance_wait(r, 0x10008),
        3 => {
            speech(u, 11, 0);
            1
        }
        4 => {
            if has_motion(v) && has(unit_flags(v), 0xc) {
                stop_script(r);
                wake(o, 30);
                return 0;
            }
            if otick(o) >= radius(o) {
                return 1;
            }
            let pt = nano_point(u);
            let (lo, hi) = target_box(v);
            reverse_spray(lo, hi, pt);
            busy(u, tick().wrapping_add(900) as i32);
            set_ticks(o, otick(o).wrapping_add(2));
            wake(o, 2);
            2
        }
        5 => {
            let pl = unit_player(u);
            let idx = pl.wrapping_sub(game() + G_PLAYERS) / PLAYER_SIZE;
            give_unit(v, idx);
            speech(u, 16, 0);
            5
        }
        _ => 7,
    }
}

pub fn k_follow_ground(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    let g = tgt(o);
    if g == 0 {
        return 5;
    }
    if r32(u + U_CARRIER) != 0 {
        return 7;
    }
    if flying(unit_def(g)) {
        return 8;
    }
    match state(o) {
        0 => {
            announce(r, 9);
            release_w(u, 3);
            let tk = (ri16(u + U_FOOTPRINT).wrapping_add(ri16(g + U_FOOTPRINT)).wrapping_add(2)).wrapping_shl(4);
            set_ticks(o, tk);
            let a = unsafe { random_int(65536) } as i16 as i32;
            let s = step(a, tk.wrapping_shl(16));
            set_opos(o, [s.0, s.1, s.2]);
            1
        }
        1 => {
            let a = lin(r32(g + U_ATTACKER));
            if a != 0 && !allied(unit_player(a), player_index(unit_player(u))) && has(c, 0x10) && !def_categories_contain(d, r16(a + U_DEF_INDEX)) {
                if crate::hooks::can_attack(u, a) && attack_order(r, a, true) {
                    set_oflags(o, 0);
                    return 3;
                }
                if has(unit_flags(u), UF_FIRE_ORDER) {
                    free_weapons(u, a, false);
                }
            }
            if !repaired(g) && has(def_flags1(d), 0x40) {
                let k = get_order_type(8, u, g, 0);
                if k != 0 {
                    release(r);
                    let no = new_order(k, g, None, 0, 0, 0);
                    insert_front(u, no);
                    set_oflags(o, 0);
                    return 3;
                }
            }
            let l = first_order(g);
            if l != 0 && r8(l + O_KIND) != 0 && has(def_flags1(d), 0x40) && has(def_flags1(unit_def(g)), 0x40) && has(flags42(l), 0x100000) && tgt(l) != u {
                let lk = r8(l + O_KIND);
                let lf = flags42(l);
                let lt = tgt(l);
                let actionable = (has(lf, 0x200) && lt != 0) || has(lf, 0x400);
                if lk != kid(25) && lk != kid(12) && actionable {
                    release(r);
                    let no = new_order(lk, lt, Some(opos(l)), 0, 0, 0);
                    insert_front(u, no);
                    set_oflags(o, 0);
                    return 3;
                }
                if (lk == kid(25) || lk == kid(12)) && lt != 0 {
                    release(r);
                    let no = new_order(kid(23), lt, Some(opos(l)), 0, 0, 0);
                    insert_front(u, no);
                    set_oflags(o, 0);
                    return 3;
                }
            }
            let gp = upos_of(g);
            let op = opos(o);
            let p: V3 = [gp[0].wrapping_add(op[0]), gp[1].wrapping_add(op[1]), gp[2].wrapping_add(op[2])];
            approach_goal(r, p, otick(o) / 2);
            wake(o, 30);
            gain(o, 0x18);
            2
        }
        _ => 7,
    }
}

pub fn k_get_built(r: &Run) -> u32 {
    let (u, o, c) = (r.u, r.o, r.c);
    let waits = |o: u32| gain(o, 0x8000);
    if build_left_zero(u) {
        dirty_mark(u);
        if has_motion(u) {
            finish_rule(r);
        }
        return 5;
    }
    match state(o) {
        0 => {
            claim(u, 3);
            wake(o, 300);
            waits(o);
            1
        }
        1 => {
            wake(o, 30);
            waits(o);
            1
        }
        2 => {
            if has(c, 0x8000) {
                wake(o, 30);
                waits(o);
            } else if has(c, 0x1) {
                build_decay(u, 11);
                wake(o, 11);
                waits(o);
            } else {
                waits(o);
            }
            2
        }
        _ => 7,
    }
}

fn finish_rule(r: &Run) {
    let (u, o) = (r.u, r.o);
    let b = tgt(o);
    let mut added = false;
    if b != 0 {
        let mut q = first_order(b);
        while q != 0 {
            let k = crate::gettype::canon(r8(q + O_KIND));
            if k == 30 || k == 31 {
                let mode = if k == 30 { 2 } else { 9 };
                let kk = get_order_type(mode, u, 0, q + O_POS);
                if kk != 0 {
                    add_order(u, kk, 1, 0, Some(opos(q)), 0, 0);
                    added = true;
                }
            }
            q = next_of(q);
        }
        if live(u) && live(b) {
            let pl = unit_player(u);
            if r32(pl + P_ACTIVE) != 0 && r8(pl + P_TYPE) == 1 {
                set_stance(u, 3, move_order(b), fire_order(b), 0);
                set_stance(u, 4, 0, 0, r32(b + U_GROUP));
            } else {
                set_stance(u, 3, move_order(b), fire_order(b), 0);
            }
        }
    }
    if !added {
        add_order(u, kid(28), 1, 0, None, 0, 0);
    }
}

pub fn k_ground_pickup(r: &Run) -> u32 {
    let (u, o, d) = (r.u, r.o, r.d);
    let c = r.c & 0xff;
    let t = tgt(o);
    if t == 0 || has(c, 8) {
        speech(u, 7, 35);
        return 8;
    }
    match state(o) {
        0 => {
            if !has_motion(u) || !has(def_flags2(d), 0x100) {
                return 7;
            }
            if ri16(t + U_FOOTPRINT) > r8(d + D_CAPACITY) as i32 {
                speech(u, 7, 39);
                return 8;
            }
            announce(r, 18);
            1
        }
        1 => busy_wait(r, 8),
        2 => {
            start_named(r, b"TransportPickup", 1, 1, 1, r16(t + U_ID), 0);
            speech(u, 12, 0);
            set_ticks(o, otick(o).wrapping_add(1));
            wake(o, 15);
            1
        }
        3 => busy_wait(r, 8),
        4 => {
            if r32(t + U_CARRIER) != 0 {
                return 5;
            }
            if otick(o) >= 3 {
                return 9;
            }
            approach_goal(r, upos_of(t), 0);
            set_oflags(o, 0xe8);
            1
        }
        5 => {
            release(r);
            0
        }
        _ => 7,
    }
}

pub fn k_ground_unload(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    if has(c, 8) {
        speech(u, 7, 42);
        return 8;
    }
    let link = o + O_LINK;
    match state(o) {
        0 => {
            if !has_motion(u) || !has(def_flags2(d), 0x100) {
                return 7;
            }
            unsafe { unit_ref_set_unit(link, lin(r32(u + U_CARGO))) };
            let t = tgt(o);
            if t == 0 {
                return 5;
            }
            announce(r, 41);
            let a1 = (ri32(o + O_POS_X) as u32 & 0xffff0000).wrapping_add((ri32(o + O_POS_Z) >> 16) as u32);
            start_named(r, b"TransportDrop", 1, 1, 1, r16(t + U_ID), a1);
            set_ticks(o, otick(o).wrapping_add(1));
            wake(o, 15);
            1
        }
        1 => busy_wait(r, 8),
        2 => {
            let t = blk(r32(o + O_TARGET));
            if lin(r32(t + U_CARRIER)) != u {
                speech(u, 13, 0);
                return 5;
            }
            if otick(o) >= 3 {
                return 9;
            }
            if has(def_flags1(d), 0x1000) {
                let h = ftol((ri16(d + D_HEIGHT180) as f64) * 1.5);
                approach_goal(r, opos(o), h);
            } else {
                approach_goal(r, opos(o), 0);
            }
            set_oflags(o, 0xe8);
            1
        }
        3 => 0,
        _ => 7,
    }
}

pub fn k_guard_nomove(r: &Run) -> u32 {
    let (u, o, c) = (r.u, r.o, r.c);
    let link = o + O_LINK;
    if has(c, 0x10008) {
        set_state(o, 3);
        return 2;
    }
    match state(o) {
        0 => {
            release_w(u, 3);
            wake(o, 30);
            1
        }
        1 => {
            let v = unsafe { get_weapon_target_unit(u, 0) };
            unsafe { unit_ref_set_unit(link, v) };
            if v != 0 && has(unit_flags(v), UF_ALIVE) {
                claim(u, 0);
                t_set_unit(u, 0, tgt(o));
                let g = unsafe { random_int(3) };
                set_opos(o, upos_of(v));
                set_ticks(o, 0);
                set_radius(o, g.wrapping_add(3));
                1
            } else {
                wake(o, 30);
                2
            }
        }
        2 => {
            let m = if has(c, 0x4000) { 0 } else { otick(o).wrapping_add(1) };
            if m <= radius(o) {
                let t = tgt(o);
                let reach = unsafe { weapon_can_reach_unit(u, t, 0) };
                if reach != 0 {
                    set_ticks(o, m);
                    gain(o, 0x7008);
                    return 2;
                }
            }
            let g = unsafe { random_int(100) };
            set_ticks(o, m);
            if g < 80 {
                set_ticks(o, 0);
                1
            } else {
                0
            }
        }
        3 => {
            let (buf, n) = enemy_list(u, o + O_POS, 0x280);
            if n > 0 {
                let g = unsafe { random_int(n as i32) } as u32;
                let v = lin(r32(buf + 4 * g));
                unsafe { unit_ref_set_unit(link, v) };
                t_set_unit(u, 0, tgt(o));
                set_state(o, 1);
                2
            } else {
                0
            }
        }
        _ => 7,
    }
}

/// The build step: HelpBuild and MobileBuild state 3.
pub fn build_step(r: &Run) -> u32 {
    let (u, o, d) = (r.u, r.o, r.d);
    let v = tgt(o);
    let a = (r16(d + D_BUILDRATE) / 30) as f32;
    let ans = unsafe { add_build_progress(u, v, a) };
    if ans != 0 {
        let pt = nano_point(u);
        let (lo, hi) = model_box(v);
        nano_spray(pt, lo, hi);
    }
    busy(u, tick().wrapping_add(300) as i32);
    if rf32(v + U_BUILD_LEFT) != 0.0 {
        wake(o, 1);
        gain(o, 0xa);
        2
    } else {
        1
    }
}

pub fn k_help_build(r: &Run) -> u32 {
    let (u, o, c, d) = (r.u, r.o, r.c, r.d);
    if has(c, 0x2) {
        dirty_mark(u);
        return 5;
    }
    let t = tgt(o);
    if t == 0 {
        speech(u, 7, 7);
        return 8;
    }
    match state(o) {
        0 => {
            if !has_motion(u) || !has(def_flags1(d), 0x40) {
                return 7;
            }
            let td = unit_def(t);
            let fx = ri16(td + D_FP_X) as f64;
            let fz = ri16(td + D_FP_Z) as f64;
            let rr = ftol(rt::sqrt(fx * fx + fz + fz) * 16.0) / 2;
            ring_goal(r, upos_of(t), (r16(d + D_BUILDRANGE) as i32).wrapping_add(rr), rr);
            set_oflags(o, 0xe8);
            1
        }
        1 => {
            if has(c, 0x40) {
                speech(u, 7, 10);
                return 8;
            }
            if rf32(t + U_BUILD_LEFT) == 0.0 {
                return 5;
            }
            crate::hooks::claim_for_work(r);
            start_building_script(r, build_heading(u, upos_of(t)));
            dirty_mark(u);
            1
        }
        2 => stance_wait(r, 10),
        3 => build_step(r),
        4 => {
            speech(u, 8, 3);
            gain(o, 2);
            5
        }
        _ => 7,
    }
}

pub fn k_make_selectable(r: &Run) -> u32 {
    set_flags(r.u, 0x8000, 0x20);
    5
}
