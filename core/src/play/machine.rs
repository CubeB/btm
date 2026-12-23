//! The modules of the game: loading them over one shared memory, calling their slots, the router and the inboxes.
use super::host::*;
use super::mem::Mem;
use super::routes::{self, Built, Module, Target};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use crate::engine as eng;
use crate::wasm::{AsContext, AsContextMut, Caller, Engine, Extern, Func, FuncType, IntFunc, Linker, Memory, Store, Table, Val, ValType};

const MANIFEST: &str = include_str!("../../manifest.json");

macro_rules! wasm_bytes {
    ($n:expr) => {
        include_bytes!(concat!("../../modules/", $n, ".wasm")) as &[u8]
    };
}

/// The module binaries built into this program, by name: what two machines must have alike to play one match
/// (docs/multiplayer-implementation.md, section 7, the build digest).
pub fn builtin_modules() -> Vec<(&'static str, &'static [u8])> {
    let mut v: Vec<(&'static str, &'static [u8])> = MODULE_NAMES.iter().map(|n| (*n, plain_module_bytes(n))).collect();
    // the multiplayer build of the presentation module (docs/multiplayer-implementation.md, section 10.2): the screens differ, so it is in
    // the digest too. The mods builds of the presentation and the client Lua module are not: a player's own client mods choose them, and
    // they reach the match only by the commands anyone can send
    v.push(("presentation_mp", wasm_bytes!("presentation_mp")));
    #[cfg(feature = "mods")]
    v.extend([
        ("economy_mods", wasm_bytes!("economy_mods")),
        ("orders_mods", wasm_bytes!("orders_mods")),
        ("scripts_mods", wasm_bytes!("scripts_mods")),
        ("targeting_mods", wasm_bytes!("targeting_mods")),
        ("units_mods", wasm_bytes!("units_mods")),
        ("weapons_mods", wasm_bytes!("weapons_mods")),
    ]);
    v
}

/// Whether the machines this process makes load the multiplayer build of the presentation module. Off unless the host program asks
/// (`btm-playtest` does); `core play` and every judged path never do.
static PRESENTATION_MP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Makes every machine made after it load the multiplayer build of the presentation module (`on`), or the plain one.
pub fn use_presentation_mp(on: bool) {
    PRESENTATION_MP.store(on, std::sync::atomic::Ordering::SeqCst);
}

/// What a machine loads in place of the plain builds.
#[derive(Clone, Copy, Default)]
struct Builds {
    /// The multiplayer build of the presentation module.
    mp: bool,
    /// The mods build of a simulation module that has one: a set other than the base set.
    mods: bool,
    /// The mods build of the presentation module: client mods run (`specs/client-lua.md`).
    client: bool,
}

/// The binary a machine loads for the module `name`.
fn module_bytes(name: &str, Builds { mp, mods, client }: Builds) -> &'static [u8] {
    #[cfg(feature = "mods")]
    if name == "presentation" && client {
        return if mp { wasm_bytes!("presentation_mp_mods") } else { wasm_bytes!("presentation_mods") };
    }
    let _ = client;
    if name == "presentation" && mp {
        return wasm_bytes!("presentation_mp");
    }
    #[cfg(feature = "mods")]
    if let Some(b) = mods_build(name).filter(|_| mods) {
        return b;
    }
    let _ = mods;
    plain_module_bytes(name)
}

/// The mods build of a module, for the modules that have one.
#[cfg(feature = "mods")]
pub fn mods_build(name: &str) -> Option<&'static [u8]> {
    match name {
        "economy" => Some(wasm_bytes!("economy_mods")),
        "orders" => Some(wasm_bytes!("orders_mods")),
        "scripts" => Some(wasm_bytes!("scripts_mods")),
        "targeting" => Some(wasm_bytes!("targeting_mods")),
        "units" => Some(wasm_bytes!("units_mods")),
        "weapons" => Some(wasm_bytes!("weapons_mods")),
        _ => None,
    }
}

fn plain_module_bytes(name: &str) -> &'static [u8] {
    match name {
        "engine" => wasm_bytes!("engine"),
        "wind_meteors" => wasm_bytes!("wind_meteors"),
        "economy" => wasm_bytes!("economy"),
        "features" => wasm_bytes!("features"),
        "ai" => wasm_bytes!("ai"),
        "pathfinding" => wasm_bytes!("pathfinding"),
        "weapons" => wasm_bytes!("weapons"),
        "targeting" => wasm_bytes!("targeting"),
        "los_radar" => wasm_bytes!("los_radar"),
        "orders" => wasm_bytes!("orders"),
        "units" => wasm_bytes!("units"),
        "players" => wasm_bytes!("players"),
        "map" => wasm_bytes!("map"),
        "scripts" => wasm_bytes!("scripts"),
        "movement" => wasm_bytes!("movement"),
        "mission" => wasm_bytes!("mission"),
        "presentation" => wasm_bytes!("presentation"),
        _ => &[],
    }
}

pub type Native = fn(&mut Caller<'_, Host>, &[Val], &mut [Val]) -> Result<(), crate::wasm::Error>;

/// A signature of the manifest: the kinds of the arguments and the result.
#[derive(Clone, Debug)]
pub struct Sig {
    pub args: Vec<ValType>,
    pub ret: Option<ValType>,
}

fn val_type(k: &str) -> ValType {
    match k {
        "f32" => ValType::F32,
        "f64" => ValType::F64,
        _ => ValType::I32,
    }
}

fn parse_sig(v: &Value) -> Sig {
    let args = v[0].as_array().map(|a| a.iter().map(|k| val_type(k.as_str().unwrap_or("int"))).collect()).unwrap_or_default();
    let r = v[1].as_str().unwrap_or("void");
    Sig { args, ret: if r == "void" { None } else { Some(val_type(r)) } }
}

pub fn err(msg: impl Into<String>) -> crate::wasm::Error {
    crate::wasm::error(msg.into())
}

/// Records the message as the fatal error of the run (the first wins) and returns the error that unwinds the call.
pub fn fatal<T>(c: &mut impl AsContextMut<Data = Host>, msg: String) -> Result<T, crate::wasm::Error> {
    let h = host(c);
    if h.fatal.is_none() {
        h.fatal = Some(msg.clone());
    }
    Err(err(msg))
}

/// The host data of a store or a caller. The reference borrows `c`, so it can't be kept across a call into a module, which may use the
/// same data through a nested import.
pub fn host<'a, C: AsContextMut<Data = Host>>(c: &'a mut C) -> &'a mut Host {
    let p: *mut Host = c.as_context_mut().data_mut();
    // the context is made for this call only, but the data is the store's, which `c` borrows for 'a
    unsafe { &mut *p }
}

pub struct Machine {
    pub store: Store<Host>,
    pub engine: Engine,
    pub memory: Memory,
    /// the core's own manifest
    pub manifest: Value,
    pub with_presentation: bool,
}

struct ImportDesc {
    group: String,
    name: String,
    ty: FuncType,
}

pub fn pre_deliver(m: Module, slot: &str) -> bool {
    match m {
        Module::Economy => matches!(slot, "UpdatePlayerEconomy" | "UpdateMetalExtraction" | "UpdateResourceSharing" | "Spend"),
        Module::Features => matches!(slot, "UpdateFeatures" | "AnimateFeatureType" | "ScanFeatureCell" | "UpdateFeatureSpot" | "Place"),
        Module::LosRadar => matches!(
            slot,
            "UpdateUnitLineOfSight" | "RecordRadarUnits" | "UpdateSensorRadarAndCloak" | "RecordRadarMapped" | "ExpireEyeballs"
        ),
        Module::Map => matches!(slot, "CanBuildAt" | "CanPlaceUnitFootprint" | "PickRandomReclaimableResourcesInRadius" | "RefreshMovedUnits" | "RefreshUnitIfStale"),
        Module::Players => matches!(slot, "UpdatePlayerHead" | "UpdatePlayerBody" | "UpdatePlayerTail" | "UpdatePlayersFinish" | "UpdatePlayers"),
        Module::Weapons => matches!(slot, "UpdateProjectiles" | "UpdateExplosions" | "UpdateUnitWeapons"),
        Module::Targeting => !matches!(slot, "Apply" | "ChooseWeapon"),
        Module::WindMeteors => matches!(slot, "UpdateWind" | "UpdateMeteors"),
        Module::Ai => matches!(slot, "UpdateSquads" | "UpdatePlayerAI"),
        _ => false,
    }
}

/// A data word of a module, which the core writes before every call of a slot of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Word {
    Game,
    SimGlobals,
    ExtTdf,
    BlockBase,
    Region,
    #[cfg(feature = "mods")]
    ModRegion,
    HookWords,
    /// a name the core does not know: 0
    Other,
}

impl Word {
    fn named(name: &str) -> Word {
        match name {
            "g_game" => Word::Game,
            "g_simGlobals" => Word::SimGlobals,
            "g_extTdf" => Word::ExtTdf,
            "g_blockBase" => Word::BlockBase,
            "g_region" => Word::Region,
            #[cfg(feature = "mods")]
            "g_modRegion" => Word::ModRegion,
            "g_hookWords" => Word::HookWords,
            _ => Word::Other,
        }
    }
}

