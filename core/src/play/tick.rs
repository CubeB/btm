//! The tick (engine-play.md 4.4) and the end test (4.5).
use super::events_digest::{Digest, Rec};
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use super::scenario::Scenario;
use crate::wasm::AsContextMut;

/// Whether `CORE_RNG` and `CORE_EVLOG` are set, asked once: a drain runs eight times a tick.
fn logs() -> (bool, bool) {
    static ON: std::sync::OnceLock<(bool, bool)> = std::sync::OnceLock::new();
    *ON.get_or_init(|| (std::env::var_os("CORE_RNG").is_some(), std::env::var_os("CORE_EVLOG").is_some()))
}

/// Hands the sim events recorded since the last drain to the digest and empties the radar arena.
pub fn drain<C: AsContextMut<Data = Host>>(c: &mut C, digest: &mut Digest, phase: &str) {
    let h = host(c);
    let recs: Vec<Rec> = h.pending().iter().map(|r| Rec { tick: r.tick, kind: r.kind, flags: r.flags, args: r.args }).collect();
    let (rng, evlog) = logs();
    if rng {
        eprintln!("RNG tick {} {} seed {:#x} main {:#x} load {:#x}", h.tick, phase, h.seed_word(), h.stream_word(0), h.stream_word(1));
    }
    if evlog {
        for r in h.pending() {
            eprintln!("EV tick {} {} kind {} flags {:#x} args {:?}", r.tick, phase, r.kind, r.flags, r.args);
        }
    }
    if h.tick == 1 && phase == "units" && super::run::probe_stem_is(&["view-mars-burn", "view-acid-plants", "view-fleet", "ten-lava-run", "orders-air-fights"]) {
        super::run::probe_note(&format!("ENV g{} t{:x} w{}-{} sea{} ws{:x} mf{:x}", h.g32(L::Game::gravity), h.g32(L::Game::tidal), h.g32(L::Game::windSpeedMin), h.g32(L::Game::windSpeedMax), h.g8(L::Game::seaLevel), h.g32(L::Game::windStrength), h.g16(L::Game::mapFlags)));
    }
    if h.tick == 1 && phase == "units" && super::run::probe_stem_is(&["mission-build-unit", "mission-timer", "mission-kill-of-type", "mission-kill-mobile"]) {
        // the kinds of the first orders of every unit
        let ub = h.blk(h.g32(L::Game::units));
        let pool = h.g16(L::Game::poolCount) as u32;
        let mut by: std::collections::BTreeMap<u8, u32> = Default::default();
        for k in 0..pool {
            let u = ub + k * L::Unit::SIZE;
            if h.mem.r16(u + L::Unit::unitDefIndex) == 0 {
                continue;
            }
            let ol = h.blk(h.mem.r32(u + L::Unit::list));
            if ol != 0 {
                *by.entry(h.mem.r8(ol + L::Order::kind)).or_default() += 1;
            }
        }
        let t: Vec<String> = by.iter().map(|(k, n)| format!("{k}:{n}")).collect();
        super::run::probe_note(&format!("ORD {}", t.join(",")));
    }
    if h.tick == 1 && phase == "units" {
        let mut hist: std::collections::BTreeMap<u16, u32> = std::collections::BTreeMap::new();
        let dfs = h.blk(h.g32(L::Game::defs));
        let mut dead: std::collections::BTreeMap<String, u32> = Default::default();
        for r in &recs {
            *hist.entry(r.kind).or_default() += 1;
            if r.kind == 32 {
                let (ty, hp, fl) = super::run::SNAP.with(|d| d.borrow().get(r.args[0] as usize).copied().unwrap_or((0, 0, 0)));
                let nm = String::from_utf8_lossy(&h.mem.field_str(dfs + L::UnitDef::SIZE * ty as u32 + L::UnitDef::unitname, 32)).into_owned();
                *dead.entry(format!("{nm}/{hp}/{:x}", fl)).or_default() += 1;
            }
        }
        let dtxt: Vec<String> = dead.iter().map(|(k, v)| format!("{k}:{v}")).collect();
        super::run::DEAD_DIAG.with(|d| *d.borrow_mut() = dtxt.join(","));
        let t: Vec<String> = hist.iter().map(|(k, n)| format!("{k}:{n}")).collect();
        super::run::EV1_DIAG.with(|d| *d.borrow_mut() = format!("EV1 {} | ", t.join(",")));
        if !super::run::probe_stem_is(&["mission-passes-z"]) {
            super::run::probe_note(&format!("EV1 {} DEAD {}", t.join(","), dtxt.join(",")));
        }
    }
    if (h.tick == 30 || h.tick == 31) && (phase == "players" || phase == "sharing" || (h.tick == 31 && phase == "units")) && super::run::probe_stem_is(&["mission-passes-z"]) {
        let ub = h.blk(h.g32(L::Game::units));
        let u = ub + 251 * L::Unit::SIZE;
        let ol = h.blk(h.mem.r32(u + L::Unit::list));
        let od = if ol != 0 { format!("{}/{}/{:x}/{:x}", h.mem.r8(ol + L::Order::kind), h.mem.r8(ol + L::Order::state), h.mem.r8(ol + L::Order::flags), h.mem.r32(ol + L::Order::wakeFrame)) } else { "-".into() };
        super::run::probe_note(&format!("U{}{} a{} f{:x} d{} o{}", h.tick, &phase[..2], h.mem.r8(u + L::Unit::activateFlags), h.mem.r32(u + L::Unit::flags), h.mem.r16(u + L::Unit::unitDefIndex), od));
    }
    if h.tick == 30 && phase == "units" && super::run::PROBE_BUILD && !super::run::probe_stem_is(&["mission-passes-z"]) {
        let p1 = h.game + L::Game::players + L::Player::SIZE;
        super::run::probe_note(&format!("AI en={} diff={} p1type={} ai={:x} gt={}", h.mem.r32(h.sim + L::SimGlobals::g_aiCommandsEnabled), h.g32(L::Game::difficulty), h.mem.r8(p1 + L::Player::type_), h.mem.r32(p1 + L::Player::ai), h.g32(L::Game::mapFlags)));
    }
    if let Some(w) = super::run::WATCH.with(|w| w.get()) {
        if h.tick >= w && h.tick <= w + 1 && !recs.is_empty() {
            let t: Vec<String> = recs.iter().map(|r| format!("{}({:x},{:x},{:x})", r.kind, r.args[0], r.args[1], r.args[2])).collect();
            super::run::EVW_DIAG.with(|d| d.borrow_mut().push_str(&format!("{}:{}:{} ", h.tick - w, phase.chars().next().unwrap_or('?'), t.join(","))));
            super::run::probe_note(&format!("{}:{}:{}", h.tick - w, phase.chars().next().unwrap_or('?'), t.join(",")));
        }
    }
    if h.queue_counters().2 != 0 {
        digest.add_dropped(h.tick, phase, h.queue_counters().2);
    }
    if h.collect {
        let pend = h.pending();
        for r in pend {
            let bytes = if r.kind == 34 || r.kind == 35 { radar_bytes(h.mem, h.arena_base() + r.args[0], r.kind) } else { Vec::new() };
            h.collected.push((r, bytes));
        }
    }
    if !recs.is_empty() {
        let mem = h.mem;
        let base = h.arena_base();
        digest.add(&recs, phase, &|off, kind| {
            // a radar snapshot: the 8-byte header then units and projectiles (kind 34), or the 12-byte header then a byte for each cell (35)
            let a = base + off;
            let n = radar_len(mem, a, kind);
            mem.read(a, n as usize)
        });
    }
    h.end_drain();
}

