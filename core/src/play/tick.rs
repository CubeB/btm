//! The tick (engine-play.md 4.4) and the end test (4.5).
use super::events_digest::{Digest, Rec};
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use super::scenario::Scenario;
use wasmi::AsContextMut;

/// Hands the sim events recorded since the last drain to the digest and empties the radar arena.
pub fn drain<C: AsContextMut<Data = Host>>(c: &mut C, digest: &mut Digest, phase: &str) {
    let h = host(c);
    let recs: Vec<Rec> = h.queue.pending().iter().map(|r| Rec { tick: r.tick, kind: r.kind, flags: r.flags, args: r.args }).collect();
    if h.queue.dropped != 0 {
        digest.add_dropped(h.tick, phase, h.queue.dropped);
    }
    if h.collect {
        let pend = h.queue.pending();
        for r in pend {
            let bytes = if r.kind == 34 || r.kind == 35 { radar_bytes(h.mem, h.arena_base + r.args[0], r.kind) } else { Vec::new() };
            h.collected.push((r, bytes));
        }
    }
    if !recs.is_empty() {
        let mem = h.mem;
        let base = h.arena_base;
        digest.add(&recs, phase, &|off, kind| {
            // a radar snapshot: the 8-byte header then units and projectiles (kind 34), or the 12-byte header then a byte for each cell (35)
            let a = base + off;
            let n = match kind {
                34 => {
                    let (nu, np) = (mem.r16(a + 4) as u32, mem.r16(a + 6) as u32);
                    8 + nu * 12 + np * 8
                }
                _ => {
                    let w = mem.r16(a + 4) as u32;
                    let hh = mem.r16(a + 6) as u32;
                    12 + w * hh
                }
            };
            mem.read(a, n as usize)
        });
    }
    h.queue.head = h.queue.tail;
    h.arena_top = 0;
}

fn radar_bytes(mem: super::mem::Mem, a: u32, kind: u16) -> Vec<u8> {
    let n = match kind {
        34 => 8 + mem.r16(a + 4) as u32 * 12 + mem.r16(a + 6) as u32 * 8,
        _ => 12 + mem.r16(a + 4) as u32 * mem.r16(a + 6) as u32,
    };
    mem.read(a, n as usize)
}

pub struct Ticker<'a> {
    pub sc: &'a Scenario,
    pub game_type: u32,
}

/// The players phase etc.: `before the step` work of 4.4 item 2 that is not a scripted line.
pub fn before_step<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, game_type: u32, tick: u32) {
    let h = host(c);
    if game_type == 3 {
        for i in 0..10u32 {
            h.mem.w8(h.game + L::Game::players + L::Player::SIZE * i + L::Player::progress, 100);
        }
    }
    if tick == 1 {
        for i in 0..10usize {
            let k = &sc.slots[i];
            let p = h.game + L::Game::players + L::Player::SIZE * i as u32;
            if let Some(v) = k.metal_storage {
                h.mem.wf32(p + L::Player::metalCapacity, v as f32);
            }
            if let Some(v) = k.energy_storage {
                h.mem.wf32(p + L::Player::energyCapacity, v as f32);
            }
            if let Some(v) = k.share_metal {
                h.mem.wf32(p + L::Player::shareMetal, v as f32);
                let f = h.mem.r16(p + L::Player::flags);
                let _ = f;
            }
            if let Some(v) = k.share_energy {
                h.mem.wf32(p + L::Player::shareEnergy, v as f32);
            }
        }
        if sc.debug_keys {
            let f = h.g16(L::Game::uiOptionFlags);
            h.gw16(L::Game::uiOptionFlags, f | 2);
        }
    }
}

/// The logic of one tick: the phases of docs/schedule.md "The tick", in a test-mode run.
pub fn logic<C: AsContextMut<Data = Host>>(c: &mut C, digest: &mut Digest) -> Result<(), wasmi::Error> {
    host(c).in_tick = true;
    // 1 units
    call_void(c, Module::Units, "UpdateAllUnits", &[])?;
    deliver_all(c)?;
    // 2 projectiles
    drain(c, digest, "projectiles");
    deliver_inbox(c, Module::Weapons)?;
    call_void(c, Module::Weapons, "UpdateProjectiles", &[])?;
    deliver_all(c)?;
    // 3 explosions
    drain(c, digest, "explosions");
    deliver_inbox(c, Module::Weapons)?;
    call_void(c, Module::Weapons, "UpdateExplosions", &[])?;
    deliver_all(c)?;
    // 4 players
    drain(c, digest, "players");
    call_void(c, Module::Players, "UpdatePlayers", &[])?;
    deliver_all(c)?;
    // 5 features
    drain(c, digest, "features");
    call_void(c, Module::Features, "UpdateFeatures", &[])?;
    deliver_all(c)?;
    // 6 wind
    drain(c, digest, "wind");
    deliver_inbox(c, Module::WindMeteors)?;
    call_void(c, Module::WindMeteors, "UpdateWind", &[0])?;
    deliver_all(c)?;
    // 7 meteors
    drain(c, digest, "meteors");
    deliver_inbox(c, Module::WindMeteors)?;
    call_void(c, Module::WindMeteors, "UpdateMeteors", &[])?;
    deliver_all(c)?;
    // the tail
    drain(c, digest, "sharing");
    super::engine_slots::call_engine_slot(c, Module::Players, "UpdateBlink", &[], &mut []).unwrap_or(Ok(()))?;
    // the engine's write: the viewed player's displayTimer
    {
        let h = host(c);
        let pi = h.g8(L::Game::playerIndex) as u32;
        if pi < 10 {
            let a = h.game + L::Game::players + L::Player::SIZE * pi + L::Player::displayTimer;
            let v = h.mem.r32(a) as i32;
            if v < h.tick as i32 {
                h.mem.w32(a, (v.wrapping_add(30)) as u32);
            }
        }
    }
    deliver_inbox(c, Module::LosRadar)?;
    call_void(c, Module::LosRadar, "ExpireEyeballs", &[])?;
    if remote_slots(host(c)) {
        deliver_inbox(c, Module::Economy)?;
        let lp = host(c).g8(L::Game::localPlayer) as i32;
        call_void(c, Module::Economy, "UpdateResourceSharing", &[lp])?;
        deliver_all(c)?;
    }
    deliver_all(c)?;
    deliver_all(c)?;
    host(c).in_tick = false;
    Ok(())
}

fn remote_slots(h: &Host) -> bool {
    (0..10u32).any(|i| h.mem.r8(h.game + L::Game::players + L::Player::SIZE * i + L::Player::type_) == 3)
}

/// The end test of 4.5.
pub fn match_over(h: &Host) -> bool {
    h.g16(L::Game::endGameFlags) & 4 != 0 || h.g8(L::Game::endGameVictory) != 0
}
