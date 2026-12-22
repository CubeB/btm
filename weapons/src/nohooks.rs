//! The plain build's side of hooks.rs: the engine's own answers, inlined, so the call sites are the same lines in both builds.
use crate::*;

#[inline(always)]
pub fn may_act(_u: u32, _w: u32, _wd: u32, _slot: u32, _pos: &V3) -> bool {
    true
}
#[inline(always)]
pub fn damage_amount(_u: u32, _att: u32, _amount: i32, engine: i32, _kind: i32) -> i32 {
    engine
}
#[inline(always)]
pub fn damaged(_u: u32, _att: u32, _amount: i32, _kind: i32) {}
#[inline(always)]
pub fn fired(_u: u32, _w: u32, _wd: u32, _target: u32) {}
#[inline(always)]
pub fn reaches_out_of_water(_u: u32, _w: u32, _wd: u32, _target: u32) -> bool {
    false
}
#[inline(always)]
pub fn leaves_water(_p: u32, _wd: u32) -> bool {
    false
}
#[inline(always)]
pub fn death_weapon(def: u32, select: i32) -> u32 {
    lin(r32(def + if select != 0 { D_SELFD } else { D_EXPLODE }))
}
#[inline(always)]
pub fn damage_level(u: u32, _amount: i32) -> i32 {
    veteran(r16u(u + U_KILLS))
}
#[inline(always)]
pub fn armour_level(u: u32, _amount: i32) -> i32 {
    veteran(r16u(u + U_KILLS))
}
#[inline(always)]
pub fn reload_level(u: u32) -> i32 {
    veteran(r16u(u + U_KILLS))
}
#[inline(always)]
pub fn accuracy_level(u: u32) -> i32 {
    r16u(u + U_KILLS) / 12
}