/// The length of a radar snapshot (docs/sim-events.md): kind 34 is an 8-byte header of the unit and projectile counts (u32 each), 48-byte
/// unit records and 12-byte projectile records; kind 35 a 12-byte header (width, height, cell count) and a byte for each cell.
fn radar_len(mem: super::mem::Mem, a: u32, kind: u16) -> u32 {
    match kind {
        34 => 8u32.wrapping_add(mem.r32(a).wrapping_mul(48)).wrapping_add(mem.r32(a + 4).wrapping_mul(12)),
        _ => 12u32.wrapping_add(mem.r32(a + 8)),
    }
}

fn radar_bytes(mem: super::mem::Mem, a: u32, kind: u16) -> Vec<u8> {
    mem.read(a, radar_len(mem, a, kind) as usize)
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
        let ub = h.blk(h.g32(L::Game::units));
        let pool = h.g16(L::Game::poolCount) as u32;
        let v: Vec<(u16, i16, u32)> = (0..pool).map(|k| { let u = ub + k * L::Unit::SIZE; (h.mem.r16(u + L::Unit::unitDefIndex), h.mem.r16(u + L::Unit::health) as i16, h.mem.r32(u + L::Unit::flags)) }).collect();
        super::run::SNAP.with(|d| *d.borrow_mut() = v);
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
            // the share bits are bits 1, 2 and 5 of `PlayerInfo.flags_97`
            let info = h.blk(h.mem.r32(p + L::Player::info));
            if let Some(v) = k.share_metal {
                h.mem.wf32(p + L::Player::shareMetal, v as f32);
                set_share_bit(h, info, 0x2, true);
            }
            if let Some(v) = k.share_energy {
                h.mem.wf32(p + L::Player::shareEnergy, v as f32);
                set_share_bit(h, info, 0x4, true);
            }
            if let Some(v) = k.share_mapping {
                set_share_bit(h, info, 0x20, v != 0);
            }
        }
        if sc.debug_keys {
            let f = h.g16(L::Game::uiOptionFlags);
            h.gw16(L::Game::uiOptionFlags, f | 2);
        }
    }
}

