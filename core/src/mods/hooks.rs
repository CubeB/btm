//! The hook dispatch (`specs/hooks.md`): the `hooks` import group, calling and combining the handlers, the effects they
//! send and the mods' random streams and stores. Everything here is behind the `mods` feature.
use super::region::{splitmix64, Region, N};
use crate::play::host::Host;
use crate::play::mem::Mem;
use crate::play::machine::{ai32, err, host, ret_i32, Native};
use crate::play::routes::Module;
use crate::wasm::{AsContextMut, Caller, Func, Val};
use std::collections::VecDeque;

/// The hook buffer (section 4.3): the argument list, then `current` and `out`, each sized for `Raise`'s 8192 items.
pub const HOOK_BUFFER: u32 = 69632;
const CURRENT: u32 = HOOK_BUFFER + 4 * (6 + MAX_ITEMS);
const OUT: u32 = CURRENT + 4 * MAX_ITEMS;
/// The first module window's `data_base` in the manifest: the buffer's 98328 bytes in use end before it.
const FIRST_WINDOW: u32 = 196608;
const _: () = assert!(OUT + 4 * MAX_ITEMS <= FIRST_WINDOW);
const MAX_ITEMS: u32 = 8192;
/// The sends a mod may make in one tick (section 4.5).
const SENDS_PER_TICK: u32 = 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Event,
    Allow,
    Value,
}

/// A hook point of the catalogue (section 4.9): its kind, *F*, *I*, the fixed word that is its subject and the subject's
/// range (section 3.5).
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub name: &'static str,
    pub kind: Kind,
    pub fixed: u32,
    pub item: u32,
    pub subject: u32,
    pub range: u32,
}

pub const POINTS: [Point; N as usize] = [
    Point { name: "CanTarget", kind: Kind::Allow, fixed: 3, item: 1, subject: 2, range: 256 },
    Point { name: "CobGetValue", kind: Kind::Value, fixed: 6, item: 0, subject: 1, range: 65536 },
    Point { name: "CobSetValue", kind: Kind::Event, fixed: 3, item: 0, subject: 1, range: 65536 },
    Point { name: "UnitCreated", kind: Kind::Event, fixed: 3, item: 0, subject: 1, range: 65536 },
    Point { name: "AllowReclaim", kind: Kind::Allow, fixed: 3, item: 0, subject: 2, range: 65536 },
];

pub fn id_of(name: &str) -> Option<u32> {
    POINTS.iter().position(|p| p.name == name).map(|i| i as u32 + 1)
}

/// The names of the group and their kinds, as the game manifest's `signatures` table writes them (section 2).
pub const SIGNATURES: [(&str, &[&str], &str); 9] = [
    ("Raise", &["int", "linear", "int", "linear"], "int"),
    ("Random", &[], "int"),
    ("Send", &["linear", "int"], "int"),
    ("Outcome", &["int"], "int"),
    ("Self", &[], "int"),
    ("FindMod", &["linear"], "int"),
    ("Store", &["int"], "linear"),
    ("StoreSize", &["int"], "int"),
    ("StoreWrite", &["int", "linear", "int"], "int"),
];

/// Declares the group, major 1, in a game manifest, as a machine with a mod set loads the hooking builds that import it.
pub fn declare(manifest: &mut serde_json::Value) {
    manifest["majors"]["hooks"] = serde_json::json!(1);
    let mut sigs = serde_json::Map::new();
    for (n, args, ret) in SIGNATURES {
        sigs.insert(n.to_string(), serde_json::json!([args, ret]));
    }
    manifest["signatures"]["hooks"] = serde_json::Value::Object(sigs);
}

/// A handler module's data words (section 2).
pub const DATA_WORDS: [&str; 5] = ["g_game", "g_simGlobals", "g_extTdf", "g_blockBase", "g_modRegion"];

