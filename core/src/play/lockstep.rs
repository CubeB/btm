//! Lockstep for a multiplayer match (docs/multiplayer-plan.md): the sync hash two peers would compare.
//!
//! Milestone 0 of the plan found that the logic reads the viewed player's state (section 8.1), so two peers that view different players
//! do not stay in sync. Nothing here is used by a run yet but the study's diagnostics (`syncdiag`).
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use wasmi::AsContextMut;

/// The state hash with the viewer's fields masked: equal on two peers that play the same match as different players.
///
/// The fields are put to fixed values in place, the judged hash is computed unchanged, and the fields are put back, so no judged output
/// is affected and the walk of the hash stays the one the gate judges.
pub fn sync_hash<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<u64, String> {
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
/// The list is the state of the viewer study (docs/multiplayer-plan.md, section 8.1) and is not final: every field here differs between
/// two runs of one match that differ only in `local_player`. It is a diagnostic mask, used to find what else differs. The unit index of
/// los_radar is deliberately left in the hash: its lists are built from the viewer's bits and the logic reads them, so two peers that
/// differ there are out of sync, and hiding the difference would hide a desync.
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