fn data_word(h: &Host, mi: &ModInfo, word: Word) -> u32 {
    match word {
        Word::Game => h.game,
        Word::SimGlobals => h.sim,
        Word::ExtTdf => u32::from_le_bytes(*b"tdf\0"),
        Word::BlockBase => BLOCK_BASE,
        Word::Region => mi.region,
        #[cfg(feature = "mods")]
        Word::ModRegion => h.mod_region.as_ref().map_or(0, |r| r.base),
        #[cfg(feature = "mods")]
        Word::HookWords => h.mod_region.as_ref().map_or(super::host::HOOK_ZERO_AREA, |r| r.hook_words()),
        #[cfg(not(feature = "mods"))]
        Word::HookWords => super::host::HOOK_ZERO_AREA,
        Word::Other => 0,
    }
}

/// What a call of a slot does besides calling it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Extra {
    None,
    /// `scripts.GetSweetSpot`, answered from the memo when it can be (`sweet_spot`)
    SweetSpot,
    /// a slot of scripts that changes what a pose reads
    PoseEpoch,
    /// `scripts.PoseUnitModel`: a new epoch, and the key of what it posed is kept
    Pose,
}

fn extra(m: Module, slot: &str) -> Extra {
    match (m, slot) {
        (Module::Scripts, "GetSweetSpot") => Extra::SweetSpot,
        (Module::Scripts, "PoseUnitModel") => Extra::Pose,
        (Module::Scripts, "UpdateObjectState" | "CreateObjectState" | "CreatePlayerObjectState" | "FreeObjectState" | "SetObjectState" | "DeleteScript" | "NewUnitScript" | "SetCob" | "Apply") => Extra::PoseEpoch,
        _ => Extra::None,
    }
}

/// An exported slot of a module, with all that a call of it asks of its name found once: the modules call each other
/// tens of thousands of times a tick in a large match, and the lookups by name cost more than most of the slots.
pub struct Slot {
    module: Module,
    name: &'static str,
    func: Func,
    /// the function with its type checked, for all but the few slots with a float in their signature
    int: Option<IntFunc>,
    results: usize,
    pre_deliver: bool,
    /// the slot is one `viewer::pre` looks at
    viewed: bool,
    extra: Extra,
    /// the module's data words and their addresses
    words: Arc<[(Word, u32)]>,
    /// of an `Init` slot: which argument is the module's region
    region_arg: Option<usize>,
}

/// The slots of one module.
#[derive(Default)]
pub struct Slots {
    by_name: HashMap<&'static str, Arc<Slot>>,
    apply: Option<Arc<Slot>>,
}

impl Slots {
    fn of<C: AsContextMut<Data = Host>>(c: &mut C, mi: &ModInfo) -> Slots {
        let words: Arc<[(Word, u32)]> = mi.data_words.iter().map(|(n, a)| (Word::named(n), *a)).collect();
        let m = mi.module;
        let by_name: HashMap<&'static str, Arc<Slot>> = mi
            .funcs
            .iter()
            .map(|(n, f)| {
                let name = static_name(n);
                let region_arg = match (name, m) {
                    ("Init", Module::Economy) => Some(2),
                    ("Init", Module::Pathfinding | Module::LosRadar | Module::Players) => Some(1),
                    _ => None,
                };
                let slot = Slot {
                    module: m,
                    name,
                    func: *f,
                    int: IntFunc::new(f, &*c),
                    results: f.ty(&*c).results().len(),
                    pre_deliver: pre_deliver(m, name),
                    viewed: super::viewer::looks_at(m, name),
                    extra: extra(m, name),
                    words: words.clone(),
                    region_arg,
                };
                (name, Arc::new(slot))
            })
            .collect();
        Slots { apply: by_name.get("Apply").cloned(), by_name }
    }
}

/// The slot `name` of module `m`; None when the module does not export it.
fn slot_of(h: &Host, m: Module, name: &str) -> Option<Arc<Slot>> {
    h.slots.get(m as usize)?.by_name.get(name).cloned()
}

/// A slot's name for the length of the program. The names are those of the manifest's slots, a few hundred: each is kept once.
fn static_name(name: &str) -> &'static str {
    static NAMES: std::sync::Mutex<std::collections::BTreeSet<&'static str>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = names.get(name) {
        return n;
    }
    let n: &'static str = Box::leak(name.into());
    names.insert(n);
    n
}

/// Calls a slot of a module, delivering its inbox first when the interface says so.
pub fn invoke<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, slot: &str, args: &[Val], results: &mut [Val]) -> Result<(), crate::wasm::Error> {
    match slot_of(host(c), m, slot) {
        Some(s) => invoke_slot(c, &s, args, results),
        None => {
            log_call(c, m, slot);
            // a slot the module does not export is the engine's own
            match super::engine_slots::call_engine_slot(c, m, slot, args, results) {
                Some(r) => r,
                None => fatal(c, format!("{}: no slot {}", m.name(), slot)),
            }
        }
    }
}

fn log_call<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, slot: &str) {
    if calllog() && (host(c).tick == 0 || calllog_mode() == "all") {
        eprintln!("CALLLOG {}.{}", m.name(), slot);
    }
}

fn invoke_slot<C: AsContextMut<Data = Host>>(c: &mut C, s: &Slot, args: &[Val], results: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let m = s.module;
    log_call(c, m, s.name);
    match s.extra {
        Extra::None => {}
        Extra::SweetSpot => return sweet_spot(c, s, args, results),
        Extra::PoseEpoch | Extra::Pose => host(c).pose_epoch += 1,
    }
    if s.pre_deliver {
        deliver_inbox(c, m)?;
    }
    // a multiplayer match: the viewed player follows the player the call computes for (viewer.rs)
    let vw = if s.viewed && super::viewer::on() { super::viewer::pre(c, m, s.name, args, results) } else { super::viewer::Pre::Go };
    if let super::viewer::Pre::Skip = vw {
        return Ok(());
    }
    let r = invoke_slot_raw(c, s, args, results);
    super::viewer::post(c, vw);
    if s.extra == Extra::Pose {
        if let Some(Val::I32(u)) = args.first() {
            let u = *u as u32;
            let k = pose_inputs_key(host(c), u);
            host(c).pose_key.insert(u, k);
        }
    }
    r
}

/// A hash of everything `scripts.GetSweetSpot` reads of a unit: its record, its script record and statics, its model state, the tick and the epoch
/// of the calls that change what a pose reads (docs: scripts.md, "GetSweetSpot", "The pose rule").
fn pose_inputs_key(h: &Host, unit: u32) -> u64 {
    use super::layout_gen as L;
    let all = h.mem.all();
    let mut x: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |a: u32, n: u32| {
        let (a, n) = (a as usize, n as usize);
        if let Some(b) = all.get(a..a + n) {
            let mut i = 0;
            while i + 8 <= b.len() {
                x = (x ^ u64::from_le_bytes(b[i..i + 8].try_into().unwrap())).wrapping_mul(0x100_0000_01b3);
                i += 8;
            }
            while i < b.len() {
                x = (x ^ b[i] as u64).wrapping_mul(0x100_0000_01b3);
                i += 1;
            }
        }
    };
    feed(unit, L::Unit::SIZE);
    let script = h.blk(h.mem.r32(unit + L::Unit::script));
    if script != 0 {
        feed(script, L::UnitScript::SIZE);
        let statics = h.blk(h.mem.r32(script + 16));
        if statics != 0 {
            feed(statics, h.alloc_size(statics));
        }
    }
    let state = h.blk(h.mem.r32(unit + L::Unit::state));
    if state != 0 {
        let n = h.mem.r32(state).min(512);
        feed(state, 34 + 54 * n);
    }
    x = (x ^ h.g32(L::Game::ticks) as u64).wrapping_mul(0x100_0000_01b3);
    x = (x ^ h.pose_epoch).wrapping_mul(0x100_0000_01b3);
    x
}

/// `scripts.GetSweetSpot(unit, out)`: poses the model and runs a query script, which costs far more than every other piece query. The answer
/// is a function of the unit's record, script, statics and model state, so a call that finds them as the last call (or the last pose) left
/// them repeats that call's answer and leaves the posed points as they are (`CORE_MEMOCHECK=1` makes the real call too and compares).
fn sweet_spot<C: AsContextMut<Data = Host>>(c: &mut C, s: &Slot, args: &[Val], results: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (unit, out) = match (args.first(), args.get(1)) {
        (Some(Val::I32(u)), Some(Val::I32(o))) => (*u as u32, *o as u32),
        _ => return real_sweet(c, s, args, results),
    };
    let h = host(c);
    h.sweet_calls += 1;
    if h.sweet_memo_off {
        return real_sweet(c, s, args, results);
    }
    // the query script can read or set a value a handler answers, and every raise must happen as the script makes it
    #[cfg(feature = "mods")]
    if h.mod_region.as_ref().is_some_and(|r| h.mem.r32(r.hook_words() + 8) != 0 || h.mem.r32(r.hook_words() + 12) != 0) {
        return real_sweet(c, s, args, results);
    }
    let k = pose_inputs_key(h, unit);
    let hit = match (h.sweet_memo.get(&unit), h.pose_key.get(&unit)) {
        (Some((mk, bytes)), Some(pk)) if *mk == k && *pk == k => Some(*bytes),
        _ => None,
    };
    if let Some(bytes) = hit {
        h.sweet_hits += 1;
        if memocheck() {
            let before = h.mem.read(out, 12);
            h.mem.write(out, &[0u8; 12]);
            real_sweet(c, s, args, results)?;
            let h = host(c);
            let got = h.mem.read(out, 12);
            if got != bytes {
                eprintln!("SWEETMEMO mismatch unit {unit:x} tick {}: memo {bytes:?} real {got:?} (before {before:?})", h.tick);
            }
            return Ok(());
        }
        h.mem.write(out, &bytes);
        return Ok(());
    }
    real_sweet(c, s, args, results)?;
    let h = host(c);
    let k2 = pose_inputs_key(h, unit);
    let mut b = [0u8; 12];
    b.copy_from_slice(&h.mem.read(out, 12));
    h.sweet_memo.insert(unit, (k2, b));
    h.pose_key.insert(unit, k2);
    Ok(())
}