/// The loader's checks of a handler module (section 2) beside those of every module: it imports exactly the names of the
/// `hooks` group its part lists, of the group's kinds, and nothing else but the memory and the table; it exports its
/// handlers with the handler kinds, `__fuel_set`, `__fuel_get` and its data words, and nothing else; and its data lies in
/// its window.
pub fn check_module(wasm: &[u8], imports: &[String], exports: &[String], data_base: u32, window: u32) -> Result<(), String> {
    use wasmparser::ValType::{I32, I64};
    let b = crate::linkcheck::Binary::read(wasm);
    for ((group, name), sig) in &b.imports {
        let want = SIGNATURES.iter().find(|s| s.0 == name.as_str() && group == "hooks" && name != "Raise" && imports.contains(name));
        let Some((_, args, ret)) = want else { return Err(format!("imports {group}.{name}, which its part doesn't list")) };
        let kinds = (args.iter().map(|s| s.to_string()).collect(), ret.to_string());
        if crate::linkcheck::kinds_types(&kinds).as_ref() != Some(sig) {
            return Err(format!("imports hooks.{name} with other kinds than the group's"));
        }
    }
    if let Some(n) = imports.iter().find(|n| !b.imports.contains_key(&("hooks".to_string(), n.to_string()))) {
        return Err(format!("doesn't import hooks.{n}, which its part lists"));
    }
    if let Some((g, n)) = b.others.iter().find(|(g, n)| g != "env" || !matches!(n.as_str(), "memory" | "__indirect_function_table")) {
        return Err(format!("imports {g}.{n}, which is no function"));
    }
    let handler = (vec![I32; 5], vec![I32]);
    for e in exports {
        if b.funcs.get(e) != Some(&handler) {
            return Err(format!("export {e} is not a handler(hook, args, count, current, out)"));
        }
    }
    if b.funcs.get("__fuel_set") != Some(&(vec![I64], vec![])) || b.funcs.get("__fuel_get") != Some(&(vec![], vec![I64])) {
        return Err("doesn't export __fuel_set and __fuel_get".to_string());
    }
    if let Some(extra) = b.funcs.keys().filter(|f| !exports.contains(f) && !f.starts_with("__fuel_")).min() {
        return Err(format!("exports {extra}, which no handler names"));
    }
    if let Some(w) = DATA_WORDS.iter().find(|w| b.globals.get(**w) != Some(&true)) {
        return Err(format!("doesn't export the data word {w}"));
    }
    if let Some(extra) = b.globals.keys().filter(|g| !DATA_WORDS.contains(&g.as_str())).min() {
        return Err(format!("exports the data word {extra}, which a handler module has not"));
    }
    for p in wasmparser::Parser::new(0).parse_all(wasm) {
        let Ok(wasmparser::Payload::DataSection(r)) = p else { continue };
        for d in r.into_iter().flatten() {
            if let wasmparser::DataKind::Active { offset_expr, .. } = d.kind {
                let mut ops = offset_expr.get_operators_reader();
                let at = match ops.read() {
                    Ok(wasmparser::Operator::I32Const { value }) => value as u32 as u64,
                    _ => return Err("a data segment's offset is not a constant".to_string()),
                };
                if at < data_base as u64 || at + d.data.len() as u64 > data_base as u64 + window as u64 {
                    return Err(format!("a data segment lies outside its window ({data_base} to {})", data_base as u64 + window as u64));
                }
            }
        }
    }
    Ok(())
}

/// What answers a handler.
pub enum Answer {
    /// The export of handler module `module`.
    Wasm { module: usize, func: Func },
    /// A Lua script, which the Lua runtime runs (`specs/lua.md`).
    Lua,
}

pub struct Handler {
    pub hook: u32,
    pub mod_index: u32,
    /// The address of its handler filter record.
    pub filter: u32,
    pub answer: Answer,
}

pub struct HandlerModule {
    pub name: String,
    pub data_words: Vec<(String, u32)>,
    pub fuel_set: Option<Func>,
    pub fuel_budget: i64,
}

