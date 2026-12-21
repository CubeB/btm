//! A computer-player mod: one more module, read from a file when the run starts, that plays for chosen computer players in
//! place of the `ai` module's build and squad logic. No part of this is in the interface specs: with no mod named, nothing here
//! runs and a run is what it was.
//!
//! The mod is not one of the game's modules and has no manifest entry. To the host it is `ai` under another instance: what it
//! publishes is routed as `ai`'s, so it can publish the kinds `ai` can and no others. The `ai` module stays loaded and keeps
//! every record it owns (`PlayerAI`, the squad manager, the squads), which the profile load, the state hash and the human
//! players' groups all read; the mod keeps its own state in its window and in memory it allocates.
//!
//! What the mod exports, each taking the player's slot index:
//! - `AiModCreate(player)`: after `ai.CreatePlayerAI` of a player the mod plays for.
//! - `AiModUpdate(player)`: each tick, in place of `ai.UpdatePlayerAI`.
//! - `AiModDestroy(player)`: before `ai.DestroyPlayerAI`.
//! The data words `g_game`, `g_simGlobals`, `g_extTdf` and `g_blockBase` are written before each call, when it exports them.
//! It is linked at `MOD_BASE` with a table of its own, and may import any slot a module may.

use super::host::*;
use super::layout_gen as L;
use super::machine::{err, fatal, host};
use super::routes::Module;
use std::sync::Mutex;
use crate::wasm::{AsContextMut, Func, Val};

/// The mod's window: its data, bss and stack. The game's modules start at 196608, and nothing of theirs is below it.
pub const MOD_BASE: u32 = 65536;
pub const MOD_SIZE: u32 = 131072;
/// The entries of the mod's own function table.
pub const MOD_TABLE: u32 = 256;

const PLAYER_COMPUTER: u8 = 2;
const PLAYER_HUMAN: u8 = 1;

/// What a run is asked to load, set before the machine is made.
struct Choice {
    wasm: Vec<u8>,
    /// Bit `n` set: the mod plays for slot `n`, when a computer player has it.
    players: u16,
}

static CHOICE: Mutex<Option<Choice>> = Mutex::new(None);
/// A second mod, for matches of one mod against another (`--ai-mod2`): it plays for its slots in place of the first.
static RIVAL: Mutex<Option<Choice>> = Mutex::new(None);

/// Names the mod of the runs to come: the bytes of its module, and the slots it plays for (`None`: every computer player).
pub fn choose(wasm: Vec<u8>, players: Option<u16>) {
    *CHOICE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Choice { wasm, players: players.unwrap_or(u16::MAX) });
}

/// Reads `--ai-mod FILE` and `--ai-mod-players N,N,...` values as `choose` takes them.
pub fn choose_file(file: &str, players: Option<&str>) -> Result<(), String> {
    let (wasm, mask) = read_choice(file, players)?;
    choose(wasm, mask);
    Ok(())
}

/// Names the second mod of the runs to come, as `choose_file` names the first. It needs its slots named.
pub fn choose_rival_file(file: &str, players: Option<&str>) -> Result<(), String> {
    let (wasm, mask) = read_choice(file, players)?;
    let players = mask.ok_or("--ai-mod2 needs --ai-mod2-players")?;
    *RIVAL.lock().unwrap_or_else(|e| e.into_inner()) = Some(Choice { wasm, players });
    Ok(())
}

fn read_choice(file: &str, players: Option<&str>) -> Result<(Vec<u8>, Option<u16>), String> {
    let wasm = std::fs::read(file).map_err(|e| format!("cannot read the AI mod {file}: {e}"))?;
    let mask = match players {
        None => None,
        Some(list) => {
            let mut mask = 0u16;
            for n in list.split(',') {
                match n.trim().parse::<u32>() {
                    Ok(n) if n < 10 => mask |= 1 << n,
                    _ => return Err(format!("--ai-mod-players: {n} is not a player slot, 0 to 9")),
                }
            }
            Some(mask)
        }
    };
    Ok((wasm, mask))
}