fn real_sweet<C: AsContextMut<Data = Host>>(c: &mut C, s: &Slot, args: &[Val], results: &mut [Val]) -> Result<(), crate::wasm::Error> {
    if s.pre_deliver {
        deliver_inbox(c, Module::Scripts)?;
    }
    invoke_slot_raw(c, s, args, results)
}

/// `CORE_CALLLOG=1`: every slot call of the load (tick 0) on stderr.
fn calllog() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORE_CALLLOG").is_some())
}

/// The value of `CORE_CALLLOG` (`all`: every call, `pub`: the effects and inbox events too), read once: a lookup of
/// the environment at each publish, event and import was a fair part of their cost.
fn calllog_mode() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| std::env::var("CORE_CALLLOG").unwrap_or_default())
}

/// `CORE_MEMOCHECK`, read once.
fn memocheck() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORE_MEMOCHECK").is_some())
}

/// Only the presentation module itself reads the player's own layer of the mods' files (`specs/mods.md`, section 4.4): a module
/// it calls reads the simulation's.
#[cfg(feature = "mods")]
pub(super) fn view_files(h: &mut Host) {
    let on = matches!(h.stack.last(), Some((Module::Presentation, _)));
    if let Some(f) = h.files.as_mut() {
        f.set_viewing(on);
    }
}

pub fn invoke_raw<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, slot: &str, args: &[Val], results: &mut [Val]) -> Result<(), crate::wasm::Error> {
    match slot_of(host(c), m, slot) {
        Some(s) => invoke_slot_raw(c, &s, args, results),
        None => fatal(c, format!("{}: no slot {}", m.name(), slot)),
    }
}

fn invoke_slot_raw<C: AsContextMut<Data = Host>>(c: &mut C, s: &Slot, args: &[Val], results: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (h, m, slot) = (host(c), s.module, s.name);
    if h.stack.len() >= CALL_CAP {
        let names: Vec<String> = h.stack.iter().map(|(mm, s)| format!("{}.{}", mm.name(), s)).collect();
        let msg = format!("slot {}: called past the cap of {} module calls on the stack: {} > {}.{}", slot, CALL_CAP, names.join(" > "), m.name(), slot);
        return fatal(c, msg);
    }
    // the region argument of the Init slots becomes the module's g_region
    if let Some(Val::I32(r)) = s.region_arg.and_then(|i| args.get(i)) {
        h.mods[m as usize].region = *r as u32;
    }
    // the data words, before every call
    {
        let mi = &h.mods[m as usize];
        for (w, a) in s.words.iter() {
            h.mem.w32(*a, data_word(h, mi, *w));
        }
    }
    h.stack.push((m, slot));
    #[cfg(feature = "mods")]
    view_files(h);
    let mi = &mut h.mods[m as usize];
    if mi.on_stack == 0 {
        mi.handles = 0;
    }
    mi.on_stack += 1;
    let mark = h.scratch_top;
    h.calls += 1;
    // a caller that asks for one result of a slot that returns none (e.g. a void `Apply`) gets a 0
    let t0 = if h.prof.is_some() { h.prof_child.push(0); Some(std::time::Instant::now()) } else { None };
    let rc_idx = if super::run::PROBE_BUILD { super::refcheck::entry(h, m, slot) } else { None };
    let r = match s.int.as_ref().and_then(|f| f.call(&mut *c, args)) {
        Some(r) => r.map(|v| {
            if let (Some(v), Some(d)) = (v, results.first_mut()) {
                *d = Val::I32(v);
            }
        }),
        None if s.results == results.len() => s.func.call(&mut *c, args, results),
        None => {
            let mut tmp = vec![Val::I32(0); s.results];
            let r = s.func.call(&mut *c, args, &mut tmp);
            for (d, v) in results.iter_mut().zip(tmp.iter()) {
                *d = v.clone();
            }
            r
        }
    };
    let h = host(c);
    if super::run::PROBE_BUILD && rc_idx.is_some() {
        let res = match results.first() {
            Some(Val::I32(v)) => Some(*v as u32),
            _ => None,
        };
        super::refcheck::exit(h, m, slot, rc_idx, res);
    }
    if let Some(t0) = t0 {
        let total = t0.elapsed().as_nanos() as u64;
        let child = h.prof_child.pop().unwrap_or(0);
        if let Some(l) = h.prof_child.last_mut() {
            *l += total;
        }
        if let Some(p) = h.prof.as_mut() {
            let e = p.entry(format!("{}.{}", m.name(), slot)).or_default();
            e.0 += 1;
            e.1 += total;
            e.2 += total.saturating_sub(child);
        }
    }
    h.scratch_top = mark;
    h.stack.pop();
    #[cfg(feature = "mods")]
    view_files(h);
    let mi = &mut h.mods[m as usize];
    mi.on_stack -= 1;
    if mi.on_stack == 0 {
        mi.handles = 0;
    }
    if let Err(e) = &r {
        if h.fatal.is_none() {
            h.fatal = Some(format!("{} trapped at tick {}: {}", m.name(), h.tick, e));
        }
    }
    // the effects mods' handlers sent are applied once the module run is over (specs/hooks.md, section 4.5)
    #[cfg(feature = "mods")]
    if r.is_ok() && h.stack.is_empty() {
        crate::mods::hooks::deliver(c)?;
    }
    r
}

pub fn call_i<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, slot: &str, args: &[i32]) -> Result<i32, crate::wasm::Error> {
    let a: Vec<Val> = args.iter().map(|v| Val::I32(*v)).collect();
    let mut r = [Val::I32(0)];
    invoke(c, m, slot, &a, &mut r)?;
    Ok(match r[0] {
        Val::I32(v) => v,
        _ => 0,
    })
}

pub fn call_void<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, slot: &str, args: &[i32]) -> Result<(), crate::wasm::Error> {
    let a: Vec<Val> = args.iter().map(|v| Val::I32(*v)).collect();
    invoke(c, m, slot, &a, &mut [])
}

/// A store over a machine with every module loaded and the block started, for the tests that need the engine's allocator.
#[cfg(test)]
pub fn test_store() -> Store<Host> {
    #[cfg(feature = "mods")]
    let _one = crate::mods::machine_test::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut m = Machine::new().expect("the machine");
    m.init_state();
    m.store
}

/// A call of a slot of the engine module made by the host itself (the module's own fuel and data words, as any slot call).
fn engine_call<C: AsContextMut<Data = Host>>(c: &mut C, slot: &str, args: &[i32]) -> Result<i32, String> {
    let a: Vec<Val> = args.iter().map(|v| Val::I32(*v)).collect();
    let mut r = [Val::I32(0)];
    match invoke_raw(c, Module::Engine, slot, &a, &mut r) {
        Ok(()) => Ok(match r[0] {
            Val::I32(v) => v,
            _ => 0,
        }),
        Err(e) => Err(host(c).fatal.clone().unwrap_or_else(|| e.to_string())),
    }
}

/// Starts a block: the head words the host owns (the streams at 1 until seeded, the block's size, the load words of the last block), then the
/// records through `SimAlloc` in the order of the transition spec, the Game record first, and the queue's and the arena's offsets in the head.
pub fn start_block<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    {
        let h = host(c);
        // the load words outlive a block (docs/module-abi.md, section 19, "The block's head"): the new block starts with the last one's
        let w = [h.head(eng::HEAD_DEPTH), h.head(eng::HEAD_FILL), h.head(eng::HEAD_MARK)];
        h.block_size = BLOCK_MAX;
        h.mem.fill(BLOCK_BASE, 64, 0);
        h.set_head(eng::HEAD_MAIN, 1);
        h.set_head(eng::HEAD_LOAD, 1);
        h.set_head(eng::HEAD_SIZE, BLOCK_MAX);
        h.game = 0;
        h.sim = 0;
        h.set_head(eng::HEAD_DEPTH, w[0]);
        h.set_head(eng::HEAD_FILL, w[1]);
        h.set_head(eng::HEAD_MARK, w[2]);
    }
    let game = sim_alloc(c, super::layout_gen::Game::SIZE)?;
    host(c).game = game;
    host(c).mem.w32(GAME_WORD, game);
    let sim = sim_alloc(c, super::layout_gen::SimGlobals::SIZE)?;
    host(c).sim = sim;
    let queue = sim_alloc(c, eng::QUEUE_BYTES)?;
    let arena = sim_alloc(c, eng::ARENA_BYTES)?;
    let h = host(c);
    h.queue_stock = queue - BLOCK_BASE;
    h.arena_stock = arena - BLOCK_BASE;
    h.set_head(eng::HEAD_QUEUE, h.queue_stock);
    h.set_head(eng::HEAD_ARENA, h.arena_stock);
    Ok(())
}

