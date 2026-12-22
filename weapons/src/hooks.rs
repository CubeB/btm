//! The hooks weapons raises (specs/hooks.md, section 4.9; specs/weapons.md, "The hooks").
use crate::*;

#[link(wasm_import_module = "hooks")]
extern "C" {
    #[link_name = "Raise"]
    fn hooks_raise(hook: i32, args: u32, count: i32, answers: u32) -> i32;
}

#[no_mangle]
pub static mut g_hookWords: u32 = 0;

const U_DEFIDX: u32 = 166;
const U_LIST: u32 = 92;
const O_KIND: u32 = 4;
const O_TARGET: u32 = 22;
const O_TICKS: u32 = 54;
const ATTACK_CHASE: i32 = 6;
const CAN_TARGET: u32 = 1;
const CAN_FIRE: u32 = 6;
const CAN_REACH_OUT_OF_WATER: u32 = 7;
const PROJECTILE_LEAVES_WATER: u32 = 8;
const VETERANCY_LEVEL: u32 = 9;
const UNIT_DAMAGED: u32 = 15;
const DAMAGE_AMOUNT: u32 = 16;
const WEAPON_FIRED: u32 = 17;

/// The test of specs/hooks.md, section 4.1: the hook-active word, then the subject's bit of the interest bitset.
fn wanted(hook: u32, subject: i32, range: u32) -> bool {
    // The mod region lies past MEM_LIMIT, where the crate's checked readers give 0.
    let word = |a: u32| unsafe { read_unaligned(a as *const u32) };
    let words = unsafe { read_volatile(&raw const g_hookWords) };
    if word(words + 4 * hook) == 0 {
        return false;
    }
    if subject < 0 || subject as u32 >= range {
        return true;
    }
    let bits = word(words + 4 * (word(words) + hook));
    let byte = unsafe { read_unaligned((bits + subject as u32 / 8) as *const u8) };
    byte >> (subject as u32 % 8) & 1 != 0
}

/// Raises a hook of one item and gives its answer word as `Raise` wrote it back.
fn ask<const N: usize>(hook: u32, args: [i32; N], engine: i32) -> i32 {
    let mut answer = [engine];
    unsafe {
        hooks_raise(hook as i32, args.as_ptr() as u32, 1, answer.as_mut_ptr() as u32);
        read_volatile(&answer[0])
    }
}

/// A unit's number, -1 for none.
fn number(u: u32) -> i32 {
    if u == 0 { -1 } else { (u.wrapping_sub(units_base()) as i32) / U_SIZE as i32 }
}

/// Whether slot `w`, ready to fire, keeps its target (`CanTarget`, for a slot no order holds) and may act (`CanFire`).
pub fn may_act(u: u32, w: u32, wd: u32, slot: u32, pos: &V3) -> bool {
    if r16u(slot + SL_RELOAD) != 0 {
        return true;
    }
    let id = weapon_index(wd);
    let chase = r8(slot + SL_FLAGS) & 0x10 != 0 && wanted(CAN_TARGET, id, 256);
    let fire = wanted(CAN_FIRE, id, 256);
    if !chase && !fire {
        return true;
    }
    let target = unsafe { tg_target_unit(u, w as i32) };
    let t = number(target);
    if chase && t >= 0 && !ordered(u, w, target) && ask(CAN_TARGET, [number(u), w as i32, id, t], 1) == 0 {
        w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) & !1);
        emit_words([E_CLEAR, boff(u), w as i32]);
        return false;
    }
    if fire && ask(CAN_FIRE, [number(u), w as i32, id, t], 1) == 0 {
        w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) & !1);
        // an attack order waits for this to follow its target
        if reach_pos(u, u + U_POS, pos.as_ptr() as u32, w) == 0 {
            emit_words([E_OUT_OF_REACH, boff(u)]);
        }
        return false;
    }
    true
}

/// Raises an Event hook.
fn tell<const N: usize>(hook: u32, args: [i32; N]) {
    unsafe { hooks_raise(hook as i32, args.as_ptr() as u32, 1, 0) };
}

