//! The viewer of a multiplayer match (docs/multiplayer-implementation.md, section 8.2): which player the logic takes as the viewed and the local one.
//!
//! The modules keep one viewed player (`Game.playerIndex`) and one local player (`Game.localPlayer`), and part of the logic reads them: a
//! unit's radar, sonar and jammed bits are those of the viewed player, the visibility tests read the viewed player's bit of the mask, and a
//! defeat is acted on for the local player. Two machines that each view their own player would therefore compute different matches.
//!
//! When this is on (never in a single-player run), the logic of a tick runs under a viewer that is the same on every machine:
//!
//!  * outside a player's turn the viewed and the local player are the neutral ones (`canon`, `canon_local`; 10 names no player);
//!  * in the players pass, from `ai.UpdateSquads(p)` to the end of player *p*'s turn, the viewed player is *p*, so the module's own pass
//!    computes *p*'s sensors, index and radar for *p*;
//!  * around a call that names a player (`IsUnitVisibleToPlayer`, `IsPointVisible`, `CanBuildAt`) or a unit whose order is asked
//!    (`GetOrderType`) the viewed player is that player;
//!  * each player's radar, sonar and jammed bits of every unit are kept here and put into `Unit.flags` while that player is viewed.
//!
//! After the tick the machine's own player (the seat) is put back, for the display. Nothing here changes a module.
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use std::cell::{Cell, RefCell};
use crate::wasm::{AsContextMut, Val};

/// No player: the neutral viewer.
pub const NOBODY: u8 = 10;

struct State {
    /// the viewed and the local player of the logic outside a player's turn
    canon: u8,
    canon_local: u8,
    /// this machine's player
    seat: u8,
    /// inside `players.UpdatePlayers`
    in_pass: bool,
    /// inside a tick's logic
    in_logic: bool,
    /// whose bits `Unit.flags` holds now
    held: u8,
    /// bits 8 to 10 of `Unit.flags` for each viewer (0 to 10) and unit slot
    bits: Vec<Vec<u8>>,
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static ST: RefCell<State> = const { RefCell::new(State { canon: NOBODY, canon_local: NOBODY, seat: 0, in_pass: false, in_logic: false, held: 0, bits: Vec::new() }) };
}

#[inline]
pub fn on() -> bool {
    ON.with(|o| o.get())
}

/// Turns the viewer handling on for the match being loaded: `seat` is this machine's player.
pub fn enable(seat: u8, canon: u8, canon_local: u8) {
    ON.with(|o| o.set(true));
    ST.with(|s| *s.borrow_mut() = State { canon, canon_local, seat, in_pass: false, in_logic: false, held: seat, bits: Vec::new() });
}

/// Turns the viewer handling off again: the match between people is over and this thread goes back to the menus, whose next match
/// may be a single-player one (the multiplayer build of `btm-playtest`).
pub fn disable() {
    ON.with(|o| o.set(false));
}

/// The study's switch (`CORE_VIEWER=follow`, with `CORE_VIEWER_CANON` and `CORE_VIEWER_LOCAL` to try other neutral players).
fn env_enable(h: &Host) {
    thread_local! { static DONE: Cell<bool> = const { Cell::new(false) }; }
    if DONE.with(|d| d.replace(true)) {
        return;
    }
    if std::env::var("CORE_VIEWER").is_ok_and(|v| v == "follow") {
        let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u8>().ok()).unwrap_or(NOBODY);
        enable(h.g8(L::Game::localPlayer), num("CORE_VIEWER_CANON"), num("CORE_VIEWER_LOCAL"));
    }
}

fn units(h: &Host) -> (u32, u32) {
    (h.blk(h.g32(L::Game::units)), h.g16(L::Game::poolCount) as u32)
}

