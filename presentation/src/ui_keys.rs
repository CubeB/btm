//! The game keys (interface spec 4.7, "The game keys"): what one pending key code does in step 4 of a frame.

use crate::mem::*;
use crate::ordercur::{own_selectable, row};
use crate::ui::*;
use crate::ui_mouse::{back_to_default, clear_selection};
use crate::view::*;
use crate::{a, dlg, e, interface, send, side};

fn play(n: &[u8]) {
    unsafe { crate::request_named(n, -585) }
}

/// Whether the type is in the category `word` (4.7, "Select a category"): the word among the first 99 characters of `Category`.
#[inline(never)]
unsafe fn in_category(def: u32, word: &[u8]) -> bool {
    if eq_ci(word, b"ALL") {
        return true;
    }
    let ud = match crate::defs::unit(def) {
        Some(d) => d,
        None => return false,
    };
    let cat = match ud.key(b"category") {
        Some(c) => &c[..c.len().min(99)],
        None => return false,
    };
    cat.split(|&c| c <= b' ').any(|w| !w.is_empty() && eq_ci(w, word))
}

#[inline(never)]
unsafe fn make_group(n: i32) {
    let v = g().view;
    let ctl = r8(v + V_CONTROLLER);
    let cnt = r32(v + V_UNIT_COUNT) as usize;
    let s = u();
    s.squad_frame = g().frame;
    s.squad_n = 0;
    let ids = tmp_alloc(4 * PLAYER_UNITS) as *mut i32;
    let mut k = 0usize;
    for i in 0..cnt {
        let ur = v + V_UNITS + i * U_SIZE;
        if r8(ur + U_OWNER) != ctl || r16(ur + U_UNIT_DEF_INDEX) == 0 {
            continue;
        }
        let id = r16(ur + U_ID);
        if sel_has(id) {
            send::set_squad(id, n);
            if k < PLAYER_UNITS {
                *ids.add(k) = id as i32;
                k += 1;
            }
            note_squad(id, n);
        } else if r8(ur + U_GROUP) as i32 == n {
            send::set_squad(id, 0);
            note_squad(id, 0);
        }
    }
    interface::Group(n, k as i32, ids as i32);
    play(b"CreateSquad");
}

#[inline(never)]
unsafe fn note_squad(id: u32, n: i32) {
    let s = u();
    if (s.squad_n as usize) < s.squad.len() {
        s.squad[s.squad_n as usize] = [id as u16, n as u16];
        s.squad_n += 1;
    }
}

/// The number of a unit's control group drawn in this frame from a squad key (4.9), None when no key of the frame decided it.
#[inline(never)]
pub unsafe fn group_of(id: u32) -> Option<u32> {
    let s = u();
    if s.squad_frame != g().frame {
        return None;
    }
    for i in 0..s.squad_n as usize {
        if s.squad[i][0] as u32 == id {
            return Some(s.squad[i][1] as u32);
        }
    }
    None
}

#[inline(never)]
unsafe fn recall_group(n: i32) {
    let v = g().view;
    let ctl = r8(v + V_CONTROLLER);
    let cnt = r32(v + V_UNIT_COUNT) as usize;
    // Groupsel: the live units of the controller whose group is n
    let ids = tmp_alloc(4 * PLAYER_UNITS) as *mut i32;
    let mut k = 0usize;
    for i in 0..cnt {
        let ur = v + V_UNITS + i * U_SIZE;
        if r8(ur + U_OWNER) == ctl && r16(ur + U_UNIT_DEF_INDEX) != 0 && r8(ur + U_GROUP) as i32 == n && k < PLAYER_UNITS {
            *ids.add(k) = r16(ur + U_ID) as i32;
            k += 1;
        }
    }
    interface::Groupsel(n, k as i32, ids as i32);
    // the group's units: the own selectable units of the range whose group is n
    let grp = tmp_alloc(4 * PLAYER_UNITS) as *mut u32;
    let mut gn = 0usize;
    let mut has_f = false;
    let mut has_armed = false;
    for i in 0..cnt {
        let ur = v + V_UNITS + i * U_SIZE;
        if r8(ur + U_OWNER) == ctl && own_selectable(ur) && r8(ur + U_GROUP) as i32 == n && gn < PLAYER_UNITS {
            *grp.add(gn) = r16(ur + U_ID);
            gn += 1;
            let def = r16(ur + U_UNIT_DEF_INDEX);
            if in_category(def, b"CTRL_F") {
                has_f = true;
            }
            if r32(ur + U_FLAGS) & 0x8000_0000 != 0 {
                has_armed = true;
            }
        }
    }
    let partial = has_f && has_armed;
    let shift = shift_held();
    if !shift {
        // every own selectable unit that is not one of the group's leaves the selection
        let keep = tmp_alloc(4 * PLAYER_UNITS) as *mut u32;
        let mut kn = 0;
        for i in 0..sel_count() {
            let id = sel_at(i);
            let in_group = (0..gn).any(|q| *grp.add(q) == id);
            let ur = row(id);
            let own = ur != 0 && own_selectable(ur);
            if !own || in_group {
                if kn < PLAYER_UNITS {
                    *keep.add(kn) = id;
                    kn += 1;
                }
            }
        }
        sel_clear();
        for k2 in 0..kn {
            sel_add(*keep.add(k2));
        }
    }
    for i in 0..gn {
        let id = *grp.add(i);
        let ur = row(id);
        let def = if ur != 0 { r16(ur + U_UNIT_DEF_INDEX) } else { 0 };
        if partial && in_category(def, b"CTRL_F") {
            sel_remove(id);
        } else {
            sel_add(id);
        }
    }
    back_to_default();
    side::selection_changed();
    play(b"SelectSquad");
}