/// The bytes and the players of the second mod, if one was chosen.
pub fn chosen_rival() -> Option<(Vec<u8>, u16)> {
    RIVAL.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|c| (c.wasm.clone(), c.players))
}

/// The bytes and the players of the mod that was chosen, if one was.
pub fn chosen() -> Option<(Vec<u8>, u16)> {
    CHOICE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|c| (c.wasm.clone(), c.players))
}

/// The loaded mod, in the host data.
pub struct AiMod {
    pub create: Func,
    pub update: Func,
    pub destroy: Func,
    pub data_words: Vec<(String, u32)>,
    pub players: u16,
    /// Where the mod's `g_debug` is, if it exports one: `DEBUG_WORDS` words that `report` prints as they are.
    pub debug: Option<u32>,
    /// The mod's `g_ownOrders` was not 0 when it was loaded: `ai`'s REACT_TO_ATTACK is kept from its units.
    pub own_orders: bool,
}

pub const DEBUG_WORDS: u32 = 16;

/// The second mod of a match of two. Both are linked at `MOD_BASE`, so one window is in memory at a time and the other
/// is kept in `parked`; `live` says that the window in memory is this mod's.
pub struct Rival {
    pub m: AiMod,
    pub parked: Vec<u8>,
    pub live: bool,
}

/// Puts the window of the first mod (`rival` false) or the second in memory, when there are two.
fn make_live(h: &mut Host, rival: bool) {
    let Some(r) = h.ai_rival.as_mut() else { return };
    if r.live != rival {
        let (a, n) = (MOD_BASE as usize, MOD_SIZE as usize);
        h.mem.all_mut()[a..a + n].swap_with_slice(&mut r.parked);
        r.live = rival;
    }
}

fn player_record(h: &Host, slot: u32) -> u32 {
    h.game + L::Game::players + slot * L::Player::SIZE
}

/// Whether a mod plays for the slot, a slot it was given that an active computer player holds, and whether it is the
/// second mod (which has the slots that both were given).
fn whose(h: &Host, slot: u32) -> Option<bool> {
    let m = h.ai_mod.as_ref()?;
    if slot >= 10 {
        return None;
    }
    let rival = h.ai_rival.as_ref().is_some_and(|r| r.m.players & (1 << slot) != 0);
    if !rival && m.players & (1 << slot) == 0 {
        return None;
    }
    let p = player_record(h, slot);
    (h.mem.r32(p + L::Player::active) != 0 && h.mem.r8(p + L::Player::type_) == PLAYER_COMPUTER).then_some(rival)
}

fn plays(h: &Host, slot: u32) -> bool {
    whose(h, slot).is_some()
}

fn slot_arg(args: &[Val]) -> Option<u32> {
    match args.first() {
        Some(Val::I32(v)) if *v >= 0 => Some(*v as u32),
        _ => None,
    }
}

/// Calls one of the mod's functions as a call of `ai`: the data words first, and `ai` on the stack while it runs, so that
/// what it publishes is `ai`'s.
fn call<C: AsContextMut<Data = Host>>(c: &mut C, name: &str, pick: fn(&AiMod) -> Func, slot: u32) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rival = whose(h, slot) == Some(true);
    make_live(h, rival);
    let Some(m) = (if rival { h.ai_rival.as_ref().map(|r| &r.m) } else { h.ai_mod.as_ref() }) else { return Ok(()) };
    let func = pick(m);
    if h.stack.len() >= CALL_CAP {
        return fatal(c, format!("slot {name}: called past the cap of {CALL_CAP} module calls on the stack"));
    }
    for (word, at) in &m.data_words {
        let v = match word.as_str() {
            "g_game" => h.game,
            "g_simGlobals" => h.sim,
            "g_extTdf" => u32::from_le_bytes(*b"tdf\0"),
            "g_blockBase" => BLOCK_BASE,
            _ => 0,
        };
        h.mem.w32(*at, v);
    }
    h.stack.push((Module::Ai, name.to_string()));
    h.mods[Module::Ai as usize].on_stack += 1;
    let mark = h.scratch_top;
    h.calls += 1;
    let r = func.call(&mut *c, &[Val::I32(slot as i32)], &mut []);
    let h = host(c);
    h.scratch_top = mark;
    h.stack.pop();
    h.mods[Module::Ai as usize].on_stack -= 1;
    if let Err(e) = &r {
        if h.fatal.is_none() {
            h.fatal = Some(format!("the AI mod trapped in {name} at tick {}: {e}", h.tick));
        }
    }
    r
}

