//! sim-match: assembles a match for the 14 simulation modules (the load plan with a native for every native step,
//! one commander per player) and ticks it. Local, unofficial play-hack: loud failures, conformance not required.
//! Every field this crate writes itself, and every call it skips or stubs, is listed in NOTES.md.
mod order_table;

use files::vfs::Fs;
use sim::alloc::SimHeap;
use sim::layout::{self, cell, game, player, player_info as pi, sim_globals as sg, unit};
use sim::manifest::manifest;
use sim::plan::{Delivery, Router, Step};
use sim_engine::{Engine, Options};
use sim_sched::{load_plan, tick_plan, Scheduler};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

pub use sim_defs::DefsReport;
pub use sim_map::MapReport;

/// Absolute address of unit slot 0 (the presentation module addresses units as 3315584 + 280 * slot).
pub const UNIT_TABLE_ADDR: u32 = 3_315_584;
/// Units one player may have; player p owns the slots p * 500 + 1 ..= (p + 1) * 500 (slot 0 is "no unit").
pub const UNITS_PER_PLAYER: u32 = 500;
/// Slots of the unit table: 10 players x 500, plus the empty slot 0.
pub const POOL_COUNT: u32 = 10 * UNITS_PER_PLAYER + 1;
const UNIT_SIZE: u32 = layout::unit::SIZE as u32;
const UNIT_ALIVE: u32 = 0x1000_0000;
/// Block offset of the heap: it starts past the unit table (which ends at 0x47e0d8).
const HEAP_OFF: u32 = 0x380000;
const BLOCK_SIZE: u32 = 64 << 20;
/// Load-data offsets (above the class word table at the start of the region) of what this crate puts there.
const LD_LOS_TABLE: u32 = 0x10000;
const LD_TEXT: u32 = 0x20000;
/// the sight-mask frame table in the ABI layout (see `fix_los_table`)
const LD_LOS_FIX: u32 = 0x28000;

#[derive(Clone, Debug)]
pub struct PlayerCfg {
    /// 0 ARM, 1 CORE
    pub side: u32,
    pub human: bool,
}

#[derive(Clone, Debug)]
pub struct MatchConfig {
    pub modules_dir: PathBuf,
    pub game_dir: PathBuf,
    pub map: String,
    pub players: Vec<PlayerCfg>,
    pub verbose: bool,
}

#[derive(Clone, Debug)]
pub struct UnitInfo {
    pub slot: u32,
    pub type_index: u32,
    pub owner: u32,
    /// raw 16.16 fixed point
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub heading: u16,
    pub health: u32,
}

/// Movement's and orders' effects reach units under their own kinds (336-347, 304-317), which units.Apply does not
/// accept (it takes 352-367 and 384-398): the engine has to turn each into the units event of the same meaning.
/// Layouts follow interfaces/movement.h, orders.h and units.h; None means the effect has no units event.
fn translate_for_units(p: &[u8]) -> Option<Vec<u8>> {
    if p.len() < 8 {
        return Some(p.to_vec());
    }
    let w = |i: usize| u32::from_le_bytes(p[i..i + 4].try_into().unwrap());
    let mk = |kind: u32, words: &[u32]| -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&kind.to_le_bytes());
        v.extend_from_slice(&p[4..8]);
        for x in words {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v
    };
    let need = |n: usize| p.len() >= n;
    let same = |kind: u32| -> Option<Vec<u8>> {
        let mut v = p.to_vec();
        v[0..4].copy_from_slice(&kind.to_le_bytes());
        Some(v)
    };
    match w(0) {
        // movement effects
        337 => same(365),
        338 if need(16) => Some(mk(363, &[5, w(8), 0, w(12)])),
        339 if need(20) => Some(mk(363, &[7, w(8), w(12), w(16)])),
        340 => same(366),
        341 => same(384),
        342 => same(367),
        343 if need(12) => Some(mk(353, &[0xc, (w(8) & 3) << 2])),
        344 => same(356),
        345 => same(352),
        346 => Some(mk(385, &[])),
        // orders effects
        304 => same(352),
        305 => same(356),
        306 => same(357),
        307 => same(358),
        308 => same(359),
        309 => same(360),
        310 => same(361),
        312 => same(355),
        313 => same(353),
        314 if need(12) => Some(mk(354, &[w(8), 0])),
        315 => same(362),
        316 if need(20) => Some(mk(363, &[7, w(8), w(12), w(16)])),
        317 => same(364),
        _ => Some(p.to_vec()),
    }
}

/// Effects that reach orders under another module's kind: movement's ORDER_FLAGS (336) is orders' STATUS_FLAGS (292,
/// same layout: unit, order, flags); weapons' ATTACKED (272) is orders' ATTACKED (293) and PARALYZE (277) is 294.
fn translate_for_orders(p: &[u8]) -> Option<Vec<u8>> {
    if p.len() < 4 {
        return Some(p.to_vec());
    }
    let k = u32::from_le_bytes(p[0..4].try_into().unwrap());
    let to: u32 = match k {
        336 => 292,
        272 => 293,
        277 => 294,
        240 => 288,
        243 => 290,
        _ => return Some(p.to_vec()),
    };
    let mut v = p.to_vec();
    v[0..4].copy_from_slice(&to.to_le_bytes());
    Some(v)
}

/// Load each unit type's 3DO model and COB script into the load data (sim-loaddata). A static, not a `MatchConfig`
/// field, so that other crates' struct literals keep compiling. Set before `Match::new`.
pub static LOAD_SCRIPTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn set_scripts(on: bool) {
    LOAD_SCRIPTS.store(on, std::sync::atomic::Ordering::Relaxed);
    BUILD_STANCE_SHIM.store(!on, std::sync::atomic::Ordering::Relaxed);
}