fn set_share_bit(h: &Host, info: u32, bit: u16, on: bool) {
    if info == 0 {
        return;
    }
    let a = info + L::PlayerInfo::flags_97;
    let f = h.mem.r16(a);
    h.mem.w16(a, if on { f | bit } else { f & !bit });
}

/// The logic of one tick: the phases of docs/schedule.md "The tick", in a test-mode run.
pub fn logic<C: AsContextMut<Data = Host>>(c: &mut C, digest: &mut Digest) -> Result<(), crate::wasm::Error> {
    host(c).in_tick = true;
    super::viewer::begin(c);
    // 1 units
    call_void(c, Module::Units, "UpdateAllUnits", &[])?;
    deliver_all(c)?;
    // 2 projectiles
    drain(c, digest, "units");
    deliver_inbox(c, Module::Weapons)?;
    call_void(c, Module::Weapons, "UpdateProjectiles", &[])?;
    deliver_all(c)?;
    // 3 explosions
    drain(c, digest, "projectiles");
    deliver_inbox(c, Module::Weapons)?;
    call_void(c, Module::Weapons, "UpdateExplosions", &[])?;
    deliver_all(c)?;
    // 4 players
    drain(c, digest, "explosions");
    call_void(c, Module::Players, "UpdatePlayers", &[])?;
    deliver_all(c)?;
    // 5 features
    drain(c, digest, "players");
    call_void(c, Module::Features, "UpdateFeatures", &[])?;
    deliver_all(c)?;
    // 6 wind
    drain(c, digest, "features");
    deliver_inbox(c, Module::WindMeteors)?;
    call_void(c, Module::WindMeteors, "UpdateWind", &[0])?;
    deliver_all(c)?;
    // 7 meteors
    drain(c, digest, "wind");
    deliver_inbox(c, Module::WindMeteors)?;
    call_void(c, Module::WindMeteors, "UpdateMeteors", &[])?;
    deliver_all(c)?;
    // the tail
    drain(c, digest, "meteors");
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
    super::viewer::end(c);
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