/// A call of an `ai` slot, when a mod is loaded. `stock` makes the call of the `ai` module itself; the answer says whether
/// the slot was dealt with here.
pub fn around<C, F>(c: &mut C, slot: &str, args: &[Val], stock: F) -> Option<Result<(), crate::wasm::Error>>
where
    C: AsContextMut<Data = Host>,
    F: FnOnce(&mut C) -> Result<(), crate::wasm::Error>,
{
    host(c).ai_mod.as_ref()?;
    let player = slot_arg(args)?;
    match slot {
        "CreatePlayerAI" => Some(stock(c).and_then(|()| if plays(host(c), player) { call(c, "AiModCreate", |m| m.create, player) } else { Ok(()) })),
        "DestroyPlayerAI" => {
            let first = if plays(host(c), player) { call(c, "AiModDestroy", |m| m.destroy, player) } else { Ok(()) };
            Some(first.and_then(|()| stock(c)))
        }
        // `ai` gives its squads orders only for a computer player. For the length of the call the player is a human to it,
        // which leaves the pass that every player gets (the weapons' retargeting) and none of the squad timers.
        "UpdateSquads" if plays(host(c), player) => {
            let h = host(c);
            let at = player_record(h, player) + L::Player::type_;
            h.mem.w8(at, PLAYER_HUMAN);
            let r = stock(c);
            host(c).mem.w8(at, PLAYER_COMPUTER);
            Some(r)
        }
        "UpdatePlayerAI" if plays(host(c), player) => Some(call(c, "AiModUpdate", |m| m.update, player)),
        _ => None,
    }
}

/// Whether an event for `ai` is kept from it: REACT_TO_ATTACK for a unit of a player that a mod with `g_ownOrders` set
/// plays for. `ai` answers it
/// by stopping the unit (a computer player's commander, each time it is hit) for its own plan to give it work again;
/// with a mod playing, the stop only deletes the order the mod gave.
pub fn keeps_from_ai(h: &Host, ev: &[u8]) -> bool {
    use super::routes;
    if h.ai_mod.is_none() || ev.len() < 4 || u32::from_le_bytes([ev[0], ev[1], ev[2], ev[3]]) != routes::kind::AI_REACT_TO_ATTACK {
        return false;
    }
    let Some((at, 4)) = routes::field(routes::kind::AI_REACT_TO_ATTACK, "unit") else { return false };
    let Some(unit) = ev.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) else { return false };
    if unit == 0 {
        return false;
    }
    let slot = h.mem.r8(h.blk(unit) + L::Unit::playerIndex) as u32;
    match whose(h, slot) {
        Some(true) => h.ai_rival.as_ref().is_some_and(|r| r.m.own_orders),
        Some(false) => h.ai_mod.as_ref().is_some_and(|m| m.own_orders),
        None => false,
    }
}

/// The mod's functions from its instance's exports.
pub fn exports(get: &mut dyn FnMut(&str) -> Option<Func>) -> Result<(Func, Func, Func), crate::wasm::Error> {
    let mut need = |name: &str| get(name).ok_or_else(|| err(format!("the AI mod does not export {name}")));
    Ok((need("AiModCreate")?, need("AiModUpdate")?, need("AiModDestroy")?))
}

