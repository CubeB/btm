//! The commands the presentation module sends (`CommandCalls.Send`): their unit refs and their delivery (engine-play.md 4.9).
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use super::unit_refs_gen::UNIT_REF_FIELDS;
use crate::wasm::AsContextMut;

/// The ref a module writes for a unit: `3315584 + 280 * id` (docs/commands.md, "A unit ref written by a presentation module").
pub const REF_OFFSET: u32 = 3315584;
pub const REF_STRIDE: u32 = 280;

/// Turns the unit refs of a payload into the units' block offsets.
pub fn translate(h: &Host, kind: u32, bytes: &mut [u8]) {
    let units = h.g32(L::Game::units);
    for (k, off) in UNIT_REF_FIELDS {
        if *k != kind || off + 4 > bytes.len() {
            continue;
        }
        let v = u32::from_le_bytes([bytes[*off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
        if v != 0 {
            let t = v.wrapping_sub(REF_OFFSET).wrapping_add(units);
            bytes[*off..off + 4].copy_from_slice(&t.to_le_bytes());
        }
    }
}

/// Publishes a command of the module at once to the engine's bus (no tick is running).
pub fn deliver<C: AsContextMut<Data = Host>>(c: &mut C, payload: &[u8]) -> Result<(), crate::wasm::Error> {
    if payload.len() < 4 {
        return Ok(());
    }
    let kind = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
    let mut b = payload.to_vec();
    translate(host(c), kind, &mut b);
    publish(c, Module::Engine, &b)
}