/// Load the weapon definitions (sim-weapons) after the unit types; on by default (`sim_match::set_weapons`).
pub static LOAD_WEAPONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn set_weapons(on: bool) {
    LOAD_WEAPONS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// See `SharedSched::on_emit`: true while no unit has a script.
pub static BUILD_STANCE_SHIM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// orders' START_SCRIPT (311) and movement's (347) are scripts' START (416, same 76-byte layout).
fn translate_for_scripts(p: &[u8]) -> Option<Vec<u8>> {
    let mut v = p.to_vec();
    if v.len() >= 4 && matches!(u32::from_le_bytes(v[0..4].try_into().unwrap()), 311 | 347) {
        v[0..4].copy_from_slice(&416u32.to_le_bytes());
    }
    Some(v)
}

/// The scheduler, shared so that this crate can route commands itself between ticks.
struct SharedSched(Arc<Mutex<Scheduler>>);
impl Router for SharedSched {
    fn on_emit(&mut self, publisher: &str, payload: &[u8], in_tick: bool) -> Vec<Delivery> {
        let mut dels = self.0.lock().unwrap().on_emit(publisher, payload, in_tick);
        if let Some(k) = emit_trace() {
            let kind = payload.get(0..4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).unwrap_or(0);
            if k.contains(&kind) {
                eprintln!("emit {publisher} kind {kind} {:02x?} -> {:?}", payload, dels.iter().map(|d| (d.subscriber.clone(), d.payload.get(0..4).map(|b| u32::from_le_bytes(b.try_into().unwrap())))).collect::<Vec<_>>());
            }
        }
        // Build-stance shim: no unit has a COB script here, so orders' START_SCRIPT (311, form 2) for StartBuilding /
        // StopBuilding never reaches a script that sets Unit.cobStateFlags bit 0 (UNITS_SCRIPT_VALUE which 5). Send that
        // value to units ourselves (count 1 = StartBuilding, 0 = StopBuilding). Remove when scripts are loaded.
        if publisher == "orders" && payload.len() >= 60 && u32::from_le_bytes(payload[0..4].try_into().unwrap()) == 311 {
            let w = |i: usize| u32::from_le_bytes(payload[i..i + 4].try_into().unwrap());
            if w(8) == 2 && BUILD_STANCE_SHIM.load(std::sync::atomic::Ordering::Relaxed) {
                let mut v = Vec::new();
                for x in [386u32, w(4), 5, w(56)] {
                    v.extend_from_slice(&x.to_le_bytes());
                }
                dels.push(Delivery { subscriber: "units".into(), payload: v });
            }
        }
        dels.into_iter()
            .filter_map(|mut d| {
                d.payload = translate_misc(&d.subscriber, &d.payload)?;
                if d.subscriber == "units" {
                    d.payload = translate_for_units(&d.payload)?;
                } else if d.subscriber == "orders" {
                    d.payload = translate_for_orders(&d.payload)?;
                } else if d.subscriber == "scripts" {
                    d.payload = translate_for_scripts(&d.payload)?;
                }
                Some(d)
            })
            .collect()
    }
    fn drain(&mut self, subscriber: &str) -> Vec<Vec<u8>> {
        let q = self.0.lock().unwrap().drain(subscriber);
        let q: Vec<Vec<u8>> = q.iter().filter_map(|p| translate_misc(subscriber, p)).collect();
        if subscriber == "units" {
            q.iter().filter_map(|p| translate_for_units(p)).collect()
        } else if subscriber == "orders" {
            q.iter().filter_map(|p| translate_for_orders(p)).collect()
        } else if subscriber == "scripts" {
            q.iter().filter_map(|p| translate_for_scripts(p)).collect()
        } else {
            q
        }
    }
    fn reset(&mut self) {
        self.0.lock().unwrap().reset()
    }
}


struct Shared {
    fs: Fs,
    map_name: String,
    players: Vec<PlayerCfg>,
    defs: Option<DefsReport>,
    map: Option<MapReport>,
    verbose: bool,
    /// addresses of the four map info records (name -> address)
    infos: Vec<(&'static str, u32)>,
    /// first free byte of load data after the unit models and scripts (the art goes there)
    art_next: u32,
    weapon_art: Vec<sim_weapons::WeaponArt>,
    lava: bool,
    /// draws made from the load stream by `InitExplosions`
    explosion_draws: u32,
}

pub struct Match {
    pub engine: Engine,
    pub defs: DefsReport,
    pub map: MapReport,
    sched: Arc<Mutex<Scheduler>>,
    tick_steps: Vec<Step>,
    cfg: MatchConfig,
    /// the commanders made at the start: (slot, player)
    pub commanders: Vec<(u32, u32)>,
    n_ticks: u32,
    sim_events: Rc<RefCell<Vec<Vec<u8>>>>,
    /// the seeds this match was made with: (game_seed, crt_seed)
    pub seeds: (u32, u32),
    /// for each player the start position (index in `map.start_positions`) it was given
    pub start_slots: Vec<usize>,
}

impl Match {
    pub fn num_players(&self) -> u32 {
        self.cfg.players.len() as u32
    }
    pub fn ticks(&self) -> u32 {
        self.n_ticks
    }
}

fn off(e: &Engine, addr: u32) -> u32 {
    addr.wrapping_sub(e.block_base())
}

fn player_addr(e: &Engine, p: u32) -> u32 {
    e.game_addr() + game::PLAYERS_1B63 as u32 + p * player::SIZE as u32
}

/// Runs `f` with the engine's memory and its heap taken out together (the loaders want both at once).
fn with_heap<R>(e: &mut Engine, f: impl FnOnce(&mut sim::mem::Mem, &mut SimHeap) -> R) -> R {
    let mut heap = std::mem::replace(e.heap(), SimHeap::new(0, 0));
    let r = {
        let mut m = e.mem();
        f(&mut m, &mut heap)
    };
    *e.heap() = heap;
    r
}

fn put_text(e: &mut Engine, at: &mut u32, s: &str) -> u32 {
    let a = *at;
    let mut m = e.mem();
    m.write_cstr(a, s, s.len() as u32 + 1);
    *at += (s.len() as u32 + 1 + 3) & !3;
    a
}

impl Match {
    pub fn new(cfg: MatchConfig) -> Result<Match, String> {
        if cfg.players.is_empty() || cfg.players.len() > 10 {
            return Err("MatchConfig.players must hold 1 to 10 players".into());
        }
        let mut fs = Fs::new();
        fs.mount_game_directory(&cfg.game_dir).map_err(|e| format!("cannot mount game directory {}: {e}", cfg.game_dir.display()))?;
        let opts = Options { verbose: cfg.verbose, block_size: Some(BLOCK_SIZE), heap_off: HEAP_OFF, print_summary: cfg.verbose, ..Options::default() };
        let mut engine = Engine::new(&cfg.modules_dir, opts)?;
        let (game_seed, crt_seed) = resolve_seeds();
        engine.rng().srand(0, crt_seed); // the main stream: seeded once, when the program starts
        let sched = Arc::new(Mutex::new(Scheduler::new()));
        engine.set_router(Box::new(SharedSched(sched.clone())));
        if !AI_ON.load(std::sync::atomic::Ordering::Relaxed) {
            engine.set_skip(&["ai"]);
        }

        let sh = Rc::new(RefCell::new(Shared {
            fs,
            map_name: cfg.map.clone(),
            players: cfg.players.clone(),
            defs: None,
            map: None,
            verbose: cfg.verbose,
            infos: Vec::new(),
            art_next: manifest().load_data.0 + 0x40000,
            weapon_art: Vec::new(),
            lava: false,
            explosion_draws: 0,
        }));
        register_load_natives(&mut engine, &sh);
        let sim_events: Rc<RefCell<Vec<Vec<u8>>>> = Rc::new(RefCell::new(Vec::new()));
        register_tick_natives(&mut engine, &sim_events);
        // the infos the RegionSize/Init calls name: allocate now, fill when the map and the unit table exist
        for (name, size) in [("econ_map_info", 8u32), ("path_map_info", 16), ("los_map_info", 4), ("players_map_info", 4)] {
            let a = engine.alloc(size);
            if a == 0 {
                return Err("heap exhausted allocating a map info".into());
            }
            engine.set_named(name, a as i32);
            sh.borrow_mut().infos.push((name, a));
        }
        engine.set_named("local_player", 0);
        // the regions and move limits get their values in the natives that make them; give every named argument a value
        for (n, _) in sim_sched::NAMED_ARGS {
            if !matches!(*n, "econ_map_info" | "path_map_info" | "los_map_info" | "players_map_info") {
                engine.set_named(n, 0);
            }
        }
        engine.set_named("local_player", cfg.players.iter().position(|p| p.human).unwrap_or(0) as i32);

        // schedule.md "The load" / engine-core.md 4.1: the main stream was seeded from crt_seed when the engine was made (above);
        // the match load seeds the generator of RandomInt from game_seed and the load stream from crt_seed.
        {
            let r = engine.rng();
            r.seed_int(game_seed);
            r.srand(1, crt_seed);
        }
        engine.set_in_tick(false);
        engine.run(&load_plan()).map_err(|e| format!("load plan failed: {e}"))?;
        // schedule.md "The load", after the steps: the start position shuffle of a skirmish whose start positions are not fixed
        let np = cfg.players.len();
        let mut start_slots: Vec<usize> = (0..np).collect();
        if RANDOM_STARTS.load(std::sync::atomic::Ordering::Relaxed) {
            let r = engine.rng();
            // 2 players or fewer: one draw v first, shuffle only when (v * 2) / 0x8000 is not 0; more: shuffle with no such draw
            let go = if np <= 2 { (r.game_rand(1) * 2) / 0x8000 != 0 } else { true };
            if go {
                r.shuffle(1, &mut start_slots);
            }
        }

        let (defs, map) = {
            let s = sh.borrow();
            (s.defs.clone().ok_or("the load never ran units.LoadUnitTypes")?, s.map.clone().ok_or("the load never ran los_radar.LoadTntMap")?)
        };
        let mut m = Match { engine, defs, map, sched, tick_steps: tick_plan(), cfg, commanders: Vec::new(), n_ticks: 0, sim_events, seeds: (game_seed, crt_seed), start_slots };
        m.create_commanders()?;
        Ok(m)
    }

    fn create_commanders(&mut self) -> Result<(), String> {
        let n = self.cfg.players.len();
        if self.map.start_positions.len() < n {
            return Err(format!("map {} has {} start positions for {} players", self.cfg.map, self.map.start_positions.len(), n));
        }
        for p in 0..n {
            let side = self.cfg.players[p].side as usize;
            let cmd = self.defs.sides.get(side).map(|s| s.1.clone()).ok_or(format!("no side {side} in sidedata"))?;
            let ty = self.defs.unit_index(&cmd).ok_or(format!("commander type {cmd} not found"))?;
            let (x, z) = self.map.start_positions[self.start_slots.get(p).copied().unwrap_or(p)];
            let slot = self.create_unit(p as u32, ty, x, z)?;
            if self.cfg.verbose {
                eprintln!("match: player {p} side {side} commander {cmd} (type {ty}) in slot {slot} at ({x}, {z})");
            }
            self.commanders.push((slot, p as u32));
        }
        Ok(())
    }

    /// units.CreateUnit(player, type, pos, finished 1, mode 1, id 0) at a world position (x, z); returns the slot.
    pub fn create_unit(&mut self, player: u32, ty: u32, wx: i32, wz: i32) -> Result<u32, String> {
        let (scratch, size) = manifest().scratch;
        let at = scratch + size - 64; // the high end: nested Applys use the low end
        let y = self.ground_height(wx, wz);
        {
            let mut m = self.engine.mem();
            m.wi32(at, wx.wrapping_mul(65536));
            m.wi32(at + 4, y);
            m.wi32(at + 8, wz.wrapping_mul(65536));
        }
        let r = self.engine.call("units", "CreateUnit", &[player as i32, ty as i32, at as i32, 1, 1, 0])? as u32;
        if r == 0 {
            return Err(format!("units.CreateUnit({player}, {ty}) returned 0 (no unit made)"));
        }
        Ok((r - UNIT_TABLE_ADDR) / UNIT_SIZE)
    }

    /// `Cell.height` under a world position, as the y of a position (16.16).
    fn ground_height(&mut self, wx: i32, wz: i32) -> i32 {
        let g = self.engine.game_addr();
        let bb = self.engine.block_base();
        let mut m = self.engine.mem();
        let (w, h) = (m.r32(g + game::WIDTH as u32) as i32, m.r32(g + game::HEIGHT as u32) as i32);
        let (cx, cz) = ((wx / 16).clamp(0, w - 1), (wz / 16).clamp(0, h - 1));
        let cells = m.r32(g + game::CELLS as u32) + bb;
        m.r8(cells + (cz * w + cx) as u32 * cell::SIZE as u32 + cell::HEIGHT as u32) as i32 * 65536
    }

    /// One tick: the counter first (engine-core 4.2), then the tick plan.
    pub fn tick(&mut self) -> Result<(), String> {
        let a = self.engine.game_addr() + game::TICKS as u32;
        self.n_ticks += 1;
        let t = self.n_ticks;
        self.engine.mem().w32(a, t);
        self.engine.set_in_tick(true);
        let r = self.engine.run(&self.tick_steps);
        self.engine.set_in_tick(false);
        r.map_err(|e| format!("tick {}: {e}", self.ticks()))
    }

    /// An interface command event (for example ORDERS_GROUP_COMMAND, 112 bytes), delivered between two ticks to
    /// the subscribers of publisher "engine".
    pub fn send_command(&mut self, payload: &[u8]) -> Result<(), String> {
        if payload.len() < 4 {
            return Err("a command payload starts with its 32-bit kind".into());
        }
        let kind = u32::from_le_bytes(payload[0..4].try_into().unwrap());
        if kind == 297 || kind == 298 {
            // ExpandGroupCommand runs instead of Apply (specs/orders.md); it publishes one COMMAND per unit itself
            let (scratch, size) = manifest().scratch;
            let at = scratch + size - 4096;
            self.engine.mem().slice_mut(at, payload.len() as u32).copy_from_slice(payload);
            let n = self.engine.call("orders", "ExpandGroupCommand", &[at as i32, payload.len() as i32])?;
            if self.cfg.verbose {
                eprintln!("match: ExpandGroupCommand published {n} COMMAND(s)");
            }
            return Ok(());
        }
        let dels = self.sched.lock().unwrap().on_emit("engine", payload, false);
        let (scratch, size) = manifest().scratch;
        let at = scratch + size - 4096;
        for d in dels {
            if !self.engine.has_export(&d.subscriber, "Apply") || (!AI_ON.load(std::sync::atomic::Ordering::Relaxed) && d.subscriber == "ai") {
                continue;
            }
            {
                let mut m = self.engine.mem();
                m.slice_mut(at, d.payload.len() as u32).copy_from_slice(&d.payload);
            }
            self.engine.call(&d.subscriber, "Apply", &[at as i32, d.payload.len() as i32])?;
        }
        Ok(())
    }

    /// Absolute address of unit slot `slot`.
    pub fn unit_addr(&self, slot: u32) -> u32 {
        UNIT_TABLE_ADDR + UNIT_SIZE * slot
    }

    /// The 112-byte ORDERS_GROUP_COMMAND (kind 297) for one unit: `mode` 2 is an explicit move, with the position in
    /// world units (x, z); the unit is bit `slot - first` of the commanding player's range.
    pub fn group_command(&self, slot: u32, mode: i32, wx: i32, wz: i32, y: i32) -> Vec<u8> {
        let player = (slot.max(1) - 1) / UNITS_PER_PLAYER;
        let first = player * UNITS_PER_PLAYER + 1;
        let mut b = vec![0u8; 112];
        let mut w = |o: usize, v: u32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
        w(0, 297);
        w(4, self.unit_addr(first) - self.engine.block_base());
        w(8, mode as u32); // mode
        w(12, 0); // type
        w(16, 0); // queue
        w(20, 0); // target
        w(24, 1); // hasPos
        w(28, (wx as u32).wrapping_mul(65536));
        w(32, y as u32);
        w(36, (wz as u32).wrapping_mul(65536));
        let bit = slot - first;
        w(48 + 4 * (bit / 32) as usize, 1 << (bit % 32));
        b
    }

    /// The 112-byte ORDERS_GROUP_BUILD (kind 298) for one builder: build unit type `ty` (a type index) with its
    /// footprint centred on the world position (wx, wz) as the interface places it (docs/commands.md `build`:
    /// the site cell is snapped to a 2 x 2 cell grid; pos[1] is the ground height).
    pub fn group_build(&mut self, slot: u32, ty: u32, wx: i32, wz: i32) -> Vec<u8> {
        let def = self.defs.unit_def_addr(ty);
        let (fx, fz) = {
            let m = self.engine.mem();
            (m.r16(def + layout::unit_def::FOOTPRINTX as u32) as i16 as i32, m.r16(def + layout::unit_def::FOOTPRINTZ as u32) as i16 as i32)
        };
        let (x, z) = (wx.wrapping_mul(65536), wz.wrapping_mul(65536));
        let cx = ((x.wrapping_sub(fx << 19)).wrapping_add(0x80000) >> 20) as i16 as i32;
        let cz = ((z.wrapping_sub(fz << 19)).wrapping_add(0x80000) >> 20) as i16 as i32;
        let px = (fx + cx * 2) << 19;
        let pz = (fz + cz * 2) << 19;
        let py = self.ground_height(px >> 16, pz >> 16);
        let mut b = self.group_command(slot, 0, 0, 0, 0);
        let mut w = |o: usize, v: u32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
        w(0, 298);
        w(8, 0);
        w(24, 1);
        w(28, px as u32);
        w(32, py as u32);
        w(36, pz as u32);
        w(40, ty);
        w(44, 0);
        b
    }

    /// Every unit that is alive, by slot.
    pub fn units_alive(&mut self) -> Vec<UnitInfo> {
        let mut v = Vec::new();
        let mut m = self.engine.mem();
        for slot in 1..POOL_COUNT {
            let u = UNIT_TABLE_ADDR + UNIT_SIZE * slot;
            let ty = m.r16(u + unit::UNIT_DEF_INDEX as u32) as u32;
            let flags = m.r32(u + unit::FLAGS as u32);
            if ty == 0 || flags & UNIT_ALIVE == 0 {
                continue;
            }
            v.push(UnitInfo {
                slot,
                type_index: ty,
                owner: m.r8(u + unit::PLAYER_INDEX as u32) as u32,
                x: m.ri32(u + unit::POS as u32),
                y: m.ri32(u + unit::POS as u32 + 4),
                z: m.ri32(u + unit::POS as u32 + 8),
                heading: m.r16(u + unit::HEADING as u32),
                health: m.r16(u + unit::HEALTH as u32) as u32,
            });
        }
        v
    }
}

// ------------------------------------------------------------------------------------------------------------------
// the natives

fn register_tick_natives(e: &mut Engine, sim_events: &Rc<RefCell<Vec<Vec<u8>>>>) {
    for n in ["net.ApplyReceivedPackets", "net.SendQueuedPackets", "presentation.CycleFollowedUnit", "presentation.CameraFollowUnit", "presentation.AdvanceParticles", "players.UpdateBlink"] {
        e.set_native(n, Box::new(|_| Ok(())));
    }
    let acc = sim_events.clone();
    e.set_native(
        "sim_events.Drain",
        Box::new(move |e| {
            let mut out = acc.borrow_mut();
            if out.len() > 1 << 18 {
                out.drain(..1 << 17);
            }
            for r in e.drain_sim_events() {
                let mut b = Vec::with_capacity(32);
                b.extend_from_slice(&r.kind.to_le_bytes());
                b.extend_from_slice(&r.flags.to_le_bytes());
                b.extend_from_slice(&r.tick.to_le_bytes());
                for a in r.args {
                    b.extend_from_slice(&a.to_le_bytes());
                }
                out.push(b);
            }
            Ok(())
        }),
    );
}

fn register_load_natives(e: &mut Engine, sh: &Rc<RefCell<Shared>>) {
    for n in [
        "units.InitUnitCategories",
        "features.NopAfterFeatureEnum",
        "weapons.LoadWeaponTypes",
        "units.LoadDownloadMenus",
        "features.FreeFeatureFileList",
        "los_radar.InitRadar",
    ] {
        e.set_native(n, Box::new(|_| Ok(())));
    }

    e.set_native("features.LoadFeatureFileList", Box::new(init_feature_pool));
    let s = sh.clone();
    e.set_native("features.ResolveFeatureLinks", Box::new(move |e| load_features_native(e, &s)));
    let s = sh.clone();
    e.set_native("engine.PublishWindMeteorsReset", Box::new(move |e| wind_reset(e, &s)));
    e.set_native(
        "weapons.AllocWeaponArray",
        Box::new(|e| {
            let p = e.alloc(0x7d64);
            if p == 0 {
                return Err("heap exhausted".into());
            }
            let (g, o) = (e.game_addr(), off(e, p));
            let mut m = e.mem();
            m.w32(g + game::PROJECTILES as u32, o);
            m.w32(g + game::PROJECTILE_COUNT as u32, 0);
            Ok(())
        }),
    );

    let s = sh.clone();
    e.set_native(
        "los_radar.LoadTntMap",
        Box::new(move |e| {
            let (g, gl) = (e.game_addr(), e.globals_addr());
            let ld = manifest().load_data.0;
            let opts = sim_map::MapOptions { reveal_all: true, los_table_addr: Some(ld + LD_LOS_TABLE) };
            let name = s.borrow().map_name.clone();
            let rep = with_heap(e, |m, h| sim_map::load_map(m, h, g, gl, &s.borrow().fs, &name, &opts))?;
            let lava = ota_int(&s.borrow().fs, &name, "lavaworld") != 0;
            s.borrow_mut().lava = lava;
            fix_los_table(e, g);
            // Cell.metal: every cell takes the low 8 bits of the schema's SurfaceMetal (presentation-battle.md 4.A.4 mode 3)
            let sm = surface_metal(&s.borrow().fs, &name, s.borrow().players.len());
            {
                let bb = e.block_base();
                let mut m = e.mem();
                let (w, h) = (m.r32(g + game::WIDTH as u32), m.r32(g + game::HEIGHT as u32));
                let cells = m.r32(g + game::CELLS as u32) + bb;
                for i in 0..w * h {
                    m.w8(cells + i * cell::SIZE as u32 + cell::METAL as u32, sm);
                }
            }
            fill_mission(e, &rep, sm, s.borrow().players.len(), lava)?;
            if rep.gravity.is_none() {
                let mut m = e.mem();
                m.wi32(g + game::GRAVITY as u32, 112);
            }
            // the players of this match, for Game.numPlayers
            let n = s.borrow().players.len() as u16;
            let mut m = e.mem();
            m.w16(g + game::NUM_PLAYERS as u32, n);
            if s.borrow().verbose {
                eprintln!("match: map {} {}x{} cells, {} start positions", rep.map_name, rep.width, rep.height, rep.start_positions.len());
            }
            s.borrow_mut().map = Some(rep);
            Ok(())
        }),
    );

    let s = sh.clone();
    e.set_native(
        "units.LoadUnitTypes",
        Box::new(move |e| {
            let (g, gl) = (e.game_addr(), e.globals_addr());
            let opts = sim_defs::DefsOptions { block_base: e.block_base(), ..Default::default() };
            let rep = with_heap(e, |m, h| sim_defs::load_defs(m, h, g, gl, &s.borrow().fs, &opts))?;
            if s.borrow().verbose {
                eprintln!("match: {} unit types, {} movement classes", rep.unit_count, rep.movement_classes);
                for w in rep.warnings.iter().take(5) {
                    eprintln!("match: defs warning: {w}");
                }
            }
            let mut weapon_art = Vec::new();
            if LOAD_WEAPONS.load(std::sync::atomic::Ordering::Relaxed) {
                let units = sim_weapons::UnitsIn::from_defs(&rep);
                let bb = e.block_base();
                let wrep = with_heap(e, |m, h| {
                    sim_weapons::load_weapons(m, h, g, gl, bb, &s.borrow().fs, &units, &sim_weapons::WeaponsOptions::standard())
                })?;
                weapon_art = wrep.art.clone();
                if s.borrow().verbose {
                    eprintln!("match: {} weapon records, {} damage entries, {} type sets", wrep.count, wrep.damage_entries, wrep.type_sets);
                    for w in wrep.warnings.iter().take(5) {
                        eprintln!("match: weapons warning: {w}");
                    }
                }
            }
            if LOAD_SCRIPTS.load(std::sync::atomic::Ordering::Relaxed) {
                let ld = manifest().load_data;
                let dl = sim_loaddata::DefsLike { defs_addr: rep.defs_addr, types_addr: rep.types_addr };
                let (units, rpt) = {
                    let m = e.mem();
                    let units: Vec<sim_loaddata::UnitRef> = (1..rep.names.len() as u32).map(|i| sim_loaddata::UnitRef::from_defs(&m, &dl, i)).collect();
                    (units, ())
                };
                let _ = rpt;
                let bb = e.block_base();
                let r = {
                    let mut m = e.mem();
                    sim_loaddata::load_unit_data(&mut m, ld.0, ld.1, ld.0 + 0x40000, bb, &s.borrow().fs, &units)?
                };
                s.borrow_mut().art_next = r.next_free.max(ld.0 + 0x40000);
                if s.borrow().verbose {
                    eprintln!("match: loaddata {} bytes used, {} bytes wanted, overflow {}", r.bytes_used, r.bytes_wanted, r.overflow);
                }
            }
            s.borrow_mut().weapon_art = weapon_art;
            *TYPE_NAMES.lock().unwrap() = rep.names.clone();
            s.borrow_mut().defs = Some(rep);
            Ok(())
        }),
    );

    e.set_native("units.AllocateUnitMemory", Box::new(alloc_unit_memory));

    e.set_native(
        "units.GetMovementLimits",
        Box::new(|e| {
            let gl = e.globals_addr();
            let arr = e.alloc(32 * 16);
            if arr == 0 {
                return Err("heap exhausted".into());
            }
            let mut count = 0;
            {
                let mut m = e.mem();
                for k in 0..32u32 {
                    let c = gl + sg::G_MOVEMENT_CLASSES as u32 + k * layout::movement_class::SIZE as u32;
                    if m.r32(c + layout::movement_class::NAME as u32) == 0 {
                        continue;
                    }
                    let o = arr + count * 16;
                    m.w32(o, k);
                    // footprintX, footprintZ, maxWaterDepth, minWaterDepth (shorts), then the four slope bytes: the
                    // movement class record has the same order from offset 4
                    let src = m.slice(c + 4, 12).to_vec();
                    m.slice_mut(o + 4, 12).copy_from_slice(&src);
                    count += 1;
                }
            }
            e.set_named("move_limits", arr as i32);
            e.set_named("move_class_count", count as i32);
            Ok(())
        }),
    );

    let s = sh.clone();
    e.set_native("engine.GrowStateBlock", Box::new(move |e| grow_state_block(e, &s)));
    let s = sh.clone();
    e.set_native("players.InitPlayers", Box::new(move |e| init_players(e, &s)));
    let s = sh.clone();
    e.set_native("weapons.InitExplosions", Box::new(move |e| init_explosions(e, &s)));
}

fn alloc_unit_memory(e: &mut Engine) -> Result<(), String> {
    let (g, bb) = (e.game_addr(), e.block_base());
    let end = UNIT_TABLE_ADDR + POOL_COUNT * UNIT_SIZE;
    if end > bb + HEAP_OFF {
        return Err(format!("the unit table ends at {end:#x}, past the heap start {:#x}", bb + HEAP_OFF));
    }
    let pa: Vec<u32> = (0..11).map(|p| player_addr(e, p)).collect();
    let mut m = e.mem();
    m.fill(UNIT_TABLE_ADDR, POOL_COUNT * UNIT_SIZE, 0);
    for k in 1..POOL_COUNT {
        let u = UNIT_TABLE_ADDR + k * UNIT_SIZE;
        let p = (k - 1) / UNITS_PER_PLAYER;
        m.w16(u + unit::ID as u32, k as u16);
        m.w32(u + unit::PLAYER as u32, pa[p as usize] - bb);
        m.w8(u + unit::PLAYER_INDEX as u32, p as u8);
    }
    for p in 0..10u32 {
        let first = p * UNITS_PER_PLAYER + 1;
        m.w32(pa[p as usize] + player::UNITS_BEGIN as u32, UNIT_TABLE_ADDR + first * UNIT_SIZE - bb);
        m.w32(pa[p as usize] + player::UNITS_END as u32, UNIT_TABLE_ADDR + (first + UNITS_PER_PLAYER - 1) * UNIT_SIZE - bb);
    }
    m.w16(g + game::UNITS_PER_PLAYER as u32, UNITS_PER_PLAYER as u16);
    m.w16(g + game::POOL_COUNT as u32, POOL_COUNT as u16);
    m.w32(g + game::UNITS as u32, UNIT_TABLE_ADDR - bb);
    m.w32(g + game::UNIT_TABLE as u32, UNIT_TABLE_ADDR - bb);
    m.w32(g + game::UNITS_END as u32, UNIT_TABLE_ADDR + (POOL_COUNT - 1) * UNIT_SIZE - bb);
    m.w16(g + game::MAX_UNITS_SETTING as u32, UNITS_PER_PLAYER as u16);
    m.w16(g + game::MAX_UNITS as u32, UNITS_PER_PLAYER as u16);
    m.w16(g + game::MAX_UNITS_37EEC as u32, UNITS_PER_PLAYER as u16);
    Ok(())
}

fn init_players(e: &mut Engine, sh: &Rc<RefCell<Shared>>) -> Result<(), String> {
    let (g, bb) = (e.game_addr(), e.block_base());
    let players = sh.borrow().players.clone();
    let local = players.iter().position(|p| p.human).unwrap_or(0) as u8;
    for p in 0..11u32 {
        let pa = player_addr(e, p);
        let cfg = players.get(p as usize).filter(|_| p < 10);
        let info = if cfg.is_some() { e.alloc(pi::SIZE as u32) } else { 0 };
        if cfg.is_some() && info == 0 {
            return Err("heap exhausted".into());
        }
        let mut m = e.mem();
        m.w8(pa + player::INDEX as u32, p as u8);
        m.w32(pa + player::ID as u32, 0x2000 + p);
        if let Some(c) = cfg {
            let ty = if c.human { 1u8 } else { 2 };
            m.wi32(pa + player::ACTIVE as u32, 1);
            m.w8(pa + player::TYPE as u32, ty);
            m.w32(pa + player::INFO as u32, info - bb);
            m.write_cstr(pa + player::NAME as u32, &format!("Player {p}"), 30);
            m.write_cstr(pa + player::FULL_NAME as u32, &format!("Player {p}"), 30);
            m.w8(info + pi::KIND as u32, ty);
            m.w8(info + pi::SIDE as u32, c.side as u8);
            m.w8(info + pi::COLOR as u32, p as u8);
            m.w32(info + pi::ID as u32, 0x2000 + p);
            m.w16(info + pi::ENERGY as u32, 10); // hundreds
            m.w16(info + pi::METAL as u32, 10);
            m.w16(info + pi::MAX_UNITS as u32, UNITS_PER_PLAYER as u16);
            if p as u8 == local {
                m.w8(info + pi::FLAGS_97 as u32, 1); // host
            }
            // starting resources; the capacity is computed by economy (storage of the finished units + these two
            // bonuses, players.md "the start": max(setup hundreds * 100, 200))
            m.w32(pa + player::ENERGY as u32, 1000f32.to_bits());
            m.w32(pa + player::METAL as u32, 1000f32.to_bits());
            m.w32(pa + player::ENERGY_STORAGE_BONUS as u32, 1000f32.to_bits());
            m.w32(pa + player::METAL_STORAGE_BONUS as u32, 1000f32.to_bits());
            // alliances none: each player is allied with itself only
            m.w8(pa + player::ALLIED as u32 + p, 1);
            m.w8(pa + player::ALLIED_BY as u32 + p, 1);
            m.w8(pa + player::SHARE_LOS as u32 + p, 1);
            m.w8(pa + player::SHARE_VISION as u32 + p, 1);
            m.w8(pa + player::SHARE_MAPPING as u32 + p, 1);
        }
    }
    {
        let mut m = e.mem();
        let f = m.r16(g + game::UI_OPTION_FLAGS as u32);
        m.w16(g + game::UI_OPTION_FLAGS as u32, f | 0x400);
        m.w8(g + game::LOCAL_PLAYER as u32, local);
        m.w8(g + game::PLAYER_INDEX as u32, local);
        m.w16(g + game::NUM_PLAYERS as u32, players.len() as u16);
    }
    // each player's UnitResources record (Player.econ; economy.md section 3) and the RESET that names its player
    let (scratch, size) = manifest().scratch;
    let at = scratch + size - 4096;
    for p in 0..players.len() as u32 {
        let rec = e.alloc(layout::unit_resources::SIZE as u32);
        if rec == 0 {
            return Err("heap exhausted".into());
        }
        let pa = player_addr(e, p);
        {
            let mut m = e.mem();
            m.w32(pa + player::ECON as u32, rec - bb);
            m.w32(at, 0); // ECONOMY_RESET
            m.w32(at + 4, p);
            m.w32(at + 8, 0);
        }
        e.call("economy", "Apply", &[at as i32, 12])?;
    }
    if AI_ON.load(std::sync::atomic::Ordering::Relaxed) {
        for p in 0..players.len() as u32 {
            let off = player_addr(e, p) as i32; // the module takes the record address
            e.call("ai", "CreateSquads", &[off])?;
            e.call("ai", "CreateSquadManager", &[off])?;
            e.call("ai", "CreatePlayerAI", &[p as i32])?;
            e.call("ai", "RebuildFeatureCells", &[p as i32])?;
        }
    }
    for p in 0..players.len() as i32 {
        e.call("units", "CreateFactoryIndex", &[p])?;
        e.call("los_radar", "CreateUnitIndex", &[p])?;
    }
    Ok(())
}

fn init_explosions(e: &mut Engine, sh: &Rc<RefCell<Shared>>) -> Result<(), String> {
    let g = e.game_addr();
    // the three explosion animations (Game.lists, each pixel one draw of the load stream), the fx sequences
    // (Game.src1..3 and the other six) and every weapon's explosionSeq / splash, as GAF frame tables in load data
    {
        let want = sim_weapons::art::shadow_pixel_total();
        if want != sim_weapons::art::SHADOW_DRAWS {
            eprintln!("match: WARNING the explosion animations have {want} pixels, the schedule says {}", sim_weapons::art::SHADOW_DRAWS);
        }
        let draws: Vec<u16> = {
            let r = e.rng();
            (0..want).map(|_| r.game_rand(1) as u16).collect()
        };
        let s = sh.borrow();
        let ld = manifest().load_data;
        let mut art = sim_weapons::art::ArtLoader::new(&s.fs, s.art_next, ld.0 + ld.1);
        let mut it = draws.iter();
        let mut m = e.mem();
        let n = art.build_lists(&mut m, g, || *it.next().unwrap_or(&0) as u32);
        EXPLOSION_DRAWS.store(n, std::sync::atomic::Ordering::Relaxed);
        if n != sim_weapons::art::SHADOW_DRAWS {
            eprintln!("match: WARNING the explosion animations took {n} load stream draws, not {}", sim_weapons::art::SHADOW_DRAWS);
        }
        art.load_fx_and_weapons(&mut m, g, &s.weapon_art, s.lava);
        *ART_NAMES.lock().unwrap() = art.rep.names.clone();
        if s.verbose {
            let r = &art.rep;
            eprintln!(
                "match: art: {} frame tables, {} frames, {} bytes of load data (from {:#x}); {} weapons with an explosion, {} with a splash; frame durations seen {}..{}",
                r.tables, r.frames, r.bytes, s.art_next, r.weapons_explosion, r.weapons_splash, r.duration_range.0, r.duration_range.1
            );
            for w in r.warnings.iter().take(8) {
                eprintln!("match: art warning: {w}");
            }
        }
    }
    let ld = manifest().load_data.0;
    let mut at = ld + LD_TEXT + 0x4000;
    let name = put_text(e, &mut at, "explodepiece");
    let bb = e.block_base();
    let mut m = e.mem();
    m.w32(g + game::COUNT_1491B as u32, 0);
    for i in 0..300u32 {
        let s = g + game::SLOTS as u32 + i * layout::debris_piece::SIZE as u32;
        m.w8(s + layout::debris_piece::STATE as u32, 0xff);
        m.w32(s + layout::debris_piece::VERTEX_COUNT as u32, 8);
        m.w32(s + layout::debris_piece::FACE_COUNT as u32, 6);
        m.wi32(s + layout::debris_piece::FIRST_FACE as u32, -1);
        m.w32(s + layout::debris_piece::NAME as u32, name);
        m.w32(s + layout::debris_piece::VERTS as u32, g + game::VERTICES as u32 + i * 96 - bb);
        let faces = g + game::FRAMES as u32 + i * 192;
        m.w32(s + layout::debris_piece::FACES as u32, faces - bb);
        for f in 0..6u32 {
            let fa = faces + f * layout::piece_frame::SIZE as u32;
            m.w32(fa + layout::piece_frame::COUNT as u32, 4);
            m.w32(fa + layout::piece_frame::COLOR as u32, 200);
            m.w32(fa + layout::piece_frame::FLAGS as u32, 1);
        }
    }
    Ok(())
}

/// Sizes, allocates and names the four regions; fills the map infos; makes the order type table.
fn grow_state_block(e: &mut Engine, sh: &Rc<RefCell<Shared>>) -> Result<(), String> {
    let g = e.game_addr();
    let (w, h) = {
        let m = e.mem();
        (m.r32(g + game::WIDTH as u32), m.r32(g + game::HEIGHT as u32))
    };
    let move_classes = {
        let gl = e.globals_addr();
        let m = e.mem();
        (0..32u32).filter(|k| m.r32(gl + sg::G_MOVEMENT_CLASSES as u32 + k * 16) != 0).count() as u32
    };
    let infos = sh.borrow().infos.clone();
    let addr = |n: &str| infos.iter().find(|i| i.0 == n).unwrap().1;
    {
        let mut m = e.mem();
        let a = addr("econ_map_info");
        m.w32(a, POOL_COUNT);
        m.w32(a + 4, 10);
        let a = addr("path_map_info");
        m.w32(a, w);
        m.w32(a + 4, h);
        m.w32(a + 8, POOL_COUNT);
        m.w32(a + 12, move_classes);
        m.w32(addr("los_map_info"), POOL_COUNT);
        m.w32(addr("players_map_info"), 10);
    }
    for (module, info, region) in [
        ("pathfinding", "path_map_info", "pathfinding"),
        ("economy", "econ_map_info", "economy"),
        ("players", "players_map_info", "players"),
        ("los_radar", "los_map_info", "los_radar"),
    ] {
        let size = e.call(module, "RegionSize", &[addr(info) as i32])? as u32;
        let a = e.alloc(size.max(8) + 64);
        if a == 0 {
            return Err(format!("heap exhausted allocating the {module} region of {size} bytes"));
        }
        if sh.borrow().verbose {
            eprintln!("match: {module} region {size} bytes at {a:#x}");
        }
        e.set_region(module, a);
        e.set_named(&format!("{region}_region"), a as i32);
        e.set_named(&format!("{region}_region_size"), size as i32);
    }
    make_order_table(e)
}

fn make_order_table(e: &mut Engine) -> Result<(), String> {
    let gl = e.globals_addr();
    let bb = e.block_base();
    let n = order_table::ORDER_TABLE.len() as u32;
    let tab = e.alloc(n * layout::order_table_entry::SIZE as u32);
    if tab == 0 {
        return Err("heap exhausted".into());
    }
    let mut at = manifest().load_data.0 + LD_TEXT;
    for (k, (name, value, flags, notify)) in order_table::ORDER_TABLE.iter().enumerate() {
        let np = put_text(e, &mut at, name);
        let vp = put_text(e, &mut at, value);
        let a = tab + k as u32 * layout::order_table_entry::SIZE as u32;
        let mut m = e.mem();
        m.w32(a + layout::order_table_entry::VALUE as u32, vp);
        m.w32(a + layout::order_table_entry::NOTIFY as u32, *notify);
        m.w32(a + layout::order_table_entry::FLAGS as u32, *flags);
        m.w32(a + layout::order_table_entry::NAME as u32, np);
    }
    if at > manifest().load_data.0 + LD_TEXT + 0x4000 {
        return Err("the order table text overran its room".into());
    }
    let v = gl + sg::G_MISSION_ORDER_TABLE_VEC as u32;
    let mut m = e.mem();
    m.w32(v + layout::block_vector::FIRST_WORD as u32, tab - bb);
    m.w32(v + layout::block_vector::LAST_WORD as u32, tab - bb + n * layout::order_table_entry::SIZE as u32);
    m.w32(v + layout::block_vector::END_WORD as u32, tab - bb + n * layout::order_table_entry::SIZE as u32);
    Ok(())
}

/// features.InitFeatureAnimPool (an engine slot the plan does not name): 2048 free spots, a pseudo-unit, empty lists.
fn init_feature_pool(e: &mut Engine) -> Result<(), String> {
    let (g, bb) = (e.game_addr(), e.block_base());
    let spots = e.alloc(2048 * layout::feature_spot::SIZE as u32);
    let pu = e.alloc(layout::feature_pseudo_unit::SIZE as u32);
    if spots == 0 || pu == 0 {
        return Err("heap exhausted".into());
    }
    let mut m = e.mem();
    for i in 0..2048u32 {
        let s = spots + i * layout::feature_spot::SIZE as u32;
        m.w16(s + layout::feature_spot::NEXT as u32, (i as i32 - 1) as u16);
        m.w16(s + layout::feature_spot::PREV as u32, if i == 2047 { 0xffff } else { (i + 1) as u16 });
    }
    let pool = g + game::POOL as u32;
    m.w32(pool, spots - bb); // entries
    m.w32(pool + 4, pu - bb); // featureUnit
    m.wi32(pool + 8, -1); // usedHead
    m.wi32(pool + 12, -1); // restHead
    m.wi32(pool + 16, 0); // freeHead
    Ok(())
}

/// A player's resource fields, as the on-screen view reads them (linuxhost/src/viewbuild.rs).
#[derive(Clone, Debug, Default)]
pub struct PlayerRes {
    pub metal: f32,
    pub energy: f32,
    pub metal_capacity: f32,
    pub energy_capacity: f32,
    pub metal_income: f32,
    pub energy_income: f32,
    pub metal_usage: f32,
    pub energy_usage: f32,
}

impl Match {
    pub fn player_res(&mut self, p: u32) -> PlayerRes {
        let pa = player_addr(&self.engine, p);
        let m = self.engine.mem();
        let f = |o: usize| f32::from_bits(m.r32(pa + o as u32));
        PlayerRes {
            metal: f(player::METAL),
            energy: f(player::ENERGY),
            metal_capacity: f(player::METAL_CAPACITY),
            energy_capacity: f(player::ENERGY_CAPACITY),
            metal_income: f(player::METAL_INCOME),
            energy_income: f(player::ENERGY_INCOME),
            metal_usage: f(player::METAL_USAGE),
            energy_usage: f(player::ENERGY_USAGE),
        }
    }
}

impl Match {
    /// A one-line dump of a unit's order list, motion and flags, for debugging.
    pub fn debug_unit(&mut self, slot: u32) -> String {
        let bb = self.engine.block_base();
        let u = self.unit_addr(slot);
        let m = self.engine.mem();
        let list = m.r32(u + unit::LIST as u32);
        let list2 = m.r32(u + unit::LIST2 as u32);
        let motion = m.r32(u + unit::MOTION as u32);
        let kinds = if list != 0 { vec![m.r8(list + bb + 4), m.r8(list + bb + 5)] } else { vec![] };
        let hex = |a: u32, n: u32| m.slice(a, n).iter().map(|b| format!("{b:02x}")).collect::<String>();
        let mo = if motion != 0 { hex(motion + bb, 47) } else { String::new() };
        let goal = if motion != 0 { m.r32(motion + bb) } else { 0 };
        let gd = if goal != 0 { hex(goal + bb, 101) } else { String::new() };
        let od = if list != 0 { hex(list + bb, 86) } else { String::new() };
        format!("goal[{gd}] motion[{mo}] order[{od}] list {list:#x} kind/state {kinds:?} list2 {list2:#x} motion {motion:#x} flags {:#x}", m.r32(u + unit::FLAGS as u32))
    }
}

impl Match {
    /// map.CanPlaceUnitFootprint(def of `slot`'s type, id, cell, 1) for a cell (debugging).
    pub fn can_place(&mut self, slot: u32, cx: i32, cz: i32) -> Result<i32, String> {
        let u = self.unit_addr(slot);
        let ty = self.engine.mem().r16(u + unit::UNIT_DEF_INDEX as u32) as u32;
        let def = self.defs.unit_def_addr(ty);
        let (scratch, size) = manifest().scratch;
        let at = scratch + size - 128;
        {
            let mut m = self.engine.mem();
            m.w16(at, cx as u16);
            m.w16(at + 2, cz as u16);
        }
        self.engine.call("map", "CanPlaceUnitFootprint", &[def as i32, slot as i32, at as i32, 1])
    }
}

impl Match {
    /// The unit def of type `ty`: (energymake, metalmake, energystorage, metalstorage, energyuse, buildtime, metalcost, energycost) as read from the block.
    pub fn def_economy(&mut self, ty: u32) -> [f32; 8] {
        use sim::layout::unit_def as ud;
        let def = self.defs.unit_def_addr(ty);
        let m = self.engine.mem();
        let f = |o: usize| f32::from_bits(m.r32(def + o as u32));
        [f(ud::ENERGYMAKE), f(ud::METALMAKE), f(ud::ENERGYSTORAGE), f(ud::METALSTORAGE), f(ud::ENERGYUSE), f(ud::BUILDTIME), f(ud::METAL_COST), f(ud::ENERGY_COST)]
    }
}

impl Match {
    /// Cells with metal (`Cell.metal` > 0) as (cell x, cell z, metal), in scan order.
    pub fn metal_cells(&mut self) -> Vec<(i32, i32, u8)> {
        let g = self.engine.game_addr();
        let bb = self.engine.block_base();
        let mut m = self.engine.mem();
        let (w, h) = (m.r32(g + game::WIDTH as u32) as i32, m.r32(g + game::HEIGHT as u32) as i32);
        let cells = m.r32(g + game::CELLS as u32) + bb;
        let mut v = Vec::new();
        for z in 0..h {
            for x in 0..w {
                let c = m.r8(cells + (z * w + x) as u32 * cell::SIZE as u32 + cell::METAL as u32);
                if c > 0 {
                    v.push((x, z, c));
                }
            }
        }
        v
    }
}

fn count_start_pos(sec: &files::tdf::Section) -> u32 {
    let mut n = 0;
    for s in sec.sections() {
        if let Some(w) = s.first_value("specialwhat") {
            if String::from_utf8_lossy(w).to_ascii_lowercase().trim().starts_with("startpos") {
                n += 1;
            }
        }
        n += count_start_pos(s);
    }
    n
}

/// The low 8 bits of `SurfaceMetal` of the match's schema: the last schema whose StartPos count is the player count,
/// else the first (presentation-battle.md 4.B.2); 0 when absent.
fn surface_metal(fs: &Fs, map: &str, players: usize) -> u8 {
    let Ok(bytes) = fs.read_file(format!("maps/{map}.ota")) else { return 0 };
    let Ok(ota) = files::ota::Ota::parse(&bytes) else { return 0 };
    let mut pick = None;
    for (i, sc) in ota.schemas.iter().enumerate() {
        if let Some(sec) = ota.schema_section(sc) {
            if count_start_pos(sec) as usize == players {
                pick = Some(i);
            }
        }
    }
    let Some(sc) = ota.schemas.get(pick.unwrap_or(0)) else { return 0 };
    let v = ota.schema_section(sc).map(|s| s.int_value("surfacemetal", 0)).unwrap_or(0);
    if v < 0 { 0 } else { v as u8 }
}

impl Match {
    /// ORDERS_QUEUE_BUILD (kind 289, 44 bytes, docs/commands.md `qbuild`): the build menu click for factory `slot`:
    /// `count` more (or fewer when negative) of the unit type `name`.
    pub fn queue_build(&self, slot: u32, count: i32, name: &str) -> Vec<u8> {
        let mut b = vec![0u8; 44];
        b[0..4].copy_from_slice(&289u32.to_le_bytes());
        b[4..8].copy_from_slice(&(self.unit_addr(slot) - self.engine.block_base()).to_le_bytes());
        b[8..12].copy_from_slice(&count.to_le_bytes());
        for (i, c) in name.bytes().take(31).enumerate() {
            b[12 + i] = c;
        }
        b
    }
}

/// Calls `module.Apply` with one event, the way the engine delivers an event published outside a tick.
fn apply_event(e: &mut Engine, module: &str, payload: &[u8]) -> Result<(), String> {
    let (scratch, size) = manifest().scratch;
    let at = scratch + size - 4096;
    e.mem().slice_mut(at, payload.len() as u32).copy_from_slice(payload);
    e.call(module, "Apply", &[at as i32, payload.len() as i32])?;
    Ok(())
}

/// Before the load step `wind_meteors.UpdateWind` (schedule.md step 14): the wind limits of the map
/// (WIND_METEORS_LIMITS 68, which `los_radar.LoadTntMap` publishes in the real load), WIND_METEORS_RESET (69),
/// meteors off (DISABLE 65) and harmless shower parameters (PARAMS 66: no meteors fall while disabled; the gap is
/// long so that the schedule does not draw every tick).
fn wind_reset(e: &mut Engine, sh: &Rc<RefCell<Shared>>) -> Result<(), String> {
    let (lo, hi) = {
        let s = sh.borrow();
        let m = s.map.as_ref().ok_or("wind reset before the map loaded")?;
        (m.wind_min, m.wind_max)
    };
    let mut v = Vec::new();
    for x in [68u32, lo as u32, hi as u32] {
        v.extend_from_slice(&x.to_le_bytes());
    }
    apply_event(e, "wind_meteors", &v)?;
    apply_event(e, "wind_meteors", &69u32.to_le_bytes())?;
    apply_event(e, "wind_meteors", &65u32.to_le_bytes())?;
    let mut p = vec![0u8; 52];
    p[0..4].copy_from_slice(&66u32.to_le_bytes());
    p[36..40].copy_from_slice(&50i32.to_le_bytes());
    for (o, f) in [(40usize, 1.0f32), (44, 1.0), (48, 600.0)] {
        p[o..o + 4].copy_from_slice(&f.to_bits().to_le_bytes());
    }
    apply_event(e, "wind_meteors", &p)?;
    if sh.borrow().verbose {
        eprintln!("match: wind limits {lo}..{hi}");
    }
    Ok(())
}

impl Match {
    /// (windSpeed, windDirection, windStrength, windX, windZ, speed min, speed max) of Game.
    pub fn wind(&mut self) -> (i32, u16, f32, i32, i32) {
        let g = self.engine.game_addr();
        let m = self.engine.mem();
        (
            m.ri32(g + game::WIND_SPEED as u32),
            m.r16(g + game::WIND_DIRECTION as u32),
            f32::from_bits(m.r32(g + game::WIND_STRENGTH as u32)),
            m.ri32(g + game::WIND_X as u32),
            m.ri32(g + game::WIND_Z as u32),
        )
    }
}

/// `Game.net` (the Mission record, specs/mission.md section 3) for a skirmish: type 2 and the map's figures, the start
/// resources and the start position rules, so that `mission.GetGameType` / `GetMissionParams` / `GetStartPosition`
/// answer what the map says (a null record would read the first bytes of the block).
fn fill_mission(e: &mut Engine, rep: &MapReport, surface_metal: u8, players: usize, lava: bool) -> Result<(), String> {
    use layout::{mission as mi, mission_rule as mr};
    let rec = e.alloc(mi::SIZE as u32);
    let rules = e.alloc(12 * rep.start_positions.len().max(1) as u32);
    if rec == 0 || rules == 0 {
        return Err("heap exhausted".into());
    }
    let (g, bb) = (e.game_addr(), e.block_base());
    let mut m = e.mem();
    m.w32(rec + mi::TYPE as u32, 2);
    m.w32(rec + mi::LAVA_WORLD as u32, lava as u32);
    m.w32(rec + mi::SURFACE_METAL as u32, surface_metal as u32);
    m.wi32(rec + mi::MIN_WIND_SPEED as u32, rep.wind_min);
    m.wi32(rec + mi::MAX_WIND_SPEED as u32, rep.wind_max);
    m.wi32(rec + mi::GRAVITY as u32, rep.gravity.unwrap_or(112));
    m.w32(rec + mi::TIDAL_STRENGTH as u32, (rep.tidal as f32).to_bits());
    m.w32(rec + mi::KILL_MUL as u32, 1f32.to_bits());
    m.w32(rec + mi::TIME_MUL as u32, 1f32.to_bits());
    for p in 0..players.min(10) as u32 {
        m.w32(rec + mi::START_METAL as u32 + 4 * p, 1000f32.to_bits());
        m.w32(rec + mi::START_ENERGY as u32 + 4 * p, 1000f32.to_bits());
    }
    for (i, &(x, z)) in rep.start_positions.iter().enumerate() {
        let r = rules + 12 * i as u32;
        m.w32(r + mr::TYPE as u32, 1);
        m.w32(r + mr::ID as u32, i as u32);
        m.w16(r + mr::X as u32, x as u16);
        m.w16(r + mr::Z as u32, z as u16);
    }
    m.w32(rec + mi::RULES as u32, rules - bb);
    m.w32(rec + mi::RULE_COUNT as u32, rep.start_positions.len() as u32);
    m.w32(g + game::NET as u32, rec - bb);
    Ok(())
}

impl Match {
    /// The sim event records (32 bytes each, the layout of docs/sim-events.md: kind u16, flags u16, tick u32, six u32
    /// arguments; a continuation record keeps flag bit 15) drained since the last call, oldest first. The caller hands
    /// them to the presentation. Radar events name a snapshot in the radar arena, which is emptied at each drain: not kept.
    pub fn take_sim_events(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut *self.sim_events.borrow_mut())
    }
}

impl Match {
    /// ORDERS_GROUP_COMMAND mode 3 (attack) for one unit against the unit in slot `target` (docs/commands.md 6.2:
    /// `target` the unit's reference, the position the target's whole world units).
    pub fn group_attack(&mut self, slot: u32, target: u32) -> Vec<u8> {
        let tu = self.unit_addr(target);
        let (x, y, z) = {
            let m = self.engine.mem();
            (m.ri32(tu + unit::POS as u32), m.ri32(tu + unit::POS as u32 + 4), m.ri32(tu + unit::POS as u32 + 8))
        };
        let mut b = self.group_command(slot, 3, 0, 0, 0);
        let bb = self.engine.block_base();
        let mut w = |o: usize, v: u32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
        w(20, tu - bb);
        w(28, ((x >> 16) << 16) as u32);
        w(32, y as u32);
        w(36, ((z >> 16) << 16) as u32);
        b
    }

    /// Creates a finished unit of type `name` for `player` at a world position (the match's own start-up path).
    pub fn spawn(&mut self, player: u32, name: &str, wx: i32, wz: i32) -> Result<u32, String> {
        let ty = self.defs.unit_index(name).ok_or(format!("unit type {name} not found"))?;
        self.create_unit(player, ty, wx, wz)
    }
}

/// Unit type names by type index (for the AI queue-build translation); set at the unit type load.
pub static TYPE_NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());