/// A line for each player in the match: what it has and what it has made, for comparing computer players.
pub fn report(h: &Host, tick: u32) -> String {
    let units = h.blk(h.g32(L::Game::units));
    let pool = h.g16(L::Game::poolCount) as u32;
    let mut alive = [0u32; 10];
    let mut armed = [0u32; 10];
    let mut roster: [std::collections::BTreeMap<String, u32>; 10] = Default::default();
    for i in 1..pool {
        let u = units + L::Unit::SIZE * i;
        let flags = h.mem.r32(u + L::Unit::flags);
        let p = h.mem.r8(u + L::Unit::playerIndex) as usize;
        if flags & 0x1000_0000 == 0 || p >= 10 {
            continue;
        }
        alive[p] += 1;
        let def = h.blk(h.mem.r32(u + L::Unit::def));
        *roster[p].entry(String::from_utf8_lossy(&h.mem.field_str(def + L::UnitDef::unitname, 32)).into_owned()).or_default() += 1;
        // a finished unit that can move and has a weapon
        if h.mem.rf32(u + L::Unit::buildLeft) == 0.0 && h.mem.r8(def + L::UnitDef::mobile) != 0 && h.mem.r32(def + L::UnitDef::weapons) != 0 {
            armed[p] += 1;
        }
    }
    let mut out = String::new();
    let live_rival = h.ai_rival.as_ref().is_some_and(|r| r.live);
    let mods = [(false, "mod", h.ai_mod.as_ref()), (true, "mod2", h.ai_rival.as_ref().map(|r| &r.m))];
    for (rival, label, m) in mods {
        let Some(at) = m.and_then(|m| m.debug) else { continue };
        // the words of the mod whose window is in memory, or of the one that is parked
        let word = |i: u32| match h.ai_rival.as_ref() {
            Some(r) if rival != live_rival => {
                let o = (at - MOD_BASE + 4 * i) as usize;
                r.parked.get(o..o + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
            _ => h.mem.r32(at + 4 * i),
        };
        let words: Vec<String> = (0..DEBUG_WORDS).map(|i| (word(i) as i32).to_string()).collect();
        out += &format!("report tick {tick} {label} debug {}\n", words.join(" "));
    }
    for slot in 0..10u32 {
        let p = player_record(h, slot);
        if h.mem.r32(p + L::Player::active) == 0 {
            continue;
        }
        let who = match h.mem.r8(p + L::Player::type_) {
            PLAYER_COMPUTER if whose(h, slot) == Some(true) => "mod2",
            PLAYER_COMPUTER if plays(h, slot) => "mod",
            PLAYER_COMPUTER => "ai",
            PLAYER_HUMAN => "human",
            _ => "other",
        };
        out += &format!(
            "report tick {tick} player {slot} {who} units {} armed {} metal {:.0} +{:.1} energy {:.0} +{:.1} made_metal {:.0} made_energy {:.0} kills {} losses {}\n",
            alive[slot as usize],
            armed[slot as usize],
            h.mem.rf32(p + L::Player::metal),
            h.mem.rf32(p + L::Player::metalIncome),
            h.mem.rf32(p + L::Player::energy),
            h.mem.rf32(p + L::Player::energyIncome),
            f64::from_bits(h.mem.r64(p + L::Player::totalMetalProduced)),
            f64::from_bits(h.mem.r64(p + L::Player::totalEnergyProduced)),
            h.mem.r16(p + L::Player::kills),
            h.mem.r16(p + L::Player::losses),
        );
        let has: Vec<String> = roster[slot as usize].iter().map(|(name, n)| format!("{name} {n}")).collect();
        out += &format!("report tick {tick} player {slot} has {}", has.join(", "));
        out.push(char::from(10u8));
    }
    out
}

/// A line for each unit type the game has loaded (`--defs`): what it costs, what it is, its weapons and what it builds,
/// for working out which units are worth their metal.
pub fn defs(h: &Host) -> String {
    use L::{UnitDef as U, WeaponDef as W};
    let m = &h.mem;
    let base = h.blk(h.g32(L::Game::defs));
    let count = h.g32(L::Game::unitDefCount);
    let text = |at: u32, n: usize| String::from_utf8_lossy(&m.field_str(at, n)).into_owned();
    let def_at = |kind: u32| base + U::SIZE * kind;
    let mut out = format!(
        "map wind {} to {} of {} tidal {} sea {}\n",
        h.g32(L::Game::windSpeedMin) as i32,
        h.g32(L::Game::windSpeedMax) as i32,
        h.g32(L::Game::windSpeedDenominator) as i32,
        h.g32(L::Game::tidal) as i32,
        h.g8(L::Game::seaLevel),
    );
    for kind in 1..=count {
        let d = def_at(kind);
        let name = text(d + U::unitname, 32);
        if name.is_empty() {
            continue;
        }
        out += &format!(
            "def {kind} {name} side {} metal {:.0} energy {:.0} buildtime {} health {} speed {} mobile {} flags1 {:#x} flags2 {:#x} class {} workertime {} sight {} radar {} extracts {:.4} emake {:.1} euse {:.1} mmake {:.2} makesmetal {} estore {:.0} mstore {:.0} wind {:.1} tidal {:.1} builddist {} name \"{}\"",
            text(d + U::side, 30).replace(' ', "_"),
            m.rf32(d + U::metalCost),
            m.rf32(d + U::energyCost),
            m.r32(d + U::buildtime),
            m.r32(d + U::maxHealth),
            m.r32(d + U::maxvelocity) as i32,
            m.r8(d + U::mobile),
            m.r32(d + U::flags1),
            m.r32(d + U::flags2),
            m.r32(d + U::movementclass),
            m.r16(d + U::buildRate),
            m.r16(d + U::range),
            m.r16(d + U::radardistance),
            m.rf32(d + U::extractsMetal),
            m.rf32(d + U::energymake),
            m.rf32(d + U::energyuse),
            m.rf32(d + U::metalmake),
            m.r8(d + U::makesMetal),
            m.rf32(d + U::energystorage),
            m.rf32(d + U::metalstorage),
            m.rf32(d + U::windgenerator),
            m.rf32(d + U::tidalgenerator),
            m.r16(d + U::buildRange),
            text(d + U::name, 32),
        );
        for slot in 0..3 {
            let w = h.blk(m.r32(d + U::weapons + 4 * slot));
            if w != 0 && m.r16(w + W::damage) != 0 {
                out += &format!(
                    " weapon {} damage {} reload {} range {} aoe {} edge {:#x} burst {} burstrate {} eshot {:.0} mshot {:.0} speed {} kind {} flags {:#x}",
                    text(w + W::name, 32).replace(' ', "_"),
                    m.r16(w + W::damage),
                    m.r16(w + W::reloadTime),
                    m.r32(w + W::range),
                    m.r16(w + W::areaOfEffect),
                    m.r32(w + W::edgeDamage),
                    m.r16(w + W::burst),
                    m.r16(w + W::burstRate),
                    m.rf32(w + W::energyPerShot),
                    m.rf32(w + W::metalPerShot),
                    m.r32(w + W::speed),
                    m.r8(w + W::shotKind),
                    m.r32(w + W::flags),
                );
            }
        }
        let (n, ids) = (m.r32(d + U::count), h.blk(m.r32(d + U::ids)));
        if n != 0 && ids != 0 {
            let made: Vec<String> = (0..n.min(256)).map(|i| text(def_at(m.r16(ids + 2 * i) as u32) + U::unitname, 32)).collect();
            out += &format!(" builds {}", made.join(","));
        }
        out.push(char::from(10u8));
    }
    out
}
