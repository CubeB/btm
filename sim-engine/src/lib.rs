//! sim-engine: hosts the 14 simulation modules in one wasmtime Store with one shared memory and one shared table.
//! A local, unofficial hack: loud failures, conformance not required.
//!
//! Where the records live (all absolute addresses, from `block_base` = 1048576):
//!   Game        block_base + 0x1000   (size 234062)  -> `game_addr()`
//!   SimGlobals  block_base + 0x50000  (size 49244)   -> `globals_addr()`
//!   sim event queue (SimEventQueue, 131088 bytes) at block_base + 0x60000 -> `queue_addr()`
//!   SimAlloc heap from block_base + 0x100000 up to the radar arena (the last 2 MiB of `block_size`)
//! A module learns the Game record from its data word `g_game` (and the globals from `g_simGlobals`), which this
//! host writes at load and again before every top-level call; the match-load code therefore only has to fill the
//! records at those addresses (pointers stored in the block are block offsets, i.e. address - block_base).
pub mod gaf;
pub mod host;
pub mod rand;
pub mod world;

use host::{HostState, Where, ARENA_SIZE};
use sim::alloc::SimHeap;
use sim::layout;
use sim::manifest::{manifest, Module as ManifestModule};
use sim::mem::Mem;
use sim::plan::{Arg, Delivery, Router, Step};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use wasmtime::error::{format_err, Result as WResult};
use wasmtime::{Caller, ExternType, Linker, Memory, MemoryType, Module, Ref, RefType, Store, Table, TableType, Val};

pub use host::{invoke, MAX_DEPTH};
pub use rand::Rng;

/// A router that delivers nothing.
pub struct NoRouter;
impl Router for NoRouter {
    fn on_emit(&mut self, _p: &str, _payload: &[u8], _in_tick: bool) -> Vec<Delivery> {
        Vec::new()
    }
    fn drain(&mut self, _s: &str) -> Vec<Vec<u8>> {
        Vec::new()
    }
    fn reset(&mut self) {}
}

#[derive(Clone, Debug)]
pub struct Options {
    pub verbose: bool,
    /// modules whose plan `Call` and `Drain` steps are no-ops (they stay loaded)
    pub skip_modules: Vec<String>,
    /// bytes of the state block (default: the manifest's block_size; at most block_max)
    pub block_size: Option<u32>,
    pub game_off: u32,
    pub globals_off: u32,
    pub queue_off: u32,
    pub heap_off: u32,
    /// print the import summary table at load
    pub print_summary: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            verbose: false,
            skip_modules: Vec::new(),
            block_size: None,
            game_off: 0x1000,
            globals_off: 0x50000,
            queue_off: 0x60000,
            heap_off: 0x100000,
            print_summary: true,
        }
    }
}

#[derive(Default, Debug, Clone)]
pub struct ImportSummary {
    /// group -> (implemented, stubbed), counted over distinct group.name imports
    pub groups: BTreeMap<String, (usize, usize)>,
    /// group -> names of stubbed imports
    pub stubbed: BTreeMap<String, Vec<String>>,
    pub unresolved: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct SimEventRec {
    pub kind: u16,
    pub flags: u16,
    pub tick: u32,
    pub args: [u32; 6],
}

pub type NativeFn = Box<dyn FnMut(&mut Engine) -> Result<(), String>>;

/// `BTM_TRACE=units.CreateUnit,map,*` prints every cross-module call to a listed slot (or module, or `*`) with its
/// arguments and results (local debugging aid).
fn trace_filter() -> Option<&'static Vec<String>> {
    static F: std::sync::OnceLock<Option<Vec<String>>> = std::sync::OnceLock::new();
    F.get_or_init(|| std::env::var("BTM_TRACE").ok().filter(|v| !v.is_empty()).map(|v| v.split(',').map(|s| s.trim().to_string()).collect())).as_ref()
}

pub struct Engine {
    store: Store<HostState>,
    mem: Memory,
    modules: Vec<String>,
    /// data word addresses (in the module's window): module -> name -> address
    words: HashMap<String, HashMap<String, u32>>,
    region: HashMap<String, u32>,
    named: HashMap<String, i32>,
    natives: HashMap<String, NativeFn>,
    native_logged: HashSet<String>,
    summary: ImportSummary,
    verbose: bool,
}