/// Selects a category (4.7, "Select a category") with the word `CTRL_<letter>`.
#[inline(never)]
unsafe fn select_category(letter: u8) {
    let v = g().view;
    let ctl = r8(v + V_CONTROLLER);
    let cnt = r32(v + V_UNIT_COUNT) as usize;
    let mut word = [b'C', b'T', b'R', b'L', b'_', letter];
    word[5] = letter;
    let shift = shift_held();
    let take = tmp_alloc(4 * PLAYER_UNITS) as *mut u32;
    let mut tn = 0;
    for i in 0..cnt {
        let ur = v + V_UNITS + i * U_SIZE;
        if r8(ur + U_OWNER) == ctl && own_selectable(ur) && tn < PLAYER_UNITS && in_category(r16(ur + U_UNIT_DEF_INDEX), &word) {
            *take.add(tn) = r16(ur + U_ID);
            tn += 1;
        }
    }
    if !shift {
        // each other leaves the selection: the selection is cleared (4.7, "Clear the selection")
        clear_selection();
    }
    for i in 0..tn {
        sel_add(*take.add(i));
    }
    back_to_default();
    if sel_count() > 0 {
        side::selection_changed();
    }
}

#[inline(never)]
unsafe fn self_destruct() {
    let v = g().view;
    let cnt = r32(v + V_UNIT_COUNT) as usize;
    let mut any = false;
    for i in 0..cnt {
        let ur = v + V_UNITS + i * U_SIZE;
        let id = r16(ur + U_ID);
        if !sel_has(id) {
            continue;
        }
        // the orders of both lists (the self-destruct order of a unit is in its second list: `ViewUnitMore.firstOrder2`)
        let um = v + V_UNITS_MORE + i * UM_SIZE;
        let lists = [
            (r32(ur + U_FIRST_ORDER) as usize, r32(ur + U_ORDER_COUNT) as usize),
            (r32(um + UM_FIRST_ORDER2) as usize, r32(um + UM_ORDER_COUNT2) as usize),
        ];
        let mut has = false;
        for (fo, oc) in lists {
            for k in 0..oc.min(4096) {
                if fo + k < r32(v + V_ORDER_COUNT) as usize && r8(v + V_ORDERS + (fo + k) * O_SIZE + O_KIND) == 38 {
                    has = true;
                }
            }
        }
        if has {
            send::orders_cancel(id, 38);
            any = true;
        }
    }
    if !any {
        let target = hover_unit();
        send::group_command(send::ORDERS_GROUP_COMMAND, 0, 38, u().pass_shift, target, None, 0, 0);
    }
}

#[inline(never)]
unsafe fn debug_key(code: u32) {
    let v = g().view;
    if code == b']' as u32 {
        if let Some(h) = hover_unit() {
            if row(h) != 0 {
                send::header(send::UNITS_FORGET_ATTACKER, Some(h));
            }
        }
    } else if code == b'=' as u32 {
        for p in 0..10usize {
            let r = v + V_PLAYERS + p * P_SIZE;
            let ty = r8(r + P_TYPE);
            if r8(r + P_ACTIVE) != 0 && (1..=3).contains(&ty) {
                send::set_store(p as i32, 0, rf32(r + P_ENERGY_CAPACITY));
                send::set_store(p as i32, 1, rf32(r + P_METAL_CAPACITY));
            }
        }
    }
}