/// The mod whose handler (or Lua load call) is running, and the tickets its sends were given in the call.
struct Running {
    mod_index: u32,
    may_send: bool,
    tickets: Vec<u32>,
}

struct Queued {
    mod_index: u32,
    ticket: u32,
    target: Module,
    effect: Vec<u8>,
}

/// The dispatch's state beside the region: none of it lasts past a module run but the region's own bytes.
pub struct Hooks {
    pub handlers: Vec<Handler>,
    pub modules: Vec<HandlerModule>,
    /// Per raising module (by `Module` index), bit *h* when its manifest entry lists hook *h* in `raises`.
    pub raises: [u32; 17],
    /// Per mod: its manifest name and its `sends` list.
    pub names: Vec<String>,
    pub sends: Vec<Vec<i32>>,
    running: Option<Running>,
    queue: VecDeque<Queued>,
    delivering: bool,
    /// The raises that reached the dispatch, for the tests.
    pub raised: u64,
}

impl Hooks {
    pub fn new(names: Vec<String>, sends: Vec<Vec<i32>>) -> Hooks {
        Hooks { handlers: Vec::new(), modules: Vec::new(), raises: [0; 17], names, sends, running: None, queue: VecDeque::new(), delivering: false, raised: 0 }
    }
}

fn refuse(name: &str, why: &str) -> Result<(), crate::wasm::Error> {
    Err(err(format!("import hooks.{name}: {why}")))
}

fn parts(h: &mut Host) -> Option<(&Region, &mut Hooks)> {
    let r = h.mod_region.as_deref()?;
    let k = h.hooks.as_deref_mut()?;
    Some((r, k))
}

fn record(r: &Region, m: u32) -> u32 {
    r.base + r.layout.mods[m as usize].record
}

fn dropped(mem: &Mem, r: &Region, m: u32) -> bool {
    mem.r32(record(r, m)) != 0
}

/// Whether a handler's filter record holds subject `s` (section 3.5).
fn holds(mem: &Mem, filter: u32, s: i32, range: u32) -> bool {
    let kind = mem.r32(filter + 8);
    if kind == 0 {
        return true;
    }
    if s < 0 || s as u32 >= range {
        return false;
    }
    mem.r8(filter + 80 + s as u32 / 8) >> (s as u32 % 8) & 1 != 0
}

/// The import group's host functions.
pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        "Raise" => raise as Native,
        "Random" => random as Native,
        "Send" => send as Native,
        "Outcome" => outcome as Native,
        "Self" => self_ as Native,
        "FindMod" => find_mod as Native,
        "Store" => store as Native,
        "StoreSize" => store_size as Native,
        "StoreWrite" => store_write as Native,
        _ => return None,
    })
}

/// The running mod, or the refusal of an import called when no handler runs (section 2).
fn running(h: &mut Host, name: &str) -> Result<u32, crate::wasm::Error> {
    match h.hooks.as_ref().and_then(|k| k.running.as_ref()) {
        Some(r) => Ok(r.mod_index),
        None => Err(err(format!("import hooks.{name}: no handler is running"))),
    }
}

fn reaches(h: &Host, a: u32, n: u64) -> bool {
    a as u64 + n <= h.mem.len() as u64
}