/// The block's `SimAlloc` for the host's own records: zeroed, 8-byte aligned, from the module's allocator like any other.
pub fn sim_alloc<C: AsContextMut<Data = Host>>(c: &mut C, n: u32) -> Result<u32, String> {
    engine_call(c, "SimAlloc", &[n as i32]).map(|a| a as u32)
}

pub fn sim_free<C: AsContextMut<Data = Host>>(c: &mut C, addr: u32) {
    let _ = engine_call(c, "SimFree", &[addr as i32]);
}

/// The module's `LoadAlloc`, legal inside a bracket of the load only.
pub fn load_alloc<C: AsContextMut<Data = Host>>(c: &mut C, n: u32) -> Result<u32, String> {
    engine_call(c, "LoadAlloc", &[n as i32]).map(|a| a as u32)
}

/// Opens a bracket of the load (`docs/module-abi.md`, section 18.4): `LoadBegin` of the module.
pub fn load_begin<C: AsContextMut<Data = Host>>(c: &mut C, kind: i32) -> Result<(), String> {
    engine_call(c, "LoadBegin", &[kind]).map(|_| ())
}

/// Closes the innermost bracket: `LoadEnd` of the module with the kind its `LoadBegin` was given.
pub fn load_end<C: AsContextMut<Data = Host>>(c: &mut C, kind: i32) {
    let _ = engine_call(c, "LoadEnd", &[kind]);
}

/// The end of the process-start load: the fill mark becomes the mark.
pub fn end_process_load<C: AsContextMut<Data = Host>>(c: &mut C) {
    load_end(c, eng::LOAD_PROCESS);
}

/// `GameRand` of the module: one draw of a stream (0 main, 1 load).
pub fn game_rand<C: AsContextMut<Data = Host>>(c: &mut C, stream: u32) -> u32 {
    engine_call(c, "GameRand", &[stream as i32]).unwrap_or(0) as u32
}

/// `RandomInt` of the module.
pub fn random_int<C: AsContextMut<Data = Host>>(c: &mut C, range: i32) -> u32 {
    engine_call(c, "RandomInt", &[range]).unwrap_or(0) as u32
}

/// The shuffle draw of a range `d` (`specs/engine-core.md`, section 5): one `GameRand` draw, widened 15 bits at a time while the range is above the reach.
pub fn shuffle_draw<C: AsContextMut<Data = Host>>(c: &mut C, stream: u32, d: u32) -> u32 {
    let mut r = game_rand(c, stream);
    let mut m: u32 = 0x7fff;
    while m < d && m != 0xffff_ffff {
        m = (m << 15) | 0x7fff;
        r = (r << 15) | 0x7fff;
    }
    if d == 0 { 0 } else { r % d }
}

/// Hands the subscriber an event: through its `Apply` (or the engine's own handler for a module with none).
pub fn apply_event<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, ev: &[u8]) -> Result<i32, crate::wasm::Error> {
    if m == Module::Pathfinding {
        return pathfinding_event(c, ev);
    }
    let h = host(c);
    let Some(mut s) = h.slots.get(m as usize).and_then(|x| x.apply.clone()) else { return Ok(0) };
    let mark = h.scratch_top;
    let p = match h.scratch_put(ev) {
        Some(p) => p,
        None => return fatal(c, format!("slot Apply: the argument does not fit the scratch area ({})", m.name())),
    };
    let mut r = [Val::I32(0)];
    // orders' ORDERS_GROUP_COMMAND (297) and ORDERS_GROUP_BUILD (298) are consumed by `ExpandGroupCommand`, not `Apply`
    // (docs/schedule.md, Routes: "as published"); `Apply` refuses them
    let kind0 = if ev.len() >= 4 { u32::from_le_bytes([ev[0], ev[1], ev[2], ev[3]]) } else { 0 };
    if m == Module::Orders && (kind0 == 297 || kind0 == 298) {
        if let Some(x) = slot_of(host(c), m, "ExpandGroupCommand") {
            s = x;
        }
    }
    let res = invoke_slot_raw(c, &s, &[Val::I32(p as i32), Val::I32(ev.len() as i32)], &mut r);
    host(c).scratch_top = mark;
    if matches!(calllog_mode(), "all" | "pub") {
        let kind = u32::from_le_bytes([ev[0], ev[1], ev[2], ev[3]]);
        eprintln!("CALLLOG apply {}.Apply(kind {}, {} bytes) = {:?} tick {}", m.name(), kind, ev.len(), r[0], host(c).tick);
    }
    res?;
    Ok(match r[0] {
        Val::I32(v) => v,
        _ => 0,
    })
}

/// The engine's handler of pathfinding's inbox: PATHFINDING_SET_SEARCH (`steps`, `hasScale`, `scale`).
fn pathfinding_event<C: AsContextMut<Data = Host>>(c: &mut C, ev: &[u8]) -> Result<i32, crate::wasm::Error> {
    let kind = ev.get(0..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0);
    if kind != routes::kind::PATHFINDING_SET_SEARCH {
        return Ok(0);
    }
    let (so, _) = routes::field(kind, "steps").unwrap_or((8, 4));
    let steps = ev.get(so..so + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0);
    if steps != 0 {
        host(c).pathfinding_search_steps = steps;
        // the block header's word of the search steps (0x1c): the host's, which the module never reads
        host(c).set_head(0x1c, steps);
    }
    Ok(1)
}

/// Delivers the inbox of one module in full, in the order it was filled.
pub fn deliver_inbox<C: AsContextMut<Data = Host>>(c: &mut C, m: Module) -> Result<(), crate::wasm::Error> {
    loop {
        let ev = host(c).inbox[m as usize].pop_front();
        match ev {
            Some(ev) => {
                apply_event(c, m, &ev)?;
            }
            None => return Ok(()),
        }
    }
}

/// Every inbox is delivered: in the inbox order, each in full, again from the first while any holds an effect.
pub fn deliver_all<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), crate::wasm::Error> {
    loop {
        for m in Module::INBOX_ORDER {
            if m != Module::Engine {
                deliver_inbox(c, m)?;
            }
        }
        let h = host(c);
        if !Module::INBOX_ORDER.iter().any(|m| *m != Module::Engine && !h.inbox[*m as usize].is_empty()) {
            return Ok(());
        }
    }
}

/// Publishes an effect from `publisher`'s outbox: each row of the route table, in order.
pub fn publish<C: AsContextMut<Data = Host>>(c: &mut C, publisher: Module, effect: &[u8]) -> Result<(), crate::wasm::Error> {
    if effect.len() < 4 {
        return fatal(c, "an effect has no kind".to_string());
    }
    let kind = u32::from_le_bytes([effect[0], effect[1], effect[2], effect[3]]);
    if matches!(calllog_mode(), "all" | "pub") {
        eprintln!("CALLLOG publish {}: kind {} ({} bytes) tick {}", publisher.name(), kind, effect.len(), host(c).tick);
    }
    if let Some(log) = host(c).emit_log.as_mut() {
        log.push((publisher, effect.to_vec()));
    }
    if super::viewer::on() {
        super::viewer::published(c, publisher, effect)?;
    }
    for row in routes::routes_for(publisher, kind) {
        let built = {
            let h = host(c);
            super::host::build_event(h, row, effect)
        };
        let immediate = row.synchronous || !host(c).in_tick;
        match built {
            Built::None => {}
            Built::Event(bytes) => {
                let sub = row.subscriber;
                if immediate {
                    deliver_inbox(c, sub)?;
                    apply_event(c, sub, &bytes)?;
                } else {
                    if host(c).inbox[sub as usize].len() >= INBOX_CAP {
                        deliver_inbox(c, sub)?;
                    }
                    host(c).inbox[sub as usize].push_back(bytes);
                }
            }
            Built::Slot { name, args } => {
                let a: Vec<Val> = args.iter().map(|v| Val::I32(*v as i32)).collect();
                if let Target::Slot { .. } = row.target {
                    deliver_inbox(c, row.subscriber)?;
                    invoke_raw(c, row.subscriber, name, &a, &mut [])?;
                }
            }
        }
    }
    Ok(())
}

fn ret_val(t: ValType) -> Val {
    match t {
        ValType::F32 => crate::wasm::val_f32(0.0f32),
        ValType::F64 => crate::wasm::val_f64(0.0f64),
        _ => Val::I32(0),
    }
}

/// The slot an import calls, kept from its first call; the importers of one slot share it.
type SlotCell = Arc<OnceLock<Arc<Slot>>>;

/// How an import of an interface group is answered.
#[derive(Clone)]
enum Target2 {
    /// the slot of another module, found by name when first called
    Slot(Module, String, SlotCell),
    Native(Native),
}

fn sig_type(engine: &Engine, sig: &crate::linkcheck::Sig) -> FuncType {
    let ret = (sig.1 != "void").then(|| val_type(&sig.1));
    crate::wasm::func_type(engine, sig.0.iter().map(|k| val_type(k)).collect(), ret.into_iter().collect())
}