/// The damage `u` takes, after its armour. As with the armour's level, an amount of 30000 or more isn't asked about.
pub fn damage_amount(u: u32, att: u32, amount: i32, engine: i32, kind: i32) -> i32 {
    let ty = r16u(u + U_DEFIDX);
    let f = ru32(u + U_FLAGS);
    if amount >= 30000 || f & UF_ALIVE == 0 || f & UF_KILL_PENDING != 0 || !wanted(DAMAGE_AMOUNT, ty, 65536) {
        return engine;
    }
    let got = ask(DAMAGE_AMOUNT, [number(u), ty, number(att), kind], engine);
    if got == engine { engine } else { got.clamp(0, 29999) }
}

pub fn damaged(u: u32, att: u32, amount: i32, kind: i32) {
    let ty = r16u(u + U_DEFIDX);
    if wanted(UNIT_DAMAGED, ty, 65536) {
        tell(UNIT_DAMAGED, [number(u), ty, amount, number(att), kind]);
    }
}

pub fn fired(u: u32, w: u32, wd: u32, target: u32) {
    let id = weapon_index(wd);
    if wanted(WEAPON_FIRED, id, 256) {
        tell(WEAPON_FIRED, [number(u), w as i32, id, number(target)]);
    }
}

/// Whether the unit's current order aims slot `w` at the target: Attack_Chase leaves slot 1 released even when it is the one it aims.
fn ordered(u: u32, w: u32, target: u32) -> bool {
    let o = lin(r32(u + U_LIST));
    o != 0 && r8(o + O_KIND) == ATTACK_CHASE && ru32(o + O_TICKS) == w && lin(r32(o + O_TARGET)) == target
}

/// Whether a water weapon reaches a target above the water, which the engine refuses.
pub fn reaches_out_of_water(u: u32, w: u32, wd: u32, target: u32) -> bool {
    let id = weapon_index(wd);
    wanted(CAN_REACH_OUT_OF_WATER, id, 256) && ask(CAN_REACH_OUT_OF_WATER, [number(u), w as i32, id, number(target)], 2) != 0
}

/// Whether a water weapon's projectile keeps its propulsion above the water, where the engine lets it fall.
pub fn leaves_water(p: u32, wd: u32) -> bool {
    let id = weapon_index(wd);
    wanted(PROJECTILE_LEAVES_WATER, id, 256) && ask(PROJECTILE_LEAVES_WATER, [number(lin(r32(p + P_ATTACKER))), id, number(lin(r32(p + P_TARGET_UNIT)))], 2) != 0
}

/// The weapon a dying unit sets off (specs/weapons.md, DETONATE): from 2 on, `select` is a weapon's ID plus 2.
pub fn death_weapon(def: u32, select: i32) -> u32 {
    if (2..258).contains(&select) {
        return weapons_base() + (select - 2) as u32 * W_SIZE;
    }
    lin(r32(def + if select != 0 { D_SELFD } else { D_EXPLODE }))
}

/// The unit's veteran level for `use_`, within 0 to `max`.
fn level(u: u32, use_: i32, engine: i32, max: i32) -> i32 {
    let ty = r16u(u + U_DEFIDX);
    if !wanted(VETERANCY_LEVEL, ty, 65536) {
        return engine;
    }
    ask(VETERANCY_LEVEL, [number(u), use_, ty], engine).clamp(0, max)
}

/// The level is held to a damage that stays below 30000 when the game's option doubles it: a larger one skips the armour, and one
/// past 32767 wraps the health.
pub fn damage_level(u: u32, amount: i32) -> i32 {
    let engine = veteran(r16u(u + U_KILLS));
    let most = if amount > 0 { (14_999 * 100 / amount - 100) / 6 } else { 1000 };
    level(u, 0, engine, 1000).min(most.max(engine))
}
/// A damage of 30000 or more is a death the engine orders, which no level may weaken further.
pub fn armour_level(u: u32, amount: i32) -> i32 {
    let k = veteran(r16u(u + U_KILLS));
    if amount < 30000 { level(u, 1, k, 25) } else { k }
}
pub fn reload_level(u: u32) -> i32 {
    level(u, 2, veteran(r16u(u + U_KILLS)), 16)
}
pub fn accuracy_level(u: u32) -> i32 {
    level(u, 3, r16u(u + U_KILLS) / 12, 65535)
}