/// Handles one pending code in step 4 (4.7, "The game keys").
#[inline(never)]
pub unsafe fn handle_code(code: u32) {
    let s = u();
    let v = g().view;
    if v == 0 {
        return;
    }
    let in_debug = debug_mode();
    match code {
        27 => {
            if s.omode != 1 {
                back_to_default();
            } else {
                clear_selection();
                crate::gui::pop_to_main();
                s.focus_unit = -1;
            }
        }
        197..=205 => make_group(code as i32 - 196),
        49..=57 => {
            // the swapped digits option (`+switchalt`, interface 4.7): Alt+digit recalls the group, or the plain digit when it is on
            if (s.alt != 0) != crate::SWITCHALT {
                recall_group(code as i32 - 48);
            } else {
                side::page_key(code);
            }
        }
        210..=213 | 230..=233 => {
            play(b"SelectSquad");
            e::handle_code(code);
        }
        33 | 35 | 42 | 96 | 126 => {
            a::key(true, code, false);
        }
        44 | 46 => side::page_key(code),
        248 => dlg::key_pause(),
        226 | 227 => {
            if s.shift == 0 {
                if code == 227 {
                    dlg::open_options();
                } else {
                    crate::uinfo::key();
                }
            }
        }
        9 => {
            if dlg::game_type() == 3 {
                dlg::key_tab();
            } else if s.shift == 0 {
                dlg::open_options();
            }
        }
        228 => {
            a::key(false, 0x72, false);
        }
        237 => {
            a::key(false, 0x7b, false);
        }
        229 => s.score_option ^= 1,
        236 => {
            if s.debug_keys != 0 {
                a::key(false, 122, false);
            }
        }
        215 | 92 => {}
        170 => {
            let ctl = r8(v + V_CONTROLLER);
            let cnt = r32(v + V_UNIT_COUNT) as usize;
            for i in 0..cnt {
                let ur = v + V_UNITS + i * U_SIZE;
                if r8(ur + U_OWNER) == ctl && own_selectable(ur) {
                    sel_add(r16(ur + U_ID));
                }
            }
            back_to_default();
            if sel_count() > 0 {
                side::selection_changed();
            }
        }
        171 | 174..=187 | 189..=194 => select_category((code - 105) as u8),
        172 => {
            select_category(b'C');
            e::handle_code(172);
        }
        195 => {
            let ctl = r8(v + V_CONTROLLER);
            let cnt = r32(v + V_UNIT_COUNT) as usize;
            // the types of the selection, one bit for each definition index
            let m0 = tmp_mark();
            let types = tmp_alloc(8192);
            zero(types, 8192);
            for i in 0..sel_count() {
                let ur = row(sel_at(i));
                if ur != 0 {
                    let d = r16(ur + U_UNIT_DEF_INDEX) as usize;
                    w8(types + d / 8, r8(types + d / 8) | (1 << (d % 8)));
                }
            }
            for i in 0..cnt {
                let ur = v + V_UNITS + i * U_SIZE;
                if r8(ur + U_OWNER) == ctl && own_selectable(ur) && { let d = r16(ur + U_UNIT_DEF_INDEX) as usize; r8(types + d / 8) & (1 << (d % 8)) != 0 } {
                    sel_add(r16(ur + U_ID));
                }
            }
            tmp_release(m0);
            back_to_default();
            if sel_count() > 0 {
                side::selection_changed();
            }
        }
        173 => self_destruct(),
        104 => dlg::key_h(),
        110 | 116 | 84 => e::handle_code(code),
        188 => {
            clear_selection();
            e::marks_clear();
            let ctl = r8(v + V_CONTROLLER);
            let av = a::st();
            let mut any = false;
            for i in 0..av.vis_n as usize {
                let ur = row(av.vis[i] as u32);
                if ur != 0 && r8(ur + U_OWNER) == ctl && own_selectable(ur) {
                    sel_add(r16(ur + U_ID));
                    any = true;
                }
            }
            if any {
                back_to_default();
                side::selection_changed();
            }
        }
        13 => dlg::key_enter(),
        45 | 95 | 43 | 61 => {
            a::key(true, code, false);
        }
        _ => {}
    }
    if in_debug {
        match code {
            105 | 109 => {
                a::key(true, code, false);
            }
            93 | 61 => debug_key(code),
            _ => {}
        }
    }
}
