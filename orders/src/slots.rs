//! The exported slots.

use crate::api::*;
use crate::gettype::*;
use crate::kinds::run_kind;
use crate::mem::*;
use crate::ord::*;

fn blk_valid_unit(off_: u32) -> bool {
    let g = game();
    let first = r32(g + G_UNITS);
    let last = r32(g + G_UNITS_END);
    off_ != 0 && off_ >= first && off_ <= last && (off_ - first) % UNIT_SIZE == 0
}

/// `block_max` of the manifest entry: the block's largest extent.
const BLOCK_SIZE: u32 = 268435456;

fn valid_order(off_: u32) -> bool {
    off_ != 0 && off_ <= BLOCK_SIZE - ORDER_SIZE && r32(base() + off_) == order_class_word()
}

fn valid_type(t: u32) -> bool {
    (t & 0xff) < table_count()
}

// ---- Apply ----

pub fn apply(ev: u32, size: u32) -> u32 {
    if size < 8 {
        return 0;
    }
    let kind = r32(ev);
    if kind < 288 || kind > 296 {
        return 0;
    }
    let need = match kind {
        288 | 289 | 295 => 44,
        290 | 293 | 294 | 296 => 12,
        291 => 8,
        _ => 16,
    };
    if size < need {
        return 0;
    }
    let unit_off = r32(ev + 4);
    if kind != 292 && !blk_valid_unit(unit_off) {
        return 0;
    }
    match kind {
        288 | 295 => {
            if !valid_type(r32(ev + 8)) {
                return 0;
            }
            let tg = r32(ev + 16);
            if tg != 0 && !blk_valid_unit(tg) {
                return 0;
            }
        }
        292 => {
            if !valid_order(r32(ev + 8)) {
                return 0;
            }
        }
        293 => {
            let a = r32(ev + 8);
            if a != 0 && !blk_valid_unit(a) {
                return 0;
            }
        }
        296 => {
            if !valid_type(r32(ev + 8)) {
                return 0;
            }
        }
        _ => {}
    }
    let u = lin(unit_off);
    match kind {
        288 => {
            let pos = if r32(ev + 20) != 0 { Some([ri32(ev + 24), ri32(ev + 28), ri32(ev + 32)]) } else { None };
            add_order(u, r32(ev + 8) & 0xff, r32(ev + 12), lin(r32(ev + 16)), pos, ri32(ev + 36), ri32(ev + 40));
            1
        }
        289 => {
            queue_build(u, ri32(ev + 8), ev + 12);
            1
        }
        290 => {
            delete_all(u, r32(ev + 8) != 0);
            1
        }
        291 => {
            let c = lin(r32(u + U_CARRIER));
            if c != 0 {
                delete_all(u, false);
                let o = new_order(kid(11), c, None, 0, 0, 0);
                insert_front(u, o);
            }
            1
        }
        292 => {
            let o = lin(r32(ev + 8));
            w32(o + O_SUB, r32(o + O_SUB) | r32(ev + 12));
            1
        }
        293 => {
            attacked(u, lin(r32(ev + 8)));
            1
        }
        294 => {
            let f = first_order(u);
            if f != 0 && r8(f + O_KIND) == kid(27) {
                set_ticks(f, otick(f).wrapping_add(ri32(ev + 8)));
            } else {
                let o = new_order(kid(27), 0, None, ri32(ev + 8), 0, 0);
                insert_front(u, o);
            }
            1
        }
        295 => {
            command_rule(u, ev);
            1
        }
        _ => {
            // CANCEL
            let k = r32(ev + 8) & 0xff;
            let second = table_flags(k) & 0x40000 != 0;
            let mut o = lin(r32(u + if second { U_LIST2 } else { U_LIST }));
            while o != 0 {
                if r8(o + O_KIND) == k {
                    delete_order(u, o);
                    return 1;
                }
                o = next_of(o);
            }
            0
        }
    }
}