fn import_func(store: &mut Store<Host>, imp: &ImportDesc, target: Target2) -> Func {
    let ty = imp.ty.clone();
    let iname = format!("import {}.{}", imp.group, imp.name);
    crate::wasm::host_func(store, ty, move |mut caller: Caller<'_, Host>, params: &[Val], results: &mut [Val]| {
        match &target {
            Target2::Native(n) => {
                if host(&mut caller).prof.is_none() {
                    return n(&mut caller, params, results);
                }
                let t0 = std::time::Instant::now();
                let r = n(&mut caller, params, results);
                let dt = t0.elapsed().as_nanos() as u64;
                let h = host(&mut caller);
                // the import's time is not the module's own: take it off the caller's self time
                if let Some(l) = h.prof_child.last_mut() {
                    *l += dt;
                }
                if let Some(p) = h.prof.as_mut() {
                    let e = p.entry(iname.clone()).or_default();
                    e.0 += 1;
                    e.1 += dt;
                    e.2 += dt;
                }
                r
            }
            Target2::Slot(m, slot, cell) => {
                if cell.get().is_none() {
                    if let Some(s) = slot_of(host(&mut caller), *m, slot) {
                        let _ = cell.set(s);
                    }
                }
                let r = match cell.get() {
                    Some(s) => invoke_slot(&mut caller, s, params, results),
                    None => invoke(&mut caller, *m, slot, params, results),
                };
                if calllog_mode() == "all" {
                    eprintln!("CALLLOG   -> {}.{}({:?}) = {:?}", m.name(), slot, params, results);
                    if slot == "CanPlaceUnitFootprint" || slot == "CanBuildAt" {
                        if let Some(Val::I32(a)) = params.get(2) {
                            let h = host(&mut caller);
                            let t = match params.first() { Some(Val::I32(t)) => *t as u32, _ => 0 };
                            use super::layout_gen as L;
                            eprintln!("CALLLOG      cell ({}, {}) tick {} type {} fp {}x{} water {}..{} slope {} wslope {} mobile {}", h.mem.r16(*a as u32) as i16, h.mem.r16(*a as u32 + 2) as i16, h.tick,
                                String::from_utf8_lossy(&h.mem.field_str(t + L::UnitDef::unitname, 32)), h.mem.r16(t + L::UnitDef::footprintx), h.mem.r16(t + L::UnitDef::footprintz),
                                h.mem.r16(t + L::UnitDef::minwaterdepth) as i16, h.mem.r16(t + L::UnitDef::maxwaterdepth) as i16, h.mem.r8(t + L::UnitDef::maxslope), h.mem.r8(t + L::UnitDef::maxwaterslope), h.mem.r8(t + L::UnitDef::mobile));
                        }
                    }
                }
                r
            }
        }
    })
}

#[cfg(all(compiled, feature = "guest-profile"))]
impl Drop for Machine {
    fn drop(&mut self) {
        crate::wasm::guestprof::write();
    }
}

impl Machine {
    pub fn new() -> Result<Machine, String> {
        Machine::new_with(false)
    }

    /// `with_presentation` also loads the presentation module (its imports are `present::resolve`'s).
    pub fn new_with(with_presentation: bool) -> Result<Machine, String> {
        Machine::build(with_presentation, with_presentation && PRESENTATION_MP.load(std::sync::atomic::Ordering::SeqCst), false)
    }

    /// A machine that a player plays on: with the presentation, and with the client mods the session runs.
    pub fn new_live() -> Result<Machine, String> {
        #[cfg(feature = "mods")]
        let client = super::client::wanted();
        #[cfg(not(feature = "mods"))]
        let client = false;
        Machine::build(true, PRESENTATION_MP.load(std::sync::atomic::Ordering::SeqCst), client)
    }

    /// `mp`, `client`: the presentation module is its multiplayer or its mods build, and the core's manifest declares the groups
    /// that build imports.
    fn build(with_presentation: bool, mp: bool, client: bool) -> Result<Machine, String> {
        let mut manifest: Value = serde_json::from_str(MANIFEST).map_err(|e| e.to_string())?;
        if mp {
            super::netlobby::declare(&mut manifest);
        }
        #[cfg(feature = "mods")]
        if client {
            super::client::declare(&mut manifest);
        }
        let engine = crate::wasm::engine();
        let mut dummy_host = Host::new(Mem::new(std::ptr::null_mut(), 0));
        let _ = &mut dummy_host;
        let mut store = Store::new(&engine, dummy_host);
        #[cfg(all(compiled, feature = "guest-profile"))]
        crate::wasm::guestprof::attach(&engine, &mut store);
        let tsize = manifest["table_size"].as_u64().unwrap_or(560) as u32;
        #[cfg(feature = "mods")]
        let (region, table_extra, set) = match crate::mods::session::active() {
            Some(r) => {
                let window = manifest["window"].as_u64().unwrap_or(32768) as u32;
                let region = crate::mods::region::Region::new(&r, HOST_PAGES * 65536, window, tsize)?;
                let extra = crate::mods::region::LUA_TABLE_SLOTS * r.has_lua as u32;
                crate::mods::hooks::declare(&mut manifest);
                (Some((region, r.options)), extra, Some(r))
            }
            None => (None, 0, None),
        };
        #[cfg(not(feature = "mods"))]
        let table_extra = 0;
        #[cfg(feature = "mods")]
        let pages = HOST_PAGES + region.as_ref().map_or(0, |(r, _)| r.pages());
        #[cfg(not(feature = "mods"))]
        let pages = HOST_PAGES;
        let memory = crate::wasm::memory(&mut store, pages).map_err(|e| format!("memory: {e}"))?;
        let ptr = memory.data_ptr(&store);
        let len = memory.data_size(&store);
        store.data_mut().mem = Mem::new(ptr, len);
        #[cfg(feature = "mods")]
        if let Some((r, options)) = region {
            r.write(&store.data().mem, &options);
            store.data_mut().mod_max_units = options[crate::mods::resolve::OPTION_MAX_UNITS];
            store.data_mut().mod_search_steps = options[crate::mods::resolve::OPTION_SEARCH_STEPS];
            store.data_mut().mod_region = Some(Box::new(r));
        }
        #[cfg(feature = "mods")]
        if let Some(s) = &set {
            let names = s.mods.iter().map(|m| m.manifest.name.clone()).collect();
            let sends = s.mods.iter().map(|m| m.manifest.sends.clone()).collect();
            store.data_mut().hooks = Some(Box::new(crate::mods::hooks::Hooks::new(names, sends)));
            store.data_mut().sweet_memo_off = s.data_files().iter().any(|(p, _)| p.to_ascii_lowercase().ends_with(b".cob"))
                || s.modules.iter().any(|m| m.name == "scripts" && matches!(m.source, crate::mods::resolve::Source::Replacement { .. }));
        }
        let table = crate::wasm::func_table(&mut store, tsize + table_extra).map_err(|e| format!("table: {e}"))?;
        let ptable = crate::wasm::func_table(&mut store, tsize).map_err(|e| format!("table: {e}"))?;
        let mut m = Machine { store, engine, memory, manifest, with_presentation };
        m.load_modules(table, ptable, mp, client)?;
        #[cfg(feature = "mods")]
        if client {
            let defs = crate::mods::session::active_session().map(|s| s.script_mods).unwrap_or_default();
            let made = super::client::Client::new(&m.engine, &mut m.store, defs)?;
            m.store.data_mut().client = Some(Box::new(made));
        }
        #[cfg(feature = "mods")]
        if let Some(s) = &set {
            m.load_handler_modules(s)?;
            if s.has_lua {
                m.load_lua(s, table)?;
            }
        }
        Ok(m)
    }

    /// Starts the block as a match starts one (`specs/engine-core-transition.md`, section 2, "The engine module"): the head words the host
    /// owns, the Game and SimGlobals records, the queue and the arena through the module's `SimAlloc`, and the class word table as the
    /// first allocation of the load region, in the bracket of the process-start load, which stays open until `end_process_load`.
    pub fn init_state(&mut self) {
        let c = &mut self.store;
        if let Err(e) = start_block(c) {
            eprintln!("engine: {e}");
            host(c).fatal.get_or_insert(e);
        }
        let layout: Value = serde_json::from_str(include_str!("class_words.json")).unwrap_or(Value::Null);
        // the class word table: a distinct nonzero word for every entry that is not removed
        let words = layout["class_words"].as_array().cloned().unwrap_or_default();
        let n = words.iter().map(|e| e["index"].as_u64().unwrap_or(0) as u32 + 1).max().unwrap_or(0);
        let at = load_begin(c, eng::LOAD_PROCESS).and_then(|_| load_alloc(c, 4 * n));
        match at {
            Ok(at) => {
                let h = host(c);
                for e in &words {
                    let idx = e["index"].as_u64().unwrap_or(0) as u32;
                    if e.get("removed").is_none() {
                        h.mem.w32(at + 4 * idx, 0x0050_0000 + 0x40 * (idx + 1));
                    }
                }
            }
            Err(e) => {
                eprintln!("engine: {e}");
                host(c).fatal.get_or_insert(e);
            }
        }
    }