fn raise(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (hook, args, count, answers) = (ai32(p, 0), ai32(p, 1) as u32, ai32(p, 2), ai32(p, 3) as u32);
    let h = host(c);
    let caller = h.stack.last().map(|(m, _)| *m);
    let Some((reg, k)) = parts(h) else { return refuse("Raise", "the mod set has no hook") };
    let _ = reg;
    if hook < 1 || hook > N as i32 {
        return refuse("Raise", &format!("hook {hook} is not 1 to {N}"));
    }
    let point = POINTS[hook as usize - 1];
    if !caller.is_some_and(|m| k.raises[m as usize] >> hook & 1 != 0) {
        return refuse("Raise", &format!("hook {} is not in the module's raises", point.name));
    }
    if !(0..=MAX_ITEMS as i32).contains(&count) {
        return refuse("Raise", &format!("count {count} is outside 0 to {MAX_ITEMS}"));
    }
    if point.item == 0 && count != 1 {
        return refuse("Raise", &format!("count {count} is not 1 for {}", point.name));
    }
    let words = point.fixed + count as u32 * point.item;
    if !reaches(h, args, 4 * words as u64) {
        return refuse("Raise", "the argument list runs past the module memory");
    }
    let answered = point.kind != Kind::Event;
    if answered && !reaches(h, answers, 4 * count as u64) {
        return refuse("Raise", "the answer words run past the module memory");
    }
    let engine: Vec<u32> = if answered { (0..count as u32).map(|i| h.mem.r32(answers + 4 * i)).collect() } else { Vec::new() };
    if point.kind == Kind::Allow && engine.iter().any(|w| *w > 2) {
        return refuse("Raise", "an Allow answer word is not 0, 1 or 2");
    }
    if count == 0 {
        ret_i32(r, 0);
        return Ok(());
    }
    let changed = dispatch(c, hook as u32, args, count as u32, &engine)?;
    let h = host(c);
    let mut result = 0;
    if answered {
        for (i, (got, was)) in changed.iter().zip(&engine).enumerate() {
            h.mem.w32(answers + 4 * i as u32, *got);
            let differs = match point.kind {
                Kind::Allow => (*was == 1) != (*got == 1),
                _ => got != was,
            };
            result += differs as i32;
        }
    }
    ret_i32(r, result);
    Ok(())
}

/// Calls the hook's handlers in order and combines their answers (sections 4.3 and 4.4): each item's result, for Allow 1
/// allowed or 0 refused.
fn dispatch(c: &mut Caller<'_, Host>, hook: u32, args: u32, count: u32, engine: &[u32]) -> Result<Vec<u32>, crate::wasm::Error> {
    let point = POINTS[hook as usize - 1];
    let h = host(c);
    let words = point.fixed + count * point.item;
    let list = h.mem.read(args, 4 * words as usize);
    h.mem.write(HOOK_BUFFER, &list);
    let subject = h.mem.r32(HOOK_BUFFER + 4 * point.subject) as i32;
    let mem = h.mem;
    let Some((reg, k)) = parts(h) else { return Ok(engine.to_vec()) };
    k.raised += 1;
    let todo: Vec<usize> = (0..k.handlers.len())
        .filter(|i| {
            let x = &k.handlers[*i];
            x.hook == hook && !dropped(&mem, reg, x.mod_index) && holds(&mem, x.filter, subject, point.range)
        })
        .collect();
    let mut current = engine.to_vec();
    for i in todo {
        let h = host(c);
        let mem = h.mem;
        // an earlier handler of this raise may have dropped the mod
        if parts(h).is_some_and(|(reg, k)| dropped(&mem, reg, k.handlers[i].mod_index)) {
            continue;
        }
        let (cur, out) = match point.kind {
            Kind::Event => (0, 0),
            kind => {
                for (j, w) in current.iter().enumerate() {
                    h.mem.w32(CURRENT + 4 * j as u32, *w);
                    h.mem.w32(OUT + 4 * j as u32, if kind == Kind::Allow { 0 } else { *w });
                }
                (CURRENT, OUT)
            }
        };
        let Some(out_words) = call(c, i, hook, count, cur, out)? else { continue };
        for (j, w) in out_words.iter().enumerate() {
            match point.kind {
                Kind::Allow => {
                    current[j] = match (current[j], *w) {
                        (0, _) => 0,
                        (_, 2) => 0,
                        (_, 1) => 1,
                        (a, _) => a,
                    }
                }
                Kind::Value => current[j] = *w,
                Kind::Event => {}
            }
        }
    }
    if point.kind == Kind::Allow {
        for w in &mut current {
            *w = (*w == 1) as u32;
        }
    }
    Ok(current)
}

