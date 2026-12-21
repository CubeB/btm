//! Lockstep for a multiplayer match (docs/multiplayer-implementation.md): the sync hash two peers would compare.
//!
//! The logic of a multiplayer match runs under a viewer that is the same on every machine (`viewer.rs`; section 8.2), and the
//! machine's own player is put back after each tick for the display. The hash is taken then, so it masks what is the machine's own.
//! Nothing here is used by a run yet but the study's diagnostics (`syncdiag`).
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use crate::wasm::AsContextMut;

/// The state hash with the viewer's fields masked: equal on two peers that play the same match as different players.
///
/// The fields are put to fixed values in place, the judged hash is computed unchanged, and the fields are put back, so no judged output
/// is affected and the walk of the hash stays the one the gate judges.
pub fn sync_hash<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<u64, String> {
    #[cfg(feature = "mods")]
    if host(c).mod_region.is_some() {
        let h = host(c);
        let t = h.tick;
        return Ok(match h.mod_sync {
            Some((at, v)) if at == t => v,
            // the step runs from end_of_tick alone, once a tick: running it here could hash an arena out of its turn
            _ => {
                debug_assert!(false, "mods: the sync hash of tick {t} was asked before its sync step");
                h.mod_region.as_ref().map_or(0, |r| r.sync_hash(&h.mem))
            }
        });
    }
    base_sync_hash(c)
}

/// The sync step at the end of every tick (`specs/mods.md`, section 3.5): nothing with the base set.
pub fn end_of_tick<C: AsContextMut<Data = Host>>(c: &mut C, tick: u32) -> Result<(), String> {
    #[cfg(feature = "mods")]
    if host(c).mod_region.is_some() {
        mods_sync_step(c, tick)?;
    }
    let _ = (c, tick);
    Ok(())
}

#[cfg(feature = "mods")]
fn mods_sync_step<C: AsContextMut<Data = Host>>(c: &mut C, tick: u32) -> Result<u64, String> {
    let without = base_sync_hash(c)?;
    let h = host(c);
    let v = h.mod_region.as_ref().map_or(without, |r| r.sync_step(&h.mem, tick, without));
    h.mod_sync = Some((tick, v));
    Ok(v)
}

/// The sync hash without mods.
fn base_sync_hash<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<u64, String> {
    let h = host(c);
    let saved = mask_viewer(h);
    crate::statehash::set_split_classes(true);
    let ctx = crate::statehash::Ctx { mem: h.mem.all(), game: h.game, sim: h.sim, block_base: BLOCK_BASE, block_end: BLOCK_BASE + BLOCK_MAX, load_base: LOAD_BASE };
    let r = crate::statehash::compute_tick(&ctx, h.rng.seed, h.rng.main);
    unmask(h, saved);
    r.map(|rows| rows.tick)
}

/// Diagnostic: the standalone hash of each section of the state under the viewer mask, to find which section two peers differ in.
pub fn sync_sections<C: AsContextMut<Data = Host>>(c: &mut C) -> Vec<(String, u64)> {
    let h = host(c);
    let saved = mask_viewer(h);
    crate::statehash::set_split_classes(true);
    let ctx = crate::statehash::Ctx { mem: h.mem.all(), game: h.game, sim: h.sim, block_base: BLOCK_BASE, block_end: BLOCK_BASE + BLOCK_MAX, load_base: LOAD_BASE };
    let r = crate::statehash::sections_standalone(&ctx, h.rng.seed, h.rng.main);
    unmask(h, saved);
    r
}

fn unmask(h: &Host, saved: Vec<(u32, u8)>) {
    for (a, v) in saved.into_iter().rev() {
        h.mem.w8(a, v);
    }
}

/// `CORE_SYNC_NOMASK=1` (debug aid of the viewer study): the sync hash masks nothing, to see what the mask hides.
fn no_mask() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var_os("CORE_SYNC_NOMASK").is_some())
}

/// Puts each viewer-dependent byte to its masked value and returns what it held.
///
/// The list is what the machine's own player leaves in the state after a tick (docs/multiplayer-implementation.md, section 8.4): who is local and
/// viewed, the display's timer, and the viewed player's radar, sonar and jammed bits of each unit. Everything else is hashed, the unit
/// index of los_radar included.
fn mask_viewer(h: &Host) -> Vec<(u32, u8)> {
    let mut saved = Vec::new();
    if no_mask() {
        return saved;
    }
    let mut put = |a: u32, v: u8| {
        let old = h.mem.r8(a);
        if old != v {
            saved.push((a, old));
            h.mem.w8(a, v);
        }
    };
    // who plays and who is looked at
    put(h.game + L::Game::localPlayer, 0);
    put(h.game + L::Game::playerIndex, 0);
    for i in 0..10u32 {
        let p = h.game + L::Game::players + L::Player::SIZE * i;
        // the engine's write of engine-play.md 4.4, made to the viewed player's record alone
        for k in 0..4 {
            put(p + L::Player::displayTimer + k, 0);
        }
    }
    // bits 8, 9 and 10 of a unit's flags: on the viewed player's radar, on its sonar, jammed for it (los_radar.md, UpdateSensorRadarAndCloak)
    let units = h.blk(h.g32(L::Game::units));
    if units != 0 {
        let pool = h.g16(L::Game::poolCount) as u32;
        for k in 0..pool {
            let a = units + k * L::Unit::SIZE + L::Unit::flags + 1;
            let v = h.mem.r8(a);
            put(a, v & !0x07);
        }
    }
    saved
}
