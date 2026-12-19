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

/// Names the mod of the runs to come: the bytes of its module, and the slots it plays for (`None`: every computer player).
pub fn choose(wasm: Vec<u8>, players: Option<u16>) {
    *CHOICE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Choice { wasm, players: players.unwrap_or(u16::MAX) });
}

/// Reads `--ai-mod FILE` and `--ai-mod-players N,N,...` values as `choose` takes them.
pub fn choose_file(file: &str, players: Option<&str>) -> Result<(), String> {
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
    choose(wasm, mask);
    Ok(())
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
}

pub const DEBUG_WORDS: u32 = 16;

fn player_record(h: &Host, slot: u32) -> u32 {
    h.game + L::Game::players + slot * L::Player::SIZE
}

/// Whether the mod plays for the slot: a slot it was given, held by an active computer player.
fn plays(h: &Host, slot: u32) -> bool {
    let Some(m) = h.ai_mod.as_ref() else { return false };
    if slot >= 10 || m.players & (1 << slot) == 0 {
        return false;
    }
    let p = player_record(h, slot);
    h.mem.r32(p + L::Player::active) != 0 && h.mem.r8(p + L::Player::type_) == PLAYER_COMPUTER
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
    let Some(m) = h.ai_mod.as_ref() else { return Ok(()) };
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
    if let Some(at) = h.ai_mod.as_ref().and_then(|m| m.debug) {
        let words: Vec<String> = (0..DEBUG_WORDS).map(|i| (h.mem.r32(at + 4 * i) as i32).to_string()).collect();
        out += &format!("report tick {tick} mod debug {}\n", words.join(" "));
    }
    for slot in 0..10u32 {
        let p = player_record(h, slot);
        if h.mem.r32(p + L::Player::active) == 0 {
            continue;
        }
        let who = match h.mem.r8(p + L::Player::type_) {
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
