//! The hooks orders raises (specs/hooks.md, section 4.9; specs/orders.md, "The hooks"). The plain build has the engine's own
//! answers, so the call sites are the same in both builds.
use crate::mem::*;

#[cfg(feature = "mods")]
mod raise {
    use super::*;
    use core::ptr::read_volatile;

    #[link(wasm_import_module = "hooks")]
    extern "C" {
        #[link_name = "Raise"]
        fn hooks_raise(hook: i32, args: u32, count: i32, answers: u32) -> i32;
    }

    // Exported for the manifest; nothing reads it.
    #[no_mangle]
    pub static mut g_modRegion: u32 = 0;
    #[no_mangle]
    pub static mut g_hookWords: u32 = 0;

    const G_WEAPONS: u32 = 11507;
    const WEAPON_SIZE: u32 = 277;

    /// The test of specs/hooks.md, section 4.1: the hook-active word, then the subject's bit of the interest bitset.
    fn wanted(hook: u32, subject: i32, range: u32) -> bool {
        let words = unsafe { read_volatile(&raw const g_hookWords) };
        if r32(words + 4 * hook) == 0 {
            return false;
        }
        if subject < 0 || subject as u32 >= range {
            return true;
        }
        let bits = r32(words + 4 * (r32(words) + hook));
        r8(bits + subject as u32 / 8) >> (subject as u32 % 8) & 1 != 0
    }

    /// Raises a hook of one item and gives its answer word as `Raise` wrote it back.
    fn ask<const N: usize>(hook: u32, args: [i32; N], engine: i32) -> i32 {
        let mut answer = [engine];
        unsafe {
            hooks_raise(hook as i32, args.as_ptr() as u32, 1, answer.as_mut_ptr() as u32);
            read_volatile(&answer[0])
        }
    }

    fn number(u: u32) -> i32 {
        (off(u).wrapping_sub(r32(game() + G_UNITS)) as i32) / UNIT_SIZE as i32
    }

    fn weapon_id(u: u32, w: u32) -> i32 {
        (lin(u_weapon_def(u, w)).wrapping_sub(game() + G_WEAPONS) / WEAPON_SIZE) as i32
    }

    pub fn reaches_out_of_water(u: u32, w: u32, target: u32) -> bool {
        if u_weapon_flags(u, w) & 0x2 == 0 {
            return false;
        }
        let id = weapon_id(u, w);
        wanted(7, id, 256) && ask(7, [number(u), w as i32, id, number(target)], 2) != 0
    }

    pub fn can_target(u: u32, w: u32, target: u32) -> bool {
        if u_weapon_flags(u, w) & 0x2 == 0 {
            return true;
        }
        let id = weapon_id(u, w);
        !wanted(1, id, 256) || ask(1, [number(u), w as i32, id, number(target)], 1) != 0
    }

    pub fn holds_weapons(u: u32, kind: u32) -> bool {
        let ty = r16(u + U_DEF_INDEX) as i32;
        !wanted(18, ty, 65536) || ask(18, [number(u), kind as i32, ty], 1) != 0
    }

    pub fn level(u: u32, use_: i32, engine: i32) -> i32 {
        let ty = r16(u + U_DEF_INDEX) as i32;
        if !wanted(9, ty, 65536) {
            return engine;
        }
        ask(9, [number(u), use_, ty], engine).clamp(0, 1000)
    }
}

/// Whether slot `w` may take `target`, which the engine chose (`CanTarget`).
#[inline(always)]
pub fn can_target(_u: u32, _w: u32, _target: u32) -> bool {
    #[cfg(feature = "mods")]
    return raise::can_target(_u, _w, _target);
    #[cfg(not(feature = "mods"))]
    true
}

/// Whether the unit may give itself an attack order against `target`: `CanTarget` of the first slot with a weapon, which
/// targeting's ChooseWeapon gives the order.
#[inline(always)]
pub fn can_attack(_u: u32, _target: u32) -> bool {
    #[cfg(feature = "mods")]
    return match (0..3).find(|w| u_weapon_flags(_u, *w) & 0x2 != 0) {
        Some(w) => raise::can_target(_u, w, _target),
        None => true,
    };
    #[cfg(not(feature = "mods"))]
    true
}

/// Whether slot `w`'s water weapon may be ordered at a target above the water (`CanReachOutOfWater`), which the engine refuses a
/// hovering unit.
#[inline(always)]
pub fn reaches_out_of_water(_u: u32, _w: u32, _target: u32) -> bool {
    #[cfg(feature = "mods")]
    return raise::reaches_out_of_water(_u, _w, _target);
    #[cfg(not(feature = "mods"))]
    false
}

/// The claim of an order that works on a unit: all three slots, or with `WeaponSlotsForOrder` refused none, which releases those
/// an earlier order held.
#[inline(always)]
pub fn claim_for_work(r: &crate::ord::Run) {
    #[cfg(feature = "mods")]
    if !raise::holds_weapons(r.u, crate::gettype::canon(r8(r.o + O_KIND))) {
        crate::api::release_w(r.u, 3);
        return;
    }
    crate::api::claim(r.u, 3);
}

/// The veteran level a unit being captured resists with.
#[inline(always)]
pub fn capture_level(v: u32) -> i32 {
    let engine = r16(v + U_KILL_COUNT) as i32 / 5;
    #[cfg(feature = "mods")]
    return raise::level(v, 5, engine);
    #[cfg(not(feature = "mods"))]
    engine
}

/// The experience factor of the reclaim pulse: one more than the unit's veteran level.
#[inline(always)]
pub fn reclaim_factor(u: u32) -> i32 {
    let kc = r16(u + U_KILL_COUNT) as i32;
    #[cfg(feature = "mods")]
    return raise::level(u, 6, kc / 5) + 1;
    #[cfg(not(feature = "mods"))]
    {
        (kc + 5) / 5
    }
}