const SCRIPT_NAMES: [&str; 11] = [
    "", "FirePrimary", "FireSecondary", "FireTertiary", "AimPrimary", "AimSecondary", "AimTertiary", "RockUnit", "SetMaxReloadTime", "HitByWeapon", "TakeDamage",
];

/// The effect kinds that reach a subscriber under the publisher's kind (design list section 3): weapons, targeting,
/// features, ai and economy effects. None drops the delivery (the receiver has no kind for it).
fn translate_misc(sub: &str, p: &[u8]) -> Option<Vec<u8>> {
    if p.len() < 4 {
        return Some(p.to_vec());
    }
    let w = |i: usize| -> u32 { p.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).unwrap_or(0) };
    let k = w(0);
    let words = |v: &[u32]| -> Vec<u8> { v.iter().flat_map(|x| x.to_le_bytes()).collect() };
    let same = |kind: u32| -> Option<Vec<u8>> {
        let mut v = p.to_vec();
        v[0..4].copy_from_slice(&kind.to_le_bytes());
        Some(v)
    };
    // insert a zero unit word after the kind (features' header is the kind alone)
    let with_unit = |kind: u32| -> Option<Vec<u8>> {
        let mut v = words(&[kind, 0]);
        v.extend_from_slice(&p[4..]);
        Some(v)
    };
    match (sub, k) {
        ("units", 272) => Some(words(&[388, w(4)])),
        ("ai", 272) => same(224),
        ("units", 273 | 280 | 282 | 283) => None,
        ("units", 274) => Some(words(&[389, w(4)])),
        ("units", 275) => same(390),
        ("units", 276) => same(391),
        ("units", 281) => same(355),
        ("units", 208) => same(392),
        ("units", 209) => same(393),
        ("units", 210) => same(394),
        ("units", 245) => same(352),
        ("units", 246) if p.len() >= 16 => Some(words(&[362, w(4), 3, w(8), w(12), 0])),
        ("scripts", 278) if p.len() >= 44 => {
            let script = (w(8) as usize).min(10);
            let mut nm = [0u8; 32];
            nm[..SCRIPT_NAMES[script].len()].copy_from_slice(SCRIPT_NAMES[script].as_bytes());
            let mut v = words(&[416, w(4), if w(20) != 0 { 1 } else { 0 }, 0]);
            v.extend_from_slice(&nm);
            v.extend_from_slice(&words(&[w(12), w(16), w(24), w(28), w(32), w(36), w(40)]));
            Some(v)
        }
        ("scripts", 279) => same(417),
        ("scripts", 112) => {
            let mut nm = [0u8; 32];
            nm[..13].copy_from_slice(b"TargetCleared");
            let mut v = words(&[416, w(4), 1, 0]);
            v.extend_from_slice(&nm);
            v.extend_from_slice(&words(&[0, 0, 1, w(8), 0, 0, 0]));
            Some(v)
        }
        ("scripts", 48) => with_unit(418),
        ("scripts", 49) => with_unit(419),
        ("map", 50) => with_unit(168),
        ("weapons", 51) => with_unit(265),
        ("weapons", 80) => with_unit(266),
        ("orders", 241) if p.len() >= 16 => {
            let names = TYPE_NAMES.lock().unwrap();
            let name = names.get(w(8) as usize)?;
            let mut v = words(&[289, w(4), w(12)]);
            let mut nm = [0u8; 32];
            let n = name.len().min(31);
            nm[..n].copy_from_slice(&name.as_bytes()[..n]);
            v.extend_from_slice(&nm);
            Some(v)
        }
        _ => Some(p.to_vec()),
    }
}

