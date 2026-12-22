//! The hooks of catalogue 1.1 raised by the base modules' mods builds, answered by Lua handlers (`specs/hooks.md`, section 4.9).
use super::hooks_test::{machine, units};
use super::lua_test::{lua_mod, set_of};
use super::machine_test::ONE_AT_A_TIME;
use super::store::TestStore;
use crate::play::layout_gen as L;
use crate::play::machine::{call_i, Machine};
use crate::play::routes::Module;

const WATER: u32 = 1 << 16;

/// Unit 0's slot 0 gets weapon 5, a water weapon of range 500; the sea is at 50 and unit 1 stands at height *y*.
fn torpedo(m: &mut Machine, y: u32) -> Vec<u32> {
    let us = units(m);
    let h = m.store.data_mut();
    let wd = h.game + L::Game::weapons + 5 * L::WeaponDef::SIZE;
    h.mem.w32(wd + L::WeaponDef::flags, WATER);
    h.mem.w32(wd + L::WeaponDef::range, 500);
    h.mem.w32(us[0] + L::Unit::weapons + 12, h.off(wd));
    h.mem.w8(us[0] + L::Unit::weapons + 27, 0x12);
    h.mem.w8(h.game + L::Game::seaLevel, 50);
    h.mem.w32(us[1] + L::Unit::pos + 4, y << 16);
    us
}

fn reaches(m: &mut Machine, u: u32, t: u32) -> i32 {
    call_i(&mut m.store, Module::Weapons, "WeaponCanReachUnit", &[u as i32, t as i32, 0]).unwrap()
}

#[test]
fn a_yes_lets_a_water_weapon_reach_out_of_the_water_and_no_farther() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("raise-water");
    let yes = r#"Mod.on("CanReachOutOfWater", function(u, slot, weapon, t) return u == 0 and slot == 0 and weapon == 5 and t == 1 end, {subjects = {5}})"#;
    let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Yes", yes, &["CanReachOutOfWater"])]));
    let us = torpedo(&mut m, 80);
    assert_eq!(reaches(&mut m, us[0], us[1]), 1);
    m.store.data().mem.w32(us[1] + L::Unit::pos, 600 << 16);
    assert_eq!(reaches(&mut m, us[0], us[1]), 0, "the range still holds");

    let other = yes.replace("{5}", "{6}");
    let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Other", &other, &["CanReachOutOfWater"])]));
    let us = torpedo(&mut m, 80);
    assert_eq!(reaches(&mut m, us[0], us[1]), 0, "the engine's refusal stands for a weapon no handler hears");
    m.store.data().mem.w32(us[1] + L::Unit::pos + 4, 40 << 16);
    assert_eq!(reaches(&mut m, us[0], us[1]), 1, "a target in the water needs no handler");
}