fn command_rule(u: u32, ev: u32) {
    let k = r32(ev + 8) & 0xff;
    let queue = r32(ev + 12);
    let t = lin(r32(ev + 16));
    let p = if r32(ev + 20) != 0 { Some([ri32(ev + 24), ri32(ev + 28), ri32(ev + 32)]) } else { None };
    if queue != 0 {
        let f = first_order(u);
        let mut o = f;
        while o != 0 {
            let mut m = r8(o + O_KIND) == k;
            if m && t != 0 && t != tgt(o) {
                m = false;
            }
            if m {
                if let Some(pp) = p {
                    let dx = pp[0].wrapping_sub(ri32(o + O_POS_X));
                    let dz = pp[2].wrapping_sub(ri32(o + O_POS_Z));
                    if (dx as u32).wrapping_add(0x100000) > 0x200000 || (dz as u32).wrapping_add(0x100000) > 0x200000 {
                        m = false;
                    }
                }
            }
            if m {
                remove(u, o, f);
                return;
            }
            o = next_of(o);
        }
    }
    add_order(u, k, queue, t, p, ri32(ev + 36), ri32(ev + 40));
}

fn contains_bytes(h: &[u8; 32], n: &[u8]) -> bool {
    let mut i = 0;
    while i + n.len() <= 32 {
        if &h[i..i + n.len()] == n {
            return true;
        }
        i += 1;
    }
    false
}

fn queue_build(u: u32, count: i32, name_at: u32) {
    let mut name = [0u8; 32];
    let mut i = 0;
    while i < 31 {
        name[i] = r8(name_at + i as u32) as u8;
        i += 1;
    }
    name[31] = 0;
    let k;
    let id: i32;
    if contains_bytes(&name, b"MAKENUKE") || contains_bytes(&name, b"MAKEANTI") {
        k = kid(13);
        id = 0;
    } else {
        let a = unsafe { find_unit_type_id(name.as_ptr() as u32) } as u32 & 0xffff;
        if a == 0 {
            return;
        }
        id = a as i32;
        k = if has_motion(u) { kid(25) } else { kid(12) };
    }
    let second = table_flags(k) & 0x40000 != 0;
    let cell = u + if second { U_LIST2 } else { U_LIST };
    let mut c = count;
    if c > 0 {
        let mut z = 0;
        let mut o = lin(r32(cell));
        while o != 0 {
            z = o;
            o = next_of(o);
        }
        if z != 0 && r8(z + O_KIND) == k && otick(z) == id {
            set_radius(z, radius(z).wrapping_add(c));
        } else {
            add_order(u, k, 1, 0, None, id, c);
        }
    } else {
        loop {
            let mut b = 0;
            let mut o = lin(r32(cell));
            while o != 0 {
                if r8(o + O_KIND) == k && otick(o) == id {
                    b = o;
                }
                o = next_of(o);
            }
            if b == 0 {
                break;
            }
            if radius(b) > c.wrapping_neg() {
                set_radius(b, radius(b).wrapping_add(c));
                break;
            }
            c = c.wrapping_add(radius(b));
            delete_order(u, b);
        }
    }
}

fn attacked(u: u32, a: u32) {
    let d = unit_def(u);
    let q = unit_player(u);
    if a == 0 || r16(a + U_DEF_INDEX) == 0 {
        return;
    }
    if r32(q + P_ACTIVE) == 0 {
        return;
    }
    let ty = r8(q + P_TYPE);
    if ty != 1 && ty != 2 {
        return;
    }
    if def_flags1(d) & 0x10010000 == 0 {
        return;
    }
    if !build_left_zero(u) {
        return;
    }
    if allied(q, player_index(unit_player(a))) {
        return;
    }
    let r = Run { u, o: 0, c: 0, d };
    let f = first_order(u);
    let mut ordered = false;
    if f == 0 || has(flags42(f), 0x20000) {
        let ai = r16(a + U_DEF_INDEX);
        if !def_categories_contain(d, ai) && !def_weapon_cats_contain(d, 0, ai) {
            if unsafe { weapon_can_reach_unit(u, a, 0) } != 0 {
                ordered = crate::hooks::can_target(u, 0, a) && attack_order(&r, a, false);
            }
        }
    }
    if !ordered && has(unit_flags(u), UF_FIRE_ORDER) {
        free_weapons(u, a, true);
    }
}

// ---- ExpandGroupCommand ----