/// Load flag: the map's features and the unit corpses (sim-features); `set_features(false)` keeps the empty tables
/// and the 0xffff corpse guard.
pub static LOAD_FEATURES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn set_features(on: bool) {
    LOAD_FEATURES.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// `features.ResolveFeatureLinks` (load step 10): feature types of the map and of the unit corpses, the map's
/// features into the cells, `UnitDef.corpse` per unit type. Before `map.BuildAllPassMaps` (step 13).
fn load_features_native(e: &mut Engine, sh: &Rc<RefCell<Shared>>) -> Result<(), String> {
    let (g, gl, bb) = (e.game_addr(), e.globals_addr(), e.block_base());
    let defs = sh.borrow().defs.clone().ok_or("features before the unit types")?;
    let corpses: Vec<(u32, String)> = {
        let s = sh.borrow();
        (1..=defs.unit_count)
            .map(|i| {
                let txt = sim_defs::unit_fbi_text(&s.fs, &format!("units/{}.fbi", defs.names[i as usize])).unwrap_or_default();
                let c = txt
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once('=')?;
                        k.trim().eq_ignore_ascii_case("corpse").then(|| v.trim().trim_end_matches(';').trim().to_string())
                    })
                    .unwrap_or_default();
                (i, c)
            })
            .collect()
    };
    if !LOAD_FEATURES.load(std::sync::atomic::Ordering::Relaxed) {
        let mut m = e.mem();
        for (i, _) in &corpses {
            m.w16(defs.unit_def_addr(*i) + layout::unit_def::CORPSE as u32, 0xffff);
        }
        return Ok(());
    }
    let mut extra: Vec<String> = corpses.iter().map(|c| c.1.clone()).filter(|c| !c.is_empty()).collect();
    extra.sort();
    extra.dedup();
    let opts = sim_features::FeaturesOptions { extra_types: extra, ..Default::default() };
    let name = sh.borrow().map_name.clone();
    let rep = with_heap(e, |m, h| sim_features::load_features(m, h, g, gl, bb, &sh.borrow().fs, &name, &opts))?;
    {
        let mut m = e.mem();
        for (i, c) in &corpses {
            m.w16(defs.unit_def_addr(*i) + layout::unit_def::CORPSE as u32, rep.type_index(c).unwrap_or(0xffff));
        }
    }
    if sh.borrow().verbose {
        eprintln!(
            "match: {} feature types, {} placed, {} refused, {} metal stamped, {} border cells",
            rep.type_count, rep.instance_count, rep.refused, rep.metal_stamped, rep.border_cells
        );
        for w in rep.warnings.iter().take(5) {
            eprintln!("match: features warning: {w}");
        }
    }
    Ok(())
}