/// Makes `to` the viewed player: its bits go into the units, the bits that were there are kept for the player they belong to.
fn view(h: &Host, s: &mut State, to: u8) {
    let (base, pool) = units(h);
    if s.bits.len() != 11 || s.bits[0].len() != pool as usize {
        // the first use in a match: each viewer's bits start as the making of a unit leaves them (bit 9 for its owner). What the load
        // left in the units was computed for the seat, so it is dropped: it would differ from one machine to the next
        s.bits = (0..11u8)
            .map(|v| (0..pool).map(|k| if base != 0 && h.mem.r8(base + k * L::Unit::SIZE + L::Unit::playerIndex) == v { 2 } else { 0 }).collect())
            .collect();
        s.held = u8::MAX;
    }
    if base != 0 && to != s.held {
        let from = s.held as usize;
        for k in 0..pool {
            let a = base + k * L::Unit::SIZE + L::Unit::flags + 1;
            let b = h.mem.r8(a);
            if from < 10 {
                s.bits[from][k as usize] = b & 7;
            }
            h.mem.w8(a, (b & !7) | s.bits[to as usize][k as usize]);
        }
    }
    s.held = to;
    h.gw8(L::Game::playerIndex, to);
}

/// At the start of a tick's logic: the neutral viewer.
pub fn begin<C: AsContextMut<Data = Host>>(c: &mut C) {
    let h = host(c);
    env_enable(h);
    if !on() {
        return;
    }
    ST.with(|s| {
        let s = &mut *s.borrow_mut();
        s.in_logic = true;
        view(h, s, s.canon);
        h.gw8(L::Game::localPlayer, s.canon_local);
    });
}

/// At the end of a tick's logic: the seat again, for the display and for whatever runs between two ticks.
pub fn end<C: AsContextMut<Data = Host>>(c: &mut C) {
    if !on() {
        return;
    }
    let h = host(c);
    ST.with(|s| {
        let s = &mut *s.borrow_mut();
        s.in_logic = false;
        s.in_pass = false;
        view(h, s, s.seat);
        h.gw8(L::Game::localPlayer, s.seat);
        // the engine's write of engine-play.md 4.4, which the tick made for nobody: the display reads the seat's
        if s.seat < 10 {
            let a = h.game + L::Game::players + L::Player::SIZE * s.seat as u32 + L::Player::displayTimer;
            let v = h.mem.r32(a) as i32;
            if v < h.tick as i32 {
                h.mem.w32(a, v.wrapping_add(30) as u32);
            }
        }
    });
}

/// What `pre` asks of the caller.
pub enum Pre {
    Go,
    /// the call is not made; the result is already written
    Skip,
    /// after the call: `Game.playerIndex` back to the first, and the byte at the address back to its value
    Restore(u8, Option<(u32, u8)>),
    /// after the call the players pass is over
    EndPass,
}

fn player_of(h: &Host, addr: u32) -> Option<u8> {
    let base = h.game + L::Game::players;
    if addr < base {
        return None;
    }
    let d = addr - base;
    (d % L::Player::SIZE == 0 && d / L::Player::SIZE < 10).then(|| (d / L::Player::SIZE) as u8)
}

fn arg(a: &[Val], i: usize) -> u32 {
    match a.get(i) {
        Some(Val::I32(v)) => *v as u32,
        _ => 0,
    }
}

/// Whether `pre` does anything for a slot: those its `match` names. A call of any other slot does not ask it.
pub fn looks_at(m: Module, slot: &str) -> bool {
    match m {
        Module::Players => matches!(slot, "UpdatePlayers" | "UpdatePlayersOnStream"),
        Module::Ai => slot == "UpdateSquads",
        Module::LosRadar => matches!(slot, "RecordRadarUnits" | "RecordRadarMapped" | "IsUnitVisibleToPlayer" | "IsPointVisible"),
        Module::Map => slot == "CanBuildAt",
        Module::Orders => slot == "GetOrderType",
        _ => false,
    }
}

