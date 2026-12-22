//! GetOrderType and MissionTypeFromName.

use crate::api::*;
use crate::mem::*;
use crate::ord::*;

/// A record at a block offset, without the null test: offset 0 is the block base.
#[inline(always)]
pub fn blk(o: u32) -> u32 {
    base().wrapping_add(o)
}

fn visible(u: u32, p: u32) -> bool {
    let wx = whole(ri32(p));
    let wy = whole(ri32(p + 4));
    let wz = whole(ri32(p + 8));
    let x = wx >> 5;
    let y = wz.wrapping_sub(wy >> 1) >> 5;
    let pl = unit_player(u);
    let ew = ri32(pl + P_EXPLORED_W);
    let eh = ri32(pl + P_EXPLORED_H);
    let g = game();
    if (x as u32) < (ew as u32) && (y as u32) < (eh as u32) {
        let idx = x.wrapping_add(y.wrapping_mul(ew));
        let m = lin(r32(g + G_VIS_MASK)).wrapping_add((idx as u32).wrapping_mul(2));
        let bit = 1u32 << (r8(g + G_PLAYER_INDEX) & 31);
        return r16(m) & bit != 0;
    }
    false
}

/// The feature at P (the import is made here): the `Feature` record or 0.
fn feature_at(p: u32) -> u32 {
    let cell = unsafe { get_map_cell_at_position(p) };
    if cell == 0 {
        return 0;
    }
    let g = game();
    let f = r16(cell + 8);
    if f < 0xfffb {
        if f as i32 >= ri32(g + G_FEATURE_COUNT) {
            return 0;
        }
        return lin(r32(g + G_FEATURES)).wrapping_add(256u32.wrapping_mul(f));
    }
    if f == 0xfffe {
        let w = ri32(g + G_WIDTH);
        let back = (r8(cell + 10) as i32).wrapping_mul(w).wrapping_add(r8(cell + 11) as i32);
        let oc = cell.wrapping_sub((back as u32).wrapping_mul(13));
        let gg = r16(oc + 8);
        if gg >= 0xfffb {
            return 0;
        }
        return lin(r32(g + G_FEATURES)).wrapping_add(256u32.wrapping_mul(gg));
    }
    0
}

fn marked(f: u32) -> bool {
    f != 0 && r8(f + F_FLAGS) & 0x80 != 0
}

fn feature_check(u: u32, d: u32, bit: u32, p: u32) -> bool {
    if !has(def_flags2(d), bit) || p == 0 || !visible(u, p) {
        return false;
    }
    marked(feature_at(p))
}

/// The kind a click gives: its index in the order type table, found by the kind's name.
pub fn get_order_type(mode: u32, u: u32, t: u32, p: u32) -> u32 {
    let k = order_type_n(mode, u, t, p);
    if k == 0 {
        0
    } else {
        kid(k)
    }
}