/// One handler call: its `out` words when it succeeds, None when it fails (its sends discarded) or traps (its mod dropped).
fn call(c: &mut Caller<'_, Host>, i: usize, hook: u32, count: u32, cur: u32, out: u32) -> Result<Option<Vec<u32>>, crate::wasm::Error> {
    let point = POINTS[hook as usize - 1];
    let h = host(c);
    let Some((_, k)) = parts(h) else { return Ok(None) };
    let m = k.handlers[i].mod_index;
    let (module, func) = match &k.handlers[i].answer {
        Answer::Wasm { module, func } => (*module, *func),
        // TODO: the Lua runtime's entry for the hook's kind (specs/lua.md) once the Lua module loads; no opinion until then
        Answer::Lua => return Ok(None),
    };
    k.running = Some(Running { mod_index: m, may_send: true, tickets: Vec::new() });
    let (words, fuel_set, budget) = {
        let hm = &k.modules[module];
        (hm.data_words.clone(), hm.fuel_set, hm.fuel_budget)
    };
    for (n, a) in &words {
        let v = match n.as_str() {
            "g_game" => h.game,
            "g_simGlobals" => h.sim,
            "g_extTdf" => u32::from_le_bytes(*b"tdf\0"),
            "g_blockBase" => crate::play::host::BLOCK_BASE,
            "g_modRegion" => h.mod_region.as_ref().map_or(0, |r| r.base),
            _ => 0,
        };
        h.mem.w32(*a, v);
    }
    let mut res = [Val::I32(0)];
    let called = match fuel_set {
        Some(f) => f.call(&mut *c, &[Val::I64(budget)], &mut []),
        None => Ok(()),
    }
    .and_then(|_| func.call(&mut *c, &[Val::I32(hook as i32), Val::I32(HOOK_BUFFER as i32), Val::I32(count as i32), Val::I32(cur as i32), Val::I32(out as i32)], &mut res));
    let h = host(c);
    let run = parts(h).and_then(|(_, k)| k.running.take());
    let tickets = run.map(|r| r.tickets).unwrap_or_default();
    let ok = matches!((&called, &res[0]), (Ok(()), Val::I32(0)));
    let words: Vec<u32> = if point.kind == Kind::Event { Vec::new() } else { (0..count).map(|j| h.mem.r32(out + 4 * j)).collect() };
    let ok = ok && !(point.kind == Kind::Allow && words.iter().any(|w| *w > 2));
    if ok {
        return Ok(Some(words));
    }
    discard(h, m, &tickets);
    if called.is_err() {
        if let Some(r) = h.mod_region.as_deref() {
            h.mem.w32(record(r, m), 1);
        }
    }
    Ok(None)
}

/// Takes a failed handler's sends off the queue: their outcomes become 0, refused.
fn discard(h: &mut Host, m: u32, tickets: &[u32]) {
    let Some((reg, k)) = parts(h) else { return };
    k.queue.retain(|q| !(q.mod_index == m && tickets.contains(&q.ticket)));
    let rec = record(reg, m);
    for t in tickets {
        h.mem.w8(rec + 24 + (t - 1) % 1024, 0);
    }
}

fn random(c: &mut Caller<'_, Host>, _: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let m = running(h, "Random")?;
    let Some((reg, _)) = parts(h) else { return refuse("Random", "no handler is running") };
    let at = record(reg, m) + 8;
    let mut s = h.mem.r64(at);
    let v = splitmix64(&mut s);
    h.mem.write(at, &s.to_le_bytes());
    ret_i32(r, (v >> 32) as i32);
    Ok(())
}

/// The kind's module (section 4.5), whose `Apply` takes it: the interface its name starts with, for a kind that is not an
/// effect. Orders' group kinds are `ExpandGroupCommand`'s, and its `Apply` refuses them.
fn apply_target(kind: u32) -> Option<Module> {
    use crate::play::routes::kind;
    let name = crate::play::routes_gen::kind_name(kind)?;
    if name.contains("_EFFECT_") || kind == kind::ORDERS_GROUP_COMMAND || kind == kind::ORDERS_GROUP_BUILD {
        return None;
    }
    ["wind_meteors", "los_radar", "economy", "features", "targeting", "map", "players", "ai", "weapons", "orders", "movement", "units", "scripts", "pathfinding"]
        .iter()
        .find(|m| name.starts_with(&format!("{}_", m.to_ascii_uppercase())))
        .and_then(|m| Module::from_name(m))
}