/// Before a slot call. The caller is the module whose call is on top of the stack.
pub fn pre<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, slot: &str, a: &[Val], results: &mut [Val]) -> Pre {
    let h = host(c);
    ST.with(|s| {
        let s = &mut *s.borrow_mut();
        if !s.in_logic {
            return Pre::Go;
        }
        let during = |h: &Host, p: u8| {
            let old = h.g8(L::Game::playerIndex);
            h.gw8(L::Game::playerIndex, p);
            Pre::Restore(old, None)
        };
        match (m, slot) {
            (Module::Players, "UpdatePlayers" | "UpdatePlayersOnStream") => {
                s.in_pass = true;
                Pre::EndPass
            }
            (Module::Ai, "UpdateSquads") if s.in_pass => {
                let p = arg(a, 0);
                if p < 10 {
                    view(h, s, p as u8);
                }
                Pre::Go
            }
            // the snapshots are the display's: only this machine's player has one
            (Module::LosRadar, "RecordRadarUnits") if s.in_pass && s.held != s.seat => Pre::Skip,
            (Module::LosRadar, "RecordRadarMapped") if s.in_pass && s.held != s.seat => {
                // what the slot writes whether or not it takes a snapshot
                let f = h.g16(L::Game::viewDirtyFlags_142f1);
                h.gw16(L::Game::viewDirtyFlags_142f1, f & !4);
                Pre::Skip
            }
            // The map changed flag cannot follow the seat: sights move mostly while another player or nobody is viewed, and the other
            // players' turns clear it. Raised here, the seat's 30-tick update always takes its snapshot, and the slot clears it as before.
            (Module::LosRadar, "RecordRadarMapped") if s.in_pass => {
                let f = h.g16(L::Game::viewDirtyFlags_142f1);
                h.gw16(L::Game::viewDirtyFlags_142f1, f | 4);
                Pre::Go
            }
            (Module::LosRadar, "IsUnitVisibleToPlayer") => {
                let caller = h.stack.last().map(|(mm, _)| *mm);
                if caller == Some(Module::Scripts) {
                    // an effect of a script is made whoever looks, so that the model it poses is the same on every machine
                    if let Some(r) = results.first_mut() {
                        *r = Val::I32(1);
                    }
                    return Pre::Skip;
                }
                let Some(p) = player_of(h, arg(a, 0)) else { return Pre::Go };
                let old = h.g8(L::Game::playerIndex);
                h.gw8(L::Game::playerIndex, p);
                let (base, pool) = units(h);
                let u = arg(a, 1);
                let mut byte = None;
                if p != s.held && base != 0 && u >= base && (u - base) % L::Unit::SIZE == 0 && (u - base) / L::Unit::SIZE < pool && s.bits.len() == 11 {
                    let k = ((u - base) / L::Unit::SIZE) as usize;
                    let at = u + L::Unit::flags + 1;
                    let b = h.mem.r8(at);
                    h.mem.w8(at, (b & !7) | s.bits[p as usize][k]);
                    byte = Some((at, b));
                }
                Pre::Restore(old, byte)
            }
            (Module::LosRadar, "IsPointVisible") => match player_of(h, arg(a, 0)) {
                Some(p) => during(h, p),
                None => Pre::Go,
            },
            (Module::Map, "CanBuildAt") => match player_of(h, arg(a, 3)) {
                Some(p) => during(h, p),
                None => Pre::Go,
            },
            (Module::Orders, "GetOrderType") => {
                let u = arg(a, 1);
                if u == 0 {
                    return Pre::Go;
                }
                let p = h.mem.r8(u + L::Unit::playerIndex);
                if p < 10 {
                    during(h, p)
                } else {
                    Pre::Go
                }
            }
            _ => Pre::Go,
        }
    })
}

pub fn post<C: AsContextMut<Data = Host>>(c: &mut C, pre: Pre) {
    let h = host(c);
    match pre {
        Pre::Go | Pre::Skip => {}
        Pre::Restore(p, byte) => {
            h.gw8(L::Game::playerIndex, p);
            if let Some((at, b)) = byte {
                h.mem.w8(at, b);
            }
        }
        Pre::EndPass => ST.with(|s| {
            let s = &mut *s.borrow_mut();
            s.in_pass = false;
            view(h, s, s.canon);
        }),
    }
}