/// The same, as the number of the recordings' table.
fn order_type_n(mode: u32, u: u32, t: u32, p: u32) -> u32 {
    let mode = mode & 0xff;
    let d = unit_def(u);
    let f1 = def_flags1(d);
    let f2 = def_flags2(d);
    if t != 0 && !has(unit_flags(t), UF_ALIVE) {
        return 0;
    }
    let (friendly, enemy) = if t != 0 {
        if allied(unit_player(u), player_index(unit_player(t))) {
            (true, false)
        } else {
            (false, true)
        }
    } else {
        (false, false)
    };
    let fl = f1 & 0x800 != 0;
    let pick = |a: u32, b: u32| if fl { a } else { b };
    let can_repair = |t: u32| unsafe { can_repair(u, t) } != 0;
    let build_left_nz = |t: u32| rf32(t + U_BUILD_LEFT) != 0.0;
    match mode {
        1 => {
            if ri32(game() + G_INTERFACE_TYPE) == 1 {
                if has(f2, 0x10) && enemy {
                    return order_type_n(3, u, t, p);
                }
                if has(f2, 0x400) && enemy {
                    return pick(59, 33);
                }
                if friendly && can_repair(t) && build_left_nz(t) {
                    return pick(51, 23);
                }
                if friendly && can_repair(t) {
                    return pick(61, 35);
                }
                if fl && friendly && has(def_flags1(unit_def(t)), 0x200) {
                    return 53;
                }
                if t != 0 && unsafe { can_load(u, t) } != 0 {
                    return pick(57, 20);
                }
                if has(f2, 0x20) && friendly {
                    return pick(49, 18);
                }
                if feature_check(u, d, 0x800, p) {
                    return 37;
                }
                if feature_check(u, d, 0x400, p) {
                    return pick(58, 32);
                }
                if !has(f2, 0x80) || !has_motion(u) {
                    return 0;
                }
                return pick(55, 26);
            }
            if has(f2, 0x10) && enemy {
                return order_type_n(3, u, t, p);
            }
            if has(f2, 0x400) && enemy {
                return order_type_n(12, u, t, p);
            }
            if t != 0 && can_repair(t) && build_left_nz(t) {
                return order_type_n(8, u, t, p);
            }
            if t != 0 && r8(t + U_PLAYER_INDEX) == r8(game() + G_LOCAL_PLAYER) && has(unit_flags(t), 0x20) && !build_left_nz(t) && ri32(t + U_POST_TRANSFER) == 0 {
                let c = lin(r32(t + U_CARRIER));
                if c == 0 || has(unit_flags(c), 0x4000_0000) {
                    return 0;
                }
            }
            if feature_check(u, d, 0x800, p) {
                return 37;
            }
            if feature_check(u, d, 0x400, p) {
                return pick(58, 32);
            }
            if !has(f2, 0x80) || !has_motion(u) {
                return 0;
            }
            pick(55, 26)
        }
        2 => {
            if !has(f2, 0x80) {
                return 0;
            }
            if !has_motion(u) {
                return 30;
            }
            if t == 0 {
                return pick(55, 26);
            }
            if has(f2, 0x1000) && enemy {
                return 14;
            }
            if has(f2, 0x400) && enemy {
                return pick(59, 33);
            }
            if friendly && can_repair(t) && build_left_nz(t) {
                return pick(51, 23);
            }
            if friendly && can_repair(t) && health_below(t, max_health(unit_def(t))) {
                return pick(61, 35);
            }
            if fl && friendly && has(def_flags1(unit_def(t)), 0x200) {
                return 53;
            }
            if unsafe { can_load(u, t) } != 0 {
                return pick(57, 20);
            }
            if has(f2, 0x20) && friendly {
                return pick(49, 18);
            }
            pick(55, 26)
        }
        3 => mode3(u, d, t, enemy),
        4 => {
            if has(f2, 0x4000) {
                9
            } else {
                0
            }
        }
        5 => {
            if has(f2, 0x100) && fl && t != 0 && has(def_flags1(unit_def(t)), 0x200) {
                53
            } else if has(f2, 0x100) {
                pick(65, 21)
            } else {
                0
            }
        }
        6 => {
            if t == 0 {
                return 0;
            }
            if unsafe { can_load(u, t) } == 0 {
                return 0;
            }
            pick(57, 20)
        }
        7 => {
            if has(f2, 0x20) && friendly {
                pick(49, 18)
            } else {
                0
            }
        }
        8 => {
            if !can_repair(t) {
                return 0;
            }
            if rf32(blk(off(t)) + U_BUILD_LEFT) != 0.0 {
                pick(51, 23)
            } else {
                pick(61, 35)
            }
        }
        9 => {
            if !has(f2, 0x40) {
                return 0;
            }
            if !has_motion(u) {
                return 31;
            }
            if has(f2, 0x200) {
                return pick(60, 34);
            }
            pick(56, 29)
        }
        10 => 45,
        11 => 47,
        12 => {
            if !has(f2, 0x400) {
                return 0;
            }
            let f = feature_at(p);
            if p != 0 && has(f2, 0x800) && visible(u, p) && marked(f) {
                return 37;
            }
            if p != 0 && visible(u, p) && marked(f) {
                return pick(58, 32);
            }
            if t == 0 {
                return 0;
            }
            pick(59, 33)
        }
        13 => {
            if has(f2, 0x1000) && t != 0 && r32(t + U_PLAYER) != r32(u + U_PLAYER) {
                14
            } else {
                0
            }
        }
        14 => {
            if r32(d + D_IDS) == 0 || !has_motion(u) {
                return 0;
            }
            pick(54, 25)
        }
        _ => 0,
    }
}

