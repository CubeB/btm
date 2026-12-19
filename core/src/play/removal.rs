//! The removal of a match that ends (engine-play.md 4.8, item 2).
use super::events_digest::Digest;
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use super::tick::drain;
use crate::wasm::AsContextMut;

/// Clears the game-in-progress bit, kills every live unit with kill kind 8 in unit-table order, and drains the sim events once.
pub fn remove_match<C: AsContextMut<Data = Host>>(c: &mut C, digest: &mut Digest) -> Result<(), String> {
    let h = host(c);
    let f = h.g16(L::Game::netGameFlags);
    h.gw16(L::Game::netGameFlags, f & !4);
    let ub = h.blk(h.g32(L::Game::units));
    let n = h.g16(L::Game::poolCount) as u32;
    for i in 1..n {
        let u = ub + 280 * i;
        let h = host(c);
        if h.mem.r16(u + L::Unit::unitDefIndex) == 0 || h.mem.r32(u + L::Unit::flags) & 0x1000_0000 == 0 {
            continue;
        }
        call_void(c, Module::Units, "KillUnit", &[u as i32, 8]).map_err(|e| host(c).fatal.clone().unwrap_or_else(|| e.to_string()))?;
    }
    drain(c, digest, "outside");
    Ok(())
}