impl Match {
    /// Searches outward from the world position (wx, wz) for a site where `map.CanPlaceUnitFootprint` accepts unit type
    /// `name` (as an unowned slot-0 test); returns its world position, the way `group_build` would take it.
    pub fn find_site(&mut self, name: &str, wx: i32, wz: i32) -> Option<(i32, i32)> {
        let ty = self.defs.unit_index(name)?;
        let def = self.defs.unit_def_addr(ty);
        let (scratch, size) = manifest().scratch;
        let at = scratch + size - 128;
        for r in 0..40i32 {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dz.abs()) != r {
                        continue;
                    }
                    let (x, z) = (wx + dx * 16, wz + dz * 16);
                    let (fx, fz) = {
                        let m = self.engine.mem();
                        (m.r16(def + layout::unit_def::FOOTPRINTX as u32) as i16 as i32, m.r16(def + layout::unit_def::FOOTPRINTZ as u32) as i16 as i32)
                    };
                    let cx = ((x.wrapping_mul(65536)).wrapping_sub(fx << 19).wrapping_add(0x80000) >> 20) as i16 as i32;
                    let cz = ((z.wrapping_mul(65536)).wrapping_sub(fz << 19).wrapping_add(0x80000) >> 20) as i16 as i32;
                    {
                        let mut m = self.engine.mem();
                        m.w16(at, cx as u16);
                        m.w16(at + 2, cz as u16);
                    }
                    if let Ok(v) = self.engine.call("map", "CanPlaceUnitFootprint", &[def as i32, 1, at as i32, 1]) {
                        if v != 0 {
                            return Some((x, z));
                        }
                    }
                }
            }
        }
        None
    }
}