fn err<T>(r: WResult<T>) -> Result<T, String> {
    r.map_err(|e| format!("{e:#}"))
}

fn zero_results(ft: &wasmtime::FuncType, r: &mut [Val]) {
    for (i, t) in ft.results().enumerate() {
        if let Some(s) = r.get_mut(i) {
            *s = Val::default_for_ty(&t).unwrap_or(Val::I32(0));
        }
    }
}

impl Engine {
    pub fn new(modules_dir: &Path, opts: Options) -> Result<Engine, String> {
        err(Self::new_inner(modules_dir, opts))
    }

    fn new_inner(dir: &Path, opts: Options) -> WResult<Engine> {
        let man = manifest();
        let block_size = opts.block_size.unwrap_or(man.block_size);
        if block_size > man.block_max || block_size < opts.heap_off + ARENA_SIZE + 65536 {
            return Err(format_err!("block_size {block_size} is out of range"));
        }
        let bb = man.block_base;
        let at = Where {
            block_base: bb,
            block_size,
            game: bb + opts.game_off,
            globals: bb + opts.globals_off,
            queue: bb + opts.queue_off,
            arena_base: bb + block_size - ARENA_SIZE,
            scratch: man.scratch,
            load_data: man.load_data,
        };
        let heap = SimHeap::new(bb + opts.heap_off, block_size - opts.heap_off - ARENA_SIZE);
        let to_load: Vec<&ManifestModule> =
            man.modules.iter().filter(|m| m.name != "presentation" && dir.join(format!("{}.wasm", m.name)).exists()).collect();
        for m in man.modules.iter().filter(|m| m.name != "presentation") {
            if !to_load.iter().any(|l| l.name == m.name) {
                eprintln!("engine: module {} has no {}.wasm in {}, not loaded", m.name, m.name, dir.display());
            }
        }
        let state = HostState {
            mem: None,
            funcs: HashMap::new(),
            router: Some(Box::new(NoRouter)),
            heap,
            rng: Rng::default(),
            logged: HashSet::new(),
            depth: 0,
            stack: Vec::new(),
            scratch_sp: 0,
            in_tick: false,
            skip: opts.skip_modules.iter().cloned().collect(),
            loaded: to_load.iter().map(|m| m.name.clone()).collect(),
            at,
            arena_top: 0,
            verbose: opts.verbose,
            stub_calls: HashMap::new(),
        };
        let engine = wasmtime::Engine::default();
        let mut store = Store::new(&engine, state);
        let pages = man.memory_pages;
        let mem = Memory::new(&mut store, MemoryType::new(pages, Some(pages))?)?;
        let table = Table::new(&mut store, TableType::new(RefType::FUNCREF, man.table_size, Some(man.table_size))?, Ref::Func(None))?;
        store.data_mut().mem = Some(mem);

        // class word table at the start of the load data (module-abi 7.1): distinct non-zero words, the host's own
        {
            let d = mem.data_mut(&mut store);
            let lb = man.load_data.0 as usize;
            for i in 0..layout::CLASS_WORDS.len() {
                let w = 0x4357_0000u32 + 0x100 * (i as u32 + 1);
                d[lb + 4 * i..lb + 4 * i + 4].copy_from_slice(&w.to_le_bytes());
            }
        }

        let mut summary = ImportSummary::default();
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let loaded: HashSet<String> = to_load.iter().map(|m| m.name.clone()).collect();
        let mut words: HashMap<String, HashMap<String, u32>> = HashMap::new();
        let mut instances = Vec::new();

        for mm in &to_load {
            let me = mm.name.clone();
            let wasm = dir.join(format!("{}.wasm", me));
            let module = Module::from_file(&engine, &wasm).map_err(|e| format_err!("loading {}: {e:#}", wasm.display()))?;
            let mut linker: Linker<HostState> = Linker::new(&engine);
            for imp in module.imports() {
                let (g, n) = (imp.module().to_string(), imp.name().to_string());
                match imp.ty() {
                    ExternType::Memory(_) => {
                        linker.define(&store, &g, &n, mem)?;
                    }
                    ExternType::Table(_) => {
                        linker.define(&store, &g, &n, table)?;
                    }
                    ExternType::Func(ft) => {
                        let first = seen.insert((g.clone(), n.clone()));
                        let (m2, g2, n2) = (me.clone(), g.clone(), n.clone());
                        let tramp_target = man.module(&g).filter(|t| loaded.contains(&t.name) && t.exports.contains(&n) && !t.is_engine_slot(&n));
                        let imp_ok = host::is_implemented(&g, &n);
                        if g == "services" && imp_ok {
                            if first {
                                summary.groups.entry(g.clone()).or_default().0 += 1;
                            }
                            linker.func_new(&g, &n, ft, move |mut c: Caller<'_, HostState>, p, r| host::svc(&mut c, &m2, &n2, p, r))?;
                        } else if (g == "econworld" || g == "pathworld") && imp_ok {
                            if first {
                                summary.groups.entry(g.clone()).or_default().0 += 1;
                            }
                            // econworld.Emit publishes as economy; for pathworld the caller is pathfinding
                            linker.func_new(&g, &n, ft, move |mut c: Caller<'_, HostState>, p, r| host::world(&mut c, &g2, &m2, &n2, p, r))?;
                        } else if let Some(t) = tramp_target {
                            if first {
                                summary.groups.entry(g.clone()).or_default().0 += 1;
                            }
                            let key = (t.name.clone(), n.clone());
                            linker.func_new(&g, &n, ft, move |mut c: Caller<'_, HostState>, p, r| {
                                if key.0 == "scripts" && key.1 == "FindScript" && matches!(p.first(), Some(Val::I32(0))) {
                                    // a unit with no script (null Unit.script): "no such script"
                                    if let Some(x) = r.get_mut(0) {
                                        *x = Val::I32(-1);
                                    }
                                    return Ok(());
                                }
                                let f = c.data().funcs.get(&key).copied().ok_or_else(|| format_err!("no export {}.{}", key.0, key.1))?;
                                let st = c.data_mut();
                                if st.depth >= host::MAX_DEPTH {
                                    return Err(format_err!("slot {}.{}: called past the cap of {} module calls: {}", key.0, key.1, host::MAX_DEPTH, st.stack.join(" > ")));
                                }
                                st.depth += 1;
                                st.stack.push(format!("{}.{}", key.0, key.1));
                                let res = f.call(&mut c, p, r);
                                let st = c.data_mut();
                                st.depth -= 1;
                                st.stack.pop();
                                if let Some(want) = trace_filter() {
                                    let full = format!("{}.{}", key.0, key.1);
                                    if want.iter().any(|w| w == "*" || *w == full || *w == key.0) {
                                        let fmt = |v: &Val| match v {
                                            Val::I32(x) => format!("{x}"),
                                            Val::F32(b) => format!("f{}", f32::from_bits(*b)),
                                            Val::F64(b) => format!("d{}", f64::from_bits(*b)),
                                            Val::I64(x) => format!("{x}L"),
                                            _ => "?".into(),
                                        };
                                        eprintln!(
                                            "trace {} -> {}({}) => [{}]",
                                            m2,
                                            full,
                                            p.iter().map(fmt).collect::<Vec<_>>().join(", "),
                                            r.iter().map(fmt).collect::<Vec<_>>().join(", ")
                                        );
                                        if full == "scripts.QueryScript" {
                                            if let (Some(mem), Some(a2), Some(a3)) = (c.data().mem, p.get(2).and_then(|v| v.i32()), p.get(3).and_then(|v| v.i32())) {
                                                let d = mem.data(&c);
                                                let rd = |a: i32| d.get(a as usize..a as usize + 4).map(|b| i32::from_le_bytes(b.try_into().unwrap())).unwrap_or(-1);
                                                eprintln!("trace   QueryScript out words: {} {}", rd(a2), rd(a3));
                                            }
                                        }
                                    }
                                }
                                res
                            })?;
                        } else {
                            // stub: log once, return zeros
                            let known_group = man.module(&g).is_some() || matches!(g.as_str(), "services" | "econworld" | "pathworld" | "network");
                            if !known_group {
                                summary.unresolved.push(format!("{me}: {g}.{n}"));
                                continue;
                            }
                            if first {
                                summary.groups.entry(g.clone()).or_default().1 += 1;
                                summary.stubbed.entry(g.clone()).or_default().push(n.clone());
                            }
                            let ft2 = ft.clone();
                            linker.func_new(&g, &n, ft, move |mut c: Caller<'_, HostState>, _p, r| {
                                let st = c.data_mut();
                                *st.stub_calls.entry(format!("{g2}.{n2}")).or_default() += 1;
                                st.log_once(&format!("stub.{g2}.{n2}"), format!("engine: unimplemented import {g2}.{n2} called (first call from module {m2})"));
                                zero_results(&ft2, r);
                                Ok(())
                            })?;
                        }
                    }
                    _ => return Err(format_err!("{me}: import {g}.{n} is of a kind this host does not give")),
                }
            }
            if !summary.unresolved.is_empty() {
                continue;
            }
            // the window starts zeroed (a fresh memory is); instantiate
            let inst = linker.instantiate(&mut store, &module).map_err(|e| format_err!("instantiating {me}: {e:#}"))?;
            let mut w = HashMap::new();
            for name in &mm.data {
                match inst.get_global(&mut store, name).map(|g| g.get(&mut store)) {
                    Some(Val::I32(a)) => {
                        w.insert(name.clone(), a as u32);
                    }
                    _ => return Err(format_err!("{me}: data word {name} is not an exported i32 global")),
                }
            }
            words.insert(me.clone(), w);
            let exports: Vec<(String, wasmtime::Func)> = inst
                .exports(&mut store)
                .filter_map(|e| {
                    let n = e.name().to_string();
                    e.into_func().map(|f| (n, f))
                })
                .collect();
            for (n, f) in exports {
                store.data_mut().funcs.insert((me.clone(), n), f);
            }
            // loader table entries: slot i at table_base + i when the entry is still empty
            for (i, s) in mm.exports.iter().enumerate() {
                let idx = mm.table_base + i as u32;
                if let Some(f) = store.data().funcs.get(&(me.clone(), s.clone())).copied() {
                    if idx < man.table_size && matches!(table.get(&mut store, idx as u64), Some(Ref::Func(None))) {
                        table.set(&mut store, idx as u64, Ref::Func(Some(f)))?;
                    }
                } else if !mm.is_engine_slot(s) {
                    eprintln!("engine: {me} does not export the slot {s}");
                }
            }
            instances.push(me);
        }
        if !summary.unresolved.is_empty() {
            return Err(format_err!("unresolved imports: {}", summary.unresolved.join(", ")));
        }
        if opts.print_summary {
            print_summary(&summary);
        }
        let mut e = Engine {
            store,
            mem,
            modules: instances,
            words,
            region: HashMap::new(),
            named: HashMap::new(),
            natives: HashMap::new(),
            native_logged: HashSet::new(),
            summary,
            verbose: opts.verbose,
        };
        e.write_data_words();
        e.refuel_all()?;
        Ok(e)
    }