/// An effect a module publishes, before its routes. A unit that is made has every viewer's bits set as its making sets them for the
/// viewed player. A unit that dies leaves its own player an eyeball: units publishes one only for the viewed player's unit.
pub fn published<C: AsContextMut<Data = Host>>(c: &mut C, publisher: Module, effect: &[u8]) -> Result<(), crate::wasm::Error> {
    use super::routes::kind as K;
    if publisher != Module::Units || effect.len() < 8 {
        return Ok(());
    }
    let kind = u32::from_le_bytes([effect[0], effect[1], effect[2], effect[3]]);
    if kind != K::PLAYERS_UNIT_CREATED && kind != K::PLAYERS_UNIT_DIED {
        return Ok(());
    }
    let h = host(c);
    let u = h.blk(u32::from_le_bytes([effect[4], effect[5], effect[6], effect[7]]));
    let (base, pool) = units(h);
    if base == 0 || u < base || (u - base) % L::Unit::SIZE != 0 || (u - base) / L::Unit::SIZE >= pool {
        return Ok(());
    }
    let k = ((u - base) / L::Unit::SIZE) as usize;
    let owner = h.mem.r8(u + L::Unit::playerIndex);
    if kind == K::PLAYERS_UNIT_CREATED {
        ST.with(|s| {
            let s = &mut *s.borrow_mut();
            if s.bits.len() == 11 && s.bits[0].len() == pool as usize {
                for v in 0..10u8 {
                    s.bits[v as usize][k] = if v == owner { 2 } else { 0 };
                }
                let at = u + L::Unit::flags + 1;
                h.mem.w8(at, (h.mem.r8(at) & !7) | if s.held == owner { 2 } else { 0 });
            }
        });
        return Ok(());
    }
    let live = ST.with(|s| s.borrow().in_logic);
    let viewed = h.g8(L::Game::playerIndex);
    if !live || owner >= 10 || owner == viewed {
        return Ok(());
    }
    let def = h.blk(h.mem.r32(u + L::Unit::def));
    if def == 0 {
        return Ok(());
    }
    let mut ev = Vec::with_capacity(28);
    ev.extend_from_slice(&K::LOS_RADAR_ADD_EYEBALL.to_le_bytes());
    ev.extend_from_slice(&h.mem.read(u + L::Unit::pos, 12));
    ev.extend_from_slice(&(h.mem.r16(def + L::UnitDef::range) as i16 as i32).to_le_bytes());
    ev.extend_from_slice(&(h.mem.r16(def + L::UnitDef::modelMaxYHigh) as i16 as i32).to_le_bytes());
    ev.extend_from_slice(&60u32.to_le_bytes());
    h.gw8(L::Game::playerIndex, owner);
    let r = deliver_inbox(c, Module::LosRadar).and_then(|_| apply_event(c, Module::LosRadar, &ev));
    host(c).gw8(L::Game::playerIndex, viewed);
    r.map(|_| ())
}

/// Runs `f` between two ticks as the tick's logic runs: with `p` as the viewed and the local player (`NOBODY` for neither), and the
/// seat put back after. A command of a multiplayer match is delivered so, with its issuer as `p`. When the handling is off, `f` runs as it is.
pub fn as_player<C: AsContextMut<Data = Host>, R>(c: &mut C, p: u8, f: impl FnOnce(&mut C) -> R) -> R {
    if !on() {
        return f(c);
    }
    let h = host(c);
    ST.with(|s| {
        let s = &mut *s.borrow_mut();
        s.in_logic = true;
        view(h, s, p.min(NOBODY));
        h.gw8(L::Game::localPlayer, p.min(NOBODY));
    });
    let r = f(c);
    let h = host(c);
    ST.with(|s| {
        let s = &mut *s.borrow_mut();
        s.in_logic = false;
        view(h, s, s.seat);
        h.gw8(L::Game::localPlayer, s.seat);
    });
    r
}