impl Match {
    /// `Cell.feature` of the cell at (cx, cz) (0xffff none, 0xfffe covered), debugging.
    pub fn cell_feature(&mut self, cx: i32, cz: i32) -> u16 {
        let g = self.engine.game_addr();
        let bb = self.engine.block_base();
        let m = self.engine.mem();
        let w = m.r32(g + game::WIDTH as u32) as i32;
        let cells = m.r32(g + game::CELLS as u32) + bb;
        m.r16(cells + (cz * w + cx) as u32 * cell::SIZE as u32 + cell::FEATURE as u32)
    }
}

/// Run the computer player's AI module (squads, managers, per-tick updates). `sim_match::set_ai(false)` skips it.
pub static AI_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn set_ai(on: bool) {
    AI_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

impl Match {
    /// Debug: the player's AI manager and the group of a unit slot.
    pub fn debug_ai(&mut self, p: u32, slot: u32) -> String {
        let pa = player_addr(&self.engine, p);
        let bb = self.engine.block_base();
        let u = self.unit_addr(slot);
        let gl = self.engine.globals_addr();
        let m = self.engine.mem();
        let ai = m.r32(pa + player::AI as u32);
        let groups = m.r32(pa + player::GROUPS as u32);
        let mgr: String = if ai != 0 { m.slice(ai + bb, 40).iter().map(|b| format!("{b:02x}")).collect() } else { String::new() };
        let sq: String = if groups != 0 { (0..10).map(|i| format!("{} ", m.r32(groups + bb + i * 32 + 8))).collect() } else { String::new() };
        let _ = gl;
        format!("player {p} type {} active {} ai {ai:#x} groups {groups:#x} unit group {} mgr[{mgr}] sq {sq}", m.r8(pa + player::TYPE as u32), m.r32(pa + player::ACTIVE as u32), m.ri32(u + unit::GROUP as u32))
    }
}

/// Occupancy of the weapon pools (for `runmatch --pools` and the leak check).
#[derive(Clone, Copy, Debug, Default)]
pub struct PoolStats {
    /// `Game.projectileCount` (entries in the table, dead ones included until compaction) and those not dead.
    pub projectiles: u32,
    pub projectiles_live: u32,
    /// `Game.count_1491b`: used entries of the explosion/debris table (300 slots).
    pub explosions: u32,
    /// of those, entries with a debris piece (`obj` not 0)
    pub debris_obj: u32,
    /// of those, entries whose `ref1.src` or `ref2.src` (an explosion animation) is still set
    pub animating: u32,
    /// debris pool pieces in use (`DebrisPiece.state` not 0xff), of 300
    pub pieces: u32,
    /// exploded pieces in use (`g_explodedPieces`, of 100)
    pub exploded: u32,
}

impl Match {
    pub fn pool_stats(&mut self) -> PoolStats {
        use layout::{debris as db, debris_piece as dp, projectile as pj};
        let (g, gl, bb) = (self.engine.game_addr(), self.engine.globals_addr(), self.engine.block_base());
        let m = self.engine.mem();
        let mut s = PoolStats::default();
        let pc = m.r32(g + game::PROJECTILE_COUNT as u32).min(300);
        let pa = m.r32(g + game::PROJECTILES as u32);
        s.projectiles = pc;
        if pa != 0 {
            for i in 0..pc {
                let p = pa + bb + i * pj::SIZE as u32;
                if m.r16(p + pj::FLAGS as u32) & 2 == 0 {
                    s.projectiles_live += 1;
                }
            }
        }
        s.explosions = m.r32(g + game::COUNT_1491B as u32).min(300);
        for i in 0..s.explosions {
            let d = g + game::DEBRIS as u32 + i * db::SIZE as u32;
            if m.r32(d + db::OBJ as u32) != 0 {
                s.debris_obj += 1;
            }
            if m.r32(d + db::REF1 as u32 + 8) != 0 || m.r32(d + db::REF2 as u32 + 8) != 0 {
                s.animating += 1;
            }
        }
        for i in 0..300u32 {
            if m.r8(g + game::SLOTS as u32 + i * dp::SIZE as u32 + dp::STATE as u32) != 0xff {
                s.pieces += 1;
            }
        }
        for i in 0..100u32 {
            if m.r32(gl + sg::G_EXPLODED_PIECES as u32 + 4 * i) != 0 {
                s.exploded += 1;
            }
        }
        s
    }
}

/// Draws of the load stream made by `weapons.InitExplosions` in the last load (the schedule says 391,606).
pub static EXPLOSION_DRAWS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// An integer key of the map's `.ota` (the global header, else schema 0), 0 when absent.
fn ota_int(fs: &Fs, map: &str, key: &str) -> i32 {
    let Ok(bytes) = fs.read_file(format!("maps/{map}.ota")) else { return 0 };
    let Ok(ota) = files::ota::Ota::parse(&bytes) else { return 0 };
    let s0 = ota.schemas.first().and_then(|s| ota.schema_section(s));
    let r = [ota.global(), s0].into_iter().flatten().find_map(|s| s.int(key)).map(|v| v as i32).unwrap_or(0);
    r
}

/// sim-map synthesises `Game.losTable` with its entries behind a pointer at +40; the ABI (module-abi 9.3, GetGafFrame) has the
/// 8-byte entries (frame address, duration) inline from +40. Rebuild the table that way in its own place (the frames stay).
fn fix_los_table(e: &mut Engine, g: u32) {
    let at = manifest().load_data.0 + LD_LOS_FIX;
    let mut m = e.mem();
    let ft = m.r32(g + game::LOS_TABLE as u32);
    if ft == 0 {
        return;
    }
    let (n, ents) = (m.r16(ft) as u32, m.r32(ft + 40));
    if ents != ft + 44 || n > 64 {
        return;
    }
    m.fill(at, 40 + 8 * n, 0);
    m.w16(at, n as u16);
    for i in 0..n {
        let f = m.r32(ents + 4 * i);
        m.w32(at + 40 + 8 * i, f);
        m.w32(at + 44 + 8 * i, 1);
    }
    m.w32(g + game::LOS_TABLE as u32, at);
}

/// One used entry of the explosion/debris table (`Game.debris[i]`, 84 bytes), decoded for a viewer. See VIEW-NOTES.md.
#[derive(Clone, Debug, Default)]
pub struct ExplosionInfo {
    pub index: u32,
    /// `Debris.obj` (a block offset to a `DebrisPiece`, 0 for a plain explosion effect)
    pub obj: u32,
    /// position, 16.16 fixed point (x, y, z)
    pub pos: [i32; 3],
    /// the animation cursors: (animation address or 0, frame index, ticks left on the frame)
    pub ref1: (u32, u32, u32),
    pub ref2: (u32, u32, u32),
    pub flags: u16,
}

impl Match {
    /// The used entries of `Game.debris` (the first `Game.count_1491b`), in order.
    pub fn explosions(&mut self) -> Vec<ExplosionInfo> {
        use layout::debris as db;
        let g = self.engine.game_addr();
        let m = self.engine.mem();
        let n = m.r32(g + game::COUNT_1491B as u32).min(300);
        (0..n)
            .map(|i| {
                let d = g + game::DEBRIS as u32 + i * db::SIZE as u32;
                let cur = |o: usize| (m.r32(d + o as u32 + 8), m.r16(d + o as u32) as u32, m.r16(d + o as u32 + 2) as u32);
                ExplosionInfo {
                    index: i,
                    obj: m.r32(d + db::OBJ as u32),
                    pos: [m.ri32(d + db::POS as u32), m.ri32(d + db::POS as u32 + 4), m.ri32(d + db::POS as u32 + 8)],
                    ref1: cur(db::REF1),
                    ref2: cur(db::REF2),
                    flags: m.r16(d + db::FLAGS as u32),
                }
            })
            .collect()
    }
}

/// The two seeds of a match (engine-core.md 4.1): `game_seed` for the generator of `RandomInt`, `crt_seed` for the main stream
/// (when the engine starts) and the load stream (when the match loads). Set before `Match::new`.
pub static SEEDS: Mutex<Option<(u32, u32)>> = Mutex::new(None);
pub fn set_seeds(game_seed: u32, crt_seed: u32) {
    *SEEDS.lock().unwrap() = Some((game_seed, crt_seed));
}

/// Start positions: false (default, "Location: Fixed") player p starts at position p; true shuffles them from the load stream.
pub static RANDOM_STARTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_random_starts(on: bool) {
    RANDOM_STARTS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// `set_seeds`, else `BTM_SEED=n` for both, else the clock (a normal game).
fn resolve_seeds() -> (u32, u32) {
    if let Some(s) = *SEEDS.lock().unwrap() {
        return s;
    }
    if let Some(n) = std::env::var("BTM_SEED").ok().and_then(|s| s.parse::<u32>().ok()) {
        return (n, n);
    }
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let t = d.subsec_nanos() ^ (d.as_secs() as u32).rotate_left(7);
    (t, t.wrapping_mul(0x9e37_79b9).rotate_left(11) ^ 0x5bd1_e995)
}

impl Match {
    /// A 64-bit FNV-1a hash of the live units (slot, type, owner, position, heading, health), each player's resources, the
    /// tick and the three random words: equal digests of two runs mean equal states.
    pub fn digest(&mut self) -> u64 {
        self.digest_with(true)
    }

    /// `digest` without the three random words: only what the game shows (units and resources).
    pub fn digest_state(&mut self) -> u64 {
        self.digest_with(false)
    }

    fn digest_with(&mut self, with_rng: bool) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut put = |v: u64| {
            for b in v.to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100_0000_01b3);
            }
        };
        put(self.n_ticks as u64);
        for u in self.units_alive() {
            for v in [u.slot, u.type_index, u.owner, u.x as u32, u.y as u32, u.z as u32, u.heading as u32, u.health] {
                put(v as u64);
            }
        }
        for p in 0..self.cfg.players.len() as u32 {
            let r = self.player_res(p);
            for v in [r.metal, r.energy, r.metal_capacity, r.energy_capacity, r.metal_income, r.energy_income, r.metal_usage, r.energy_usage] {
                put(v.to_bits() as u64);
            }
        }
        if with_rng {
            let r = *self.engine.rng();
            put(r.main as u64);
            put(r.load as u64);
            put(r.seed as u64);
        }
        h
    }
}