    fn load_modules(&mut self, table: Table, ptable: Table, mp: bool, client: bool) -> Result<(), String> {
        let mut entries = self.manifest["modules"].as_array().cloned().unwrap_or_default();
        entries.retain(|e| self.with_presentation || e["name"] != "presentation");
        #[cfg(feature = "mods")]
        let mods = self.store.data().mod_region.is_some();
        #[cfg(not(feature = "mods"))]
        let mods = false;
        let builds = Builds { mp, mods, client };
        let set: Vec<(&str, &[u8])> = entries.iter().filter_map(|e| e["name"].as_str()).map(|n| (n, module_bytes(n, builds))).collect();
        let checked = crate::linkcheck::check_set(&self.manifest, &set, routes::payload_size)?;
        let window = self.manifest["window"].as_u64().unwrap_or(32768) as usize;
        let table_slots = self.manifest["table_slots"].as_u64().unwrap_or(32);
        // host data: one ModInfo per Module index
        let mut infos: Vec<Option<ModInfo>> = (0..17).map(|_| None).collect();
        let mut once: HashMap<(Module, String), SlotCell> = HashMap::new();
        let mut instances: Vec<(Module, crate::wasm::Instance, Vec<String>, Vec<String>)> = Vec::new();
        // the unit walk of the world views, module to module (fastimports.rs); `CORE_HOST_WALK=1` keeps the host functions
        let walk = if std::env::var_os("CORE_HOST_WALK").is_none() { super::fastimports::instantiate(&self.engine, &mut self.store, self.memory)? } else { Vec::new() };
        for (e, own) in entries.iter().zip(&checked) {
            let name = e["name"].as_str().unwrap_or("").to_string();
            let module = match Module::from_name(&name) {
                Some(m) => m,
                None => return Err(format!("unknown module {name}")),
            };
            let data_base = e["data_base"].as_u64().unwrap_or(0) as u32;
            let table_base = e["table_base"].as_u64().unwrap_or(0) as u32;
            let exports: Vec<String> = own.manifest["exports"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let data: Vec<String> = own.manifest["data"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let publishes: HashMap<u32, u32> = own.manifest["publishes"]
                .as_object()
                .map(|o| o.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_u64()? as u32))).collect())
                .unwrap_or_default();
            // the window is zeroed before the module is instantiated (it is, in a fresh memory)
            let mem = self.store.data().mem;
            mem.fill(data_base, window, 0);
            let mut linker = <Linker<Host>>::new(&self.engine);
            linker.allow_shadowing(true);
            crate::wasm::define(&mut linker, &self.store, "env", "memory", self.memory)?;
            let t = if module == Module::Presentation { ptable } else { table };
            crate::wasm::define(&mut linker, &self.store, "env", "__indirect_function_table", t)?;
            let wasm = module_bytes(&name, builds);
            // the bytes are validated before they are scanned, as the loader does (spec 4.9: `compile` precedes `nan_unwrapped`)
            wasmparser::Validator::new_with_features(wasmparser::WasmFeatures::all()).validate_all(wasm).map_err(|e| format!("{name}: compile: {e}"))?;
            if !crate::nan::is_core_module(wasm) {
                return Err(format!("{name}: compile: not a core module"));
            }
            if let Some(why) = crate::nan::refusal(wasm) {
                return Err(format!("{name}: nan_unwrapped: {why}"));
            }
            let wm = crate::wasm::module(&self.engine, &name, wasm).map_err(|e| format!("{name}: compile: {e}"))?;
            // the imports are those of the binary, with its own types
            for imp in wm.imports() {
                let (group, n) = (imp.module(), imp.name());
                if group == "env" {
                    continue;
                }
                let ety = imp.ty();
                let Some(fty) = ety.func() else { return Err(format!("{name}: import {group}.{n} is not a function")) };
                let adapted = own.adapted.get(&(group.to_string(), n.to_string()));
                if adapted.is_none() && super::fastimports::answers(group, n) && crate::wasm::is_i32_to_i32(fty) {
                    if let Some((_, f)) = walk.iter().find(|(k, _)| *k == n) {
                        crate::wasm::define(&mut linker, &self.store, group, n, *f).map_err(|e| format!("{name}: {e}"))?;
                        continue;
                    }
                }
                let mut d = ImportDesc { group: group.to_string(), name: n.to_string(), ty: fty.clone() };
                let target = resolve_import(&d, &mut once)?;
                if let Some((_, _, provider)) = adapted {
                    d.ty = sig_type(&self.engine, provider);
                }
                let mut f = import_func(&mut self.store, &d, target);
                if let Some((ad, importer, provider)) = adapted {
                    f = crate::linkcheck::adapted_play_import(&mut self.store, ad.clone(), importer, provider, f);
                }
                crate::wasm::define(&mut linker, &self.store, group, n, f).map_err(|e| format!("{name}: {e}"))?;
            }
            let instance = crate::wasm::instantiate(&linker, &mut self.store, &wm).map_err(|e| format!("{name}: instantiate: {e}"))?;
            let mut funcs = HashMap::new();
            for ex in &exports {
                match instance.get_export(&mut self.store, ex) {
                    Some(Extern::Func(f)) => {
                        funcs.insert(ex.clone(), f);
                    }
                    _ => return Err(format!("{name}: missing export {ex}")),
                }
            }
            let mut data_words = Vec::new();
            for d in &data {
                match instance.get_export(&mut self.store, d) {
                    Some(Extern::Global(g)) => {
                        if let Val::I32(a) = g.get(&mut self.store) {
                            data_words.push((d.clone(), a as u32));
                        }
                    }
                    _ => return Err(format!("{name}: missing data word {d}")),
                }
            }
            // free table entries of the module's range take its slots
            for (i, ex) in exports.iter().enumerate() {
                if i as u64 >= table_slots {
                    break;
                }
                let idx = (table_base as u64) + i as u64;
                if let Some(r) = t.get(&mut self.store, idx) {
                    if r.is_null() {
                        let _ = t.set(&mut self.store, idx, crate::wasm::func_ref(funcs[ex]));
                    }
                }
            }
            let fuel_set = match instance.get_export(&mut self.store, "__fuel_set") {
                Some(Extern::Func(f)) => Some(f),
                _ => None,
            };
            if let Some(f) = fuel_set {
                f.call(&mut self.store, &[Val::I64(i64::MAX / 4)], &mut []).map_err(|e| format!("{name}: fuel: {e}"))?;
            }
            infos[module as usize] = Some(ModInfo {
                name: name.clone(),
                module,
                data_base,
                table_base,
                exports: exports.clone(),
                data_words,
                instance: Some(instance),
                funcs,
                region: 0,
                publishes,
                fuel_set,
                on_stack: 0,
                handles: 0,
            });
            #[cfg(feature = "mods")]
            if let (Some(k), Some(raises)) = (self.store.data_mut().hooks.as_deref_mut(), own.manifest["raises"].as_array()) {
                for id in raises.iter().filter_map(|n| n.as_str().and_then(crate::mods::hooks::id_of)) {
                    k.raises[module as usize] |= 1 << id;
                }
            }
            instances.push((module, instance, exports, data));
        }
        let all = Module::INBOX_ORDER.iter().copied().chain([Module::Mission, Module::Presentation]);
        let mut v: Vec<ModInfo> = Vec::new();
        let mut order: Vec<Module> = vec![Module::Engine];
        order.extend(all.filter(|m| *m != Module::Engine));
        // ModInfo vector indexed by Module as usize
        for i in 0..17usize {
            let m = match i {
                0 => Module::Engine,
                _ => Module::from_name(MODULE_NAMES[i]).unwrap_or(Module::Engine),
            };
            let _ = m;
            let info = infos[i].take().unwrap_or_else(|| ModInfo {
                name: MODULE_NAMES[i].to_string(),
                module: Module::from_name(MODULE_NAMES[i]).unwrap_or(Module::Engine),
                data_base: 0,
                table_base: 0,
                exports: Vec::new(),
                data_words: Vec::new(),
                instance: None,
                funcs: HashMap::new(),
                region: 0,
                publishes: HashMap::new(),
                fuel_set: None,
                on_stack: 0,
                handles: 0,
            });
            v.push(info);
        }
        self.store.data_mut().slots = v.iter().map(|mi| Slots::of(&mut self.store, mi)).collect();
        self.store.data_mut().mods = v;
        Ok(())
    }
}