pub fn expand_group_command(cmd: u32, size: u32) -> u32 {
    if size < 112 {
        return 0;
    }
    let kind = r32(cmd);
    let unit_off = r32(cmd + 4);
    if !blk_valid_unit(unit_off) {
        return 0;
    }
    let mode = r32(cmd + 8);
    let ty = r32(cmd + 12);
    let queue = r32(cmd + 16);
    let target = r32(cmd + 20);
    let has_pos = r32(cmd + 24) != 0;
    let pos = [ri32(cmd + 28), ri32(cmd + 32), ri32(cmd + 36)];
    let p0 = ri32(cmd + 40);
    let p1 = ri32(cmd + 44);
    let g = game();
    let f = lin(unit_off);
    let end = r32(g + G_UNITS_END);
    let mut n = (end.wrapping_sub(unit_off) as i32) / UNIT_SIZE as i32 + 1;
    if n > 512 {
        n = 512;
    }
    let in_group = |i: i32| -> bool { r32(cmd + 48 + 4 * ((i as u32) >> 5)) & (1u32 << ((i as u32) & 31)) != 0 };
    let mut count = 0u32;
    if kind == 297 {
        if target != 0 && !blk_valid_unit(target) {
            return 0;
        }
        if mode == 0 && !valid_type(ty) {
            return 0;
        }
        let takes = if mode != 0 { !matches!(mode & 0xff, 5 | 10 | 14) } else { table_flags(ty & 0xff) & 0x200 != 0 };
        let x = if takes { lin(target) } else { 0 };
        let mut cnt = 0i32;
        let mut sx = 0i32;
        let mut sz = 0i32;
        let mut i = 0;
        while i < n {
            if in_group(i) {
                let v = f + UNIT_SIZE * i as u32;
                if v != x {
                    cnt += 1;
                    sx = sx.wrapping_add(ri32(v + U_POS_X) >> 16);
                    sz = sz.wrapping_add(ri32(v + U_POS_Z) >> 16);
                }
            }
            i += 1;
        }
        if cnt == 0 {
            return 0;
        }
        let ax = (sx / cnt).wrapping_mul(65536);
        let az = (sz / cnt).wrapping_mul(65536);
        let range = cnt.wrapping_mul(3000);
        i = 0;
        while i < n {
            if in_group(i) {
                let u = f + UNIT_SIZE * i as u32;
                if u != x {
                    let k = if mode == 0 { ty & 0xff } else { get_order_type(mode, u, x, cmd + 28) & 0xff };
                    let d = unit_def(u);
                    let skip = k == 0 || (k == kid(43) && r8(d + D_FLAGS2) & 0x2 == 0) || (k == kid(44) && r8(d + D_FLAGS2) & 0x1 == 0);
                    if !skip {
                        let mut ps = pos;
                        if has_pos && table_flags(k) & 0x2 != 0 {
                            let dx = ri32(u + U_POS_X).wrapping_sub(ax);
                            let dz = ri32(u + U_POS_Z).wrapping_sub(az);
                            let e = hi_sq(dx).wrapping_add(hi_sq(dz));
                            if e <= range {
                                ps = [pos[0].wrapping_add(ri32(u + U_POS_X)).wrapping_sub(ax), pos[1], pos[2].wrapping_add(ri32(u + U_POS_Z)).wrapping_sub(az)];
                            }
                        }
                        let (hp, pp) = if has_pos { (true, ps) } else { (false, [0, 0, 0]) };
                        command(u, k, queue, x, hp, pp, p0, p1);
                        count += 1;
                    }
                }
            }
            i += 1;
        }
        return count;
    }
    if kind == 298 {
        let mut i = 0;
        while i < n {
            if in_group(i) {
                let u = f + UNIT_SIZE * i as u32;
                let d = unit_def(u);
                let f1 = def_flags1(d);
                if has(f1, 0x40) {
                    let k = if has(f1, 0x800) { kid(54) } else { kid(25) };
                    let (hp, pp) = if has_pos { (true, pos) } else { (false, [0, 0, 0]) };
                    command(u, k, queue, 0, hp, pp, p0, p1);
                    count += 1;
                }
            }
            i += 1;
        }
        return count;
    }
    0
}

// ---- GetOrderFlags ----

pub fn get_order_flags(u: u32) -> u32 {
    if u == 0 {
        return 0;
    }
    let f = first_order(u);
    if f == 0 {
        return 0;
    }
    flags42(f)
}

// ---- RunOrders ----