/// The frame tables made from GAF entries by the last load: (address, gaf file name, entry name), for a viewer that wants the
/// file and entry of an explosion animation (`Debris.ref1.src` / `ref2.src`, `WeaponDef.explosionSeq` / `splash`).
pub static ART_NAMES: Mutex<Vec<(u32, String, String)>> = Mutex::new(Vec::new());

/// The GAF file (`anims/<file>.gaf`) and entry name of an animation address, or None for the shadow animations
/// (`Game.lists[0..3]`, made at load, not read from a GAF) and unknown addresses.
pub fn art_name(addr: u32) -> Option<(String, String)> {
    ART_NAMES.lock().unwrap().iter().find(|t| t.0 == addr).map(|t| (t.1.clone(), t.2.clone()))
}

impl Match {
    /// `Game.featureCount` (features placed on the map, wrecks included).
    pub fn feature_count(&mut self) -> u32 {
        let g = self.engine.game_addr();
        self.engine.mem().r32(g + game::FEATURE_COUNT as u32)
    }
    /// `UnitDef.corpse` of unit type `ty` (0xffff: none) and the name of that feature type's record.
    pub fn corpse_of(&mut self, ty: u32) -> (u16, String) {
        let def = self.defs.unit_def_addr(ty);
        let (g, bb) = (self.engine.game_addr(), self.engine.block_base());
        let m = self.engine.mem();
        let c = m.r16(def + layout::unit_def::CORPSE as u32);
        let feats = m.r32(g + game::FEATURES as u32) + bb;
        let name = if c < 0xfffb { m.cstr(feats + c as u32 * 256) } else { String::new() };
        (c, name)
    }
}