    // ---- accessors -------------------------------------------------------------------------------------------

    pub fn mem(&mut self) -> Mem<'_> {
        Mem::new(self.mem.data_mut(&mut self.store))
    }
    pub fn heap(&mut self) -> &mut SimHeap {
        &mut self.store.data_mut().heap
    }
    /// Allocates zeroed bytes in the block heap (the SimAlloc a module would get); 0 when exhausted.
    pub fn alloc(&mut self, size: u32) -> u32 {
        let (d, st) = self.mem.data_and_store_mut(&mut self.store);
        st.heap.alloc(&mut Mem::new(d), size)
    }
    pub fn game_addr(&self) -> u32 {
        self.store.data().at.game
    }
    pub fn globals_addr(&self) -> u32 {
        self.store.data().at.globals
    }
    pub fn queue_addr(&self) -> u32 {
        self.store.data().at.queue
    }
    pub fn block_base(&self) -> u32 {
        self.store.data().at.block_base
    }
    pub fn rng(&mut self) -> &mut Rng {
        &mut self.store.data_mut().rng
    }
    /// (import name, call count) of every stubbed import that was called, sorted by name.
    pub fn stub_calls(&self) -> Vec<(String, u64)> {
        let mut v: Vec<_> = self.store.data().stub_calls.iter().map(|(k, c)| (k.clone(), *c)).collect();
        v.sort();
        v
    }
    pub fn summary(&self) -> &ImportSummary {
        &self.summary
    }
    pub fn loaded_modules(&self) -> &[String] {
        &self.modules
    }
    pub fn has_export(&self, module: &str, slot: &str) -> bool {
        self.store.data().funcs.contains_key(&(module.to_string(), slot.to_string()))
    }
    pub fn set_router(&mut self, r: Box<dyn Router>) {
        self.store.data_mut().router = Some(r);
    }
    /// Whether emits are made inside a tick (passed to `Router::on_emit`).
    pub fn set_in_tick(&mut self, v: bool) {
        self.store.data_mut().in_tick = v;
    }
    pub fn set_named(&mut self, name: &str, v: i32) {
        self.named.insert(name.to_string(), v);
    }
    pub fn set_native(&mut self, name: &str, f: NativeFn) {
        self.natives.insert(name.to_string(), f);
    }
    /// The `g_region` of a module: the address of its state region, written with the data words before each call.
    pub fn set_region(&mut self, module: &str, addr: u32) {
        self.region.insert(module.to_string(), addr);
        self.write_data_words();
    }
    pub fn set_skip(&mut self, modules: &[&str]) {
        self.store.data_mut().skip = modules.iter().map(|s| s.to_string()).collect();
    }

    /// The pending sim events (head to tail) of the queue in the block, emptied; also empties the radar arena.
    pub fn drain_sim_events(&mut self) -> Vec<SimEventRec> {
        let q = self.queue_addr();
        let mut m = self.mem();
        let (head, tail) = (m.r32(q), m.r32(q + 4));
        let mut v = Vec::new();
        let mut i = head;
        while i != tail {
            let a = q + layout::sim_event_queue::RECORDS as u32 + (i % 4096) * 32;
            let mut args = [0u32; 6];
            for (j, x) in args.iter_mut().enumerate() {
                *x = m.r32(a + 8 + 4 * j as u32);
            }
            v.push(SimEventRec { kind: m.r16(a), flags: m.r16(a + 2), tick: m.r32(a + 4), args });
            i = i.wrapping_add(1);
        }
        m.w32(q, tail);
        self.store.data_mut().arena_top = 0;
        v
    }

    // ---- data words, fuel ------------------------------------------------------------------------------------

    /// Writes g_game, g_simGlobals, g_extTdf, g_blockBase and g_region of every module.
    pub fn write_data_words(&mut self) {
        let at = self.store.data().at;
        let (d, _) = self.mem.data_and_store_mut(&mut self.store);
        let mut m = Mem::new(d);
        for (module, w) in &self.words {
            for (name, &a) in w {
                match name.as_str() {
                    "g_game" => m.w32(a, at.game),
                    "g_simGlobals" => m.w32(a, at.globals),
                    "g_blockBase" => m.w32(a, at.block_base),
                    "g_extTdf" => m.slice_mut(a, 4).copy_from_slice(b"tdf\0"),
                    "g_region" => m.w32(a, self.region.get(module).copied().unwrap_or(0)),
                    _ => {}
                }
            }
        }
    }

    fn refuel(&mut self, module: &str) -> WResult<()> {
        if self.has_export(module, "__fuel_set") {
            let f = self.store.data().funcs[&(module.to_string(), "__fuel_set".to_string())];
            f.call(&mut self.store, &[Val::I64(1 << 60)], &mut [])?;
        }
        Ok(())
    }
    fn refuel_all(&mut self) -> WResult<()> {
        for m in self.modules.clone() {
            self.refuel(&m)?;
        }
        Ok(())
    }

    // ---- calling ---------------------------------------------------------------------------------------------

    pub fn call(&mut self, module: &str, slot: &str, args: &[i32]) -> Result<i32, String> {
        if !self.has_export(module, slot) {
            return Err(format!("{module}.{slot}: no such export (module not loaded, or an engine slot)"));
        }
        self.write_data_words();
        if self.store.data().depth == 0 {
            err(self.refuel(module)).map_err(|e| format!("{module}.{slot}: __fuel_set: {e}"))?;
        }
        match invoke(&mut self.store, module, slot, args) {
            Ok(v) => Ok(v),
            Err(e) => {
                let st = self.store.data_mut();
                let stack = st.stack.join(" > ");
                st.depth = 0;
                st.stack.clear();
                st.scratch_sp = 0;
                Err(format!("{module}.{slot} failed: {e:#}{}", if stack.is_empty() { String::new() } else { format!(" (call stack: {stack})") }))
            }
        }
    }

    /// Executes a plan. `Named` arguments resolve through `set_named`, then the built-ins `game`, `globals`/
    /// `simglobals`, `block`, `tick`.
    pub fn run(&mut self, plan: &[Step]) -> Result<(), String> {
        err(self.refuel_all())?;
        self.write_data_words();
        for step in plan {
            match step {
                Step::Call { module, slot, args, optional } => {
                    if self.store.data().skip.contains(*module) {
                        continue;
                    }
                    if !self.has_export(module, slot) {
                        if *optional {
                            continue;
                        }
                        return Err(format!("plan: {module}.{slot} is not exported and the step is not optional"));
                    }
                    let mut a = Vec::with_capacity(args.len());
                    for x in args {
                        a.push(match x {
                            Arg::Const(v) => *v,
                            Arg::Named(n) => self.resolve_named(n)?,
                        });
                    }
                    self.call(module, slot, &a)?;
                }
                Step::Drain { subscribers } => {
                    for s in subscribers {
                        if self.store.data().skip.contains(*s) {
                            continue;
                        }
                        self.write_data_words();
                        if let Err(e) = host::drain_subscriber(&mut self.store, s) {
                            let st = self.store.data_mut();
                            st.depth = 0;
                            st.stack.clear();
                            st.scratch_sp = 0;
                            return Err(format!("drain of {s} failed: {e:#}"));
                        }
                    }
                }
                Step::Native { name } => match self.natives.remove(*name) {
                    Some(mut f) => {
                        let r = f(self);
                        self.natives.entry(name.to_string()).or_insert(f);
                        r.map_err(|e| format!("native step {name}: {e}"))?;
                    }
                    None => {
                        if self.native_logged.insert(name.to_string()) {
                            eprintln!("engine: native step {name} has no registered implementation, skipped");
                        }
                    }
                },
                Step::Phase { name } => {
                    if self.verbose {
                        eprintln!("engine: phase {name}");
                    }
                }
            }
        }
        Ok(())
    }

    fn resolve_named(&mut self, n: &str) -> Result<i32, String> {
        if let Some(v) = self.named.get(n) {
            return Ok(*v);
        }
        match n {
            "game" => Ok(self.game_addr() as i32),
            "globals" | "simglobals" | "sim_globals" => Ok(self.globals_addr() as i32),
            "block" | "block_base" => Ok(self.block_base() as i32),
            "tick" => {
                let a = self.game_addr() + layout::game::TICKS as u32;
                Ok(self.mem().r32(a) as i32)
            }
            _ => Err(format!("plan: unknown named argument {n:?} (use set_named)")),
        }
    }
}

fn print_summary(s: &ImportSummary) {
    eprintln!("engine: import summary (distinct imports, implemented / stubbed)");
    eprintln!("  {:<12} {:>11} {:>8}", "group", "implemented", "stubbed");
    let (mut ti, mut ts) = (0, 0);
    for (g, (i, st)) in &s.groups {
        eprintln!("  {:<12} {:>11} {:>8}", g, i, st);
        ti += i;
        ts += st;
    }
    eprintln!("  {:<12} {:>11} {:>8}", "total", ti, ts);
    for (g, names) in &s.stubbed {
        eprintln!("  stubbed {g}: {}", names.join(", "));
    }
}