fn send(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (effect, size) = (ai32(p, 0) as u32, ai32(p, 1));
    let h = host(c);
    let m = running(h, "Send")?;
    let may = h.hooks.as_ref().and_then(|k| k.running.as_ref()).is_some_and(|r| r.may_send);
    if !may {
        return refuse("Send", "no handler is running");
    }
    if size < 0 || !reaches(h, effect, size as u64) {
        return refuse("Send", "the effect runs past the module memory");
    }
    let kind = if size >= 4 { h.mem.r32(effect) } else { u32::MAX };
    let bytes = h.mem.read(effect, size as usize);
    let target = apply_target(kind).filter(|t| *t == Module::Pathfinding || h.mods[*t as usize].funcs.contains_key("Apply"));
    let mem = h.mem;
    let Some((reg, k)) = parts(h) else { return refuse("Send", "no handler is running") };
    let listed = k.sends.get(m as usize).is_some_and(|s| s.contains(&(kind as i32)));
    let sized = crate::play::routes::payload_size(kind) == Some(size as usize);
    let rec = record(reg, m);
    let (sent, first) = (mem.r32(rec + 4), mem.r32(rec + 16));
    let (Some(target), true, true, true) = (target, listed, sized, sent.wrapping_sub(first) < SENDS_PER_TICK) else {
        ret_i32(r, 0);
        return Ok(());
    };
    let ticket = sent + 1;
    mem.w32(rec + 4, ticket);
    mem.w8(rec + 24 + (ticket - 1) % 1024, 2);
    k.queue.push_back(Queued { mod_index: m, ticket, target, effect: bytes });
    if let Some(run) = k.running.as_mut() {
        run.tickets.push(ticket);
    }
    ret_i32(r, ticket as i32);
    Ok(())
}

fn outcome(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let t = ai32(p, 0);
    let h = host(c);
    let m = running(h, "Outcome")?;
    let Some((reg, _)) = parts(h) else { return refuse("Outcome", "no handler is running") };
    let rec = record(reg, m);
    let sent = h.mem.r32(rec + 4);
    let v = if t <= 0 || t as u32 > sent || (t as u64) + 1024 < sent as u64 + 1 { -1 } else { h.mem.r8(rec + 24 + (t as u32 - 1) % 1024) as i32 };
    ret_i32(r, v);
    Ok(())
}

fn self_(c: &mut Caller<'_, Host>, _: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let m = running(host(c), "Self")?;
    ret_i32(r, m as i32);
    Ok(())
}

fn find_mod(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let at = ai32(p, 0) as u32;
    let h = host(c);
    running(h, "FindMod")?;
    let all = h.mem.all();
    let Some(n) = all.get(at as usize..).and_then(|s| s.iter().position(|b| *b == 0)) else {
        return refuse("FindMod", "the name runs past the module memory");
    };
    let name = &all[at as usize..at as usize + n];
    let i = h.hooks.as_ref().and_then(|k| k.names.iter().position(|x| x.as_bytes() == name));
    ret_i32(r, i.map_or(-1, |i| i as i32));
    Ok(())
}

/// Mod `m`'s store: its address and size, None when `m` is no index.
fn store_of(h: &Host, m: i32) -> Option<(u32, u32)> {
    let reg = h.mod_region.as_deref()?;
    let a = reg.layout.mods.get(usize::try_from(m).ok()?)?;
    Some((reg.base + a.store, a.store_size))
}

fn store(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    running(h, "Store")?;
    let v = match store_of(h, ai32(p, 0)) {
        Some((a, n)) if n > 0 => a as i32,
        _ => 0,
    };
    ret_i32(r, v);
    Ok(())
}