/// `BTM_EMIT=32,258` prints every emitted effect of those kinds with its routes (debugging).
fn emit_trace() -> Option<&'static Vec<u32>> {
    static F: std::sync::OnceLock<Option<Vec<u32>>> = std::sync::OnceLock::new();
    F.get_or_init(|| std::env::var("BTM_EMIT").ok().filter(|v| !v.is_empty()).map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())).as_ref()
}

impl Match {
    /// Features on the map: cells whose `Cell.feature` is a type index (origin cells; 0xfffe covered cells are not counted).
    pub fn features_placed(&mut self) -> u32 {
        let g = self.engine.game_addr();
        let bb = self.engine.block_base();
        let m = self.engine.mem();
        let (w, h) = (m.r32(g + game::WIDTH as u32), m.r32(g + game::HEIGHT as u32));
        let cells = m.r32(g + game::CELLS as u32) + bb;
        (0..w * h).filter(|i| m.r16(cells + i * cell::SIZE as u32 + cell::FEATURE as u32) < 0xfffb).count() as u32
    }
    /// Name of feature type `t` and its type record's first 0x100 bytes as words (debugging).
    pub fn feature_type_name(&mut self, t: u32) -> String {
        let (g, bb) = (self.engine.game_addr(), self.engine.block_base());
        let m = self.engine.mem();
        let feats = m.r32(g + game::FEATURES as u32) + bb;
        m.cstr(feats + t * 256)
    }
}

impl Match {
    /// The wreck chain of unit type `ty`: the names of corpse, then each `dead` link (0xffff ends it), debugging.
    pub fn corpse_chain(&mut self, ty: u32) -> Vec<String> {
        let (mut f, _) = self.corpse_of(ty);
        let (g, bb) = (self.engine.game_addr(), self.engine.block_base());
        let m = self.engine.mem();
        let feats = m.r32(g + game::FEATURES as u32) + bb;
        let mut v = Vec::new();
        for _ in 0..6 {
            if f >= 0xfffb {
                v.push(format!("end {f:#x}"));
                break;
            }
            v.push(format!("{}({f}, flags {:#x})", m.cstr(feats + f as u32 * 256), m.r16(feats + f as u32 * 256 + 254)));
            f = m.r16(feats + f as u32 * 256 + 244);
        }
        v
    }
}