#[cfg(feature = "mods")]
impl Machine {
    /// Loads the handler modules of a mod set (`specs/hooks.md`, section 2) into their windows of the mod region, and lists
    /// the set's handlers in the hook handler order.
    fn load_handler_modules(&mut self, set: &crate::mods::resolve::Resolved) -> Result<(), String> {
        use crate::mods::hooks::{Answer, Handler, HandlerModule};
        use crate::mods::manifest::PartKind;
        use crate::mods::resolve::Source;
        let window = self.manifest["window"].as_u64().unwrap_or(32768) as u32;
        let (base, filters, bases): (u32, Vec<u32>, Vec<u32>) = {
            let r = self.store.data().mod_region.as_deref().ok_or("mods: no mod region")?;
            (r.base, r.layout.filters.clone(), (0..r.layout.handler_windows.len()).map(|j| r.handler_base(j)).collect())
        };
        let mut loaded: Vec<(usize, usize, HashMap<String, Func>)> = Vec::new();
        let mut modules = Vec::new();
        for hm in set.handler_modules() {
            let Source::Handler { mod_index, part, j } = hm.source else { continue };
            let m = &set.mods[mod_index];
            let PartKind::Module { fuel_budget, imports, name: part_name, .. } = &m.manifest.parts[part].kind else { continue };
            let who = format!("mods: {}: module {}", m.label(), part_name);
            let mut exports: Vec<String> = Vec::new();
            for h in m.manifest.hooks.iter().filter(|h| h.part == *part_name) {
                if let Some(e) = h.export.as_ref().filter(|e| !exports.contains(e)) {
                    exports.push(e.clone());
                }
            }
            let wasm: &[u8] = &m.files[part];
            let base = bases[j];
            wasmparser::Validator::new_with_features(wasmparser::WasmFeatures::all()).validate_all(wasm).map_err(|e| format!("{who}: compile: {e}"))?;
            if !crate::nan::is_core_module(wasm) {
                return Err(format!("{who}: compile: not a core module"));
            }
            if let Some(why) = crate::nan::refusal(wasm) {
                return Err(format!("{who}: nan_unwrapped: {why}"));
            }
            let entry = crate::mods::handler_module::Entry { imports, exports: &exports, window };
            let shape = crate::mods::handler_module::check(wasm, &entry).map_err(|e| format!("{who} {e}"))?;
            let word = |n: &str| shape.words.iter().find(|(w, _)| w == n).map(|(_, off)| base + off);
            let wm = crate::wasm::module(&self.engine, &hm.name, wasm).map_err(|e| format!("{who}: compile: {e}"))?;
            self.store.data().mem.fill(base, window as usize, 0);
            let mut linker = <Linker<Host>>::new(&self.engine);
            crate::wasm::define(&mut linker, &self.store, "env", "memory", self.memory)?;
            let mut stack = None;
            for imp in wm.imports() {
                let (group, n) = (imp.module(), imp.name());
                let ext: Extern = match (group, n) {
                    ("env", "memory") => continue,
                    ("env", "__memory_base") => crate::wasm::global_i32(&mut self.store, base as i32, false)?.into(),
                    ("env", "__table_base") => crate::wasm::global_i32(&mut self.store, 0, false)?.into(),
                    ("env", "__stack_pointer") => {
                        let g = crate::wasm::global_i32(&mut self.store, (base + window) as i32, true)?;
                        stack = Some((g, base + window));
                        g.into()
                    }
                    ("env", "__indirect_function_table") => crate::wasm::func_table(&mut self.store, shape.table.unwrap_or(0))?.into(),
                    ("GOT.mem", w) => {
                        let mutable = imp.ty().global().is_some_and(|g| matches!(g.mutability(), crate::wasm::Mutability::Var));
                        crate::wasm::global_i32(&mut self.store, word(w).ok_or_else(|| format!("{who}: imports GOT.mem.{w}"))? as i32, mutable)?.into()
                    }
                    _ => {
                        let Some(fty) = imp.ty().func().cloned() else { return Err(format!("{who}: import {group}.{n} is not a function")) };
                        let native = crate::mods::hooks::resolve(n).filter(|_| group == "hooks" && n != "Raise").ok_or_else(|| format!("{who}: imports {group}.{n}"))?;
                        let d = ImportDesc { group: group.to_string(), name: n.to_string(), ty: fty };
                        import_func(&mut self.store, &d, Target2::Native(native)).into()
                    }
                };
                crate::wasm::define(&mut linker, &self.store, group, n, ext).map_err(|e| format!("{who}: {e}"))?;
            }
            let instance = crate::wasm::instantiate(&linker, &mut self.store, &wm).map_err(|e| format!("{who}: instantiate: {e}"))?;
            let mut funcs = HashMap::new();
            for ex in &exports {
                match instance.get_export(&mut self.store, ex) {
                    Some(Extern::Func(f)) => {
                        funcs.insert(ex.clone(), f);
                    }
                    _ => return Err(format!("{who}: missing export {ex}")),
                }
            }
            let data_words: Vec<(String, u32)> = shape.words.iter().map(|(n, off)| (n.clone(), base + off)).collect();
            let fuel_set = match instance.get_export(&mut self.store, "__fuel_set") {
                Some(Extern::Func(f)) => Some(f),
                _ => None,
            };
            for call in crate::mods::handler_module::LOAD_CALLS {
                let Some(Extern::Func(f)) = instance.get_export(&mut self.store, call) else { continue };
                if let Some((g, top)) = stack {
                    crate::wasm::set_global_i32(&mut self.store, &g, top as i32)?;
                }
                let budget = [Val::I64(*fuel_budget as i64)];
                let run = match fuel_set {
                    Some(fs) => fs.call(&mut self.store, &budget, &mut []).and_then(|_| f.call(&mut self.store, &[], &mut [])),
                    None => f.call(&mut self.store, &[], &mut []),
                };
                run.map_err(|e| format!("{who} traps in {call}: {e}"))?;
            }
            modules.push(HandlerModule { name: hm.name.clone(), data_words, fuel_set, fuel_budget: *fuel_budget as i64, stack });
            loaded.push((mod_index, part, funcs));
        }
        let mut handlers = Vec::new();
        for (k, hr) in set.handlers.iter().enumerate() {
            let m = &set.mods[hr.mod_index];
            let h = &m.manifest.hooks[hr.index];
            let part = m.manifest.parts.iter().position(|p| p.name() == Some(h.part.as_str()));
            let answer = match (&h.export, loaded.iter().position(|(mi, p, _)| *mi == hr.mod_index && Some(*p) == part)) {
                (Some(ex), Some(j)) => Answer::Wasm { module: j, func: loaded[j].2[ex] },
                _ => Answer::Lua { script: crate::mods::lua::script_number(m, &h.part).unwrap_or(0) },
            };
            handlers.push(Handler { hook: hr.hook, mod_index: hr.mod_index as u32, filter: base + filters[k], answer });
        }
        let k = self.store.data_mut().hooks.as_deref_mut().ok_or("mods: no hook dispatch")?;
        k.modules = modules;
        k.handlers = handlers;
        Ok(())
    }
}

#[cfg(feature = "mods")]
impl Machine {
    /// Loads the Lua runtime module (`specs/lua.md`) into its window of the mod region (`specs/mods.md`, section 3.4), its
    /// function table slots the shared table's 256 from `table_size`.
    fn load_lua(&mut self, set: &crate::mods::resolve::Resolved, table: Table) -> Result<(), String> {
        use crate::mods::region::{LUA_TABLE_SLOTS, LUA_WINDOW};
        let who = "mods: the Lua runtime module";
        let wasm = crate::mods::resolve::LUA_MODULE.ok_or_else(|| format!("{who}: this build carries none"))?;
        let tsize = self.manifest["table_size"].as_u64().unwrap_or(560) as u32;
        let (window_at, arenas) = {
            let r = self.store.data().mod_region.as_deref().ok_or("mods: no mod region")?;
            (r.base + r.layout.lua_window, r.layout.mods.iter().map(|a| (a.arena, a.arena_size)).collect::<Vec<_>>())
        };
        wasmparser::Validator::new_with_features(wasmparser::WasmFeatures::all()).validate_all(wasm).map_err(|e| format!("{who}: compile: {e}"))?;
        if let Some(why) = crate::nan::refusal(wasm) {
            return Err(format!("{who}: nan_unwrapped: {why}"));
        }
        crate::mods::lua::check_place(wasm, (window_at, LUA_WINDOW), (tsize, LUA_TABLE_SLOTS)).map_err(|e| format!("{who} {e}"))?;
        let wm = crate::wasm::module(&self.engine, "lua", wasm).map_err(|e| format!("{who}: compile: {e}"))?;
        let mut linker = <Linker<Host>>::new(&self.engine);
        crate::wasm::define(&mut linker, &self.store, "env", "memory", self.memory)?;
        crate::wasm::define(&mut linker, &self.store, "env", "__indirect_function_table", table)?;
        for imp in wm.imports() {
            let (group, n) = (imp.module(), imp.name());
            if group == "env" {
                continue;
            }
            let Some(fty) = imp.ty().func().cloned() else { return Err(format!("{who}: import {group}.{n} is not a function")) };
            let native = crate::mods::hooks::resolve(n).filter(|_| group == "hooks" && n != "Raise").ok_or_else(|| format!("{who}: imports {group}.{n}"))?;
            let d = ImportDesc { group: group.to_string(), name: n.to_string(), ty: fty };
            let f = import_func(&mut self.store, &d, Target2::Native(native));
            crate::wasm::define(&mut linker, &self.store, group, n, f).map_err(|e| format!("{who}: {e}"))?;
        }
        let lua = crate::mods::lua::Lua::new(&mut self.store, wm, linker, (window_at, LUA_WINDOW), &set.mods, arenas)?;
        self.store.data_mut().hooks.as_deref_mut().ok_or("mods: no hook dispatch")?.lua = Some(Box::new(lua));
        Ok(())
    }
}

const MODULE_NAMES: [&str; 17] = [
    "engine", "economy", "units", "orders", "players", "features", "weapons", "map", "wind_meteors", "targeting", "ai", "los_radar", "pathfinding", "scripts", "movement", "mission",
    "presentation",
];

/// The module an import group names, if it is one.
fn group_module(group: &str) -> Option<Module> {
    match group {
        "engine" | "services" | "files" | "network" | "econworld" | "pathworld" | "display" | "sound" | "music" | "interface" | "commands" | "netlobby" | "hooks" | "client" => None,
        g => Module::from_name(g),
    }
}