fn mode3(u: u32, d: u32, t: u32, enemy: bool) -> u32 {
    let f1 = def_flags1(d);
    let f2 = def_flags2(d);
    if !has(f2, 0x10) {
        return 0;
    }
    let uf = unit_flags(u);
    let armed = has(uf, UF_ARMED);
    let w0 = blk(r32(u + 4 + 12));
    let w1 = blk(r32(u + 4 + 28 + 12));
    let dw = blk(r32(d + D_WEAPONS));
    let w0f = r32(w0 + W_FLAGS);
    let w1f = r32(w1 + W_FLAGS);
    let dwf = r32(dw + W_FLAGS);
    let fl = has(f1, 0x800);
    let air = has(dwf, 0x100);
    let tv = t != 0 && has(def_flags1(unit_def(t)), 0x800);
    if armed && !enemy {
        if has(w0f, 0x20000) {
            return 0;
        }
        if !fl {
            return 46;
        }
        if has(dwf, 0x100) {
            return 2;
        }
        return 4;
    }
    if armed {
        if unit_flags(t) & 3 != 2 && has(w0f, 0x20000) {
            return 0;
        }
        let tdef = unit_def(t);
        let below = (ri16(tdef + D_MAX_Y_HIGH)).wrapping_add(whole(ri32(t + U_POS_Y))) < r8(game() + G_SEA_LEVEL) as i32;
        let w1_on = u_weapon_flags(u, 1) & 0x2 != 0;
        if below && !has(w0f, 0x10000) && (!w1_on || !has(w1f, 0x10000)) {
            return 0;
        }
        if !below && has(f1, 0x1000) && has(w0f, 0x10000) && !crate::hooks::reaches_out_of_water(u, 0, t) {
            return 0;
        }
        if !below && has(f1, 0x1000) && w1_on && has(w1f, 0x10000) && !crate::hooks::reaches_out_of_water(u, 1, t) {
            return 0;
        }
        if fl && air && !tv {
            return 2;
        }
        if fl && !air && tv {
            return 3;
        }
        if fl && !tv && !has(f1, 0x8000000) {
            return 4;
        }
        if fl && !tv && has(f1, 0x8000000) {
            return 5;
        }
        if fl {
            return 0;
        }
        if has_motion(u) {
            return 6;
        }
        if has(uf, UF_IMMOBILE) {
            return 8;
        }
    }
    if has(f1, 0x1000_0000) {
        return 7;
    }
    0
}

fn lower(b: u32) -> u32 {
    if (b'A' as u32..=b'Z' as u32).contains(&b) {
        b + 32
    } else {
        b
    }
}

/// Case-insensitive comparison of two zero-terminated strings: -1, 0 or 1.
fn strcmpi(a: u32, b: u32) -> i32 {
    let mut i = 0;
    loop {
        let x = lower(r8(a + i));
        let y = lower(r8(b + i));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if x == 0 {
            return 0;
        }
        i += 1;
    }
}

pub fn mission_type_from_name(name: u32) -> u32 {
    let n = table_count();
    let first = table_first();
    let mut i = 0;
    while i < n {
        let e = first + ENTRY_SIZE * i;
        let nm = r32(e + E_NAME);
        let c = strcmpi(nm, name);
        if c >= 0 {
            return if c == 0 { i & 0xff } else { 0 };
        }
        i += 1;
    }
    0
}

/// The kind named by entry `n` of the recordings' table, found by its name at the moment it is used
/// (0, `Ready`, when the table lacks it).
pub fn kid(n: u32) -> u32 {
    if n == 0 || n >= 68 {
        return n;
    }
    mission_type_from_name(crate::names::NAMES[n as usize].as_ptr() as u32)
}

/// The number the recordings' table gives the kind of table entry `k`, by the entry's name:
/// 0xfe when `k` is outside the table, 0xff for a name the recordings' table lacks.
pub fn canon(k: u32) -> u32 {
    if k >= table_count() {
        return 0xfe;
    }
    let nm = r32(table_first() + ENTRY_SIZE * k + E_NAME);
    let mut j = 0;
    while j < 68 {
        if strcmpi(nm, crate::names::NAMES[j].as_ptr() as u32) == 0 {
            return j as u32;
        }
        j += 1;
    }
    0xff
}
