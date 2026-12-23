//! The commands the interface sends (interface spec 2, "What a call carries"; docs/commands.md section 8): each is one `Send` of a
//! payload struct whose first word is the kind. Every field not set is 0.

use crate::mem::*;
use crate::{commands, ui};

pub const AI_SET_SQUAD: i32 = 226;
pub const LOS_RADAR_SHARE_MAP: i32 = 136;
pub const ORDERS_CANCEL: i32 = 296;
pub const ORDERS_QUEUE_BUILD: i32 = 289;
pub const ORDERS_GROUP_COMMAND: i32 = 297;
pub const ORDERS_GROUP_BUILD: i32 = 298;
pub const PLAYERS_GIVE_UNIT: i32 = 192;
pub const PLAYERS_TRANSFER: i32 = 196;
pub const PLAYERS_SET_STORE: i32 = 197;
pub const PLAYERS_LEAVE_GAME: i32 = 202;
pub const PLAYERS_COMPACT_RANKS: i32 = 205;
pub const PLAYERS_SET_WATCHING: i32 = 206;
pub const UNITS_FORGET_ATTACKER: i32 = 398;

// The order types (`MissionTypeFromName`, the order type table of specs/orders.md).
pub const T_ACTIVATE: i32 = 1;
pub const T_CLOAK_OFF: i32 = 15;
pub const T_CLOAK_ON: i32 = 16;
pub const T_DEACTIVATE: i32 = 17;
pub const T_STANDING_FIREORDER: i32 = 43;
pub const T_STANDING_MOVEORDER: i32 = 44;
pub const T_STOP: i32 = 45;

/// The ref of unit `i` (`docs/commands.md`, section 2): `3315584 + 280 * i`; 0 for no unit.
pub fn unit_ref(i: u32) -> u32 {
    3315584 + 280 * i
}

unsafe fn zbuf(n: usize) -> usize {
    let a = tmp_alloc(n);
    zero(a, n);
    a
}

unsafe fn go(a: usize, n: usize) {
    commands::Send(a as i32, n as i32);
}

/// The units one `OrdersGroupCommand` can name: a bit for each slot from its first unit on.
const SET: usize = 512;

/// An `OrdersGroupCommand` (112 bytes) for the selection, its set starting at the first unit slot of the controller's range. A selected
/// unit past that set (a unit limit above 500) is named by a further command, whose set starts `SET` slots later, and so on: one command
/// for each set that holds a selected unit, and the first set's when none does.
pub unsafe fn group_command(kind: i32, mode: i32, ty: i32, queue: i32, target: Option<u32>, pos: Option<[i32; 3]>, p0: i32, p1: i32) {
    let first = first_slot();
    let sets = PLAYER_UNITS.div_ceil(SET);
    let bits = zbuf(sets * SET / 8);
    let mut held = 0u32;
    for i in 0..ui::sel_count() {
        let k = ui::sel_at(i) as i32 - first as i32;
        if (0..(sets * SET) as i32).contains(&k) {
            let w = bits + (k as usize / 32) * 4;
            w32(w, r32(w) | (1 << (k % 32)));
            held |= 1 << (k as usize / SET);
        }
    }
    for q in 0..sets {
        if held & (1 << q) == 0 && !(q == 0 && held == 0) {
            continue;
        }
        let b = zbuf(112);
        wi32(b, kind);
        w32(b + 4, unit_ref(first + (q * SET) as u32));
        wi32(b + 8, mode);
        wi32(b + 12, ty);
        wi32(b + 16, queue);
        if let Some(t) = target {
            w32(b + 20, unit_ref(t));
        }
        if let Some(p) = pos {
            wi32(b + 24, 1);
            wi32(b + 28, p[0]);
            wi32(b + 32, p[1]);
            wi32(b + 36, p[2]);
        }
        wi32(b + 40, p0);
        wi32(b + 44, p1);
        copy(b + 48, bits + q * SET / 8, SET / 8);
        go(b, 112);
    }
}

/// The first slot of the controller's range of the unit array.
pub unsafe fn first_slot() -> u32 {
    let v = g().view;
    if v == 0 {
        return 0;
    }
    let c = r8(v + crate::view::V_CONTROLLER) as usize;
    r16(v + crate::view::V_PLAYERS + c.min(9) * crate::view::P_SIZE + crate::view::P_FIRST_UNIT)
}

pub unsafe fn set_squad(unit: u32, squad: i32) {
    let b = zbuf(12);
    wi32(b, AI_SET_SQUAD);
    w32(b + 4, unit_ref(unit));
    wi32(b + 8, squad);
    go(b, 12);
}

pub unsafe fn orders_cancel(unit: u32, ty: i32) {
    let b = zbuf(12);
    wi32(b, ORDERS_CANCEL);
    w32(b + 4, unit_ref(unit));
    wi32(b + 8, ty);
    go(b, 12);
}

pub unsafe fn queue_build(unit: u32, count: i32, name: &[u8]) {
    let b = zbuf(44);
    wi32(b, ORDERS_QUEUE_BUILD);
    w32(b + 4, unit_ref(unit));
    wi32(b + 8, count);
    for (i, &c) in name.iter().take(31).enumerate() {
        w8(b + 12 + i, c as u32);
    }
    go(b, 44);
}

/// A header-only payload (8 bytes): `PLAYERS_COMPACT_RANKS`, `PLAYERS_LEAVE_GAME`, `UNITS_FORGET_ATTACKER` (with a unit).
pub unsafe fn header(kind: i32, unit: Option<u32>) {
    let b = zbuf(8);
    wi32(b, kind);
    if let Some(u) = unit {
        w32(b + 4, unit_ref(u));
    }
    go(b, 8);
}

pub unsafe fn set_store(player: i32, resource: i32, amount: f32) {
    let b = zbuf(24);
    wi32(b, PLAYERS_SET_STORE);
    wi32(b + 8, player);
    wi32(b + 12, resource);
    w32(b + 20, amount.to_bits());
    go(b, 24);
}

pub unsafe fn transfer(from: i32, to: i32, resource: i32, amount: f32, announce: i32) {
    let b = zbuf(28);
    wi32(b, PLAYERS_TRANSFER);
    wi32(b + 8, from);
    wi32(b + 12, to);
    wi32(b + 16, resource);
    w32(b + 20, amount.to_bits());
    wi32(b + 24, announce);
    go(b, 28);
}

pub unsafe fn give_unit(unit: u32, player: i32) {
    let b = zbuf(48);
    wi32(b, PLAYERS_GIVE_UNIT);
    w32(b + 4, unit_ref(unit));
    wi32(b + 8, player);
    go(b, 48);
}

pub unsafe fn share_map(from: i32, to: i32) {
    let b = zbuf(12);
    wi32(b, LOS_RADAR_SHARE_MAP);
    wi32(b + 4, from);
    wi32(b + 8, to);
    go(b, 12);
}

/// `PlayersSetWatching` (16 bytes): the control dialog's Watching button (frontend spec 4.G.4.2).
pub unsafe fn set_watching(player: i32, watching: i32) {
    let b = zbuf(16);
    wi32(b, PLAYERS_SET_WATCHING);
    wi32(b + 8, player);
    wi32(b + 12, watching);
    go(b, 16);
}