fn default_order(u: u32) {
    let p = unit_player(u);
    let d = unit_def(u);
    if r32(p + P_ACTIVE) != 0 {
        let t = r8(p + P_TYPE);
        if (t == 1 || t == 2) && r8(d + D_DEFAULT_MISSION) != 0 {
            insert_command(u, r8(d + D_DEFAULT_MISSION));
        }
    }
}

pub fn run_orders(u: u32) {
    loop {
        let o = first_order(u);
        if o != 0 && tick() >= r32(o + O_WAKE) {
            w32(o + O_WAKE, 0xffff_ffff);
            w32(o + O_SUB, r32(o + O_SUB) | 1);
        }
        if o == 0 {
            default_order(u);
            return;
        }
        let pending = (r32(o + O_SUB) | r16(u + U_NET_DIRTY)) & r32(o + O_FLAGS);
        if r32(o + O_FLAGS) != 0 && pending == 0 {
            return;
        }
        clear_net_dirty(u, pending);
        if pending & 0x10000 != 0 {
            t_clear(u, 0);
            t_clear(u, 1);
            t_clear(u, 2);
        }
        w32(o + O_SUB, r32(o + O_SUB) & !pending);
        w32(o + O_FLAGS, 0);
        let res = run_kind(&Run::new(u, o, pending));
        match res {
            0 => set_state(o, 0),
            1 => set_state(o, state(o).wrapping_add(1) & 0xff),
            2 | 4 => {}
            3 => {
                let r = unsafe { random_int(15) };
                gain(o, 1);
                w32(o + O_WAKE, tick().wrapping_add(30).wrapping_add(r as u32));
            }
            5 | 8 => delete_order(u, o),
            6 => move_to_back(u, o),
            9 => {
                set42(o, flags42(o) | 0x80_0000);
                if r32(o + O_NEXT) != 0 {
                    delete_order(u, o);
                } else {
                    set_state(o, 0);
                    let r = unsafe { random_int(30) };
                    gain(o, 1);
                    w32(o + O_WAKE, tick().wrapping_add(30).wrapping_add(r as u32));
                }
            }
            _ => {
                delete_all(u, true);
                return;
            }
        }
    }
}

pub fn run_secondary_orders(u: u32) {
    let mut o = lin(r32(u + U_LIST2));
    while o != 0 {
        if r32(o + O_FLAGS) == 0 || tick() >= r32(o + O_WAKE) {
            w32(o + O_FLAGS, 0);
            let res = run_kind(&Run::new(u, o, 0));
            match res {
                0 => set_state(o, 0),
                1 => set_state(o, state(o).wrapping_add(1) & 0xff),
                2 | 4 => {}
                3 => {
                    gain(o, 1);
                    let r = unsafe { random_int(15) };
                    w32(o + O_WAKE, tick().wrapping_add(30).wrapping_add(r as u32));
                }
                6 | 7 => {
                    delete_order(u, o);
                    return;
                }
                _ => delete_order(u, o),
            }
            o = lin(r32(u + U_LIST2));
        } else {
            o = next_of(o);
        }
    }
}

/// Copies a zero-terminated text into the load region and returns its linear address.
fn load_text(t: &[u8]) -> u32 {
    let p = unsafe { load_alloc(t.len() as i32) };
    for (i, b) in t.iter().enumerate() {
        w8(p + i as u32, *b as u32);
    }
    p
}

/// `RegisterAllOrderTypes`: builds the 68-entry order type table (spec section 4).
pub fn register_all_order_types() {
    unsafe {
        let a1 = sim_alloc(25);
        let a2 = sim_alloc(575);
        sim_free(a1);
        let a3 = sim_alloc(1125);
        sim_free(a2);
        let table_size = crate::otable::TABLE.len() as u32 * ENTRY_SIZE;
        let a4 = sim_alloc(table_size as i32);
        sim_free(a3);
        for (k, e) in crate::otable::TABLE.iter().enumerate() {
            let p = a4 + ENTRY_SIZE * k as u32;
            w32(p, load_text(e.0));
            w32(p + 4, e.3);
            w32(p + 12, e.4);
            w8(p + 16, e.5);
            w32(p + 17, e.2);
            w32(p + 21, load_text(e.1));
        }
        let first = off(a4);
        let s = sim();
        w32(s + S_ORDER_TABLE_FIRST, first);
        w32(s + S_ORDER_TABLE_LAST, first + table_size);
        w32(s + S_ORDER_TABLE_END, first + table_size);
    }
}