fn resolve_import(imp: &ImportDesc, once: &mut HashMap<(Module, String), SlotCell>) -> Result<Target2, String> {
    let g = imp.group.as_str();
    let n = imp.name.as_str();
    if let Some(m) = group_module(g) {
        if let Some(native) = super::engine_slots::native_slot(m, n) {
            return Ok(Target2::Native(native));
        }
        let cell = once.entry((m, n.to_string())).or_default().clone();
        return Ok(Target2::Slot(m, n.to_string(), cell));
    }
    let native = match g {
        "services" => super::services::resolve(n),
        "files" => super::files_svc::resolve(n),
        "network" => super::services::resolve_network(n),
        "engine_host" => super::services::resolve_engine_host(n),
        "econworld" => super::worlds::resolve_econ(n),
        "pathworld" => super::worlds::resolve_path(n),
        "display" | "sound" | "music" | "interface" | "commands" => super::present::resolve(g, n),
        // only the multiplayer build of the presentation module imports it
        "netlobby" => super::netlobby::resolve(n),
        #[cfg(feature = "mods")]
        "hooks" => crate::mods::hooks::resolve(n),
        // only the presentation module's mods builds import it
        #[cfg(feature = "mods")]
        "client" => super::client::resolve(n),
        _ => None,
    };
    match native {
        Some(f) => Ok(Target2::Native(f)),
        None => Err(format!("no host function for {g}.{n}")),
    }
}

/// Reads an i32 argument.
pub fn ai32(p: &[Val], i: usize) -> i32 {
    match p.get(i) {
        Some(Val::I32(v)) => *v,
        _ => 0,
    }
}
pub fn au32(p: &[Val], i: usize) -> u32 {
    ai32(p, i) as u32
}
pub fn af64(p: &[Val], i: usize) -> f64 {
    match p.get(i) {
        Some(v) => crate::wasm::f64_of(v).unwrap_or(0.0),
        None => 0.0,
    }
}
pub fn ret_i32(r: &mut [Val], v: i32) {
    if let Some(x) = r.first_mut() {
        *x = Val::I32(v);
    }
}
pub fn _unused(_: &impl AsContext) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_modules_fit() {
        #[cfg(feature = "mods")]
        let _one = crate::mods::machine_test::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        for with_presentation in [false, true] {
            Machine::new_with(with_presentation).map(|_| ()).unwrap();
        }
    }

    /// The multiplayer build of the presentation module fits with the core's manifest and netlobby's declaration, and the plain build
    /// does not import the group. `build` takes the switch itself: the process-wide one stays off for the tests beside it.
    #[test]
    fn the_multiplayer_presentation_fits() {
        #[cfg(feature = "mods")]
        let _one = crate::mods::machine_test::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        Machine::build(true, true, false).map(|_| ()).unwrap();
        let imports = |wasm| crate::linkcheck::Binary::read(wasm).imports.into_keys().filter(|(g, _)| g == "netlobby").count();
        assert_eq!(imports(wasm_bytes!("presentation_mp")), 4);
        assert_eq!(imports(wasm_bytes!("presentation")), 0);
        let mut core: Value = serde_json::from_str(MANIFEST).unwrap();
        assert!(core["majors"].get("netlobby").is_none(), "core/manifest.json declares netlobby itself");
        super::super::netlobby::declare(&mut core);
        for slot in core["signatures"]["netlobby"].as_object().unwrap().keys() {
            let d = ImportDesc { group: "netlobby".into(), name: slot.clone(), ty: crate::wasm::func_type(&crate::wasm::Engine::default(), vec![], vec![]) };
            assert!(matches!(resolve_import(&d, &mut HashMap::new()), Ok(Target2::Native(_))), "netlobby.{slot}");
        }
    }

    /// The presentation's two mods builds fit with the core's manifest and the client group's declaration, and the others do not import
    /// the group.
    #[cfg(feature = "mods")]
    #[test]
    fn the_mods_presentations_fit() {
        let _one = crate::mods::machine_test::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        for mp in [false, true] {
            assert!(Machine::build(true, mp, true).unwrap().store.data().client.is_some());
        }
        let imports = |wasm| crate::linkcheck::Binary::read(wasm).imports.into_keys().filter(|(g, _)| g == "client").count();
        let all = [wasm_bytes!("presentation"), wasm_bytes!("presentation_mp"), wasm_bytes!("presentation_mods"), wasm_bytes!("presentation_mp_mods")];
        assert_eq!(all.map(imports), [0, 0, 10, 10]);
        let mut core: Value = serde_json::from_str(MANIFEST).unwrap();
        super::super::client::declare(&mut core);
        assert!(core["signatures"]["client"].as_object().unwrap().keys().all(|slot| super::super::client::resolve(slot).is_some()));
    }

    /// The mods build of the scripts module fits in the plain set in place of the plain one, its import of the mission
    /// module included, and the plain build neither imports it nor reads the mod region.
    #[cfg(feature = "mods")]
    #[test]
    fn the_mods_scripts_fits() {
        let mut core: Value = serde_json::from_str(MANIFEST).unwrap();
        crate::mods::hooks::declare(&mut core);
        let set: Vec<(&str, &[u8])> = core["modules"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e["name"].as_str())
            .filter(|n| *n != "presentation")
            .map(|n| (n, if n == "scripts" { wasm_bytes!("scripts_mods") } else { plain_module_bytes(n) }))
            .collect();
        let checked = crate::linkcheck::check_set(&core, &set, routes::payload_size).unwrap();
        let scripts = checked.iter().find(|c| c.manifest["name"] == "scripts").unwrap();
        assert!(scripts.manifest["data"].as_array().unwrap().iter().any(|d| d == "g_modRegion"));
        let imports = |wasm| crate::linkcheck::Binary::read(wasm).imports.into_keys().filter(|(g, _)| g == "mission").count();
        assert_eq!(imports(wasm_bytes!("scripts_mods")), 1);
        assert_eq!(imports(wasm_bytes!("scripts")), 0);
        assert!(!crate::linkcheck::Binary::read(wasm_bytes!("scripts")).globals.contains_key("g_modRegion"));
        let d = ImportDesc { group: "mission".into(), name: "GetMissionParams".into(), ty: crate::wasm::func_type(&crate::wasm::Engine::default(), vec![], vec![]) };
        assert!(resolve_import(&d, &mut HashMap::new()).is_ok());
    }

    /// The mods builds of economy, orders, targeting, units and weapons fit in the plain set in place of the plain ones, with the data words
    /// g_modRegion and g_hookWords and no import the plain ones lack but hooks.Raise, and the plain builds have no such word.
    #[cfg(feature = "mods")]
    #[test]
    fn the_mods_builds_that_raise_hooks_fit() {
        let mut core: Value = serde_json::from_str(MANIFEST).unwrap();
        crate::mods::hooks::declare(&mut core);
        let mods = |n: &str| match n {
            "economy" => Some(wasm_bytes!("economy_mods")),
            "orders" => Some(wasm_bytes!("orders_mods")),
            "targeting" => Some(wasm_bytes!("targeting_mods")),
            "units" => Some(wasm_bytes!("units_mods")),
            "weapons" => Some(wasm_bytes!("weapons_mods")),
            _ => None,
        };
        let set: Vec<(&str, &[u8])> = core["modules"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e["name"].as_str())
            .filter(|n| *n != "presentation")
            .map(|n| (n, mods(n).unwrap_or_else(|| plain_module_bytes(n))))
            .collect();
        let checked = crate::linkcheck::check_set(&core, &set, routes::payload_size).unwrap();
        for name in ["economy", "orders", "targeting", "units", "weapons"] {
            let c = checked.iter().find(|c| c.manifest["name"] == name).unwrap();
            assert_eq!(c.manifest["data"].as_array().unwrap().last().unwrap(), "g_hookWords");
            let (plain, with) = (crate::linkcheck::Binary::read(plain_module_bytes(name)), crate::linkcheck::Binary::read(mods(name).unwrap()));
            assert!(with.globals.contains_key("g_hookWords"));
            assert!(!plain.globals.contains_key("g_modRegion") && !plain.globals.contains_key("g_hookWords"));
            let mut want: Vec<_> = plain.imports.into_keys().collect();
            want.push(("hooks".to_string(), "Raise".to_string()));
            want.sort();
            assert_eq!(with.imports.into_keys().collect::<Vec<_>>(), want);
        }
    }

    #[test]
    fn the_core_lists_its_native_slots() {
        use crate::play::{eslots_ai, eslots_misc, eslots_mission, eslots_players};
        let core: Value = serde_json::from_str(MANIFEST).unwrap();
        let listed = |m: Module, slot: &str| core["modules"].as_array().unwrap().iter().any(|p| p["name"] == m.name() && p["engine"].get(slot).is_some());
        let native = [eslots_ai::NATIVE, eslots_misc::NATIVE, eslots_mission::NATIVE, eslots_players::NATIVE].concat();
        let missing: Vec<String> = native.iter().filter(|(m, s)| !listed(*m, s)).map(|(m, s)| format!("{}.{s}", m.name())).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn the_core_provides_what_it_declares() {
        let core: Value = serde_json::from_str(MANIFEST).unwrap();
        for (group, slots) in core["signatures"].as_object().unwrap() {
            for slot in slots.as_object().unwrap().keys() {
                let d = ImportDesc { group: group.clone(), name: slot.clone(), ty: crate::wasm::func_type(&crate::wasm::Engine::default(), vec![], vec![]) };
                let target = resolve_import(&d, &mut HashMap::new());
                assert!(matches!(target, Ok(Target2::Native(_))), "{group}.{slot}");
            }
        }
    }
}
