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
        let without = base_sync_hash(c)?;
        let h = host(c);
        return Ok(h.mod_region.as_ref().map_or(without, |r| r.sync_hash(&h.mem, without)));
    }
    base_sync_hash(c)
}

/// Whether tick `t` is a sync tick, one a match under a lockstep hook computes its sync hash at: ticks 0 and 1, then every
/// `every` ticks. The tick a match ends at is hashed as well, apart from this.
pub fn is_sync_tick(t: u32, every: u32) -> bool {
    t <= 1 || t % every.max(1) == 0
}

/// The end of a tick (`specs/mods.md`, section 3.5): with a set other than the base set, the digest step when the tick is not a
/// sync tick; nothing with the base set.
pub fn end_of_tick<C: AsContextMut<Data = Host>>(c: &mut C, tick: u32) -> Result<(), String> {
    #[cfg(feature = "mods")]
    {
        let h = host(c);
        if let Some(r) = &h.mod_region {
            r.end_of_tick(&h.mem, tick, h.hash_every);
        }
    }
    let _ = (c, tick);
    Ok(())
}

/// The sync hash without mods.
fn base_sync_hash<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<u64, String> {
    let h = host(c);
    let saved = mask_viewer(h);
    crate::statehash::set_split_classes(true);
    let ctx = crate::statehash::Ctx { mem: h.mem.all(), game: h.game, sim: h.sim, block_base: BLOCK_BASE, block_end: BLOCK_BASE + BLOCK_MAX, load_base: LOAD_BASE };
    let r = crate::statehash::compute_tick(&ctx, h.seed_word(), h.stream_word(0));
    unmask(h, saved);
    r.map(|rows| rows.tick)
}

/// Diagnostic: the standalone hash of each section of the state under the viewer mask, to find which section two peers differ in.
pub fn sync_sections<C: AsContextMut<Data = Host>>(c: &mut C) -> Vec<(String, u64)> {
    let h = host(c);
    let saved = mask_viewer(h);
    crate::statehash::set_split_classes(true);
    let ctx = crate::statehash::Ctx { mem: h.mem.all(), game: h.game, sim: h.sim, block_base: BLOCK_BASE, block_end: BLOCK_BASE + BLOCK_MAX, load_base: LOAD_BASE };
    let r = crate::statehash::sections_standalone(&ctx, h.seed_word(), h.stream_word(0));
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