fn store_size(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    running(h, "StoreSize")?;
    ret_i32(r, store_of(h, ai32(p, 0)).map_or(0, |(_, n)| n as i32));
    Ok(())
}

fn store_write(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (offset, src, size) = (ai32(p, 0), ai32(p, 1) as u32, ai32(p, 2));
    let h = host(c);
    let m = running(h, "StoreWrite")?;
    let Some((at, n)) = store_of(h, m as i32) else { return refuse("StoreWrite", "no handler is running") };
    if offset < 0 || size < 0 || offset as u64 + size as u64 > n as u64 {
        ret_i32(r, 0);
        return Ok(());
    }
    if !reaches(h, src, size as u64) {
        return refuse("StoreWrite", "the source runs past the module memory");
    }
    let bytes = h.mem.read(src, size as usize);
    h.mem.write(at + offset as u32, &bytes);
    if let Some(reg) = h.mod_region.as_deref() {
        reg.mark_store(&h.mem, m as usize);
    }
    ret_i32(r, 1);
    Ok(())
}

/// Runs `f` as mod `m`'s handler for every import but `Send`, as the Lua runtime's `Start` and `Load` calls at the match load
/// do (section 2). The Lua integration calls it around each of them.
pub fn as_loading_mod<C: AsContextMut<Data = Host>, T>(c: &mut C, m: u32, f: impl FnOnce(&mut C) -> T) -> T {
    if let Some(k) = host(c).hooks.as_deref_mut() {
        k.running = Some(Running { mod_index: m, may_send: false, tickets: Vec::new() });
    }
    let v = f(c);
    if let Some(k) = host(c).hooks.as_deref_mut() {
        k.running = None;
    }
    v
}

/// The mods' load point (section 3.5): after row 13 of the match load and before row 14.
pub fn load_point<C: AsContextMut<Data = Host>>(c: &mut C) {
    // The Lua runtime's Start and Load calls for each mod with a synced part run here, before the filters are written.
    let h = host(c);
    if let Some(r) = h.mod_region.as_deref() {
        r.write_filters(&h.mem);
    }
    // TODO: after the last Load, for each Lua handler, the Lua module's Filter(arena, script, hook, record + 8) writes that
    // handler's filter record from byte 8; a return of 1 leaves the record as written above, the empty set.
}

/// At the tick counter's increment: every mod's `tickFirst` becomes its `sent` (section 4.5).
pub fn new_tick(h: &Host) {
    let Some(r) = h.mod_region.as_deref() else { return };
    for a in &r.layout.mods {
        let rec = r.base + a.record;
        h.mem.w32(rec + 16, h.mem.r32(rec + 4));
    }
}

/// Applies the sent effects once a module run ends, oldest first, each in a run of its own (section 4.5). Effects sent while
/// they are applied join the same queue.
pub fn deliver<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), crate::wasm::Error> {
    let Some(k) = host(c).hooks.as_deref_mut() else { return Ok(()) };
    if k.delivering || k.queue.is_empty() {
        return Ok(());
    }
    k.delivering = true;
    let r = deliver_all(c);
    if let Some(k) = host(c).hooks.as_deref_mut() {
        k.delivering = false;
    }
    r
}

fn deliver_all<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), crate::wasm::Error> {
    loop {
        let Some(q) = host(c).hooks.as_deref_mut().and_then(|k| k.queue.pop_front()) else { return Ok(()) };
        let void = host(c).mods[q.target as usize].funcs.get("Apply").is_some_and(|f| f.ty(&*c).results().is_empty());
        let got = crate::play::machine::apply_event(c, q.target, &q.effect)?;
        let h = host(c);
        if let Some(reg) = h.mod_region.as_deref() {
            h.mem.w8(record(reg, q.mod_index) + 24 + (q.ticket - 1) % 1024, (void || got != 0) as u8);
        }
    }
}
